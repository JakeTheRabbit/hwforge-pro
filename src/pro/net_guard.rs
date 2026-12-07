use crate::model::{NetConnectionEntry, TelemetrySnapshot};
use crate::pro::tmog_sys::collect_net_connections;
use chrono::Local;
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::Ipv4Addr;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, RwLock};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
pub struct EnrichedConnection {
    pub protocol: String,
    pub pid: u32,
    pub process_name: String,
    pub exe_path: String,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub remote_host: String,
    pub service_name: String,
    pub scope: String, // "Public WAN" | "Private LAN" | "Loopback" | "Listening"
    pub state: String,
    pub is_new: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppNetworkSummary {
    pub process_name: String,
    pub exe_path: String,
    pub total_sockets: usize,
    pub public_wan_sockets: usize,
    pub listening_ports: Vec<u16>,
    pub remote_hosts: Vec<String>,
    pub is_blocked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct NewConnAlert {
    pub timestamp: String,
    pub process_name: String,
    pub remote: String,
    pub service: String,
}

pub struct NetGuardEngine {
    pub connections: Vec<EnrichedConnection>,
    pub app_summaries: Vec<AppNetworkSummary>,
    pub alerts: VecDeque<NewConnAlert>,
    pub blocked_rules: Vec<(String, String)>, // (rule_name, program_path)
    seen_pairs: HashSet<(String, String)>,
    dns_cache: Arc<RwLock<HashMap<String, String>>>,
    dns_in_flight: Arc<RwLock<HashSet<String>>>,
    pub action_status: Option<String>,
    initialized: bool,
}

impl Default for NetGuardEngine {
    fn default() -> Self {
        Self {
            connections: Vec::new(),
            app_summaries: Vec::new(),
            alerts: VecDeque::with_capacity(120),
            blocked_rules: Vec::new(),
            seen_pairs: HashSet::new(),
            dns_cache: Arc::new(RwLock::new(HashMap::new())),
            dns_in_flight: Arc::new(RwLock::new(HashSet::new())),
            action_status: None,
            initialized: false,
        }
    }
}

impl NetGuardEngine {
    pub fn refresh(&mut self, snap: &TelemetrySnapshot) {
        let mut pid_info: HashMap<u32, (String, String)> = HashMap::new();
        for proc in &snap.top_processes {
            pid_info.insert(proc.pid, (proc.name.clone(), proc.exe_path.clone()));
        }

        let pid_names: HashMap<u32, String> = pid_info.iter().map(|(&k, v)| (k, v.0.clone())).collect();
        let raw: Vec<NetConnectionEntry> = collect_net_connections(&pid_names);
        let blocked_set: HashSet<String> = self
            .blocked_rules
            .iter()
            .map(|(_, path)| path.to_lowercase())
            .collect();

        let mut enriched = Vec::with_capacity(raw.len());
        let mut by_app: HashMap<String, AppNetworkSummary> = HashMap::new();
        let now_str = Local::now().format("%H:%M:%S").to_string();

        for c in raw {
            let (pname, exe_path) = pid_info
                .get(&c.pid)
                .cloned()
                .unwrap_or_else(|| (c.process_name.clone(), String::new()));

            let scope = classify_ip_scope(&c.remote_addr, &c.state);
            let service = well_known_port_service(if c.remote_port > 0 { c.remote_port } else { c.local_port });

            // Async Reverse-DNS lookup for Public WAN IPs (non-blocking!)
            let remote_host = if scope == "Public WAN" {
                self.lookup_or_spawn_rdns(&c.remote_addr)
            } else {
                String::new()
            };

            let pair_key = (pname.clone(), c.remote_addr.clone());
            let is_new = self.initialized
                && scope == "Public WAN"
                && !self.seen_pairs.contains(&pair_key);
            if scope == "Public WAN" {
                self.seen_pairs.insert(pair_key);
            }
            if is_new {
                self.alerts.push_front(NewConnAlert {
                    timestamp: now_str.clone(),
                    process_name: pname.clone(),
                    remote: if remote_host.is_empty() {
                        format!("{}:{}", c.remote_addr, c.remote_port)
                    } else {
                        format!("{} ({}:{})", remote_host, c.remote_addr, c.remote_port)
                    },
                    service: service.to_string(),
                });
                while self.alerts.len() > 100 {
                    self.alerts.pop_back();
                }
            }

            // Aggregate per-app summary
            let app_entry = by_app.entry(pname.clone()).or_insert_with(|| AppNetworkSummary {
                process_name: pname.clone(),
                exe_path: exe_path.clone(),
                total_sockets: 0,
                public_wan_sockets: 0,
                listening_ports: Vec::new(),
                remote_hosts: Vec::new(),
                is_blocked: !exe_path.is_empty() && blocked_set.contains(&exe_path.to_lowercase()),
            });
            app_entry.total_sockets += 1;
            if scope == "Public WAN" {
                app_entry.public_wan_sockets += 1;
                let dest = if !remote_host.is_empty() {
                    remote_host.clone()
                } else {
                    c.remote_addr.clone()
                };
                if app_entry.remote_hosts.len() < 6 && !app_entry.remote_hosts.contains(&dest) {
                    app_entry.remote_hosts.push(dest);
                }
            }
            if c.state == "LISTEN" && !app_entry.listening_ports.contains(&c.local_port) {
                app_entry.listening_ports.push(c.local_port);
            }

            enriched.push(EnrichedConnection {
                protocol: c.protocol,
                pid: c.pid,
                process_name: pname,
                exe_path,
                local_addr: c.local_addr,
                local_port: c.local_port,
                remote_addr: c.remote_addr,
                remote_port: c.remote_port,
                remote_host,
                service_name: service.to_string(),
                scope: scope.to_string(),
                state: c.state,
                is_new,
            });
        }

        let mut summaries: Vec<AppNetworkSummary> = by_app.into_values().collect();
        summaries.sort_by(|a, b| {
            b.public_wan_sockets
                .cmp(&a.public_wan_sockets)
                .then_with(|| b.total_sockets.cmp(&a.total_sockets))
        });

        self.connections = enriched;
        self.app_summaries = summaries;
        self.initialized = true;
    }

    fn lookup_or_spawn_rdns(&self, ip: &str) -> String {
        if let Some(cached) = self.dns_cache.read().unwrap().get(ip) {
            return cached.clone();
        }
        {
            let mut inflight = self.dns_in_flight.write().unwrap();
            if inflight.contains(ip) || inflight.len() > 24 {
                return String::new();
            }
            inflight.insert(ip.to_string());
        }
        let ip_s = ip.to_string();
        let cache = Arc::clone(&self.dns_cache);
        let inflight = Arc::clone(&self.dns_in_flight);
        std::thread::spawn(move || {
            let resolved = resolve_ip_rdns(&ip_s).unwrap_or_default();
            cache.write().unwrap().insert(ip_s.clone(), resolved);
            inflight.write().unwrap().remove(&ip_s);
        });
        String::new()
    }

    pub fn refresh_firewall_rules(&mut self) {
        let ps = r#"
$ErrorActionPreference = 'SilentlyContinue'
Get-NetFirewallRule -DisplayName 'HWForge Block:*' | ForEach-Object {
    $af = $_ | Get-NetFirewallApplicationFilter
    "$($_.DisplayName)`t$($af.Program)"
}
"#;
        if let Ok(out) = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout);
            let mut list = Vec::new();
            for line in txt.lines() {
                if let Some((name, prog)) = line.split_once('\t') {
                    list.push((name.trim().to_string(), prog.trim().to_string()));
                }
            }
            self.blocked_rules = list;
        }
    }

    pub fn block_app_firewall(&mut self, app_name: &str, exe_path: &str) {
        if exe_path.is_empty() {
            self.action_status = Some("Cannot block: executable path unavailable (protected system process).".into());
            return;
        }
        let rule_name = format!("HWForge Block: {app_name}");
        let args = format!(
            "advfirewall firewall add rule name=\"{rule_name}\" dir=out action=block program=\"{exe_path}\" enable=yes"
        );
        match run_netsh_maybe_elevated(&args) {
            Ok(msg) => {
                self.action_status = Some(msg);
                self.refresh_firewall_rules();
            }
            Err(e) => self.action_status = Some(format!("Firewall block failed: {e}")),
        }
    }

    pub fn unblock_app_firewall(&mut self, rule_name: &str) {
        let args = format!("advfirewall firewall delete rule name=\"{rule_name}\"");
        match run_netsh_maybe_elevated(&args) {
            Ok(msg) => {
                self.action_status = Some(msg);
                self.refresh_firewall_rules();
            }
            Err(e) => self.action_status = Some(format!("Firewall unblock failed: {e}")),
        }
    }
}

fn run_netsh_maybe_elevated(args: &str) -> Result<String, String> {
    let out = Command::new("netsh.exe")
        .raw_arg(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok("Windows Firewall rule updated.".to_string());
    }
    // Not elevated -> invoke UAC prompt cleanly via PowerShell Start-Process -Verb RunAs
    let ps_cmd = format!(
        "Start-Process netsh.exe -ArgumentList '{}' -Verb RunAs -WindowStyle Hidden -Wait",
        args.replace('\'', "''")
    );
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    Ok("Requested Windows UAC elevation to update Firewall rule.".to_string())
}

fn resolve_ip_rdns(ip: &str) -> Option<String> {
    use windows::Win32::Networking::WinSock::{
        socklen_t, GetNameInfoW, AF_INET, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN,
    };
    let parsed: Ipv4Addr = ip.parse().ok()?;
    let oct = parsed.octets();
    let mut addr: SOCKADDR_IN = unsafe { std::mem::zeroed() };
    addr.sin_family = AF_INET;
    addr.sin_addr.S_un.S_addr = u32::from_ne_bytes(oct);
    let mut host_buf = [0u16; 256];
    let rc = unsafe {
        GetNameInfoW(
            &addr as *const SOCKADDR_IN as *const SOCKADDR,
            socklen_t(std::mem::size_of::<SOCKADDR_IN>() as i32),
            Some(&mut host_buf),
            None,
            NI_NAMEREQD as i32,
        )
    };
    if rc == 0 {
        let end = host_buf.iter().position(|&c| c == 0).unwrap_or(host_buf.len());
        let name = String::from_utf16_lossy(&host_buf[..end]).trim().to_string();
        if !name.is_empty() && name != ip {
            return Some(name);
        }
    }
    None
}

fn classify_ip_scope(ip: &str, state: &str) -> &'static str {
    if state == "LISTEN" || ip == "0.0.0.0" || ip == "*" || ip == "::" {
        return "Listening";
    }
    if ip.starts_with("127.") || ip == "::1" {
        return "Loopback";
    }
    if let Ok(v4) = ip.parse::<Ipv4Addr>() {
        if v4.is_private() || v4.is_link_local() || v4.is_loopback() || v4.is_unspecified() {
            return "Private LAN";
        }
        return "Public WAN";
    }
    "LAN / IPv6"
}

fn well_known_port_service(port: u16) -> &'static str {
    match port {
        20 | 21 => "FTP",
        22 => "SSH",
        53 => "DNS",
        80 | 8080 => "HTTP",
        123 => "NTP",
        135 => "RPC",
        137..=139 => "NetBIOS",
        443 | 8443 => "HTTPS / TLS",
        445 => "SMB",
        5432 => "PostgreSQL",
        3306 => "MySQL",
        3389 => "RDP",
        5353 => "mDNS",
        5900 => "VNC",
        6379 => "Redis",
        19850 => "HWForge API",
        27015..=27050 => "Steam",
        51820 => "WireGuard",
        _ => "—",
    }
}
