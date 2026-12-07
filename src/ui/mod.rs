pub mod automator_view;
pub mod bench_procs;
pub mod bluetooth_view;
pub mod custom_alerts;
pub mod drift_view;
pub mod event_crash_view;
pub mod flight_view;
pub mod forensics_view;
pub mod help_kb;
pub mod help_view;
pub mod ipscan_view;
pub mod m3;
pub mod net_guard_view;
pub mod osd;
pub mod palette;
pub mod power_freq;
pub mod pro_hub;
pub mod processes_view;
pub mod sensors_view;
pub mod summary;
pub mod table_kit;
pub mod tmog_views;
pub mod tree;
pub mod visualizer_view;
pub mod wifi_view;
pub mod windirstat_view;

use crate::model::{AppConfig, SystemInventory, TelemetrySnapshot, TemperatureUnit, UiTheme};
use crate::pro::dossier::{export_diagnostic_html, generate_diagnostic_markdown};
use crate::pro::flight_recorder::FlightRecorder;
use crate::pro::forensics::ForensicsEngine;
use crate::pro::remote::RemoteHttpServer;
use crate::pro::startup::format_spec_sheet;
use crate::pro::tray::{SystemTrayHandle, TrayCommand};
use crate::sensors::TelemetryController;
use egui::{Color32, CornerRadius, Margin, RichText, Sense, Stroke, Vec2};
use help_kb::{tab_eli5, Eli5Ext};
use m3::{apply_m3_style, m3_chip, shadcn_nav_item, M3Palette};
use palette::{render_command_palette, CommandPaletteState, PaletteAction};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveTab {
    Summary,
    Visualizer,
    Forensics,
    SystemTree,
    Sensors,
    PowerFreq,
    FlightRecorder,
    EventsCrash,
    WifiAnalyzer,
    BluetoothScanner,
    IpScanner,
    NetGuard,
    Connections,
    Processes,
    DiskSpace,
    Automator,
    SystemDrift,
    StartupApps,
    Services,
    InstalledApps,
    Users,
    Benchmarks,
    CustomAlerts,
    ProHub,
    HelpGuide,
}

impl ActiveTab {
    pub fn icon(self) -> &'static str {
        match self {
            ActiveTab::Summary => "🖥",
            ActiveTab::Visualizer => "📈",
            ActiveTab::Forensics => "🔍",
            ActiveTab::SystemTree => "🌳",
            ActiveTab::Sensors => "📊",
            ActiveTab::PowerFreq => "⚡",
            ActiveTab::FlightRecorder => "📼",
            ActiveTab::EventsCrash => "📋",
            ActiveTab::WifiAnalyzer => "📶",
            ActiveTab::BluetoothScanner => "🔵",
            ActiveTab::IpScanner => "📡",
            ActiveTab::NetGuard => "🔒",
            ActiveTab::Connections => "🔌",
            ActiveTab::Processes => "⚙",
            ActiveTab::DiskSpace => "💾",
            ActiveTab::Automator => "🔧",
            ActiveTab::SystemDrift => "🔄",
            ActiveTab::StartupApps => "🚀",
            ActiveTab::Services => "🛠",
            ActiveTab::InstalledApps => "📦",
            ActiveTab::Users => "👤",
            ActiveTab::Benchmarks => "🔥",
            ActiveTab::CustomAlerts => "⚠",
            ActiveTab::ProHub => "💎",
            ActiveTab::HelpGuide => "📖",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            ActiveTab::Summary => "Summary",
            ActiveTab::Visualizer => "Graph Builder",
            ActiveTab::Forensics => "Lag Forensics",
            ActiveTab::SystemTree => "System Info",
            ActiveTab::Sensors => "Sensors",
            ActiveTab::PowerFreq => "Power & Freq",
            ActiveTab::FlightRecorder => "Flight Recorder",
            ActiveTab::EventsCrash => "Events & BSOD",
            ActiveTab::WifiAnalyzer => "Wi-Fi Analyzer",
            ActiveTab::BluetoothScanner => "Bluetooth & BLE",
            ActiveTab::IpScanner => "IP Scanner",
            ActiveTab::NetGuard => "Net Guard",
            ActiveTab::Connections => "Connections",
            ActiveTab::Processes => "Processes",
            ActiveTab::DiskSpace => "Disk Treemap",
            ActiveTab::Automator => "Power & Affinity",
            ActiveTab::SystemDrift => "System Drift",
            ActiveTab::StartupApps => "Startup Apps",
            ActiveTab::Services => "Services",
            ActiveTab::InstalledApps => "Installed Apps",
            ActiveTab::Users => "Users",
            ActiveTab::Benchmarks => "Benchmarks",
            ActiveTab::CustomAlerts => "Custom & Alerts",
            ActiveTab::ProHub => "Pro Hub",
            ActiveTab::HelpGuide => "Help & ELI5",
        }
    }
}

pub const NAV_CATEGORIES: &[(&str, &[ActiveTab])] = &[
    (
        "OVERVIEW",
        &[
            ActiveTab::Summary,
            ActiveTab::Visualizer,
            ActiveTab::Forensics,
            ActiveTab::SystemTree,
        ],
    ),
    (
        "TELEMETRY & HEALTH",
        &[
            ActiveTab::Sensors,
            ActiveTab::PowerFreq,
            ActiveTab::FlightRecorder,
            ActiveTab::EventsCrash,
        ],
    ),
    (
        "NETWORK & WIRELESS",
        &[
            ActiveTab::WifiAnalyzer,
            ActiveTab::BluetoothScanner,
            ActiveTab::IpScanner,
            ActiveTab::NetGuard,
            ActiveTab::Connections,
        ],
    ),
    (
        "SYSTEM & CONTROL",
        &[
            ActiveTab::Processes,
            ActiveTab::Automator,
            ActiveTab::SystemDrift,
            ActiveTab::DiskSpace,
            ActiveTab::StartupApps,
            ActiveTab::Services,
            ActiveTab::InstalledApps,
            ActiveTab::Users,
        ],
    ),
    (
        "BENCHMARKS & PRO",
        &[
            ActiveTab::Benchmarks,
            ActiveTab::CustomAlerts,
            ActiveTab::ProHub,
            ActiveTab::HelpGuide,
        ],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitLayout {
    Single,
    TwoCols,
    TwoRows,
    ThreeCols,
    Grid2x2,
}

impl SplitLayout {
    pub fn pane_count(self) -> usize {
        match self {
            SplitLayout::Single => 1,
            SplitLayout::TwoCols | SplitLayout::TwoRows => 2,
            SplitLayout::ThreeCols => 3,
            SplitLayout::Grid2x2 => 4,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceTab {
    pub id: u64,
    pub view: ActiveTab,
}

pub struct HwForgeApp {
    inventory: Arc<SystemInventory>,
    telemetry: Arc<RwLock<TelemetrySnapshot>>,
    flight_recorder: Arc<RwLock<FlightRecorder>>,
    config: Arc<RwLock<AppConfig>>,
    controller: Arc<TelemetryController>,
    server: Option<RemoteHttpServer>,
    tray: Option<SystemTrayHandle>,
    force_quit: bool,

    // Browser-style tabs + Multi-pane Split Screen
    tabs: Vec<WorkspaceTab>,
    next_tab_id: u64,
    split_layout: SplitLayout,
    pane_tab_ids: [u64; 4],
    focused_pane: usize,
    collapsed_sections: HashSet<&'static str>,

    // View states
    palette_state: CommandPaletteState,
    forensics_engine: ForensicsEngine,
    last_forensics_tick: Instant,
    forensics_state: forensics_view::ForensicsUiState,
    net_guard_state: net_guard_view::NetGuardUiState,
    event_crash_state: event_crash_view::EventCrashUiState,
    drift_state: drift_view::DriftUiState,
    automator_state: automator_view::AutomatorUiState,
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
    help_state: help_view::HelpUiState,
    pending_jump_tab: Option<ActiveTab>,

    applied_theme: Option<UiTheme>,
    palette: M3Palette,
    toast_msg: Option<(String, Instant)>,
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

        // Start with ONLY 1 clean tab (never auto-spam extra tabs!)
        let tabs = vec![WorkspaceTab {
            id: 1,
            view: initial_tab,
        }];
        let tray = if screenshot_path.is_none() {
            Some(SystemTrayHandle::start())
        } else {
            None
        };

        let automator_state = automator_view::AutomatorUiState::new(&inventory);
        let now = Instant::now();

        Self {
            inventory,
            telemetry,
            flight_recorder,
            config,
            controller,
            server,
            tray,
            force_quit: false,
            tabs,
            next_tab_id: 2,
            split_layout: SplitLayout::Single,
            pane_tab_ids: [1, 1, 1, 1],
            focused_pane: 0,
            collapsed_sections: HashSet::new(),
            palette_state: CommandPaletteState::default(),
            forensics_engine: ForensicsEngine::default(),
            last_forensics_tick: now - Duration::from_secs(2),
            forensics_state: forensics_view::ForensicsUiState::default(),
            net_guard_state: net_guard_view::NetGuardUiState::default(),
            event_crash_state: event_crash_view::EventCrashUiState::default(),
            drift_state: drift_view::DriftUiState::default(),
            automator_state,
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
            help_state: help_view::HelpUiState::default(),
            pending_jump_tab: None,
            applied_theme: None,
            palette: M3Palette::for_theme(init_theme),
            toast_msg: None,
            screenshot_path,
            screenshot_requested: false,
            started_at: now,
        }
    }

    fn focused_tab_id(&self) -> u64 {
        let p = self.focused_pane.min(self.split_layout.pane_count() - 1);
        self.pane_tab_ids[p]
    }

    fn tab_view(&self, id: u64) -> ActiveTab {
        self.tabs
            .iter()
            .find(|t| t.id == id)
            .or_else(|| self.tabs.first())
            .map(|t| t.view)
            .unwrap_or(ActiveTab::Summary)
    }

    fn active_view(&self) -> ActiveTab {
        self.tab_view(self.focused_tab_id())
    }

    /// Navigate the CURRENT focused tab to a view (NEVER opens a new tab unless user explicitly asks!)
    fn navigate_current_tab(&mut self, view: ActiveTab) {
        let tid = self.focused_tab_id();
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == tid) {
            tab.view = view;
        }
    }

    /// Explicitly create a brand-new tab (called ONLY when user clicks '+', presses Ctrl+T, or middle-clicks sidebar)
    fn create_new_tab(&mut self, view: ActiveTab) -> u64 {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(WorkspaceTab { id, view });
        let p = self.focused_pane.min(self.split_layout.pane_count() - 1);
        self.pane_tab_ids[p] = id;
        id
    }

    fn focus_tab_id(&mut self, id: u64) {
        let p = self.focused_pane.min(self.split_layout.pane_count() - 1);
        self.pane_tab_ids[p] = id;
    }

    fn close_tab_id(&mut self, id: u64) {
        if self.tabs.len() <= 1 {
            return;
        }
        if let Some(idx) = self.tabs.iter().position(|t| t.id == id) {
            self.tabs.remove(idx);
            let fallback = self.tabs[idx.min(self.tabs.len() - 1)].id;
            for slot in &mut self.pane_tab_ids {
                if *slot == id {
                    *slot = fallback;
                }
            }
        }
    }

    fn set_split_layout(&mut self, layout: SplitLayout) {
        self.split_layout = layout;
        let needed = layout.pane_count();
        let default_views = [
            ActiveTab::Summary,
            ActiveTab::Visualizer,
            ActiveTab::Processes,
            ActiveTab::WifiAnalyzer,
        ];
        // Ensure each visible split pane points to a valid (and preferably distinct) tab
        for pane_i in 0..needed {
            let cur_id = self.pane_tab_ids[pane_i];
            let valid = self.tabs.iter().any(|t| t.id == cur_id);
            let duplicate = (0..pane_i).any(|prev| self.pane_tab_ids[prev] == cur_id);
            if !valid || duplicate {
                // First try an already-open tab not shown in earlier panes
                if let Some(existing) = self
                    .tabs
                    .iter()
                    .find(|t| !(0..pane_i).any(|prev| self.pane_tab_ids[prev] == t.id))
                {
                    self.pane_tab_ids[pane_i] = existing.id;
                } else {
                    // Spawn a companion tab for the newly split pane
                    let v = default_views
                        .iter()
                        .copied()
                        .find(|&dv| !self.tabs.iter().any(|t| t.view == dv))
                        .unwrap_or(ActiveTab::Sensors);
                    let id = self.next_tab_id;
                    self.next_tab_id += 1;
                    self.tabs.push(WorkspaceTab { id, view: v });
                    self.pane_tab_ids[pane_i] = id;
                }
            }
        }
        if self.focused_pane >= needed {
            self.focused_pane = needed - 1;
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

    fn render_view_into(
        &mut self,
        ui: &mut egui::Ui,
        view: ActiveTab,
        snap: &TelemetrySnapshot,
        temp_unit: TemperatureUnit,
        p: M3Palette,
    ) {
        match view {
            ActiveTab::Summary => summary::render_summary(ui, &self.inventory, snap, temp_unit, p),
            ActiveTab::Visualizer => visualizer_view::render_visualizer(
                ui,
                &self.inventory,
                snap,
                &self.flight_recorder,
                &self.wifi_state.engine,
                &self.bluetooth_state.engine,
                &self.bench_procs_state.bench,
                temp_unit,
                p,
                &mut self.visualizer_state,
            ),
            ActiveTab::Forensics => {
                let ev_snap = self.event_crash_state.engine.state.read().unwrap().clone();
                let wifi_snap = self.wifi_state.engine.state.read().unwrap().clone();
                let latest_bench = self.bench_procs_state.bench.saved_runs.first();
                forensics_view::render_forensics(
                    ui,
                    &self.inventory,
                    snap,
                    &mut self.forensics_engine,
                    &ev_snap,
                    &wifi_snap,
                    latest_bench,
                    temp_unit,
                    p,
                    &mut self.forensics_state,
                );
            }
            ActiveTab::Sensors => sensors_view::render_sensors(
                ui,
                snap,
                &self.config,
                &self.controller,
                &mut self.sensors_state,
            ),
            ActiveTab::PowerFreq => power_freq::render_power_freq(
                ui,
                &self.inventory,
                snap,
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
            ActiveTab::EventsCrash => {
                event_crash_view::render_event_crash(ui, p, &mut self.event_crash_state);
            }
            ActiveTab::Processes => processes_view::render_processes(
                ui,
                snap,
                &self.config,
                p,
                &mut self.procs_state,
            ),
            ActiveTab::NetGuard => {
                net_guard_view::render_net_guard(ui, snap, p, &mut self.net_guard_state);
            }
            ActiveTab::Connections => tmog_views::render_connections(ui, snap, &mut self.tmog_state),
            ActiveTab::IpScanner => {
                ipscan_view::render_ip_scanner(ui, &self.config, p, &mut self.ipscan_state)
            }
            ActiveTab::WifiAnalyzer => wifi_view::render_wifi_analyzer(ui, p, &mut self.wifi_state),
            ActiveTab::BluetoothScanner => {
                bluetooth_view::render_bluetooth_scanner(ui, p, &mut self.bluetooth_state)
            }
            ActiveTab::Automator => automator_view::render_automator(
                ui,
                &self.inventory,
                snap,
                p,
                &mut self.automator_state,
            ),
            ActiveTab::SystemDrift => {
                let latest_bench = self.bench_procs_state.bench.saved_runs.first();
                drift_view::render_drift(
                    ui,
                    &self.inventory,
                    latest_bench,
                    p,
                    &mut self.drift_state,
                );
            }
            ActiveTab::StartupApps => tmog_views::render_startup_apps(ui, &mut self.tmog_state),
            ActiveTab::Services => tmog_views::render_services(ui, &mut self.tmog_state),
            ActiveTab::InstalledApps => tmog_views::render_installed_apps(ui, &mut self.tmog_state),
            ActiveTab::DiskSpace => windirstat_view::render_windirstat(
                ui,
                &self.inventory,
                p,
                &mut self.windirstat_state,
            ),
            ActiveTab::Users => tmog_views::render_users(ui, &mut self.tmog_state),
            ActiveTab::SystemTree => tree::render_tree(ui, &self.inventory, &mut self.tree_state),
            ActiveTab::Benchmarks => bench_procs::render_bench_procs(
                ui,
                &self.inventory,
                snap,
                temp_unit,
                p,
                &mut self.bench_procs_state,
            ),
            ActiveTab::CustomAlerts => custom_alerts::render_custom_alerts(
                ui,
                snap,
                &self.config,
                &mut self.custom_alerts_state,
            ),
            ActiveTab::ProHub => pro_hub::render_pro_hub(
                ui,
                &self.inventory,
                snap,
                &self.telemetry,
                &self.config,
                &mut self.server,
                &mut self.pro_hub_state,
            ),
            ActiveTab::HelpGuide => {
                if let Some(target) = help_view::render_help_guide(ui, p, &mut self.help_state) {
                    self.pending_jump_tab = Some(target);
                }
            }
        }
    }

    fn render_pane_frame(
        &mut self,
        ui: &mut egui::Ui,
        pane_idx: usize,
        snap: &TelemetrySnapshot,
        temp_unit: TemperatureUnit,
        p: M3Palette,
    ) {
        let is_split = self.split_layout != SplitLayout::Single;
        let is_focused = self.focused_pane == pane_idx;
        let tab_id = self.pane_tab_ids[pane_idx];
        let view = self.tab_view(tab_id);

        if !is_split {
            ui.push_id(("pane", pane_idx), |ui| {
                self.render_view_into(ui, view, snap, temp_unit, p);
            });
            return;
        }

        let border_col = if is_focused { p.primary } else { p.outline_variant };
        let frame_resp = egui::Frame::new()
            .fill(p.surface)
            .stroke(Stroke::new(if is_focused { 1.5_f32 } else { 1.0_f32 }, border_col))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(8))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), ui.available_height()));

                // Compact pane header bar with quick view/tab selector & focus indicator
                let mut switch_view: Option<ActiveTab> = None;
                let mut switch_tab: Option<u64> = None;
                ui.horizontal(|ui| {
                    let dot_col = if is_focused { p.success } else { p.on_surface_variant };
                    ui.label(RichText::new("●").size(9.0).color(dot_col));
                    ui.label(
                        RichText::new(format!("Pane {} — {} {}", pane_idx + 1, view.icon(), view.title()))
                            .size(11.0)
                            .strong()
                            .color(if is_focused { p.on_surface } else { p.on_surface_variant }),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Quick view switcher for this pane
                        egui::ComboBox::from_id_salt(("pane_view_cb", pane_idx))
                            .selected_text(view.title())
                            .width(125.0)
                            .show_ui(ui, |ui| {
                                for &(cat, items) in NAV_CATEGORIES {
                                    ui.label(RichText::new(cat).size(9.5).strong().color(p.on_surface_variant));
                                    for &it in items {
                                        if ui.selectable_label(view == it, format!("{} {}", it.icon(), it.title())).clicked() {
                                            switch_view = Some(it);
                                        }
                                    }
                                }
                            });
                        if self.tabs.len() > 1 {
                            egui::ComboBox::from_id_salt(("pane_tab_cb", pane_idx))
                                .selected_text(format!("Tab #{tab_id}"))
                                .width(72.0)
                                .show_ui(ui, |ui| {
                                    for t in &self.tabs {
                                        if ui
                                            .selectable_label(t.id == tab_id, format!("#{} {}", t.id, t.view.title()))
                                            .clicked()
                                        {
                                            switch_tab = Some(t.id);
                                        }
                                    }
                                });
                        }
                    });
                });
                ui.separator();

                if let Some(tid) = switch_tab {
                    self.pane_tab_ids[pane_idx] = tid;
                    self.focused_pane = pane_idx;
                }
                if let Some(v) = switch_view {
                    self.focused_pane = pane_idx;
                    self.navigate_current_tab(v);
                }

                let live_view = self.tab_view(self.pane_tab_ids[pane_idx]);
                ui.push_id(("pane_body", pane_idx), |ui| {
                    self.render_view_into(ui, live_view, snap, temp_unit, p);
                });
            })
            .response;

        if frame_resp.interact(Sense::click()).clicked()
            || ui.rect_contains_pointer(frame_resp.rect) && ui.input(|i| i.pointer.any_pressed())
        {
            self.focused_pane = pane_idx;
        }
    }
}

impl eframe::App for HwForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.apply_theme_if_needed(ctx);
        ctx.request_repaint_after(Duration::from_millis(250));

        // Capture HWND once for instant Win32 system tray hide/restore
        if let Some(ref tray) = self.tray {
            tray.capture_main_window();
            for cmd in tray.poll_commands() {
                match cmd {
                    TrayCommand::Show => {
                        tray.restore_main_window();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                    }
                    TrayCommand::ToggleOsd => {
                        let mut c = self.config.write().unwrap();
                        c.osd_visible = !c.osd_visible;
                        let _ = c.save();
                    }
                    TrayCommand::TogglePause => {
                        let cur = self.controller.paused.load(Ordering::Relaxed);
                        self.controller.paused.store(!cur, Ordering::Relaxed);
                    }
                    TrayCommand::Quit => {
                        self.force_quit = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }

        // Intercept window 'X' button -> Close to System Tray (when enabled & not Force Quit / Screenshot)
        if ctx.input(|i| i.viewport().close_requested())
            && !self.force_quit
            && self.screenshot_path.is_none()
            && self.config.read().unwrap().close_to_tray
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if let Some(ref tray) = self.tray {
                tray.hide_main_window();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            return;
        }

        // Keyboard shortcuts: F1 (Help), Ctrl+K (palette), Ctrl+B (sidebar), Ctrl+T (new tab), Ctrl+W (close tab), Ctrl+Tab (next tab)
        let (open_help_key, open_palette_key, toggle_sb, new_tab_key, close_tab_key, next_tab_key) =
            ctx.input(|i| {
                let ctrl = i.modifiers.ctrl || i.modifiers.command;
                (
                    i.key_pressed(egui::Key::F1),
                    ctrl && i.key_pressed(egui::Key::K),
                    ctrl && i.key_pressed(egui::Key::B),
                    ctrl && i.key_pressed(egui::Key::T),
                    ctrl && i.key_pressed(egui::Key::W),
                    ctrl && i.key_pressed(egui::Key::Tab),
                )
            });
        if open_help_key {
            self.navigate_current_tab(ActiveTab::HelpGuide);
        }
        if open_palette_key {
            if self.palette_state.open {
                self.palette_state.open = false;
            } else {
                self.palette_state.open_palette();
            }
        }
        if toggle_sb && !self.palette_state.open {
            let mut c = self.config.write().unwrap();
            c.sidebar_collapsed = !c.sidebar_collapsed;
            let _ = c.save();
        }
        if new_tab_key && !self.palette_state.open {
            let cur_v = self.active_view();
            self.create_new_tab(cur_v);
        }
        if close_tab_key && !self.palette_state.open {
            let tid = self.focused_tab_id();
            self.close_tab_id(tid);
        }
        if next_tab_key && !self.palette_state.open && self.tabs.len() > 1 {
            let cur_tid = self.focused_tab_id();
            if let Some(idx) = self.tabs.iter().position(|t| t.id == cur_tid) {
                let next_id = self.tabs[(idx + 1) % self.tabs.len()].id;
                self.focus_tab_id(next_id);
            }
        }

        let snap = self.telemetry.read().unwrap().clone();

        // Continuous Forensics & Process Lasso Automator background ticks
        if self.last_forensics_tick.elapsed() >= Duration::from_millis(950) {
            self.last_forensics_tick = Instant::now();
            self.forensics_engine.analyze_tick(&self.inventory, &snap);
        }
        self.automator_state.engine.tick_enforce(&snap);

        let (temp_unit, cur_theme, sidebar_collapsed, close_to_tray) = {
            let c = self.config.read().unwrap();
            (c.temp_unit, c.theme, c.sidebar_collapsed, c.close_to_tray)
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
                    let sb_icon = if sidebar_collapsed { "»" } else { "«" };
                    if ui
                        .add_sized([28.0, 26.0], egui::Button::new(RichText::new(sb_icon).size(13.0).strong()))
                        .eli5("top_sidebar")
                        .clicked()
                    {
                        let mut c = self.config.write().unwrap();
                        c.sidebar_collapsed = !c.sidebar_collapsed;
                        let _ = c.save();
                    }

                    ui.label(RichText::new("⚡ HWForge Pro").size(15.5).strong().color(p.on_surface));
                    m3_chip(ui, "v2.1 • shadcn/ui", p.surface_container_high, p.on_surface_variant);

                    ui.add_space(6.0);
                    let search_btn = egui::Button::new(
                        RichText::new("🔍 Search sensors, apps, views...   Ctrl+K")
                            .size(11.5)
                            .color(p.on_surface_variant),
                    )
                    .fill(p.surface_container_low);
                    if ui.add(search_btn).eli5("top_palette").clicked() {
                        self.palette_state.open_palette();
                    }

                    if let Some((ref msg, until)) = self.toast_msg {
                        if Instant::now() < until {
                            ui.add_space(4.0);
                            m3_chip(ui, msg, p.secondary_container, p.success);
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("Quit").color(p.error))
                            .eli5("top_quit")
                            .clicked()
                        {
                            self.force_quit = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }

                        if ui
                            .button(RichText::new("? Help").strong().color(p.tertiary))
                            .eli5_inline(
                                "Comprehensive ELI5 Help Center (F1)",
                                "Opens HWForge Pro's built-in plain-English encyclopedia explaining every setting, metric, healthy threshold, and keyboard shortcut.",
                                "No jargon — learn what every control measures, why it matters, and whether it is safe to change.",
                                "100% offline with 1-click jump links to every screen. Press F1 anytime.",
                            )
                            .clicked()
                        {
                            self.navigate_current_tab(ActiveTab::HelpGuide);
                        }

                        let mut ctt = close_to_tray;
                        if ui.toggle_value(&mut ctt, "Tray").eli5("top_tray").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.close_to_tray = ctt;
                            let _ = c.save();
                        }

                        let mut chosen = cur_theme;
                        egui::ComboBox::from_id_salt("phosphor_theme_cb")
                            .selected_text(chosen.label())
                            .width(132.0)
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
                            })
                            .response
                            .eli5("top_theme");
                        if chosen != cur_theme {
                            let mut c = self.config.write().unwrap();
                            c.theme = chosen;
                            let _ = c.save();
                        }

                        if ui.button(temp_unit.symbol()).eli5("top_temp_unit").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.temp_unit = match c.temp_unit {
                                TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
                                TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
                            };
                            let _ = c.save();
                        }

                        if ui.button("Dossier").eli5("top_dossier").clicked() {
                            let ev_snap = self.event_crash_state.engine.state.read().unwrap().clone();
                            let wifi_snap = self.wifi_state.engine.state.read().unwrap().clone();
                            let latest_bench = self.bench_procs_state.bench.saved_runs.first();
                            let md = generate_diagnostic_markdown(
                                &self.inventory,
                                &snap,
                                &self.forensics_engine,
                                &ev_snap,
                                &wifi_snap,
                                latest_bench,
                                temp_unit,
                            );
                            match export_diagnostic_html(&md, &self.inventory.computer_name) {
                                Ok(path) => {
                                    let _ = std::process::Command::new("cmd")
                                        .args(["/C", "start", "", &path.display().to_string()])
                                        .spawn();
                                    self.toast_msg = Some((
                                        "HTML Dossier saved to Desktop".into(),
                                        Instant::now() + Duration::from_secs(3),
                                    ));
                                }
                                Err(e) => {
                                    self.toast_msg = Some((
                                        format!("Dossier error: {e}"),
                                        Instant::now() + Duration::from_secs(3),
                                    ));
                                }
                            }
                        }

                        if ui.button("Specs").eli5("top_specs").clicked() {
                            let sheet = format_spec_sheet(&self.inventory, &snap, temp_unit);
                            ctx.copy_text(sheet);
                            self.toast_msg = Some((
                                "Copied Spec Sheet".into(),
                                Instant::now() + Duration::from_secs(2),
                            ));
                        }

                        let mut osd_on = self.config.read().unwrap().osd_visible;
                        if ui.toggle_value(&mut osd_on, "OSD").eli5("top_osd").clicked() {
                            let mut c = self.config.write().unwrap();
                            c.osd_visible = osd_on;
                            let _ = c.save();
                        }

                        if ui.button("Reset").eli5("top_reset").clicked() {
                            self.controller.reset_requested.store(true, Ordering::Release);
                        }

                        let paused = self.controller.paused.load(Ordering::Relaxed);
                        if ui
                            .button(if paused { "Resume" } else { "Pause" })
                            .eli5("top_pause")
                            .clicked()
                        {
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
                    ui.label(RichText::new(format!("Poll {:.1} ms", snap.poll_duration_ms)).size(11.0).monospace().color(p.on_surface_variant))
                        .eli5("sensor_poll_rate");
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(RichText::new(format!("Flight {fr_frames}f")).size(11.0).monospace().color(p.on_surface_variant))
                        .eli5("flight_recorder");
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(
                        RichText::new(if snap.shared_mem.active { "SHM v2 Active" } else { "SHM Off" })
                            .size(11.0)
                            .color(if snap.shared_mem.active { p.success } else { p.on_surface_variant }),
                    )
                    .eli5("pro_shm");
                    ui.label(RichText::new("•").color(p.outline_variant));
                    ui.label(
                        RichText::new(if snap.rtss.active { format!("RTSS ({})", snap.rtss.items_pushed) } else { "RTSS Idle".into() })
                            .size(11.0)
                            .color(if snap.rtss.active { p.success } else { p.on_surface_variant }),
                    )
                    .eli5("pro_rtss");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "{} tab(s)  •  F1 help  •  Ctrl+K search  •  Ctrl+B sidebar",
                                self.tabs.len()
                            ))
                            .size(10.5)
                            .color(p.on_surface_variant),
                        );
                    });
                });
            });

        // ─── shadcn/ui Minimisable Categorised Sidebar ────────────────────────
        let nav_width = if sidebar_collapsed { 52.0 } else { 214.0 };
        let nav_frame = egui::Frame::new()
            .fill(p.surface_container_low)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(if sidebar_collapsed { 8 } else { 10 }, 10));

        let current_view = self.active_view();
        egui::SidePanel::left("nav_rail")
            .frame(nav_frame)
            .resizable(false)
            .exact_width(nav_width)
            .show(ctx, |ui| {
                let mut nav_target: Option<ActiveTab> = None;
                let mut new_tab_target: Option<ActiveTab> = None;

                egui::ScrollArea::vertical()
                    .id_salt("sidebar_scroll")
                    .show(ui, |ui| {
                        for (cat_idx, &(cat_name, items)) in NAV_CATEGORIES.iter().enumerate() {
                            if cat_idx > 0 {
                                if sidebar_collapsed {
                                    ui.add_space(4.0);
                                    let (sep_rect, _) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 1.0),
                                        Sense::hover(),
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
                                        ActiveTab::Forensics if !self.forensics_engine.events.is_empty() => {
                                            Some(self.forensics_engine.events.len().to_string())
                                        }
                                        ActiveTab::NetGuard => {
                                            let wan_n = self
                                                .net_guard_state
                                                .engine
                                                .connections
                                                .iter()
                                                .filter(|c| c.scope == "Public WAN")
                                                .count();
                                            if wan_n > 0 {
                                                Some(wan_n.to_string())
                                            } else {
                                                None
                                            }
                                        }
                                        ActiveTab::Automator if !self.automator_state.engine.rules.is_empty() => {
                                            Some(self.automator_state.engine.rules.len().to_string())
                                        }
                                        ActiveTab::Benchmarks if !self.bench_procs_state.bench.saved_runs.is_empty() => {
                                            Some(self.bench_procs_state.bench.saved_runs.len().to_string())
                                        }
                                        _ => None,
                                    };
                                    let mid_click = ui.input(|i| i.pointer.button_clicked(egui::PointerButton::Middle));
                                    let (what, why, impact) = tab_eli5(tab);
                                    let nav_resp = shadcn_nav_item(
                                        ui,
                                        p,
                                        current_view == tab,
                                        sidebar_collapsed,
                                        tab.icon(),
                                        tab.title(),
                                        badge_str.as_deref(),
                                    )
                                    .eli5_inline(
                                        &format!("{} {}", tab.icon(), tab.title()),
                                        what,
                                        why,
                                        impact,
                                    );
                                    if nav_resp.clicked() {
                                        if mid_click {
                                            new_tab_target = Some(tab);
                                        } else {
                                            nav_target = Some(tab);
                                        }
                                    }
                                    ui.add_space(2.0);
                                }
                            }
                        }
                    });

                // Sidebar click navigates the CURRENT focused tab (browser-style!)
                if let Some(view) = nav_target {
                    self.navigate_current_tab(view);
                }
                if let Some(view) = new_tab_target {
                    self.create_new_tab(view);
                }
            });

        // ─── Browser-Style Tab Bar + Split Screen Controls ────────────────────
        let tab_bar_frame = egui::Frame::new()
            .fill(p.surface_container_low)
            .stroke(Stroke::new(1.0_f32, p.outline_variant))
            .inner_margin(Margin::symmetric(10, 5));

        egui::TopBottomPanel::top("workspace_tab_bar")
            .frame(tab_bar_frame)
            .show(ctx, |ui| {
                let mut focus_tid: Option<u64> = None;
                let mut close_tid: Option<u64> = None;
                let mut close_others_tid: Option<u64> = None;
                let mut new_tab_view: Option<ActiveTab> = None;
                let mut req_split: Option<SplitLayout> = None;

                let focused_tid = self.focused_tab_id();
                let tab_count = self.tabs.len();

                ui.horizontal(|ui| {
                    // Left: Scrollable Browser-Style Tabs (entire tab rect is 100% clickable!)
                    let right_controls_w = 240.0;
                    let tabs_max_w = (ui.available_width() - right_controls_w).max(200.0);

                    ui.allocate_ui_with_layout(
                        Vec2::new(tabs_max_w, 28.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            egui::ScrollArea::horizontal()
                                .id_salt("workspace_tabs_scroll")
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        for tab in &self.tabs {
                                            let is_focused = tab.id == focused_tid;
                                            let shown_in_split = self.split_layout != SplitLayout::Single
                                                && (0..self.split_layout.pane_count())
                                                    .any(|pi| self.pane_tab_ids[pi] == tab.id);

                                            let label_str = format!("{} {}", tab.view.icon(), tab.view.title());
                                            let galley = ui.painter().layout_no_wrap(
                                                label_str.clone(),
                                                egui::FontId::proportional(11.5),
                                                p.on_surface,
                                            );
                                            let close_w = if tab_count > 1 { 18.0 } else { 0.0 };
                                            let tab_w = (galley.size().x + 22.0 + close_w).clamp(72.0, 200.0);
                                            let (rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(tab_w, 26.0),
                                                Sense::click(),
                                            );

                                            let close_rect = egui::Rect::from_min_max(
                                                egui::pos2(rect.right() - 20.0, rect.top() + 3.0),
                                                egui::pos2(rect.right() - 3.0, rect.bottom() - 3.0),
                                            );
                                            let pointer_on_close = tab_count > 1
                                                && resp
                                                    .hover_pos()
                                                    .map(|pos| close_rect.contains(pos))
                                                    .unwrap_or(false);

                                            let bg = if is_focused {
                                                p.surface
                                            } else if shown_in_split {
                                                p.surface_container_high
                                            } else if resp.hovered() {
                                                p.surface_container_high.gamma_multiply(0.7)
                                            } else {
                                                Color32::TRANSPARENT
                                            };
                                            let painter = ui.painter();
                                            if bg != Color32::TRANSPARENT {
                                                painter.rect_filled(rect, CornerRadius::same(6), bg);
                                            }
                                            if is_focused || shown_in_split {
                                                painter.rect_stroke(
                                                    rect,
                                                    CornerRadius::same(6),
                                                    Stroke::new(1.0_f32, p.outline_variant),
                                                    egui::StrokeKind::Inside,
                                                );
                                            }
                                            if is_focused {
                                                painter.line_segment(
                                                    [
                                                        egui::pos2(rect.left() + 6.0, rect.top() + 1.0),
                                                        egui::pos2(rect.right() - 6.0, rect.top() + 1.0),
                                                    ],
                                                    Stroke::new(2.0_f32, p.primary),
                                                );
                                            }

                                            painter.text(
                                                egui::pos2(rect.left() + 9.0, rect.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                &label_str,
                                                egui::FontId::proportional(11.5),
                                                if is_focused { p.on_surface } else { p.on_surface_variant },
                                            );

                                            if tab_count > 1 {
                                                if pointer_on_close {
                                                    painter.rect_filled(
                                                        close_rect,
                                                        CornerRadius::same(4),
                                                        p.surface_container_highest,
                                                    );
                                                }
                                                painter.text(
                                                    close_rect.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "×",
                                                    egui::FontId::proportional(12.5),
                                                    if pointer_on_close { p.error } else { p.on_surface_variant },
                                                );
                                            }

                                            // Entire tab click switches reliably; clicking '×' or middle-click closes!
                                            if resp.clicked() {
                                                if pointer_on_close {
                                                    close_tid = Some(tab.id);
                                                } else {
                                                    focus_tid = Some(tab.id);
                                                }
                                            }
                                            if resp.middle_clicked() && tab_count > 1 {
                                                close_tid = Some(tab.id);
                                            }

                                            resp.context_menu(|ui| {
                                                if ui.button("Open in Split View (2 Cols)").clicked() {
                                                    focus_tid = Some(tab.id);
                                                    req_split = Some(SplitLayout::TwoCols);
                                                    ui.close_menu();
                                                }
                                                if tab_count > 1 && ui.button("Close Tab").clicked() {
                                                    close_tid = Some(tab.id);
                                                    ui.close_menu();
                                                }
                                                if tab_count > 1 && ui.button("Close Other Tabs").clicked() {
                                                    close_others_tid = Some(tab.id);
                                                    ui.close_menu();
                                                }
                                            });
                                        }

                                        // Explicit "+" New Tab button (only way a new tab is opened!)
                                        let plus_resp = ui
                                            .add_sized(
                                                [26.0, 24.0],
                                                egui::Button::new(
                                                    RichText::new("+").size(13.5).strong().color(p.on_surface),
                                                ),
                                            )
                                            .eli5("workspace_tabs");
                                        if plus_resp.clicked() {
                                            new_tab_view = Some(ActiveTab::Summary);
                                        }
                                    });
                                });
                        },
                    );

                    // Right: Multi-Pane Split Screen Selector (1 / 2 Col / 2 Row / 3 / 2x2 Grid)
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for (layout, lbl, tip) in [
                            (SplitLayout::Grid2x2, "2x2", "Split screen into 4 panes (2x2 Grid) to watch 4 tools simultaneously."),
                            (SplitLayout::ThreeCols, "3", "Split screen into 3 side-by-side vertical columns."),
                            (SplitLayout::TwoRows, "2 Row", "Split screen into a top pane and a bottom pane."),
                            (SplitLayout::TwoCols, "2 Col", "Split screen into left and right side-by-side panes."),
                            (SplitLayout::Single, "1", "Return to a single full-width pane."),
                        ] {
                            let active = self.split_layout == layout;
                            let btn = egui::Button::new(
                                RichText::new(lbl)
                                    .size(10.5)
                                    .strong()
                                    .color(if active { p.on_primary } else { p.on_surface_variant }),
                            )
                            .fill(if active { p.primary } else { p.surface_container_high });
                            if ui
                                .add(btn)
                                .eli5_inline(
                                    &format!("Split Screen Layout: {lbl}"),
                                    tip,
                                    "Compare two or more tools at the same time — like running Benchmarks on the left while watching live temperatures on the right!",
                                    "Click any pane to focus it; use each pane's dropdown to pick which view appears there.",
                                )
                                .clicked()
                            {
                                req_split = Some(layout);
                            }
                        }
                        ui.label(RichText::new("Split:").size(10.5).color(p.on_surface_variant));
                    });
                });

                if let Some(tid) = focus_tid {
                    self.focus_tab_id(tid);
                }
                if let Some(v) = new_tab_view {
                    self.create_new_tab(v);
                }
                if let Some(tid) = close_tid {
                    self.close_tab_id(tid);
                }
                if let Some(keep_tid) = close_others_tid {
                    self.tabs.retain(|t| t.id == keep_tid);
                    self.pane_tab_ids = [keep_tid; 4];
                    self.split_layout = SplitLayout::Single;
                    self.focused_pane = 0;
                }
                if let Some(layout) = req_split {
                    self.set_split_layout(layout);
                }
            });

        // ─── Main Adaptive Content Surface (Single or Multi-Pane Split Screen!) ──
        let main_frame = egui::Frame::new()
            .fill(p.surface)
            .inner_margin(Margin::same(if self.split_layout == SplitLayout::Single { 14 } else { 8 }));

        egui::CentralPanel::default()
            .frame(main_frame)
            .show(ctx, |ui| match self.split_layout {
                SplitLayout::Single => {
                    self.render_pane_frame(ui, 0, &snap, temp_unit, p);
                }
                SplitLayout::TwoCols => {
                    ui.columns(2, |cols| {
                        self.render_pane_frame(&mut cols[0], 0, &snap, temp_unit, p);
                        self.render_pane_frame(&mut cols[1], 1, &snap, temp_unit, p);
                    });
                }
                SplitLayout::ThreeCols => {
                    ui.columns(3, |cols| {
                        self.render_pane_frame(&mut cols[0], 0, &snap, temp_unit, p);
                        self.render_pane_frame(&mut cols[1], 1, &snap, temp_unit, p);
                        self.render_pane_frame(&mut cols[2], 2, &snap, temp_unit, p);
                    });
                }
                SplitLayout::TwoRows => {
                    let half_h = ((ui.available_height() - 8.0) * 0.5).max(160.0);
                    ui.allocate_ui(Vec2::new(ui.available_width(), half_h), |ui| {
                        self.render_pane_frame(ui, 0, &snap, temp_unit, p);
                    });
                    ui.add_space(6.0);
                    ui.allocate_ui(Vec2::new(ui.available_width(), half_h), |ui| {
                        self.render_pane_frame(ui, 1, &snap, temp_unit, p);
                    });
                }
                SplitLayout::Grid2x2 => {
                    let half_h = ((ui.available_height() - 8.0) * 0.5).max(160.0);
                    ui.allocate_ui(Vec2::new(ui.available_width(), half_h), |ui| {
                        ui.columns(2, |cols| {
                            self.render_pane_frame(&mut cols[0], 0, &snap, temp_unit, p);
                            self.render_pane_frame(&mut cols[1], 1, &snap, temp_unit, p);
                        });
                    });
                    ui.add_space(6.0);
                    ui.allocate_ui(Vec2::new(ui.available_width(), half_h), |ui| {
                        ui.columns(2, |cols| {
                            self.render_pane_frame(&mut cols[0], 2, &snap, temp_unit, p);
                            self.render_pane_frame(&mut cols[1], 3, &snap, temp_unit, p);
                        });
                    });
                }
            });

        if let Some(target) = self.pending_jump_tab.take() {
            self.navigate_current_tab(target);
        }

        // Unlimited Always-On-Top Floating OSD HUD
        osd::render_osd_viewport(ctx, &snap, &self.config);

        // Global Command Palette & Instant Search (Ctrl+K)
        if let Some(action) = render_command_palette(
            ctx,
            p,
            &snap,
            &self.wifi_state.engine,
            &self.bluetooth_state.engine,
            temp_unit,
            &mut self.palette_state,
        ) {
            match action {
                PaletteAction::Navigate(view, new_tab) => {
                    if new_tab {
                        self.create_new_tab(view);
                    } else {
                        self.navigate_current_tab(view);
                    }
                }
                PaletteAction::SetSplit(layout) => self.set_split_layout(layout),
                PaletteAction::ToggleSidebar => {
                    let mut c = self.config.write().unwrap();
                    c.sidebar_collapsed = !c.sidebar_collapsed;
                    let _ = c.save();
                }
                PaletteAction::ToggleOsd => {
                    let mut c = self.config.write().unwrap();
                    c.osd_visible = !c.osd_visible;
                    let _ = c.save();
                }
                PaletteAction::TogglePause => {
                    let cur = self.controller.paused.load(Ordering::Relaxed);
                    self.controller.paused.store(!cur, Ordering::Relaxed);
                }
                PaletteAction::ToggleTempUnit => {
                    let mut c = self.config.write().unwrap();
                    c.temp_unit = match c.temp_unit {
                        TemperatureUnit::Celsius => TemperatureUnit::Fahrenheit,
                        TemperatureUnit::Fahrenheit => TemperatureUnit::Celsius,
                    };
                    let _ = c.save();
                }
                PaletteAction::SetTheme(theme) => {
                    let mut c = self.config.write().unwrap();
                    c.theme = theme;
                    let _ = c.save();
                }
                PaletteAction::CopyText(text, label) => {
                    ctx.copy_text(text);
                    self.toast_msg = Some((label, Instant::now() + Duration::from_secs(3)));
                }
                PaletteAction::ExportDossierMarkdown => {
                    let ev_snap = self.event_crash_state.engine.state.read().unwrap().clone();
                    let wifi_snap = self.wifi_state.engine.state.read().unwrap().clone();
                    let latest_bench = self.bench_procs_state.bench.saved_runs.first();
                    let md = generate_diagnostic_markdown(
                        &self.inventory,
                        &snap,
                        &self.forensics_engine,
                        &ev_snap,
                        &wifi_snap,
                        latest_bench,
                        temp_unit,
                    );
                    ctx.copy_text(md);
                    self.toast_msg = Some((
                        "Copied Markdown Diagnostic Dossier".into(),
                        Instant::now() + Duration::from_secs(3),
                    ));
                }
                PaletteAction::ExportDossierHtml => {
                    let ev_snap = self.event_crash_state.engine.state.read().unwrap().clone();
                    let wifi_snap = self.wifi_state.engine.state.read().unwrap().clone();
                    let latest_bench = self.bench_procs_state.bench.saved_runs.first();
                    let md = generate_diagnostic_markdown(
                        &self.inventory,
                        &snap,
                        &self.forensics_engine,
                        &ev_snap,
                        &wifi_snap,
                        latest_bench,
                        temp_unit,
                    );
                    if let Ok(path) = export_diagnostic_html(&md, &self.inventory.computer_name) {
                        let _ = std::process::Command::new("cmd")
                            .args(["/C", "start", "", &path.display().to_string()])
                            .spawn();
                        self.toast_msg = Some((
                            "HTML Dossier saved to Desktop".into(),
                            Instant::now() + Duration::from_secs(3),
                        ));
                    }
                }
                PaletteAction::RunFullBenchmark => {
                    self.navigate_current_tab(ActiveTab::Benchmarks);
                    if !self.bench_procs_state.bench.any_running() {
                        self.bench_procs_state.bench.start_full_suite(
                            &self.inventory,
                            &snap,
                            self.bench_procs_state.selected_drive.clone(),
                            self.bench_procs_state.lan_target_ip.clone(),
                        );
                    }
                }
                PaletteAction::QuitApp => {
                    self.force_quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        // Automated GPU framebuffer screenshot (--screenshot=<path.png>)
        if let Some(ref out_path) = self.screenshot_path.clone() {
            let cur_v = self.active_view();
            let wait_ms = if matches!(
                cur_v,
                ActiveTab::IpScanner
                    | ActiveTab::DiskSpace
                    | ActiveTab::WifiAnalyzer
                    | ActiveTab::BluetoothScanner
                    | ActiveTab::Visualizer
                    | ActiveTab::EventsCrash
                    | ActiveTab::NetGuard
                    | ActiveTab::SystemDrift
            ) {
                5000
            } else {
                2600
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
                self.force_quit = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(ref tray) = self.tray {
            tray.shutdown();
        }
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
        Sense::click(),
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
