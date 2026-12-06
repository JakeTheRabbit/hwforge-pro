use crate::model::NetworkAdapterInfo;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::NetworkManagement::IpHelper::{
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, SendARP, ICMP_ECHO_REPLY,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeederMode {
    IpRange,
    Cidr,
    CustomList,
    RandomSubnet,
}

impl FeederMode {
    pub fn label(self) -> &'static str {
        match self {
            FeederMode::IpRange => "IP Range",
            FeederMode::Cidr => "CIDR Subnet",
            FeederMode::CustomList => "IP / Host List",
            FeederMode::RandomSubnet => "Random in /24",
        }
    }
}

#[derive(Debug, Clone)]
pub struct IpScanConfig {
    pub targets: Vec<Ipv4Addr>,
    pub ports: Vec<u16>,
    pub threads: usize,
    pub ping_timeout_ms: u32,
    pub port_timeout_ms: u64,
    pub resolve_hostname: bool,
    pub fetch_mac: bool,
    pub fetch_netbios: bool,
    pub fetch_web_detect: bool,
    pub tcp_ping_fallback: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct HostScanResult {
    pub ip: String,
    pub ip_u32: u32,
    pub alive: bool,
    pub ping_ms: Option<u32>,
    pub ttl: Option<u8>,
    pub os_hint: String,
    pub packet_loss_pct: u8,
    pub hostname: String,
    pub netbios_name: String,
    pub mac_address: String,
    pub mac_vendor: String,
    pub open_ports: Vec<u16>,
    pub web_server: String,
    pub web_title: String,
    pub method: String, // "ICMP" | "ARP" | "TCP" | "Dead"
}

pub struct IpScannerEngine {
    pub running: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
    pub scanned_count: Arc<AtomicUsize>,
    pub alive_count: Arc<AtomicUsize>,
    pub open_port_hosts: Arc<AtomicUsize>,
    pub total_targets: Arc<AtomicUsize>,
    pub results: Arc<Mutex<Vec<HostScanResult>>>,
    pub started_at: Arc<Mutex<Option<Instant>>>,
    pub finished_secs: Arc<Mutex<Option<f64>>>,
}

impl Default for IpScannerEngine {
    fn default() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
            scanned_count: Arc::new(AtomicUsize::new(0)),
            alive_count: Arc::new(AtomicUsize::new(0)),
            open_port_hosts: Arc::new(AtomicUsize::new(0)),
            total_targets: Arc::new(AtomicUsize::new(0)),
            results: Arc::new(Mutex::new(Vec::new())),
            started_at: Arc::new(Mutex::new(None)),
            finished_secs: Arc::new(Mutex::new(None)),
        }
    }
}

impl IpScannerEngine {
    pub fn start_scan(&self, cfg: IpScanConfig) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        self.cancel.store(false, Ordering::SeqCst);
        self.scanned_count.store(0, Ordering::SeqCst);
        self.alive_count.store(0, Ordering::SeqCst);
        self.open_port_hosts.store(0, Ordering::SeqCst);
        self.total_targets.store(cfg.targets.len(), Ordering::SeqCst);
        self.results.lock().unwrap().clear();
        *self.started_at.lock().unwrap() = Some(Instant::now());
        *self.finished_secs.lock().unwrap() = None;

        let running = Arc::clone(&self.running);
        let cancel = Arc::clone(&self.cancel);
        let scanned = Arc::clone(&self.scanned_count);
        let alive = Arc::clone(&self.alive_count);
        let open_hosts = Arc::clone(&self.open_port_hosts);
        let results = Arc::clone(&self.results);
        let finished_secs = Arc::clone(&self.finished_secs);
        let started_at = Arc::clone(&self.started_at);

        std::thread::spawn(move || {
            let queue = Arc::new(Mutex::new(cfg.targets.clone().into_iter()));
            let worker_count = cfg.threads.clamp(1, 256).min(cfg.targets.len().max(1));
            let cfg_arc = Arc::new(cfg);

            let mut handles = Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                let q = Arc::clone(&queue);
                let c = Arc::clone(&cfg_arc);
                let cancel_f = Arc::clone(&cancel);
                let scanned_c = Arc::clone(&scanned);
                let alive_c = Arc::clone(&alive);
                let open_c = Arc::clone(&open_hosts);
                let res_m = Arc::clone(&results);

                handles.push(std::thread::spawn(move || {
                    loop {
                        if cancel_f.load(Ordering::Relaxed) {
                            break;
                        }
                        let next_ip = { q.lock().unwrap().next() };
                        let Some(ip) = next_ip else { break };
                        let host = scan_single_host(ip, &c, &cancel_f);
                        if host.alive {
                            alive_c.fetch_add(1, Ordering::Relaxed);
                        }
                        if !host.open_ports.is_empty() {
                            open_c.fetch_add(1, Ordering::Relaxed);
                        }
                        res_m.lock().unwrap().push(host);
                        scanned_c.fetch_add(1, Ordering::Relaxed);
                    }
                }));
            }

            for h in handles {
                let _ = h.join();
            }

            // Sort results cleanly by numeric IP
            results.lock().unwrap().sort_by_key(|r| r.ip_u32);
            if let Some(t0) = *started_at.lock().unwrap() {
                *finished_secs.lock().unwrap() = Some(t0.elapsed().as_secs_f64());
            }
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

fn scan_single_host(ip: Ipv4Addr, cfg: &IpScanConfig, cancel: &AtomicBool) -> HostScanResult {
    let mut res = HostScanResult {
        ip: ip.to_string(),
        ip_u32: u32::from(ip),
        alive: false,
        ping_ms: None,
        ttl: None,
        os_hint: String::new(),
        packet_loss_pct: 100,
        hostname: String::new(),
        netbios_name: String::new(),
        mac_address: String::new(),
        mac_vendor: String::new(),
        open_ports: Vec::new(),
        web_server: String::new(),
        web_title: String::new(),
        method: "Dead".to_string(),
    };

    // 1. Fast Native Win32 ICMP Echo (single fast probe first; 2nd confirmation only if alive)
    if cancel.load(Ordering::Relaxed) {
        return res;
    }
    if let Some((rtt, ttl)) = icmp_ping_once(ip, cfg.ping_timeout_ms) {
        res.alive = true;
        res.ping_ms = Some(rtt);
        res.ttl = Some(ttl);
        res.os_hint = guess_os_from_ttl(ttl).to_string();
        res.packet_loss_pct = 0;
        res.method = "ICMP".to_string();
    }

    // 2. Optional TCP ping fallback on common ports if ICMP didn't reply (fast 200ms connect)
    if !res.alive && cfg.tcp_ping_fallback {
        let probe_ports: &[u16] = if !cfg.ports.is_empty() {
            &cfg.ports[..cfg.ports.len().min(2)]
        } else {
            &[80, 443]
        };
        let to = Duration::from_millis(cfg.port_timeout_ms.min(200));
        for &port in probe_ports {
            if cancel.load(Ordering::Relaxed) {
                return res;
            }
            let t0 = Instant::now();
            if TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), to).is_ok() {
                res.alive = true;
                res.ping_ms = Some(t0.elapsed().as_millis() as u32);
                res.packet_loss_pct = 0;
                res.method = "TCP".to_string();
                res.open_ports.push(port);
                break;
            }
        }
    }

    if !res.alive {
        return res;
    }

    // 3. Native Win32 SendARP (only on alive hosts so dead IPs never trigger 3s ARP timeouts!)
    if cfg.fetch_mac {
        if let Some(mac) = send_arp_mac(ip) {
            res.mac_vendor = lookup_mac_vendor(&mac).to_string();
            res.mac_address = mac;
        }
    }

    // 4. Configurable TCP Port Scan on alive hosts
    let port_timeout = Duration::from_millis(cfg.port_timeout_ms.clamp(80, 3000));
    for &port in &cfg.ports {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if res.open_ports.contains(&port) {
            continue;
        }
        if TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), port_timeout).is_ok() {
            res.open_ports.push(port);
        }
    }
    res.open_ports.sort_unstable();

    // 5. Reverse DNS Hostname Fetcher
    if cfg.resolve_hostname {
        if let Some(h) = reverse_dns_lookup(ip) {
            res.hostname = h;
        }
    }

    // 6. NetBIOS Name Query (UDP 137) — discovers Windows LAN computer names!
    if cfg.fetch_netbios {
        if let Some(nb) = query_netbios_name(ip) {
            res.netbios_name = nb;
        }
    }

    // 7. WebDetect Fetcher (HTTP Server header + HTML <title>)
    if cfg.fetch_web_detect {
        for &web_port in &[80u16, 8080, 8000, 3000, 5000] {
            if res.open_ports.contains(&web_port) {
                if let Some((srv, title)) = fetch_http_info(ip, web_port) {
                    res.web_server = srv;
                    res.web_title = title;
                    break;
                }
            }
        }
    }

    res
}

/// Native Win32 ICMP Echo via `iphlpapi.dll` (no Admin privileges required!).
pub fn icmp_ping_once(ip: Ipv4Addr, timeout_ms: u32) -> Option<(u32, u8)> {
    unsafe {
        let handle = IcmpCreateFile().ok()?;
        let dest = u32::from_ne_bytes(ip.octets());
        let payload = b"HWForgePingData0123456789ABCDEF!";
        let reply_size = std::mem::size_of::<ICMP_ECHO_REPLY>() + payload.len() + 64;
        let mut reply_buf = vec![0u8; reply_size];

        let ret = IcmpSendEcho(
            handle,
            dest,
            payload.as_ptr() as *const _,
            payload.len() as u16,
            None,
            reply_buf.as_mut_ptr() as *mut _,
            reply_buf.len() as u32,
            timeout_ms.clamp(100, 4000),
        );
        let _ = IcmpCloseHandle(handle);

        if ret > 0 {
            let rep = &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY);
            if rep.Status == 0 {
                return Some((rep.RoundTripTime, rep.Options.Ttl));
            }
        }
        None
    }
}

/// Native Win32 `SendARP` — resolves Layer-2 Ethernet MAC address on local LAN!
pub fn send_arp_mac(ip: Ipv4Addr) -> Option<String> {
    unsafe {
        let dest = u32::from_ne_bytes(ip.octets());
        let mut mac = [0u8; 8];
        let mut mac_len = 6u32;
        let ret = SendARP(dest, 0, mac.as_mut_ptr() as *mut _, &mut mac_len);
        if ret == 0 && mac_len >= 6 {
            let s = mac[..6]
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(":");
            if s != "00:00:00:00:00:00" {
                return Some(s);
            }
        }
        None
    }
}

/// Reverse DNS via WinSock2 `GetNameInfoW`.
fn reverse_dns_lookup(ip: Ipv4Addr) -> Option<String> {
    use windows::Win32::Networking::WinSock::{
        socklen_t, GetNameInfoW, AF_INET, IN_ADDR, IN_ADDR_0, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN,
    };
    unsafe {
        let sa = SOCKADDR_IN {
            sin_family: AF_INET,
            sin_port: 0,
            sin_addr: IN_ADDR {
                S_un: IN_ADDR_0 {
                    S_addr: u32::from_ne_bytes(ip.octets()),
                },
            },
            sin_zero: [0; 8],
        };
        let mut host = [0u16; 256];
        let ret = GetNameInfoW(
            &sa as *const SOCKADDR_IN as *const SOCKADDR,
            socklen_t(std::mem::size_of::<SOCKADDR_IN>() as i32),
            Some(&mut host),
            None,
            NI_NAMEREQD as i32,
        );
        if ret == 0 {
            let end = host.iter().position(|&c| c == 0).unwrap_or(host.len());
            let name = String::from_utf16_lossy(&host[..end]).trim().to_string();
            if !name.is_empty() && name != ip.to_string() {
                return Some(name);
            }
        }
        None
    }
}

/// Standard NetBIOS NBSTAT wildcard node status query (UDP port 137) — Angry IP `NetBIOSInfoFetcher`!
fn query_netbios_name(ip: Ipv4Addr) -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(350)));
    let _ = sock.set_write_timeout(Some(Duration::from_millis(250)));

    // RFC 1002 NBSTAT '*' query packet (50 bytes)
    let mut pkt = [0u8; 50];
    pkt[0] = 0xAB;
    pkt[1] = 0xCD; // Transaction ID
    pkt[5] = 0x01; // QDCOUNT = 1
    pkt[12] = 0x20; // Length 32 encoded name
    pkt[13] = b'C';
    pkt[14] = b'K'; // '*' encoded in NetBIOS first-level encoding
    for b in &mut pkt[15..45] {
        *b = b'A';
    }
    pkt[45] = 0x00; // Terminator
    pkt[47] = 0x21; // QTYPE = NBSTAT (0x0021)
    pkt[49] = 0x01; // QCLASS = IN

    sock.send_to(&pkt, SocketAddr::new(IpAddr::V4(ip), 137)).ok()?;
    let mut buf = [0u8; 512];
    let (n, _) = sock.recv_from(&mut buf).ok()?;
    if n < 57 {
        return None;
    }
    let num_names = buf[56] as usize;
    let mut pos = 57usize;
    for _ in 0..num_names {
        if pos + 18 > n {
            break;
        }
        let suffix = buf[pos + 15];
        let flags = u16::from_be_bytes([buf[pos + 16], buf[pos + 17]]);
        let is_group = (flags & 0x8000) != 0;
        let name = String::from_utf8_lossy(&buf[pos..pos + 15]).trim().to_string();
        if !is_group && (suffix == 0x00 || suffix == 0x20) && !name.is_empty() {
            return Some(name);
        }
        pos += 18;
    }
    None
}

/// Lightweight HTTP `HEAD/GET` WebDetect fetcher (extracts `Server:` header & `<title>`).
fn fetch_http_info(ip: Ipv4Addr, port: u16) -> Option<(String, String)> {
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::new(IpAddr::V4(ip), port), Duration::from_millis(500)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(400)));
    let req = format!("GET / HTTP/1.0\r\nHost: {ip}\r\nUser-Agent: HWForgePro/1.0\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).ok()?;

    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).ok()?;
    if n == 0 {
        return None;
    }
    let text = String::from_utf8_lossy(&buf[..n]);
    let mut server = String::new();
    for line in text.lines() {
        if line.is_empty() {
            break;
        }
        if let Some(rest) = line.strip_prefix("Server:").or_else(|| line.strip_prefix("server:")) {
            server = rest.trim().to_string();
        }
    }

    let lower = text.to_lowercase();
    let title = if let (Some(a), Some(b)) = (lower.find("<title>"), lower.find("</title>")) {
        if b > a + 7 {
            text[a + 7..b]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(64)
                .collect()
        } else {
            String::new()
        }
    } else {
        String::new()
    };

    if server.is_empty() && title.is_empty() {
        None
    } else {
        Some((server, title))
    }
}

/// Sends a Wake-on-LAN (WoL) Magic Packet (6x 0xFF + 16x MAC) to UDP broadcast port 9!
pub fn send_wake_on_lan(mac_str: &str) -> Result<(), String> {
    let parts: Vec<u8> = mac_str
        .split([':', '-'])
        .filter_map(|p| u8::from_str_radix(p.trim(), 16).ok())
        .collect();
    if parts.len() != 6 {
        return Err(format!("Invalid MAC address '{mac_str}'"));
    }
    let mut pkt = [0xFFu8; 102];
    for i in 0..16 {
        pkt[6 + i * 6..12 + i * 6].copy_from_slice(&parts);
    }
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    sock.set_broadcast(true).map_err(|e| e.to_string())?;
    sock.send_to(&pkt, "255.255.255.255:9")
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Auto-detects the user's primary active LAN IPv4 `/24` range (e.g. `192.168.1.1` -> `192.168.1.254`).
pub fn default_lan_range(adapters: &[NetworkAdapterInfo]) -> (String, String, String) {
    for nic in adapters.iter().filter(|a| a.is_up) {
        for ip_str in &nic.ipv4_addresses {
            if let Ok(ip) = ip_str.parse::<Ipv4Addr>() {
                let o = ip.octets();
                if o[0] == 192 && o[1] == 168 || o[0] == 10 || (o[0] == 172 && (16..=31).contains(&o[1])) {
                    return (
                        format!("{}.{}.{}.1", o[0], o[1], o[2]),
                        format!("{}.{}.{}.254", o[0], o[1], o[2]),
                        format!("{}.{}.{}.0/24", o[0], o[1], o[2]),
                    );
                }
            }
        }
    }
    ("192.168.1.1".into(), "192.168.1.254".into(), "192.168.1.0/24".into())
}

/// Parses IP Range (`start..=end`), capped at 4096 hosts for safety & responsiveness.
pub fn build_targets_range(start_s: &str, end_s: &str) -> Result<Vec<Ipv4Addr>, String> {
    let a: Ipv4Addr = start_s.trim().parse().map_err(|_| format!("Invalid start IP '{start_s}'"))?;
    let b: Ipv4Addr = end_s.trim().parse().map_err(|_| format!("Invalid end IP '{end_s}'"))?;
    let lo = u32::from(a).min(u32::from(b));
    let hi = u32::from(a).max(u32::from(b));
    if hi - lo > 4096 {
        return Err("Range exceeds 4,096 addresses — narrow the range or use /20 or smaller.".to_string());
    }
    Ok((lo..=hi).map(Ipv4Addr::from).collect())
}

/// Parses CIDR notation (e.g. `192.168.1.0/24`).
pub fn build_targets_cidr(cidr: &str) -> Result<Vec<Ipv4Addr>, String> {
    let (ip_part, prefix_part) = cidr
        .trim()
        .split_once('/')
        .ok_or_else(|| "CIDR must look like 192.168.1.0/24".to_string())?;
    let ip: Ipv4Addr = ip_part.trim().parse().map_err(|_| format!("Invalid IP '{ip_part}'"))?;
    let prefix: u32 = prefix_part.trim().parse().map_err(|_| "Invalid CIDR prefix")?;
    if !(20..=32).contains(&prefix) {
        return Err("CIDR prefix must be between /20 and /32 (max 4,096 hosts).".to_string());
    }
    let mask = if prefix == 0 { 0 } else { !0u32 << (32 - prefix) };
    let net = u32::from(ip) & mask;
    let bcast = net | !mask;
    if prefix >= 31 {
        Ok((net..=bcast).map(Ipv4Addr::from).collect())
    } else {
        Ok(((net + 1)..bcast).map(Ipv4Addr::from).collect())
    }
}

/// Parses comma/space/newline-separated IPs (and CIDR blocks!).
pub fn build_targets_list(text: &str) -> Result<Vec<Ipv4Addr>, String> {
    let mut out = Vec::new();
    for tok in text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()) {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        if t.contains('/') {
            out.extend(build_targets_cidr(t)?);
        } else if let Ok(ip) = t.parse::<Ipv4Addr>() {
            out.push(ip);
        }
    }
    if out.is_empty() {
        return Err("No valid IPv4 addresses found in list.".to_string());
    }
    out.truncate(4096);
    Ok(out)
}

/// Parses comma-separated port numbers and ranges (e.g. `22,80,443,8000-8005`).
pub fn parse_ports(text: &str) -> Vec<u16> {
    let mut ports = Vec::new();
    for tok in text.split([',', ' ', ';']) {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        if let Some((a, b)) = t.split_once('-') {
            if let (Ok(lo), Ok(hi)) = (a.trim().parse::<u16>(), b.trim().parse::<u16>()) {
                for p in lo..=hi.min(lo.saturating_add(64)) {
                    if p > 0 {
                        ports.push(p);
                    }
                }
            }
        } else if let Ok(p) = t.parse::<u16>() {
            if p > 0 {
                ports.push(p);
            }
        }
    }
    ports.sort_unstable();
    ports.dedup();
    ports.truncate(128);
    ports
}

pub fn export_scan_results(
    format: &str,
    path: &str,
    results: &[HostScanResult],
    comments: &HashMap<String, String>,
    alive_only: bool,
) -> Result<usize, String> {
    let filtered: Vec<&HostScanResult> = results
        .iter()
        .filter(|r| !alive_only || r.alive)
        .collect();

    let content = match format {
        "json" => serde_json::to_string_pretty(&filtered).map_err(|e| e.to_string())?,
        "iplist" => filtered.iter().map(|r| r.ip.as_str()).collect::<Vec<_>>().join("\n"),
        "xml" => {
            let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<HWForgeIpScan>\n");
            for r in &filtered {
                let ports = r.open_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
                let cmt = comments.get(&r.ip).map(|s| s.as_str()).unwrap_or("");
                x.push_str(&format!(
                    "  <Host IP=\"{}\" Alive=\"{}\" PingMs=\"{}\" TTL=\"{}\" Hostname=\"{}\" NetBIOS=\"{}\" MAC=\"{}\" Vendor=\"{}\" Ports=\"{}\" Web=\"{}\" Comment=\"{}\" />\n",
                    r.ip,
                    r.alive,
                    r.ping_ms.map(|v| v.to_string()).unwrap_or_default(),
                    r.ttl.map(|v| v.to_string()).unwrap_or_default(),
                    xml_esc(&r.hostname),
                    xml_esc(&r.netbios_name),
                    r.mac_address,
                    xml_esc(&r.mac_vendor),
                    ports,
                    xml_esc(&r.web_title),
                    xml_esc(cmt),
                ));
            }
            x.push_str("</HWForgeIpScan>\n");
            x
        }
        "txt" => {
            let mut s = String::from("IP Address       Status  Ping   TTL  Hostname                   MAC Address        Vendor               Open Ports\n");
            s.push_str("-----------------------------------------------------------------------------------------------------------------------\n");
            for r in &filtered {
                let ports = r.open_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
                s.push_str(&format!(
                    "{:<16} {:<7} {:<6} {:<4} {:<26} {:<18} {:<20} {}\n",
                    r.ip,
                    r.method,
                    r.ping_ms.map(|v| format!("{v}ms")).unwrap_or_else(|| "-".into()),
                    r.ttl.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
                    if !r.hostname.is_empty() { &r.hostname } else { &r.netbios_name },
                    r.mac_address,
                    r.mac_vendor,
                    ports
                ));
            }
            s
        }
        _ => {
            // CSV default
            let mut rows = vec!["IP,Alive,Method,PingMs,TTL,OSHint,Hostname,NetBIOS,MAC,Vendor,OpenPorts,WebServer,WebTitle,Comment".to_string()];
            for r in &filtered {
                let ports = r.open_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(";");
                let cmt = comments.get(&r.ip).map(|s| s.as_str()).unwrap_or("");
                rows.push(format!(
                    "{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                    r.ip,
                    r.alive,
                    r.method,
                    r.ping_ms.map(|v| v.to_string()).unwrap_or_default(),
                    r.ttl.map(|v| v.to_string()).unwrap_or_default(),
                    csv_esc(&r.os_hint),
                    csv_esc(&r.hostname),
                    csv_esc(&r.netbios_name),
                    r.mac_address,
                    csv_esc(&r.mac_vendor),
                    ports,
                    csv_esc(&r.web_server),
                    csv_esc(&r.web_title),
                    csv_esc(cmt),
                ));
            }
            rows.join("\n")
        }
    };

    std::fs::write(path, content).map_err(|e| format!("Failed writing '{path}': {e}"))?;
    Ok(filtered.len())
}

fn guess_os_from_ttl(ttl: u8) -> &'static str {
    if ttl <= 64 {
        "Linux / macOS / IoT"
    } else if ttl <= 128 {
        "Windows"
    } else {
        "Router / Network Gear"
    }
}

fn lookup_mac_vendor(mac: &str) -> &'static str {
    let oui = mac.get(0..8).unwrap_or("");
    match oui {
        "00:1B:21" | "3C:97:0E" | "A4:4C:C8" | "D8:BB:C1" | "00:15:5D" => "Intel / Hyper-V",
        "DC:A6:32" | "B8:27:EB" | "E4:5F:01" | "28:CD:C1" | "D8:3A:DD" => "Raspberry Pi",
        "00:0C:29" | "00:50:56" => "VMware",
        "08:00:27" => "VirtualBox",
        "F0:9F:C2" | "78:8A:20" | "24:5A:4C" | "68:D7:9A" | "AC:8B:A9" | "74:AC:B9" => "Ubiquiti",
        "00:11:32" | "90:09:D0" => "Synology",
        "B0:BE:76" | "50:C7:BF" | "C0:25:E9" | "60:32:B1" | "98:DA:C4" => "TP-Link",
        "04:D4:C4" | "18:31:BF" | "2C:FD:A1" | "A8:5E:45" | "70:8B:CD" => "ASUS",
        "00:1E:58" | "C4:12:F5" | "10:DA:43" | "A0:04:60" => "Netgear / D-Link",
        "00:17:88" | "EC:B5:FA" => "Philips Hue",
        "3C:22:FB" | "A4:83:E7" | "F0:18:98" | "D0:81:7A" | "14:7D:DA" | "8C:85:90" => "Apple",
        "24:0A:C4" | "30:AE:A4" | "A4:CF:12" | "CC:50:E3" | "7C:9E:BD" => "Espressif IoT",
        "B8:AE:ED" | "4C:CC:6A" | "70:85:C2" | "A8:A1:59" => "ASRock / MSI",
        "00:E0:4C" | "52:54:00" => "Realtek / QEMU",
        "28:11:A8" | "54:B2:03" | "D4:3D:7E" => "Intel / Dell / HP",
        "94:9F:3E" | "78:28:CA" | "B8:E9:37" => "Sonos",
        "38:F7:3D" | "FC:65:DE" | "68:37:E9" => "Amazon",
        "F4:F5:D8" | "54:60:09" | "30:FD:38" => "Google",
        "00:04:4B" | "48:B0:2D" => "NVIDIA",
        _ => {
            // Check locally administered bit (bit 1 of first octet) -> Randomized MAC (phones/Win11)
            if let Ok(b0) = u8::from_str_radix(mac.get(0..2).unwrap_or("00"), 16) {
                if (b0 & 0x02) != 0 {
                    return "Randomized / Local MAC";
                }
            }
            "LAN Device"
        }
    }
}

fn csv_esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ip_feeders_and_ports() {
        let range = build_targets_range("192.168.1.1", "192.168.1.10").unwrap();
        assert_eq!(range.len(), 10);
        let cidr = build_targets_cidr("10.0.0.0/29").unwrap();
        assert_eq!(cidr.len(), 6);
        let ports = parse_ports("80, 443, 8000-8002, 22");
        assert_eq!(ports, vec![22, 80, 443, 8000, 8001, 8002]);
    }
}
