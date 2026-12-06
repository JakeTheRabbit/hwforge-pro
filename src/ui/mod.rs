pub mod bench_procs;
pub mod bluetooth_view;
pub mod custom_alerts;
pub mod flight_view;
pub mod ipscan_view;
pub mod m3;
pub mod osd;
pub mod power_freq;
pub mod pro_hub;
pub mod processes_view;
pub mod sensors_view;
pub mod summary;
pub mod tmog_views;
pub mod tree;
pub mod wifi_view;
pub mod windirstat_view;

use crate::model::{AppConfig, SystemInventory, TelemetrySnapshot, TemperatureUnit, UiTheme};
use crate::pro::flight_recorder::FlightRecorder;
use crate::pro::remote::RemoteHttpServer;
use crate::pro::startup::format_spec_sheet;
use crate::sensors::TelemetryController;
use egui::{Margin, RichText, Stroke};
use m3::{apply_m3_style, m3_chip, m3_nav_item, M3Palette};
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Summary,
    Sensors,
    PowerFreq,
    FlightRecorder,
    Processes,
    Connections,
    IpScanner,
    WifiAnalyzer,
    BluetoothScanner,
    StartupApps,
    Services,
    InstalledApps,
    DiskSpace,
    Users,
    SystemTree,
    Benchmarks,
    CustomAlerts,
    ProHub,
}

pub struct HwForgeApp {
    inventory: Arc<SystemInventory>,
    telemetry: Arc<RwLock<TelemetrySnapshot>>,
    flight_recorder: Arc<RwLock<FlightRecorder>>,
    config: Arc<RwLock<AppConfig>>,
    controller: Arc<TelemetryController>,
    server: Option<RemoteHttpServer>,
    active_tab: ActiveTab,
    tree_state: tree::TreeState,
    sensors_state: sensors_view::SensorsViewState,
    power_freq_state: power_freq::PowerFreqState,
    flight_state: flight_view::FlightViewState,
    procs_state: processes_view::ProcessesViewState,
    ipscan_state: ipscan_view::IpScanUiState,
    wifi_state: wifi_view::WifiUiState,
    bluetooth_state: bluetooth_view::BluetoothUiState,
    windirstat_state: windirstat_view::WinDirStatUiState,
    tmog_state: tmog_views::TmogViewsState,
    bench_procs_state: bench_procs::BenchProcsUiState,
    custom_alerts_state: custom_alerts::CustomAlertsState,
    pro_hub_state: pro_hub::ProHubState,
    applied_theme: Option<UiTheme>,
    palette: M3Palette,
    copied_toast_until: Option<Instant>,
    screenshot_path: Option<String>,
    screenshot_requested: bool,
    started_at: Instant,
}

impl HwForgeApp {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        inventory: Arc<SystemInventory>,
        telemetry: Arc<RwLock<TelemetrySnapshot>>,
        flight_recorder: Arc<RwLock<FlightRecorder>>,
        config: Arc<RwLock<AppConfig>>,
        controller: Arc<TelemetryController>,
        server: Option<RemoteHttpServer>,
        initial_tab: ActiveTab,
        screenshot_path: Option<String>,
    ) -> Self {
        let (default_bind, init_theme) = {
            let c = config.read().unwrap();
            (c.remote_server_bind.clone(), c.theme)
        };
        let comp = inventory.computer_name.clone();
        let logical = inventory.cpu.logical_processors;
        let ipscan_state = ipscan_view::IpScanUiState::new(&inventory);
        let mut windirstat_state = windirstat_view::WinDirStatUiState::default();
        if screenshot_path.is_some() && initial_tab == ActiveTab::DiskSpace {
            // Auto-scan the project/home workspace for live screenshot capture!
            let dir = std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| windirstat_state.target_path.clone());
            windirstat_state.target_path = dir.clone();
            windirstat_state.engine.start_scan(dir);
        }
        if screenshot_path.is_some() && initial_tab == ActiveTab::IpScanner {
            if let Ok(targets) = crate::pro::ipscan::build_targets_range(
                &ipscan_state.range_start,
                &ipscan_state.range_end,
            ) {
                ipscan_state.engine.start_scan(crate::pro::ipscan::IpScanConfig {
                    targets,
                    ports: crate::pro::ipscan::parse_ports(&ipscan_state.ports_input),
                    threads: 128,
                    ping_timeout_ms: 400,
                    port_timeout_ms: 250,
                    resolve_hostname: true,
                    fetch_mac: true,
                    fetch_netbios: true,
                    fetch_web_detect: true,
                    tcp_ping_fallback: false,
                });
            }
        }
        Self {
            inventory,
            telemetry,
            flight_recorder,
            config,
            controller,
            server,
            active_tab: initial_tab,
            tree_state: tree::TreeState::default(),
            sensors_state: sensors_view::SensorsViewState::default(),
            power_freq_state: power_freq::PowerFreqState::default(),
            flight_state: flight_view::FlightViewState::default(),
            procs_state: processes_view::ProcessesViewState::default(),
            ipscan_state,
            wifi_state: wifi_view::WifiUiState::default(),
            bluetooth_state: bluetooth_view::BluetoothUiState::default(),
            windirstat_state,
            tmog_state: tmog_views::TmogViewsState::default(),
            bench_procs_state: bench_procs::BenchProcsUiState::new(logical),
            custom_alerts_state: custom_alerts::CustomAlertsState::default(),
            pro_hub_state: pro_hub::ProHubState::new(&default_bind, &comp),
            applied_theme: None,
            palette: M3Palette::for_theme(init_theme),
            copied_toast_until: None,
            screenshot_path,
            screenshot_requested: false,
            started_at: Instant::now(),
        }
    }

    fn apply_theme_if_needed(&mut self, ctx: &egui::Context) {
        let desired = self.config.read().unwrap().theme;
        if self.applied_theme == Some(desired) {
            return;
        }
        self.palette = apply_m3_style(ctx, desired);
        self.applied_theme = Some(desired);
    }
}

impl eframe::App for HwForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme_if_needed(ctx);
        ctx.request_repaint_after(Duration::from_millis(250));

        let snap = self.telemetry.read().unwrap().clone();
        let (temp_unit, cur_theme) = {
            let c = self.config.read().unwrap();
            (c.temp_unit, c.theme)
        };
        let p = self.palette;

        // shadcn/ui Top Header Bar
        let top_frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(16, 10));

        egui::TopBottomPanel::top("top_header")
            .frame(top_frame)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("⚡ HWForge Pro").size(16.0).strong().color(p.on_surface));
                    m3_chip(ui, "shadcn/ui • HWiNFO + TMOG + IP + DISK + WIFI/BLE", p.surface_container_high, p.on_surface_variant);

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Material 3 + Phosphor Theme Selector
                        let mut chosen = cur_theme;
                        egui::ComboBox::from_id_salt("phosphor_theme_cb")
                            .selected_text(chosen.label())
                            .width(155.0)
                            .show_ui(ui, |ui| {
                                for t in [
                                    UiTheme::CyberObsidian,
                                    UiTheme::LightStudio,
                                    UiTheme::GreenPhosphor,
                                    UiTheme::AmberPhosphor,
                                    UiTheme::BluePhosphor,
                                    UiTheme::Mono,
                                ] {
                                    ui.selectable_value(&mut chosen, t, t.label());
                                }
                            });
                        if chosen != cur_theme {
                            let mut c = self.config.write().unwrap();
                            c.theme = chosen;
                            let _ = c.save();
                        }

                        // °C / °F Pill Toggle
                        if ui.button(temp_unit.symbol()).on_hover_text("Toggle °C / °F").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.temp_unit = match c.temp_unit {
                                TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
                                TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
                            };
                            let _ = c.save();
                        }

                        // Copy Specs
                        let copied_active = self.copied_toast_until.map(|t| Instant::now() < t).unwrap_or(false);
                        let copy_lbl = if copied_active { "✅ Copied" } else { "📋 Specs" };
                        if ui.button(copy_lbl).on_hover_text("Copy Markdown PC Spec Sheet").clicked() {
                            let sheet = format_spec_sheet(&self.inventory, &snap, temp_unit);
                            ctx.copy_text(sheet);
                            self.copied_toast_until = Some(Instant::now() + Duration::from_secs(2));
                        }

                        // Floating OSD Toggle
                        let mut osd_on = self.config.read().unwrap().osd_visible;
                        if ui.toggle_value(&mut osd_on, "📌 OSD").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.osd_visible = osd_on;
                            let _ = c.save();
                        }

                        if ui.button("↺ Reset").on_hover_text("Reset Min / Max / Avg").clicked() {
                            self.controller.reset_requested.store(true, Ordering::Release);
                        }

                        let paused = self.controller.paused.load(Ordering::Relaxed);
                        if ui.button(if paused { "▶ Resume" } else { "⏸ Pause" }).clicked() {
                            self.controller.paused.store(!paused, Ordering::Relaxed);
                        }
                    });
                });
            });

        // shadcn/ui Bottom Status Bar
        let bottom_frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(16, 6));

        egui::TopBottomPanel::bottom("status_bar")
            .frame(bottom_frame)
            .show(ctx, |ui| {
                let fr_frames = self.flight_recorder.read().unwrap().frames.len();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&self.inventory.computer_name).size(11.5).strong().color(p.on_surface));
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(RichText::new(format!("Poll {:.1} ms", snap.poll_duration_ms)).size(11.5).monospace().color(p.on_surface_variant));
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(RichText::new(format!("📼 Flight {fr_frames}f")).size(11.5).monospace().color(p.on_surface_variant));
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(
                        RichText::new(if snap.shared_mem.active { "● SHM v2 Active" } else { "○ SHM Off" })
                            .size(11.5)
                            .color(if snap.shared_mem.active { p.success } else { p.on_surface_variant }),
                    );
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(
                        RichText::new(if snap.rtss.active { format!("● RTSS ({})", snap.rtss.items_pushed) } else { "○ RTSS Idle".into() })
                            .size(11.5)
                            .color(if snap.rtss.active { p.success } else { p.on_surface_variant }),
                    );
                    ui.label(RichText::new("•").color(p.outline_variant));
                    let srv_on = self.server.as_ref().map(|s| s.running).unwrap_or(false);
                    ui.label(
                        RichText::new(if srv_on {
                            format!("● API/Prom {}", self.server.as_ref().unwrap().bind_addr)
                        } else {
                            "○ API Off".to_string()
                        })
                        .size(11.5)
                        .color(if srv_on { p.primary } else { p.on_surface_variant }),
                    );
                    if snap.logging_active {
                        ui.label(RichText::new("•").color(p.outline_variant));
                        ui.label(RichText::new(format!("⏺ LOG ({})", snap.logging_rows_written)).size(11.5).color(p.error));
                    }
                    if !snap.alert_events.is_empty() {
                        ui.label(RichText::new("•").color(p.outline_variant));
                        ui.label(RichText::new(format!("⚠ Alerts {}", snap.alert_events.len())).size(11.5).color(p.warning));
                    }
                });
            });

        // shadcn/ui Sidebar Navigation (`bg-sidebar` + `1px solid border` + 6px active items)
        let nav_frame = egui::Frame::new()
            .fill(p.surface_container_low)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(10, 12));

        egui::SidePanel::left("nav_rail")
            .frame(nav_frame)
            .resizable(false)
            .exact_width(204.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    nav_section(ui, p, "TELEMETRY");
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Summary, "🖥  Summary") { self.active_tab = ActiveTab::Summary; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Sensors, &format!("📊  Sensors ({})", snap.readings.len())) { self.active_tab = ActiveTab::Sensors; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::PowerFreq, "⚡  Power & Freq") { self.active_tab = ActiveTab::PowerFreq; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::FlightRecorder, "📼  Flight Recorder") { self.active_tab = ActiveTab::FlightRecorder; }

                    ui.add_space(10.0);
                    nav_section(ui, p, "TASK MANAGER");
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Processes, &format!("⚙  Processes ({})", snap.top_processes.len())) { self.active_tab = ActiveTab::Processes; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Connections, "🔌  Connections") { self.active_tab = ActiveTab::Connections; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::IpScanner, "📡  IP Scanner") { self.active_tab = ActiveTab::IpScanner; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::WifiAnalyzer, "📶  Wi-Fi Analyzer") { self.active_tab = ActiveTab::WifiAnalyzer; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::BluetoothScanner, "🔵  Bluetooth & BLE") { self.active_tab = ActiveTab::BluetoothScanner; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::StartupApps, "🚀  Startup Apps") { self.active_tab = ActiveTab::StartupApps; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Services, "🛠  Services") { self.active_tab = ActiveTab::Services; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::InstalledApps, "📦  Installed Apps") { self.active_tab = ActiveTab::InstalledApps; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::DiskSpace, "💾  Disk Treemap") { self.active_tab = ActiveTab::DiskSpace; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Users, "👤  Users") { self.active_tab = ActiveTab::Users; }

                    ui.add_space(10.0);
                    nav_section(ui, p, "HARDWARE & PRO");
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::SystemTree, "🌳  System Info") { self.active_tab = ActiveTab::SystemTree; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::Benchmarks, "🔥  Benchmarks") { self.active_tab = ActiveTab::Benchmarks; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::CustomAlerts, "🧪  Custom & Alerts") { self.active_tab = ActiveTab::CustomAlerts; }
                    if m3_nav_item(ui, p, self.active_tab == ActiveTab::ProHub, "💎  Pro Hub") { self.active_tab = ActiveTab::ProHub; }
                });
            });

        // Material Design 3 Main Surface Canvas
        let main_frame = egui::Frame::new()
            .fill(p.surface)
            .inner_margin(Margin::same(16));

        egui::CentralPanel::default()
            .frame(main_frame)
            .show(ctx, |ui| match self.active_tab {
                ActiveTab::Summary => summary::render_summary(ui, &self.inventory, &snap, temp_unit, p),
                ActiveTab::Sensors => sensors_view::render_sensors(
                    ui,
                    &snap,
                    &self.config,
                    &self.controller,
                    &mut self.sensors_state,
                ),
                ActiveTab::PowerFreq => power_freq::render_power_freq(
                    ui,
                    &self.inventory,
                    &snap,
                    temp_unit,
                    &mut self.power_freq_state,
                ),
                ActiveTab::FlightRecorder => flight_view::render_flight_recorder(
                    ui,
                    &self.inventory,
                    &self.flight_recorder,
                    &self.config,
                    temp_unit,
                    &mut self.flight_state,
                ),
                ActiveTab::Processes => processes_view::render_processes(
                    ui,
                    &snap,
                    &self.config,
                    &mut self.procs_state,
                ),
                ActiveTab::Connections => tmog_views::render_connections(ui, &snap, &mut self.tmog_state),
                ActiveTab::IpScanner => ipscan_view::render_ip_scanner(ui, &self.config, p, &mut self.ipscan_state),
                ActiveTab::WifiAnalyzer => wifi_view::render_wifi_analyzer(ui, p, &mut self.wifi_state),
                ActiveTab::BluetoothScanner => bluetooth_view::render_bluetooth_scanner(ui, p, &mut self.bluetooth_state),
                ActiveTab::StartupApps => tmog_views::render_startup_apps(ui, &mut self.tmog_state),
                ActiveTab::Services => tmog_views::render_services(ui, &mut self.tmog_state),
                ActiveTab::InstalledApps => tmog_views::render_installed_apps(ui, &mut self.tmog_state),
                ActiveTab::DiskSpace => windirstat_view::render_windirstat(ui, &self.inventory, p, &mut self.windirstat_state),
                ActiveTab::Users => tmog_views::render_users(ui, &mut self.tmog_state),
                ActiveTab::SystemTree => tree::render_tree(ui, &self.inventory, &mut self.tree_state),
                ActiveTab::Benchmarks => bench_procs::render_bench_procs(
                    ui,
                    &self.inventory,
                    &snap,
                    temp_unit,
                    &mut self.bench_procs_state,
                ),
                ActiveTab::CustomAlerts => custom_alerts::render_custom_alerts(
                    ui,
                    &snap,
                    &self.config,
                    &mut self.custom_alerts_state,
                ),
                ActiveTab::ProHub => pro_hub::render_pro_hub(
                    ui,
                    &self.inventory,
                    &snap,
                    &self.telemetry,
                    &self.config,
                    &mut self.server,
                    &mut self.pro_hub_state,
                ),
            });

        // Unlimited Always-On-Top Floating OSD HUD
        osd::render_osd_viewport(ctx, &snap, &self.config);

        // Automated GPU framebuffer screenshot (--screenshot=<path.png>)
        if let Some(ref out_path) = self.screenshot_path.clone() {
            let wait_ms = if matches!(
                self.active_tab,
                ActiveTab::IpScanner
                    | ActiveTab::DiskSpace
                    | ActiveTab::WifiAnalyzer
                    | ActiveTab::BluetoothScanner
            ) {
                5000
            } else {
                2400
            };
            if !self.screenshot_requested && self.started_at.elapsed() >= Duration::from_millis(wait_ms) {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let captured = ctx.input(|i| {
                i.events.iter().find_map(|ev| match ev {
                    egui::Event::Screenshot { image, .. } => Some(Arc::clone(image)),
                    _ => None,
                })
            });
            if let Some(img) = captured {
                let w = img.size[0] as u32;
                let h = img.size[1] as u32;
                let mut rgba = Vec::with_capacity((w * h * 4) as usize);
                for px in &img.pixels {
                    rgba.extend_from_slice(&px.to_array());
                }
                let _ = image::save_buffer(out_path, &rgba, w, h, image::ColorType::Rgba8);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.bluetooth_state.engine.stop_ble_watcher();
        self.bench_procs_state.bench.stop_stress();
        let _ = self.config.read().unwrap().save();
        self.controller.stop_flag.store(true, Ordering::Relaxed);
        if let Some(mut srv) = self.server.take() {
            srv.stop();
        }
    }
}

fn nav_section(ui: &mut egui::Ui, p: M3Palette, label: &str) {
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(RichText::new(label).size(10.5).strong().color(p.on_surface_variant));
    });
    ui.add_space(4.0);
}
