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
pub mod visualizer_view;
pub mod wifi_view;
pub mod windirstat_view;

use crate::model::{AppConfig, SystemInventory, TelemetrySnapshot, TemperatureUnit, UiTheme};
use crate::pro::flight_recorder::FlightRecorder;
use crate::pro::remote::RemoteHttpServer;
use crate::pro::startup::format_spec_sheet;
use crate::sensors::TelemetryController;
use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Vec2};
use m3::{apply_m3_style, m3_chip, shadcn_nav_item, M3Palette};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveTab {
    Summary,
    Visualizer,
    SystemTree,
    Sensors,
    PowerFreq,
    FlightRecorder,
    WifiAnalyzer,
    BluetoothScanner,
    IpScanner,
    Connections,
    Processes,
    DiskSpace,
    StartupApps,
    Services,
    InstalledApps,
    Users,
    Benchmarks,
    CustomAlerts,
    ProHub,
}

impl ActiveTab {
    pub fn icon(self) -> &'static str {
        match self {
            ActiveTab::Summary => "🖥",
            ActiveTab::Visualizer => "📈",
            ActiveTab::SystemTree => "🌳",
            ActiveTab::Sensors => "📊",
            ActiveTab::PowerFreq => "⚡",
            ActiveTab::FlightRecorder => "📼",
            ActiveTab::WifiAnalyzer => "📶",
            ActiveTab::BluetoothScanner => "🔵",
            ActiveTab::IpScanner => "📡",
            ActiveTab::Connections => "🔌",
            ActiveTab::Processes => "⚙",
            ActiveTab::DiskSpace => "💾",
            ActiveTab::StartupApps => "🚀",
            ActiveTab::Services => "🛠",
            ActiveTab::InstalledApps => "📦",
            ActiveTab::Users => "👤",
            ActiveTab::Benchmarks => "🔥",
            ActiveTab::CustomAlerts => "⚠",
            ActiveTab::ProHub => "💎",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ActiveTab::Summary => "Summary",
            ActiveTab::Visualizer => "Visualizer",
            ActiveTab::SystemTree => "System Info",
            ActiveTab::Sensors => "Sensors",
            ActiveTab::PowerFreq => "Power & Freq",
            ActiveTab::FlightRecorder => "Flight Recorder",
            ActiveTab::WifiAnalyzer => "Wi-Fi Analyzer",
            ActiveTab::BluetoothScanner => "Bluetooth & BLE",
            ActiveTab::IpScanner => "IP Scanner",
            ActiveTab::Connections => "Connections",
            ActiveTab::Processes => "Processes",
            ActiveTab::DiskSpace => "Disk Treemap",
            ActiveTab::StartupApps => "Startup Apps",
            ActiveTab::Services => "Services",
            ActiveTab::InstalledApps => "Installed Apps",
            ActiveTab::Users => "Users",
            ActiveTab::Benchmarks => "Benchmarks",
            ActiveTab::CustomAlerts => "Custom & Alerts",
            ActiveTab::ProHub => "Pro Hub",
        }
    }
}

const NAV_CATEGORIES: &[(&str, &[ActiveTab])] = &[
    (
        "OVERVIEW",
        &[ActiveTab::Summary, ActiveTab::Visualizer, ActiveTab::SystemTree],
    ),
    (
        "TELEMETRY",
        &[ActiveTab::Sensors, ActiveTab::PowerFreq, ActiveTab::FlightRecorder],
    ),
    (
        "NETWORK & WIRELESS",
        &[
            ActiveTab::WifiAnalyzer,
            ActiveTab::BluetoothScanner,
            ActiveTab::IpScanner,
            ActiveTab::Connections,
        ],
    ),
    (
        "SYSTEM & STORAGE",
        &[
            ActiveTab::Processes,
            ActiveTab::DiskSpace,
            ActiveTab::StartupApps,
            ActiveTab::Services,
            ActiveTab::InstalledApps,
            ActiveTab::Users,
        ],
    ),
    (
        "BENCHMARKS & PRO",
        &[ActiveTab::Benchmarks, ActiveTab::CustomAlerts, ActiveTab::ProHub],
    ),
];

pub struct HwForgeApp {
    inventory: Arc<SystemInventory>,
    telemetry: Arc<RwLock<TelemetrySnapshot>>,
    flight_recorder: Arc<RwLock<FlightRecorder>>,
    config: Arc<RwLock<AppConfig>>,
    controller: Arc<TelemetryController>,
    server: Option<RemoteHttpServer>,
    active_tab: ActiveTab,
    open_tabs: Vec<ActiveTab>,
    collapsed_sections: HashSet<&'static str>,
    visualizer_state: visualizer_view::VisualizerUiState,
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

        // Initialize workspace tabs with the active view + useful defaults
        let mut open_tabs = vec![
            ActiveTab::Summary,
            ActiveTab::Visualizer,
            ActiveTab::Sensors,
            ActiveTab::WifiAnalyzer,
            ActiveTab::Processes,
        ];
        if !open_tabs.contains(&initial_tab) {
            open_tabs.push(initial_tab);
        }

        Self {
            inventory,
            telemetry,
            flight_recorder,
            config,
            controller,
            server,
            active_tab: initial_tab,
            open_tabs,
            collapsed_sections: HashSet::new(),
            visualizer_state: visualizer_view::VisualizerUiState::default(),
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

    fn open_or_focus_tab(&mut self, tab: ActiveTab) {
        if !self.open_tabs.contains(&tab) {
            self.open_tabs.push(tab);
        }
        self.active_tab = tab;
    }

    fn close_tab(&mut self, tab: ActiveTab) {
        if self.open_tabs.len() <= 1 {
            return;
        }
        if let Some(idx) = self.open_tabs.iter().position(|&t| t == tab) {
            self.open_tabs.remove(idx);
            if self.active_tab == tab {
                let next_idx = idx.min(self.open_tabs.len() - 1);
                self.active_tab = self.open_tabs[next_idx];
            }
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

        // Keyboard shortcuts: Ctrl+B (toggle sidebar), Ctrl+W (close active tab), Ctrl+Tab (cycle tabs)
        let (toggle_sidebar_key, close_tab_key, next_tab_key) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            (
                ctrl && i.key_pressed(egui::Key::B),
                ctrl && i.key_pressed(egui::Key::W),
                ctrl && i.key_pressed(egui::Key::Tab),
            )
        });
        if toggle_sidebar_key {
            let mut c = self.config.write().unwrap();
            c.sidebar_collapsed = !c.sidebar_collapsed;
            let _ = c.save();
        }
        if close_tab_key {
            let cur = self.active_tab;
            self.close_tab(cur);
        }
        if next_tab_key && self.open_tabs.len() > 1 {
            if let Some(idx) = self.open_tabs.iter().position(|&t| t == self.active_tab) {
                self.active_tab = self.open_tabs[(idx + 1) % self.open_tabs.len()];
            }
        }

        let snap = self.telemetry.read().unwrap().clone();
        let (temp_unit, cur_theme, sidebar_collapsed) = {
            let c = self.config.read().unwrap();
            (c.temp_unit, c.theme, c.sidebar_collapsed)
        };
        let p = self.palette;

        // ─── shadcn/ui Top Header Bar ─────────────────────────────────────────
        let top_frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(12, 8));

        egui::TopBottomPanel::top("top_header")
            .frame(top_frame)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // shadcn SidebarTrigger button
                    let sb_icon = if sidebar_collapsed { "»" } else { "«" };
                    if ui
                        .add_sized([28.0, 26.0], egui::Button::new(RichText::new(sb_icon).size(13.0).strong()))
                        .on_hover_text(if sidebar_collapsed {
                            "Expand Sidebar (Ctrl+B)"
                        } else {
                            "Minimize Sidebar to Icons (Ctrl+B)"
                        })
                        .clicked()
                    {
                        let mut c = self.config.write().unwrap();
                        c.sidebar_collapsed = !c.sidebar_collapsed;
                        let _ = c.save();
                    }

                    ui.label(RichText::new("⚡ HWForge Pro").size(15.5).strong().color(p.on_surface));
                    m3_chip(
                        ui,
                        "v1.3 • shadcn/ui",
                        p.surface_container_high,
                        p.on_surface_variant,
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut chosen = cur_theme;
                        egui::ComboBox::from_id_salt("phosphor_theme_cb")
                            .selected_text(chosen.label())
                            .width(150.0)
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

                        if ui.button(temp_unit.symbol()).on_hover_text("Toggle °C / °F").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.temp_unit = match c.temp_unit {
                                TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
                                TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
                            };
                            let _ = c.save();
                        }

                        let copied_active = self.copied_toast_until.map(|t| Instant::now() < t).unwrap_or(false);
                        let copy_lbl = if copied_active { "Copied" } else { "Specs" };
                        if ui.button(copy_lbl).on_hover_text("Copy Markdown PC Spec Sheet").clicked() {
                            let sheet = format_spec_sheet(&self.inventory, &snap, temp_unit);
                            ctx.copy_text(sheet);
                            self.copied_toast_until = Some(Instant::now() + Duration::from_secs(2));
                        }

                        let mut osd_on = self.config.read().unwrap().osd_visible;
                        if ui.toggle_value(&mut osd_on, "OSD").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.osd_visible = osd_on;
                            let _ = c.save();
                        }

                        if ui.button("Reset").on_hover_text("Reset Min / Max / Avg").clicked() {
                            self.controller.reset_requested.store(true, Ordering::Release);
                        }

                        let paused = self.controller.paused.load(Ordering::Relaxed);
                        if ui.button(if paused { "Resume" } else { "Pause" }).clicked() {
                            self.controller.paused.store(!paused, Ordering::Relaxed);
                        }
                    });
                });
            });

        // ─── shadcn/ui Bottom Status Bar ──────────────────────────────────────
        let bottom_frame = egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(14, 5));

        egui::TopBottomPanel::bottom("status_bar")
            .frame(bottom_frame)
            .show(ctx, |ui| {
                let fr_frames = self.flight_recorder.read().unwrap().frames.len();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&self.inventory.computer_name).size(11.0).strong().color(p.on_surface));
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(RichText::new(format!("Poll {:.1} ms", snap.poll_duration_ms)).size(11.0).monospace().color(p.on_surface_variant));
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(RichText::new(format!("Flight {fr_frames}f")).size(11.0).monospace().color(p.on_surface_variant));
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(
                        RichText::new(if snap.shared_mem.active { "SHM v2 Active" } else { "SHM Off" })
                            .size(11.0)
                            .color(if snap.shared_mem.active { p.success } else { p.on_surface_variant }),
                    );
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(
                        RichText::new(if snap.rtss.active { format!("RTSS ({})", snap.rtss.items_pushed) } else { "RTSS Idle".into() })
                            .size(11.0)
                            .color(if snap.rtss.active { p.success } else { p.on_surface_variant }),
                    );
                    ui.label(RichText::new("•").color(p.outline_variant));
                    let srv_on = self.server.as_ref().map(|s| s.running).unwrap_or(false);
                    ui.label(
                        RichText::new(if srv_on {
                            format!("API/Prom {}", self.server.as_ref().unwrap().bind_addr)
                        } else {
                            "API Off".to_string()
                        })
                        .size(11.0)
                        .color(if srv_on { p.tertiary } else { p.on_surface_variant }),
                    );
                    if snap.logging_active {
                        ui.label(RichText::new("•").color(p.outline_variant));
                        ui.label(RichText::new(format!("LOG ({})", snap.logging_rows_written)).size(11.0).color(p.error));
                    }
                    if !snap.alert_events.is_empty() {
                        ui.label(RichText::new("•").color(p.outline_variant));
                        ui.label(RichText::new(format!("Alerts {}", snap.alert_events.len())).size(11.0).color(p.warning));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} open tabs  •  Ctrl+B sidebar  •  Ctrl+W close tab", self.open_tabs.len()))
                                .size(10.5)
                                .color(p.on_surface_variant),
                        );
                    });
                });
            });

        // ─── shadcn/ui Minimisable Categorised Sidebar ────────────────────────
        let nav_width = if sidebar_collapsed { 52.0 } else { 216.0 };
        let nav_frame = egui::Frame::new()
            .fill(p.surface_container_low)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(if sidebar_collapsed { 8 } else { 10 }, 10));

        egui::SidePanel::left("nav_rail")
            .frame(nav_frame)
            .resizable(false)
            .exact_width(nav_width)
            .show(ctx, |ui| {
                let mut clicked_tab: Option<ActiveTab> = None;

                egui::ScrollArea::vertical()
                    .id_salt("sidebar_scroll")
                    .show(ui, |ui| {
                        for (cat_idx, &(cat_name, items)) in NAV_CATEGORIES.iter().enumerate() {
                            if cat_idx > 0 {
                                if sidebar_collapsed {
                                    ui.add_space(4.0);
                                    let (sep_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 1.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(sep_rect, 0.0, p.outline_variant);
                                    ui.add_space(4.0);
                                } else {
                                    ui.add_space(10.0);
                                }
                            }

                            let section_hidden = if sidebar_collapsed {
                                false
                            } else {
                                let is_col = self.collapsed_sections.contains(cat_name);
                                if nav_section_header(ui, p, cat_name, is_col) {
                                    if is_col {
                                        self.collapsed_sections.remove(cat_name);
                                    } else {
                                        self.collapsed_sections.insert(cat_name);
                                    }
                                }
                                self.collapsed_sections.contains(cat_name)
                            };

                            if !section_hidden {
                                for &tab in items {
                                    let badge_str = match tab {
                                        ActiveTab::Sensors => Some(snap.readings.len().to_string()),
                                        ActiveTab::Processes => Some(snap.top_processes.len().to_string()),
                                        ActiveTab::Benchmarks if !self.bench_procs_state.bench.saved_runs.is_empty() => {
                                            Some(self.bench_procs_state.bench.saved_runs.len().to_string())
                                        }
                                        _ => None,
                                    };
                                    if shadcn_nav_item(
                                        ui,
                                        p,
                                        self.active_tab == tab,
                                        sidebar_collapsed,
                                        tab.icon(),
                                        tab.title(),
                                        badge_str.as_deref(),
                                    ) {
                                        clicked_tab = Some(tab);
                                    }
                                    ui.add_space(2.0);
                                }
                            }
                        }
                    });

                if let Some(tab) = clicked_tab {
                    self.open_or_focus_tab(tab);
                }
            });

        // ─── Workspace Multi-Tab Strip (Top of Central Area) ──────────────────
        let tab_bar_frame = egui::Frame::new()
            .fill(p.surface_container_low)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(10, 5));

        egui::TopBottomPanel::top("workspace_tab_bar")
            .frame(tab_bar_frame)
            .show(ctx, |ui| {
                let mut focus_req: Option<ActiveTab> = None;
                let mut close_req: Option<ActiveTab> = None;
                let mut close_others_req: Option<ActiveTab> = None;
                let mut close_right_req: Option<ActiveTab> = None;
                let mut open_new_req: Option<ActiveTab> = None;

                let tab_count = self.open_tabs.len();

                ui.horizontal(|ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("workspace_tabs_scroll")
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for &tab in &self.open_tabs {
                                    let active = tab == self.active_tab;
                                    let tab_bg = if active {
                                        p.surface
                                    } else {
                                        Color32::TRANSPARENT
                                    };
                                    let tab_stroke = if active {
                                        Stroke::new(1.0_f32, p.outline_variant)
                                    } else {
                                        Stroke::NONE
                                    };

                                    let resp = egui::Frame::new()
                                        .fill(tab_bg)
                                        .stroke(tab_stroke)
                                        .corner_radius(CornerRadius::same(6))
                                        .inner_margin(Margin::symmetric(9, 4))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;
                                                let fg = if active { p.on_surface } else { p.on_surface_variant };
                                                let lbl_resp = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!("{} {}", tab.icon(), tab.title()))
                                                            .size(11.5)
                                                            .color(fg),
                                                    )
                                                    .sense(egui::Sense::click()),
                                                );
                                                if lbl_resp.clicked() {
                                                    focus_req = Some(tab);
                                                }
                                                if lbl_resp.middle_clicked() && tab_count > 1 {
                                                    close_req = Some(tab);
                                                }

                                                if tab_count > 1 {
                                                    let x_resp = ui.add(
                                                        egui::Label::new(
                                                            RichText::new("×")
                                                                .size(12.5)
                                                                .color(p.on_surface_variant),
                                                        )
                                                        .sense(egui::Sense::click()),
                                                    );
                                                    if x_resp.clicked() {
                                                        close_req = Some(tab);
                                                    }
                                                }
                                            });
                                        })
                                        .response;

                                    // Crisp top accent line on active tab
                                    if active {
                                        let r = resp.rect;
                                        ui.painter().line_segment(
                                            [
                                                egui::pos2(r.left() + 6.0, r.top() + 1.0),
                                                egui::pos2(r.right() - 6.0, r.top() + 1.0),
                                            ],
                                            Stroke::new(2.0_f32, p.primary),
                                        );
                                    }

                                    resp.context_menu(|ui| {
                                        if tab_count > 1 && ui.button("Close Tab").clicked() {
                                            close_req = Some(tab);
                                            ui.close_menu();
                                        }
                                        if tab_count > 1 && ui.button("Close Other Tabs").clicked() {
                                            close_others_req = Some(tab);
                                            ui.close_menu();
                                        }
                                        if tab_count > 1 && ui.button("Close Tabs to the Right").clicked() {
                                            close_right_req = Some(tab);
                                            ui.close_menu();
                                        }
                                    });
                                }

                                // "+" Open New Tab dropdown menu
                                ui.menu_button(
                                    RichText::new("+").size(13.5).strong().color(p.on_surface_variant),
                                    |ui| {
                                        for &(cat_name, items) in NAV_CATEGORIES {
                                            ui.label(
                                                RichText::new(cat_name)
                                                    .size(10.0)
                                                    .strong()
                                                    .color(p.on_surface_variant),
                                            );
                                            for &t in items {
                                                let already = self.open_tabs.contains(&t);
                                                let lbl = if already {
                                                    format!("{} {}  •", t.icon(), t.title())
                                                } else {
                                                    format!("{} {}", t.icon(), t.title())
                                                };
                                                if ui.button(lbl).clicked() {
                                                    open_new_req = Some(t);
                                                    ui.close_menu();
                                                }
                                            }
                                            ui.separator();
                                        }
                                    },
                                );
                            });
                        });
                });

                if let Some(t) = focus_req {
                    self.active_tab = t;
                }
                if let Some(t) = open_new_req {
                    self.open_or_focus_tab(t);
                }
                if let Some(t) = close_req {
                    self.close_tab(t);
                }
                if let Some(keep) = close_others_req {
                    self.open_tabs = vec![keep];
                    self.active_tab = keep;
                }
                if let Some(pivot) = close_right_req {
                    if let Some(idx) = self.open_tabs.iter().position(|&t| t == pivot) {
                        self.open_tabs.truncate(idx + 1);
                        if !self.open_tabs.contains(&self.active_tab) {
                            self.active_tab = pivot;
                        }
                    }
                }
            });

        // ─── Main Content Surface Canvas ──────────────────────────────────────
        let main_frame = egui::Frame::new()
            .fill(p.surface)
            .inner_margin(Margin::same(14));

        egui::CentralPanel::default()
            .frame(main_frame)
            .show(ctx, |ui| match self.active_tab {
                ActiveTab::Summary => summary::render_summary(ui, &self.inventory, &snap, temp_unit, p),
                ActiveTab::Visualizer => visualizer_view::render_visualizer(
                    ui,
                    &self.inventory,
                    &snap,
                    &self.flight_recorder,
                    &self.wifi_state.engine,
                    &self.bluetooth_state.engine,
                    &self.bench_procs_state.bench,
                    temp_unit,
                    p,
                    &mut self.visualizer_state,
                ),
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
                    p,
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
                    | ActiveTab::Visualizer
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

fn nav_section_header(ui: &mut egui::Ui, p: M3Palette, label: &str, collapsed: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 20.0),
        egui::Sense::click(),
    );
    let painter = ui.painter();
    let col = if resp.hovered() {
        p.on_surface
    } else {
        p.on_surface_variant.gamma_multiply(0.8)
    };
    painter.text(
        egui::pos2(rect.left() + 8.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(10.0),
        col,
    );
    painter.text(
        egui::pos2(rect.right() - 8.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        if collapsed { "+" } else { "-" },
        egui::FontId::monospace(10.5),
        col,
    );
    ui.add_space(2.0);
    resp.clicked()
}
