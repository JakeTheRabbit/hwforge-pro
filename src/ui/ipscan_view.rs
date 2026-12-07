use crate::model::{AppConfig, SystemInventory};
use crate::pro::ipscan::{
    build_targets_cidr, build_targets_list, build_targets_range, default_lan_range,
    export_scan_results, parse_ports, send_wake_on_lan, FeederMode, HostScanResult, IpScanConfig,
    IpScannerEngine,
};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, m3_linear_progress, M3Palette};
use egui::{Color32, RichText, Ui};
use std::net::Ipv4Addr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostFilter {
    AliveOnly,
    OpenPortsOnly,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostSort {
    Ip,
    Ping,
    Ports,
    Hostname,
}

pub struct IpScanUiState {
    pub engine: IpScannerEngine,
    pub feeder_mode: FeederMode,
    pub range_start: String,
    pub range_end: String,
    pub cidr_input: String,
    pub custom_list: String,
    pub ports_input: String,
    pub threads: usize,
    pub ping_timeout_ms: u32,
    pub port_timeout_ms: u64,
    pub resolve_hostname: bool,
    pub fetch_mac: bool,
    pub fetch_netbios: bool,
    pub fetch_web_detect: bool,
    pub tcp_ping_fallback: bool,
    pub filter: HostFilter,
    pub sort: HostSort,
    pub search: String,
    pub selected_ip: Option<String>,
    pub comment_draft: String,
    pub export_base: String,
    pub status_msg: Option<String>,
}

impl IpScanUiState {
    pub fn new(inv: &SystemInventory) -> Self {
        let (start, end, cidr) = default_lan_range(&inv.network_adapters);
        Self {
            engine: IpScannerEngine::default(),
            feeder_mode: FeederMode::IpRange,
            range_start: start,
            range_end: end,
            cidr_input: cidr.clone(),
            custom_list: format!("{cidr}"),
            ports_input: "22,53,80,135,139,443,445,3389,5900,8080,8443".to_string(),
            threads: 96,
            ping_timeout_ms: 600,
            port_timeout_ms: 350,
            resolve_hostname: true,
            fetch_mac: true,
            fetch_netbios: true,
            fetch_web_detect: true,
            tcp_ping_fallback: true,
            filter: HostFilter::AliveOnly,
            sort: HostSort::Ip,
            search: String::new(),
            selected_ip: None,
            comment_draft: String::new(),
            export_base: "hwforge_ipscan".to_string(),
            status_msg: None,
        }
    }
}

pub fn render_ip_scanner(
    ui: &mut Ui,
    config: &Arc<RwLock<AppConfig>>,
    p: M3Palette,
    state: &mut IpScanUiState,
) {
    let running = state.engine.running.load(Ordering::Relaxed);
    let scanned = state.engine.scanned_count.load(Ordering::Relaxed);
    let total = state.engine.total_targets.load(Ordering::Relaxed);
    let alive = state.engine.alive_count.load(Ordering::Relaxed);
    let open_hosts = state.engine.open_port_hosts.load(Ordering::Relaxed);

    // 1. Feeder & Scan Configuration Card (Angry IP Scanner Parity + M3)
    m3_card(ui, p, "NETWORK & IP SCANNER (ANGRY IP SCANNER ENGINE • NATIVE RUST ICMP/ARP/TCP)", |ui| {
        ui.horizontal_wrapped(|ui| {
            for mode in [
                FeederMode::IpRange,
                FeederMode::Cidr,
                FeederMode::CustomList,
                FeederMode::RandomSubnet,
            ] {
                ui.selectable_value(&mut state.feeder_mode, mode, mode.label());
            }
            ui.separator();

            match state.feeder_mode {
                FeederMode::IpRange => {
                    ui.label("From:");
                    ui.add(egui::TextEdit::singleline(&mut state.range_start).desired_width(120.0));
                    ui.label("To:");
                    ui.add(egui::TextEdit::singleline(&mut state.range_end).desired_width(120.0));
                }
                FeederMode::Cidr | FeederMode::RandomSubnet => {
                    ui.label("Subnet:");
                    ui.add(egui::TextEdit::singleline(&mut state.cidr_input).desired_width(150.0));
                }
                FeederMode::CustomList => {
                    ui.label("IPs / CIDRs:");
                    ui.add(egui::TextEdit::singleline(&mut state.custom_list).desired_width(260.0));
                }
            }

            ui.separator();
            if running {
                if ui.button(RichText::new("⏹ Stop Scan").strong().color(p.error)).clicked() {
                    state.engine.stop();
                }
            } else {
                if ui
                    .add(
                        egui::Button::new(RichText::new("▶ Start Scan").strong().color(p.on_primary_container))
                            .fill(p.primary_container),
                    )
                    .clicked()
                {
                    match build_targets(state) {
                        Ok(targets) => {
                            state.status_msg = None;
                            state.engine.start_scan(make_cfg(state, targets));
                        }
                        Err(e) => state.status_msg = Some(format!("❌ {e}")),
                    }
                }
                if alive > 0 && ui.button("🔄 Rescan Alive").clicked() {
                    let targets: Vec<Ipv4Addr> = state
                        .engine
                        .results
                        .lock()
                        .unwrap()
                        .iter()
                        .filter(|r| r.alive)
                        .filter_map(|r| r.ip.parse().ok())
                        .collect();
                    if !targets.is_empty() {
                        state.engine.start_scan(make_cfg(state, targets));
                    }
                }
            }

            if ui.small_button("⭐ Save Fav").clicked() {
                let fav = match state.feeder_mode {
                    FeederMode::IpRange => format!("{} - {}", state.range_start.trim(), state.range_end.trim()),
                    FeederMode::Cidr | FeederMode::RandomSubnet => state.cidr_input.trim().to_string(),
                    FeederMode::CustomList => state.custom_list.trim().to_string(),
                };
                if !fav.is_empty() {
                    let mut c = config.write().unwrap();
                    if !c.ip_favorites.contains(&fav) {
                        c.ip_favorites.push(fav);
                        let _ = c.save();
                    }
                }
            }
        });

        // Fetchers & Ports Row
        ui.horizontal_wrapped(|ui| {
            eli5_badge(ui, "ipscan_engine");
            ui.label(RichText::new("TCP Ports:").small()).eli5_inline(
                "TCP Port Scan List",
                "Comma-separated port numbers (or ranges like 8000-8010) to check on each live host (e.g. 22=SSH, 80/443=Web, 445=Windows Files, 3389=RDP).",
                "Reveals which services each device on your network is running.",
                "Adding many ports increases scan time proportionally.",
            );
            ui.add(egui::TextEdit::singleline(&mut state.ports_input).desired_width(250.0))
                .eli5("ipscan_engine");
            ui.label(RichText::new("Threads:").small());
            ui.add(egui::Slider::new(&mut state.threads, 16..=256)).eli5_inline(
                "Scanner Worker Threads (16–256)",
                "How many IP addresses HWForge probes simultaneously in parallel.",
                "128–256 threads scans an entire /24 home subnet (254 IPs) in under 2 seconds!",
                "Lower to 32–64 on fragile Wi-Fi routers that drop packets under heavy bursts.",
            );
            ui.checkbox(&mut state.resolve_hostname, "DNS").eli5_inline(
                "Reverse DNS Hostname Lookup",
                "Asks your router/DNS server for each IP address's friendly domain/host name (via GetNameInfoW).",
                "Turns cryptic IPs like 192.168.1.42 into readable names like 'nas.local' or 'living-room-tv'.",
                "Adds slight time per live host if your router has no PTR records.",
            );
            ui.checkbox(&mut state.fetch_mac, "MAC/Vendor").eli5_inline(
                "Layer-2 ARP MAC Address & Hardware Vendor",
                "Reads each LAN device's hardware MAC address via Windows SendARP and matches its OUI prefix to the manufacturer (Apple, Intel, Ubiquiti, Synology...).",
                "Instantly identifies mystery devices on your Wi-Fi even if they hide their hostname.",
                "Works on your local subnet (L2 broadcast domain) only; zero extra risk.",
            );
            ui.checkbox(&mut state.fetch_netbios, "NetBIOS").eli5_inline(
                "Windows NetBIOS Name Query (UDP 137)",
                "Sends a classic Windows NBSTAT query to discover Windows PC/Workgroup names on your LAN.",
                "Finds Windows computer names even when router DNS doesn't know them.",
                "Fast local UDP probe on port 137.",
            );
            ui.checkbox(&mut state.fetch_web_detect, "WebDetect").eli5_inline(
                "HTTP Web Server & Page Title Detector",
                "When port 80/8080/8000/3000/5000 is open, grabs the HTTP Server header and HTML <title> tag.",
                "Shows you immediately if an IP is your router admin panel, Home Assistant, Plex, or a printer UI.",
                "Performs one safe HTTP GET / request on open web ports.",
            );
            ui.checkbox(&mut state.tcp_ping_fallback, "TCP Ping").eli5_inline(
                "TCP Ping Fallback (Stealth Hosts)",
                "If a device ignores normal ICMP ping (common with Windows Firewall), tries a quick TCP handshake on port 80/443/445 to see if it's alive.",
                "Discovers firewalled Windows PCs and phones that look 'dead' to ordinary ping.",
                "Takes slightly longer on empty IP addresses.",
            );
        });

        // Saved Favorites Row
        let favs = config.read().unwrap().ip_favorites.clone();
        if !favs.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Favorites:").small().color(p.on_surface_variant));
                let mut remove_fav = None;
                for (idx, f) in favs.iter().enumerate() {
                    if ui.small_button(f).clicked() {
                        if let Some((a, b)) = f.split_once(" - ") {
                            state.feeder_mode = FeederMode::IpRange;
                            state.range_start = a.trim().to_string();
                            state.range_end = b.trim().to_string();
                        } else if f.contains('/') {
                            state.feeder_mode = FeederMode::Cidr;
                            state.cidr_input = f.clone();
                        } else {
                            state.feeder_mode = FeederMode::CustomList;
                            state.custom_list = f.clone();
                        }
                    }
                    if ui.small_button("×").on_hover_text("Remove favorite").clicked() {
                        remove_fav = Some(idx);
                    }
                }
                if let Some(i) = remove_fav {
                    let mut c = config.write().unwrap();
                    if i < c.ip_favorites.len() {
                        c.ip_favorites.remove(i);
                        let _ = c.save();
                    }
                }
            });
        }

        // Progress Bar & Summary Chips
        if total > 0 {
            let elapsed = if running {
                state
                    .engine
                    .started_at
                    .lock()
                    .unwrap()
                    .map(|t| t.elapsed().as_secs_f64())
                    .unwrap_or(0.0)
            } else {
                state.engine.finished_secs.lock().unwrap().unwrap_or(0.0)
            };
            let rate = if elapsed > 0.05 { scanned as f64 / elapsed } else { 0.0 };
            m3_linear_progress(
                ui,
                p,
                if running { "Scanning Subnet..." } else { "Scan Complete" },
                scanned as f64,
                total as f64,
                &format!("{scanned}/{total} hosts • {alive} alive • {open_hosts} with open ports • {elapsed:.1}s ({rate:.0} hosts/s)"),
                if running { p.primary } else { p.success },
            );
        }
    });

    ui.add_space(8.0);

    // 2. Filter, Sort & Exporter Strip
    let results_snapshot: Vec<HostScanResult> = state.engine.results.lock().unwrap().clone();
    let comments = config.read().unwrap().ip_comments.clone();

    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut state.search).desired_width(170.0).hint_text("IP, host, MAC, port, vendor..."));
        ui.separator();
        ui.selectable_value(&mut state.filter, HostFilter::AliveOnly, format!("Alive ({alive})"));
        ui.selectable_value(&mut state.filter, HostFilter::OpenPortsOnly, format!("Open Ports ({open_hosts})"));
        ui.selectable_value(&mut state.filter, HostFilter::All, format!("All ({})", results_snapshot.len()));
        ui.separator();
        ui.label("Sort:");
        ui.selectable_value(&mut state.sort, HostSort::Ip, "IP");
        ui.selectable_value(&mut state.sort, HostSort::Ping, "Ping");
        ui.selectable_value(&mut state.sort, HostSort::Ports, "Ports");
        ui.selectable_value(&mut state.sort, HostSort::Hostname, "Host");

        ui.separator();
        ui.label(RichText::new("Export:").small());
        for (lbl, fmt, ext) in [
            ("CSV", "csv", "csv"),
            ("JSON", "json", "json"),
            ("XML", "xml", "xml"),
            ("TXT", "txt", "txt"),
            ("IPs", "iplist", "txt"),
        ] {
            if ui.small_button(lbl).clicked() && !results_snapshot.is_empty() {
                let path = format!("{}_{fmt}.{ext}", state.export_base);
                match export_scan_results(
                    fmt,
                    &path,
                    &results_snapshot,
                    &comments,
                    state.filter != HostFilter::All,
                ) {
                    Ok(n) => state.status_msg = Some(format!("✅ Exported {n} hosts -> {path}")),
                    Err(e) => state.status_msg = Some(format!("❌ {e}")),
                }
            }
        }
    });

    // 3. Selected Host Openers, Wake-on-LAN & Persistent Comment Bar
    if let Some(sel_ip) = state.selected_ip.clone() {
        if let Some(host) = results_snapshot.iter().find(|r| r.ip == sel_ip) {
            ui.add_space(4.0);
            egui::Frame::new()
                .fill(p.surface_container_high)
                .corner_radius(egui::CornerRadius::same(12))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        m3_chip(ui, &host.ip, p.primary_container, p.on_primary_container);
                        if ui.small_button("🌐 HTTP").clicked() {
                            open_url(&format!("http://{}", host.ip));
                        }
                        if ui.small_button("🔒 HTTPS").clicked() {
                            open_url(&format!("https://{}", host.ip));
                        }
                        if ui.small_button("📁 SMB").clicked() {
                            let _ = std::process::Command::new("explorer.exe")
                                .arg(format!("\\\\{}", host.ip))
                                .spawn();
                        }
                        if ui.small_button("🖥 RDP").clicked() {
                            let _ = std::process::Command::new("mstsc.exe")
                                .arg(format!("/v:{}", host.ip))
                                .spawn();
                        }
                        if ui.small_button("⌨ SSH").clicked() {
                            let _ = std::process::Command::new("cmd.exe")
                                .args(["/C", "start", "cmd.exe", "/K", &format!("ssh {}", host.ip)])
                                .spawn();
                        }
                        if !host.mac_address.is_empty() && ui.small_button("⚡ Wake-on-LAN").clicked() {
                            match send_wake_on_lan(&host.mac_address) {
                                Ok(()) => state.status_msg = Some(format!("⚡ Sent Wake-on-LAN magic packet to {}", host.mac_address)),
                                Err(e) => state.status_msg = Some(format!("❌ WoL error: {e}")),
                            }
                        }
                        if ui.small_button("📋 Copy IP").clicked() {
                            ui.ctx().copy_text(host.ip.clone());
                            state.status_msg = Some(format!("📋 Copied {}", host.ip));
                        }
                        ui.separator();
                        ui.label(RichText::new("Comment:").small());
                        ui.add(egui::TextEdit::singleline(&mut state.comment_draft).desired_width(140.0));
                        if ui.small_button("💾").on_hover_text("Save persistent host comment").clicked() {
                            let mut c = config.write().unwrap();
                            if state.comment_draft.trim().is_empty() {
                                c.ip_comments.remove(&host.ip);
                            } else {
                                c.ip_comments.insert(host.ip.clone(), state.comment_draft.trim().to_string());
                            }
                            let _ = c.save();
                            state.status_msg = Some(format!("✅ Saved comment for {}", host.ip));
                        }
                    });
                });
        }
    }

    if let Some(ref msg) = state.status_msg {
        ui.label(RichText::new(msg).small());
    }

    ui.add_space(6.0);

    // 4. Live Host Results Table
    let q = state.search.trim().to_lowercase();
    let mut rows: Vec<&HostScanResult> = results_snapshot
        .iter()
        .filter(|r| match state.filter {
            HostFilter::AliveOnly => r.alive,
            HostFilter::OpenPortsOnly => !r.open_ports.is_empty(),
            HostFilter::All => true,
        })
        .filter(|r| {
            if q.is_empty() {
                return true;
            }
            let ports_s = r.open_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(",");
            let cmt = comments.get(&r.ip).map(|s| s.as_str()).unwrap_or("");
            r.ip.contains(&q)
                || r.hostname.to_lowercase().contains(&q)
                || r.netbios_name.to_lowercase().contains(&q)
                || r.mac_address.to_lowercase().contains(&q)
                || r.mac_vendor.to_lowercase().contains(&q)
                || r.web_title.to_lowercase().contains(&q)
                || r.web_server.to_lowercase().contains(&q)
                || ports_s.contains(&q)
                || cmt.to_lowercase().contains(&q)
        })
        .collect();

    match state.sort {
        HostSort::Ip => rows.sort_by_key(|r| r.ip_u32),
        HostSort::Ping => rows.sort_by_key(|r| r.ping_ms.unwrap_or(u32::MAX)),
        HostSort::Ports => rows.sort_by(|a, b| b.open_ports.len().cmp(&a.open_ports.len()).then(a.ip_u32.cmp(&b.ip_u32))),
        HostSort::Hostname => rows.sort_by(|a, b| a.hostname.to_lowercase().cmp(&b.hostname.to_lowercase())),
    }

    if rows.is_empty() && !running {
        ui.label(
            RichText::new("Click ▶ Start Scan above to discover hosts, ping latencies, TTL/OS hints, MAC vendors, NetBIOS names, open ports, and HTTP titles on your LAN.")
                .color(p.on_surface_variant),
        );
        return;
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("ipscan_results_grid")
            .num_columns(9)
            .striped(true)
            .spacing([12.0, 5.0])
            .show(ui, |ui| {
                for h in ["Status", "IP Address", "Ping", "TTL / OS", "Hostname / NetBIOS", "MAC & Vendor", "Open Ports", "WebDetect", "Comment"] {
                    ui.label(RichText::new(h).small().strong().color(p.on_surface_variant));
                }
                ui.end_row();

                for r in rows {
                    let dot_col = if !r.alive {
                        p.outline_variant
                    } else if !r.open_ports.is_empty() {
                        p.primary
                    } else {
                        p.success
                    };
                    let status_txt = if r.alive { format!("● {}", r.method) } else { "○ Dead".into() };
                    ui.label(RichText::new(status_txt).small().color(dot_col));

                    let is_sel = state.selected_ip.as_deref() == Some(r.ip.as_str());
                    if ui.selectable_label(is_sel, RichText::new(&r.ip).monospace().strong()).clicked() {
                        state.selected_ip = Some(r.ip.clone());
                        state.comment_draft = comments.get(&r.ip).cloned().unwrap_or_default();
                    }

                    ui.label(
                        RichText::new(
                            r.ping_ms
                                .map(|ms| format!("{ms} ms"))
                                .unwrap_or_else(|| "—".into()),
                        )
                        .monospace()
                        .small(),
                    );

                    let ttl_s = match r.ttl {
                        Some(t) => format!("{t} ({})", r.os_hint),
                        None => "—".into(),
                    };
                    ui.label(RichText::new(ttl_s).small().color(p.on_surface_variant));

                    let host_display = match (r.hostname.is_empty(), r.netbios_name.is_empty()) {
                        (false, false) if r.hostname.to_lowercase() != r.netbios_name.to_lowercase() => {
                            format!("{} [{}]", r.hostname, r.netbios_name)
                        }
                        (false, _) => r.hostname.clone(),
                        (true, false) => format!("[{}]", r.netbios_name),
                        (true, true) => "—".into(),
                    };
                    ui.label(RichText::new(host_display).small());

                    let mac_display = if !r.mac_address.is_empty() {
                        format!("{} ({})", r.mac_address, r.mac_vendor)
                    } else {
                        "—".into()
                    };
                    ui.label(RichText::new(mac_display).monospace().small().color(p.on_surface_variant));

                    let ports_s = if r.open_ports.is_empty() {
                        "—".to_string()
                    } else {
                        r.open_ports.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ")
                    };
                    ui.label(
                        RichText::new(ports_s)
                            .monospace()
                            .small()
                            .color(if r.open_ports.is_empty() { p.on_surface_variant } else { p.primary }),
                    );

                    let web_s = if !r.web_title.is_empty() && !r.web_server.is_empty() {
                        format!("{} ({})", r.web_title, r.web_server)
                    } else if !r.web_title.is_empty() {
                        r.web_title.clone()
                    } else if !r.web_server.is_empty() {
                        r.web_server.clone()
                    } else {
                        "—".into()
                    };
                    ui.label(RichText::new(web_s).small().color(p.tertiary));

                    let cmt = comments.get(&r.ip).map(|s| s.as_str()).unwrap_or("");
                    ui.label(RichText::new(cmt).small().color(Color32::from_rgb(253, 214, 99)));
                    ui.end_row();
                }
            });
    });
}

fn build_targets(state: &IpScanUiState) -> Result<Vec<Ipv4Addr>, String> {
    match state.feeder_mode {
        FeederMode::IpRange => build_targets_range(&state.range_start, &state.range_end),
        FeederMode::Cidr => build_targets_cidr(&state.cidr_input),
        FeederMode::CustomList => build_targets_list(&state.custom_list),
        FeederMode::RandomSubnet => {
            let mut all = build_targets_cidr(&state.cidr_input)?;
            // Deterministic lightweight shuffle using timestamp seed
            let mut seed = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(12345) as u64;
            for i in (1..all.len()).rev() {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let j = (seed as usize) % (i + 1);
                all.swap(i, j);
            }
            all.truncate(64);
            Ok(all)
        }
    }
}

fn make_cfg(state: &IpScanUiState, targets: Vec<Ipv4Addr>) -> IpScanConfig {
    IpScanConfig {
        targets,
        ports: parse_ports(&state.ports_input),
        threads: state.threads,
        ping_timeout_ms: state.ping_timeout_ms,
        port_timeout_ms: state.port_timeout_ms,
        resolve_hostname: state.resolve_hostname,
        fetch_mac: state.fetch_mac,
        fetch_netbios: state.fetch_netbios,
        fetch_web_detect: state.fetch_web_detect,
        tcp_ping_fallback: state.tcp_ping_fallback,
    }
}

fn open_url(url: &str) {
    let _ = std::process::Command::new("cmd.exe")
        .args(["/C", "start", "", url])
        .spawn();
}
