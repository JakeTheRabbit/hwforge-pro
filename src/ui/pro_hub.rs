use crate::cli::ReportFormat;
use crate::model::{AppConfig, RemotePeer, SystemInventory, TelemetrySnapshot};
use crate::pro::remote::RemoteHttpServer;
use crate::pro::reports::export_report;
use crate::pro::startup::{
    is_launch_on_startup_enabled, restart_as_administrator, set_launch_on_startup,
};
use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use std::sync::{Arc, RwLock};

pub struct ProHubState {
    pub new_peer_name: String,
    pub new_peer_endpoint: String,
    pub server_bind_input: String,
    pub report_filename: String,
    pub report_status: Option<String>,
    pub startup_enabled: bool,
    pub sys_status: Option<String>,
}

impl ProHubState {
    pub fn new(default_bind: &str, computer_name: &str) -> Self {
        Self {
            new_peer_name: "Remote Rig".to_string(),
            new_peer_endpoint: "http://192.168.1.100:19850".to_string(),
            server_bind_input: default_bind.to_string(),
            report_filename: format!("{computer_name}_hwforge_report"),
            report_status: None,
            startup_enabled: is_launch_on_startup_enabled(),
            sys_status: None,
        }
    }
}

pub fn render_pro_hub(
    ui: &mut Ui,
    inv: &Arc<SystemInventory>,
    snap: &TelemetrySnapshot,
    telemetry_arc: &Arc<RwLock<TelemetrySnapshot>>,
    config: &Arc<RwLock<AppConfig>>,
    server: &mut Option<RemoteHttpServer>,
    state: &mut ProHubState,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Row 1: Shared Memory v2 & Embedded Telemetry Server
        ui.columns(2, |cols| {
            pro_card(&mut cols[0], "SHARED MEMORY v2 (UNLIMITED — NO 12-HOUR CAP)", |ui| {
                let mut shm_en = config.read().unwrap().shared_memory_enabled;
                if ui.checkbox(&mut shm_en, "Enable HWiNFO_SENS_SM2 Compatible Binary Export").changed() {
                    let mut c = config.write().unwrap();
                    c.shared_memory_enabled = shm_en;
                    let _ = c.save();
                }
                ui.add_space(4.0);
                let sm = &snap.shared_mem;
                kv(ui, "Status", if sm.active { "ACTIVE (Unlimited Runtime)" } else { "Inactive" });
                kv(ui, "Primary Mapping", &sm.mapping_name);
                kv(ui, "HWiNFO ABI Mirror", sm.mirror_hwinfo_name.as_deref().unwrap_or("Unavailable"));
                kv(ui, "Exported Payload", &format!("{} groups • {} readings • {} bytes", sm.sensor_groups_exported, sm.readings_exported, sm.bytes_written));
                kv(ui, "Session Uptime", &format!("{} s (No 12h timeout!)", sm.uptime_secs));
                if let Some(ref err) = sm.last_error {
                    ui.label(RichText::new(err).small().color(Color32::from_rgb(248, 113, 113)));
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Live HWiNFO_SENSORS_SHARED_MEM2 Header Bytes (Magic = 'HWiS')").small().weak());
                egui::Frame::new()
                    .fill(Color32::from_rgb(10, 14, 22))
                    .corner_radius(CornerRadius::same(5))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(&sm.header_hex_preview).monospace().size(11.0).color(Color32::from_rgb(56, 189, 248)));
                    });
            });

            pro_card(&mut cols[1], "TELEMETRY SERVER • REST API • PROMETHEUS • WEB UI", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Bind Addr:");
                    ui.add(egui::TextEdit::singleline(&mut state.server_bind_input).desired_width(170.0));
                    let is_running = server.as_ref().map(|s| s.running).unwrap_or(false);
                    if is_running {
                        if ui.button("⏹ Stop Server").clicked() {
                            if let Some(mut srv) = server.take() {
                                srv.stop();
                            }
                            let mut c = config.write().unwrap();
                            c.remote_server_enabled = false;
                            let _ = c.save();
                        }
                    } else if ui.button("▶ Start Server").clicked() {
                        let srv = RemoteHttpServer::start(
                            state.server_bind_input.trim(),
                            Arc::clone(inv),
                            Arc::clone(telemetry_arc),
                        );
                        let mut c = config.write().unwrap();
                        c.remote_server_bind = state.server_bind_input.trim().to_string();
                        c.remote_server_enabled = srv.running;
                        let _ = c.save();
                        *server = Some(srv);
                    }
                });

                if let Some(srv) = server.as_ref() {
                    if srv.running {
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("● Listening on http://{}", srv.bind_addr)).color(Color32::from_rgb(34, 197, 94)).strong());
                        let base = format!("http://{}", srv.bind_addr);
                        ui.hyperlink_to(format!("🌐 Live Web Dashboard:  {base}/"), format!("{base}/"));
                        ui.hyperlink_to(format!("📊 Prometheus Metrics:  {base}/metrics"), format!("{base}/metrics"));
                        ui.hyperlink_to(format!("🔌 Sensors JSON API:    {base}/api/v1/sensors"), format!("{base}/api/v1/sensors"));
                        ui.hyperlink_to(format!("🖥 Hardware JSON API:   {base}/api/v1/system"), format!("{base}/api/v1/system"));
                    } else if let Some(ref err) = srv.last_error {
                        ui.label(RichText::new(err).small().color(Color32::from_rgb(248, 113, 113)));
                    }
                } else {
                    ui.label(RichText::new("Server stopped.").small().weak());
                }
            });
        });

        ui.add_space(10.0);

        // Row 2: RTSS In-Game OSD & Floating HUD Settings + Windows Integration & Persistence
        ui.columns(2, |cols| {
            pro_card(&mut cols[0], "RTSS DIRECT IN-GAME OSD & FLOATING HUD (UNLIMITED ITEMS)", |ui| {
                let (mut rtss_en, mut opacity, mut font_sz, mut show_mm) = {
                    let c = config.read().unwrap();
                    (c.rtss_osd_enabled, c.osd_opacity, c.osd_font_size, c.osd_show_minmax)
                };
                let mut changed = false;
                if ui.checkbox(&mut rtss_en, "Push Pinned Sensors to RivaTuner Statistics Server (RTSSSharedMemoryV2)").changed() {
                    changed = true;
                }
                let rt = &snap.rtss;
                kv(
                    ui,
                    "RTSS Status",
                    if rt.active {
                        "CONNECTED — Pushing Unlimited In-Game OSD"
                    } else if rt.rtss_detected {
                        "Detected (no free slot)"
                    } else {
                        "Waiting for RivaTuner Statistics Server"
                    },
                );
                if rt.active {
                    kv(ui, "RTSS Slot / Items", &format!("Slot #{} • {} sensors pushed", rt.slot_index.unwrap_or(0), rt.items_pushed));
                }
                ui.separator();
                ui.label(RichText::new("Native Floating OSD HUD Appearance").small().strong());
                if ui.add(egui::Slider::new(&mut opacity, 0.35..=1.0).text("HUD Opacity")).changed() {
                    changed = true;
                }
                if ui.add(egui::Slider::new(&mut font_sz, 10.0..=18.0).text("HUD Font Size")).changed() {
                    changed = true;
                }
                if ui.checkbox(&mut show_mm, "Show [Min / Max] in Floating HUD").changed() {
                    changed = true;
                }
                if changed {
                    let mut c = config.write().unwrap();
                    c.rtss_osd_enabled = rtss_en;
                    c.osd_opacity = opacity;
                    c.osd_font_size = font_sz;
                    c.osd_show_minmax = show_mm;
                    let _ = c.save();
                }
                ui.horizontal(|ui| {
                    if ui.small_button("🎮 Default Gaming Pins").clicked() {
                        let mut c = config.write().unwrap();
                        c.osd_pins.clear();
                        for id in ["cpu_total_util", "cpu_eff_clock", "gpu0_temp", "gpu0_util", "gpu0_power", "gpu0_core_clock", "gpu0_vram_used", "mem_load"] {
                            c.osd_pins.insert(id.to_string());
                        }
                        let _ = c.save();
                    }
                    if ui.small_button("🗑 Clear All Pins").clicked() {
                        let mut c = config.write().unwrap();
                        c.osd_pins.clear();
                        let _ = c.save();
                    }
                });
            });

            pro_card(&mut cols[1], "WINDOWS INTEGRATION, PRIVILEGES & PERSISTENT CONFIG", |ui| {
                if ui.checkbox(&mut state.startup_enabled, "Launch HWForge Pro automatically on Windows Startup").changed() {
                    match set_launch_on_startup(state.startup_enabled) {
                        Ok(()) => state.sys_status = Some(if state.startup_enabled { "✅ Startup entry registered".into() } else { "✅ Startup entry removed".into() }),
                        Err(e) => state.sys_status = Some(format!("❌ {e}")),
                    }
                }
                ui.add_space(4.0);
                kv(ui, "Privilege Mode", if inv.is_elevated { "Administrator (Full Global\\ SHM & Raw IOCTL)" } else { "Standard User" });
                if !inv.is_elevated && ui.button("🛡 Restart as Administrator (UAC)").clicked() {
                    match restart_as_administrator() {
                        Ok(()) => state.sys_status = Some("✅ Elevated instance launched — you may close this window.".into()),
                        Err(e) => state.sys_status = Some(format!("⚠ {e}")),
                    }
                }
                ui.separator();
                let cfg_path = AppConfig::config_path();
                kv(ui, "Config File", &cfg_path.display().to_string());
                ui.horizontal(|ui| {
                    if ui.button("💾 Save Config Now").clicked() {
                        match config.read().unwrap().save() {
                            Ok(()) => state.sys_status = Some("✅ Settings, formulas, alerts & pins saved.".into()),
                            Err(e) => state.sys_status = Some(format!("❌ {e}")),
                        }
                    }
                    if ui.button("↺ Reset Config to Defaults").clicked() {
                        let mut c = config.write().unwrap();
                        *c = AppConfig::default();
                        let _ = c.save();
                        state.sys_status = Some("✅ Config reset to defaults.".into());
                    }
                });
                if let Some(ref msg) = state.sys_status {
                    ui.add_space(4.0);
                    ui.label(RichText::new(msg).small());
                }
            });
        });

        ui.add_space(10.0);

        // Row 3: Unlimited Remote Client + Report Exporter
        ui.columns(2, |cols| {
            pro_card(&mut cols[0], "REMOTE SENSOR MONITORING CLIENT (UNLIMITED MACHINES)", |ui| {
                ui.label(
                    RichText::new("Connect to unlimited remote HWForge Pro nodes (zero 5-machine cap, zero 12h timeout).")
                        .small()
                        .weak(),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.new_peer_name).desired_width(110.0).hint_text("Label"));
                    ui.add(egui::TextEdit::singleline(&mut state.new_peer_endpoint).desired_width(190.0).hint_text("http://host:19850"));
                    if ui.button("➕ Connect").clicked() && !state.new_peer_endpoint.trim().is_empty() {
                        let mut c = config.write().unwrap();
                        c.remote_peers.push(RemotePeer {
                            id: format!("p{}", chrono::Utc::now().timestamp_millis() % 100000),
                            name: state.new_peer_name.trim().to_string(),
                            endpoint: state.new_peer_endpoint.trim().to_string(),
                            enabled: true,
                            connected: false,
                            last_error: None,
                            last_latency_ms: None,
                            remote_hostname: None,
                            sensor_count: 0,
                        });
                        let _ = c.save();
                    }
                });
                if let Some(srv) = server.as_ref() {
                    if srv.running && ui.small_button("⚡ Add Local Loopback Test Peer").clicked() {
                        let mut c = config.write().unwrap();
                        c.remote_peers.push(RemotePeer {
                            id: format!("local{}", chrono::Utc::now().timestamp_millis() % 10000),
                            name: "Loopback Test".to_string(),
                            endpoint: format!("http://{}", srv.bind_addr),
                            enabled: true,
                            connected: false,
                            last_error: None,
                            last_latency_ms: None,
                            remote_hostname: None,
                            sensor_count: 0,
                        });
                        let _ = c.save();
                    }
                }
                ui.separator();
                let mut rm_peer = None;
                {
                    let mut cfg = config.write().unwrap();
                    if cfg.remote_peers.is_empty() {
                        ui.label(RichText::new("No remote machines configured yet.").small().weak());
                    }
                    for (idx, p) in cfg.remote_peers.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut p.enabled, "");
                            let status_col = if p.connected { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(248, 113, 113) };
                            ui.label(RichText::new(if p.connected { "●" } else { "○" }).color(status_col));
                            ui.label(RichText::new(&p.name).strong());
                            ui.label(RichText::new(&p.endpoint).monospace().small());
                            if p.connected {
                                ui.label(
                                    RichText::new(format!("{} sensors • {:.1} ms", p.sensor_count, p.last_latency_ms.unwrap_or(0.0)))
                                        .small()
                                        .color(Color32::from_rgb(56, 189, 248)),
                                );
                            } else if let Some(ref e) = p.last_error {
                                ui.label(RichText::new(e).small().color(Color32::from_rgb(248, 113, 113)));
                            }
                            if ui.small_button("🗑").clicked() {
                                rm_peer = Some(idx);
                            }
                        });
                    }
                    if let Some(i) = rm_peer {
                        cfg.remote_peers.remove(i);
                        let _ = cfg.save();
                    }
                }
            });

            pro_card(&mut cols[1], "HARDWARE & TELEMETRY REPORT EXPORTER", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Base filename:");
                    ui.text_edit_singleline(&mut state.report_filename);
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    let exports = [
                        ("🌐 Interactive HTML", ReportFormat::Html, "html"),
                        ("📦 JSON", ReportFormat::Json, "json"),
                        ("📄 XML", ReportFormat::Xml, "xml"),
                        ("📊 CSV", ReportFormat::Csv, "csv"),
                        ("📝 Plain Text", ReportFormat::Text, "txt"),
                        ("📑 Markdown", ReportFormat::Markdown, "md"),
                    ];
                    for (label, fmt, ext) in exports {
                        if ui.button(label).clicked() {
                            let path = format!("{}.{ext}", state.report_filename.trim());
                            match export_report(&fmt, &path, inv, snap) {
                                Ok(()) => state.report_status = Some(format!("✅ Exported {path}")),
                                Err(e) => state.report_status = Some(format!("❌ {e}")),
                            }
                        }
                    }
                });
                if let Some(ref st) = state.report_status {
                    ui.add_space(6.0);
                    ui.label(RichText::new(st).small());
                }
                ui.separator();
                ui.label(RichText::new("HWiNFO64 Pro CLI Parity Ready:").small().strong());
                ui.label(
                    RichText::new("hwforge -h{comp_name}.html -j{comp_name}.json -l{comp_name}_log.csv -poll_rate=500 -max_time=60 --headless")
                        .monospace()
                        .size(11.0)
                        .weak(),
                );
            });
        });
    });
}

fn pro_card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(11.0).strong().color(ui.visuals().selection.stroke.color));
            ui.add_space(6.0);
            body(ui);
        });
}

fn kv(ui: &mut Ui, k: &str, v: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{k}:")).small().weak());
        ui.label(RichText::new(v).small().monospace());
    });
}
