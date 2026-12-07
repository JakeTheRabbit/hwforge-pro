use crate::model::{
    DiskFolderEntry, InstalledAppItem, NetConnectionEntry, ServiceItem, StartupItem,
    SystemInventory, TelemetrySnapshot, UserSessionItem,
};
use crate::pro::tmog_sys::{
    collect_installed_apps, collect_net_connections, collect_services, collect_startup_items,
    collect_user_sessions, control_windows_service, scan_disk_folders, toggle_hkcu_startup,
};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use egui::{Color32, RichText, Ui, Vec2};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct TmogViewsState {
    // Connections
    pub conns: Vec<NetConnectionEntry>,
    pub conn_search: String,
    pub conn_state_filter: String,
    // Startup
    pub startups: Vec<StartupItem>,
    pub startup_status: Option<String>,
    // Services
    pub services: Vec<ServiceItem>,
    pub svc_search: String,
    pub svc_running_only: bool,
    pub svc_status: Option<String>,
    // Installed Apps
    pub apps: Vec<InstalledAppItem>,
    pub app_search: String,
    pub app_sort_size: bool,
    // Users
    pub users: Vec<UserSessionItem>,
    // Disk Space Analyzer
    pub disk_root_input: String,
    pub disk_scanning: Arc<AtomicBool>,
    pub disk_cancel: Arc<AtomicBool>,
    pub disk_results: Arc<Mutex<Vec<DiskFolderEntry>>>,
}

impl Default for TmogViewsState {
    fn default() -> Self {
        let home = std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".to_string());
        Self {
            conns: Vec::new(),
            conn_search: String::new(),
            conn_state_filter: "ALL".to_string(),
            startups: Vec::new(),
            startup_status: None,
            services: Vec::new(),
            svc_search: String::new(),
            svc_running_only: false,
            svc_status: None,
            apps: Vec::new(),
            app_search: String::new(),
            app_sort_size: true,
            users: Vec::new(),
            disk_root_input: home,
            disk_scanning: Arc::new(AtomicBool::new(false)),
            disk_cancel: Arc::new(AtomicBool::new(false)),
            disk_results: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

pub fn render_connections(ui: &mut Ui, snap: &TelemetrySnapshot, state: &mut TmogViewsState) {
    if state.conns.is_empty() {
        refresh_connections(snap, state);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("🔄 Refresh Connections").clicked() {
            refresh_connections(snap, state);
        }
        ui.label("Filter:");
        ui.add(egui::TextEdit::singleline(&mut state.conn_search).desired_width(180.0).hint_text("process, IP, port..."));
        ui.separator();
        for st in ["ALL", "ESTABLISHED", "LISTEN", "TIME_WAIT", "BOUND"] {
            ui.selectable_value(&mut state.conn_state_filter, st.to_string(), st);
        }
        ui.label(RichText::new(format!("({} sockets)", state.conns.len())).small().weak());
    });
    ui.separator();

    let q = state.conn_search.trim().to_lowercase();
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("tmog_conns_grid")
            .num_columns(6)
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Proto").small().weak());
                ui.label(RichText::new("Process").small().weak());
                ui.label(RichText::new("PID").small().weak());
                ui.label(RichText::new("Local Endpoint").small().weak());
                ui.label(RichText::new("Remote Endpoint").small().weak());
                ui.label(RichText::new("State").small().weak());
                ui.end_row();

                for c in &state.conns {
                    if state.conn_state_filter != "ALL" && c.state != state.conn_state_filter {
                        continue;
                    }
                    if !q.is_empty()
                        && !c.process_name.to_lowercase().contains(&q)
                        && !c.local_addr.contains(&q)
                        && !c.remote_addr.contains(&q)
                        && !c.local_port.to_string().contains(&q)
                        && !c.remote_port.to_string().contains(&q)
                    {
                        continue;
                    }
                    let st_col = match c.state.as_str() {
                        "ESTABLISHED" => Color32::from_rgb(34, 197, 94),
                        "LISTEN" => Color32::from_rgb(56, 189, 248),
                        "TIME_WAIT" | "CLOSE_WAIT" => Color32::from_rgb(251, 191, 36),
                        _ => Color32::from_rgb(148, 163, 184),
                    };
                    ui.label(RichText::new(&c.protocol).monospace().small().strong());
                    ui.label(RichText::new(&c.process_name).small().strong());
                    ui.label(RichText::new(c.pid.to_string()).monospace().small().weak());
                    ui.label(RichText::new(format!("{}:{}", c.local_addr, c.local_port)).monospace().small());
                    ui.label(RichText::new(if c.remote_port > 0 { format!("{}:{}", c.remote_addr, c.remote_port) } else { "*:*".into() }).monospace().small());
                    ui.label(RichText::new(&c.state).monospace().small().color(st_col));
                    ui.end_row();
                }
            });
    });
}

fn refresh_connections(snap: &TelemetrySnapshot, state: &mut TmogViewsState) {
    let pid_map: HashMap<u32, String> = snap
        .top_processes
        .iter()
        .map(|p| (p.pid, p.name.clone()))
        .collect();
    state.conns = collect_net_connections(&pid_map);
}

pub fn render_startup_apps(ui: &mut Ui, state: &mut TmogViewsState) {
    if state.startups.is_empty() {
        state.startups = collect_startup_items();
    }
    ui.horizontal(|ui| {
        eli5_badge(ui, "startup_services");
        if ui.button("🔄 Refresh Startup Apps").eli5("startup_services").clicked() {
            state.startups = collect_startup_items();
        }
        ui.label(RichText::new(format!("{} startup entries found", state.startups.len())).small().weak());
        if let Some(ref msg) = state.startup_status {
            ui.label(RichText::new(msg).small());
        }
    });
    ui.separator();

    let mut action: Option<(String, String, bool)> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("tmog_startup_grid")
            .num_columns(5)
            .striped(true)
            .spacing([12.0, 5.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Status").small().weak());
                ui.label(RichText::new("Name").small().weak());
                ui.label(RichText::new("Location").small().weak());
                ui.label(RichText::new("Action").small().weak());
                ui.label(RichText::new("Command").small().weak());
                ui.end_row();

                for s in &state.startups {
                    let col = if s.enabled { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(148, 163, 184) };
                    ui.label(RichText::new(if s.enabled { "● Enabled" } else { "○ Disabled" }).small().color(col));
                    ui.label(RichText::new(&s.name).small().strong());
                    ui.label(RichText::new(&s.location).small().weak());
                    if s.can_toggle {
                        let lbl = if s.enabled { "Disable" } else { "Enable" };
                        if ui.small_button(lbl).eli5("startup_services").clicked() {
                            action = Some((s.name.clone(), s.command.clone(), !s.enabled));
                        }
                    } else {
                        ui.label(RichText::new(&s.scope).small().weak());
                    }
                    ui.label(RichText::new(&s.command).monospace().small().weak());
                    ui.end_row();
                }
            });
    });

    if let Some((name, cmd, enable)) = action {
        match toggle_hkcu_startup(&name, &cmd, enable) {
            Ok(()) => {
                state.startup_status = Some(format!("✅ {} '{}'", if enable { "Enabled" } else { "Disabled" }, name));
                state.startups = collect_startup_items();
            }
            Err(e) => state.startup_status = Some(format!("❌ {e}")),
        }
    }
}

pub fn render_services(ui: &mut Ui, state: &mut TmogViewsState) {
    if state.services.is_empty() {
        state.services = collect_services();
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("🔄 Refresh Services").clicked() {
            state.services = collect_services();
        }
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut state.svc_search).desired_width(180.0));
        ui.checkbox(&mut state.svc_running_only, "Running Only");
        ui.label(RichText::new(format!("({} total)", state.services.len())).small().weak());
        if let Some(ref msg) = state.svc_status {
            ui.label(RichText::new(msg).small());
        }
    });
    ui.separator();

    let q = state.svc_search.trim().to_lowercase();
    let mut svc_action: Option<(String, bool)> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("tmog_services_grid")
            .num_columns(5)
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Status").small().weak());
                ui.label(RichText::new("Service Name").small().weak());
                ui.label(RichText::new("Display Name").small().weak());
                ui.label(RichText::new("PID").small().weak());
                ui.label(RichText::new("Control").small().weak());
                ui.end_row();

                for s in &state.services {
                    if state.svc_running_only && s.status != "Running" {
                        continue;
                    }
                    if !q.is_empty()
                        && !s.name.to_lowercase().contains(&q)
                        && !s.display_name.to_lowercase().contains(&q)
                    {
                        continue;
                    }
                    let col = if s.status == "Running" {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        Color32::from_rgb(148, 163, 184)
                    };
                    ui.label(RichText::new(&s.status).small().color(col));
                    ui.label(RichText::new(&s.name).monospace().small().strong());
                    ui.label(RichText::new(&s.display_name).small());
                    ui.label(RichText::new(if s.pid > 0 { s.pid.to_string() } else { "—".into() }).monospace().small().weak());
                    if s.status == "Running" {
                        if ui.small_button("⏹ Stop").clicked() {
                            svc_action = Some((s.name.clone(), false));
                        }
                    } else if ui.small_button("▶ Start").clicked() {
                        svc_action = Some((s.name.clone(), true));
                    }
                    ui.end_row();
                }
            });
    });

    if let Some((name, start)) = svc_action {
        match control_windows_service(&name, start) {
            Ok(()) => {
                state.svc_status = Some(format!("✅ {} service '{name}'", if start { "Started" } else { "Stopped" }));
                state.services = collect_services();
            }
            Err(e) => state.svc_status = Some(format!("❌ {e}")),
        }
    }
}

pub fn render_installed_apps(ui: &mut Ui, state: &mut TmogViewsState) {
    if state.apps.is_empty() {
        state.apps = collect_installed_apps();
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("🔄 Refresh Installed Apps").clicked() {
            state.apps = collect_installed_apps();
        }
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut state.app_search).desired_width(200.0));
        ui.checkbox(&mut state.app_sort_size, "Sort by Largest Size");
        let total_gb: f64 = state.apps.iter().map(|a| a.size_mb).sum::<f64>() / 1024.0;
        ui.label(RichText::new(format!("{} apps • {:.1} GB reported", state.apps.len(), total_gb)).small().weak());
    });
    ui.separator();

    let q = state.app_search.trim().to_lowercase();
    let mut rows: Vec<&InstalledAppItem> = state
        .apps
        .iter()
        .filter(|a| {
            q.is_empty()
                || a.name.to_lowercase().contains(&q)
                || a.publisher.to_lowercase().contains(&q)
        })
        .collect();
    if state.app_sort_size {
        rows.sort_by(|a, b| b.size_mb.partial_cmp(&a.size_mb).unwrap_or(std::cmp::Ordering::Equal));
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("tmog_apps_grid")
            .num_columns(5)
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Application").small().weak());
                ui.label(RichText::new("Publisher").small().weak());
                ui.label(RichText::new("Version").small().weak());
                ui.label(RichText::new("Size").small().weak());
                ui.label(RichText::new("Installed").small().weak());
                ui.end_row();
                for a in rows {
                    ui.label(RichText::new(&a.name).small().strong()).on_hover_text(&a.install_location);
                    ui.label(RichText::new(&a.publisher).small().weak());
                    ui.label(RichText::new(&a.version).monospace().small().weak());
                    ui.label(RichText::new(if a.size_mb > 0.1 { format!("{:.1} MB", a.size_mb) } else { "—".into() }).monospace().small());
                    ui.label(RichText::new(&a.install_date).monospace().small().weak());
                    ui.end_row();
                }
            });
    });
}

#[allow(dead_code)]
pub fn render_disk_space(ui: &mut Ui, inv: &SystemInventory, state: &mut TmogViewsState) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.label(RichText::new("LOGICAL VOLUMES").size(11.0).strong().color(Color32::from_rgb(56, 189, 248)));
        ui.add_space(4.0);
        for v in &inv.volumes {
            let tot = v.total_bytes as f64 / 1073741824.0;
            let used = (v.total_bytes.saturating_sub(v.free_bytes)) as f64 / 1073741824.0;
            let free = v.free_bytes as f64 / 1073741824.0;
            let pct = if tot > 0.0 { used / tot } else { 0.0 };

            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} {} ({})", v.mount_point, v.label, v.filesystem)).strong());
                ui.label(RichText::new(format!("{used:.1} / {tot:.1} GB used • {free:.1} GB free")).monospace().small());
                if ui.small_button("Scan This Drive").clicked() {
                    state.disk_root_input = v.mount_point.clone();
                    start_disk_scan(state);
                }
            });
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width().min(680.0), 10.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(rect, 4.0, Color32::from_rgb(30, 41, 59));
            let fill = egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + rect.width() * pct as f32, rect.bottom()));
            p.rect_filled(fill, 4.0, if pct > 0.9 { Color32::from_rgb(239, 68, 68) } else { Color32::from_rgb(56, 189, 248) });
            ui.add_space(6.0);
        }

        ui.separator();
        ui.label(RichText::new("FOLDER SPACE ANALYZER").size(11.0).strong().color(Color32::from_rgb(56, 189, 248)));
        let scanning = state.disk_scanning.load(Ordering::Relaxed);
        ui.horizontal(|ui| {
            ui.label("Folder:");
            ui.add(egui::TextEdit::singleline(&mut state.disk_root_input).desired_width(300.0));
            if scanning {
                ui.spinner();
                if ui.button("⏹ Cancel Scan").clicked() {
                    state.disk_cancel.store(true, Ordering::Relaxed);
                }
            } else if ui.button("🔍 Analyze Space").clicked() {
                start_disk_scan(state);
            }
        });
        ui.add_space(6.0);

        let entries = state.disk_results.lock().unwrap().clone();
        if !entries.is_empty() {
            let max_sz = entries.first().map(|e| e.size_bytes).unwrap_or(1).max(1) as f64;
            let total_scanned: u64 = entries.iter().map(|e| e.size_bytes).sum();
            ui.label(RichText::new(format!("Scanned total: {:.2} GB across {} folders", total_scanned as f64 / 1073741824.0, entries.len())).small().weak());
            ui.add_space(4.0);

            egui::Grid::new("disk_folders_grid")
                .num_columns(4)
                .striped(true)
                .spacing([12.0, 5.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Folder").small().weak());
                    ui.label(RichText::new("Size").small().weak());
                    ui.label(RichText::new("Files").small().weak());
                    ui.label(RichText::new("Share").small().weak());
                    ui.end_row();
                    for e in entries.iter().take(40) {
                        let gb = e.size_bytes as f64 / 1073741824.0;
                        let sz_str = if gb >= 1.0 {
                            format!("{gb:.2} GB")
                        } else {
                            format!("{:.1} MB", e.size_bytes as f64 / (1024.0 * 1024.0))
                        };
                        ui.label(RichText::new(&e.name).small().strong()).on_hover_text(&e.path);
                        ui.label(RichText::new(sz_str).monospace().small());
                        ui.label(RichText::new(e.file_count.to_string()).monospace().small().weak());
                        let frac = (e.size_bytes as f64 / max_sz) as f32;
                        let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 10.0), egui::Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(rect, 3.0, Color32::from_rgb(30, 41, 59));
                        let fill = egui::Rect::from_min_max(rect.min, egui::pos2(rect.left() + rect.width() * frac, rect.bottom()));
                        p.rect_filled(fill, 3.0, Color32::from_rgb(56, 189, 248));
                        ui.end_row();
                    }
                });
        }
    });
}

fn start_disk_scan(state: &mut TmogViewsState) {
    if state.disk_scanning.swap(true, Ordering::SeqCst) {
        return;
    }
    state.disk_cancel.store(false, Ordering::SeqCst);
    let root = state.disk_root_input.trim().to_string();
    let scanning = Arc::clone(&state.disk_scanning);
    let cancel = Arc::clone(&state.disk_cancel);
    let results = Arc::clone(&state.disk_results);
    std::thread::spawn(move || {
        let list = scan_disk_folders(&root, &cancel);
        *results.lock().unwrap() = list;
        scanning.store(false, Ordering::SeqCst);
    });
}

pub fn render_users(ui: &mut Ui, state: &mut TmogViewsState) {
    if state.users.is_empty() {
        state.users = collect_user_sessions();
    }
    if ui.button("🔄 Refresh Active Sessions").clicked() {
        state.users = collect_user_sessions();
    }
    ui.separator();
    egui::Grid::new("tmog_users_grid")
        .num_columns(5)
        .striped(true)
        .spacing([14.0, 6.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Session ID").small().weak());
            ui.label(RichText::new("User").small().weak());
            ui.label(RichText::new("Domain").small().weak());
            ui.label(RichText::new("Station").small().weak());
            ui.label(RichText::new("State").small().weak());
            ui.end_row();
            for u in &state.users {
                ui.label(RichText::new(u.session_id.to_string()).monospace());
                ui.label(RichText::new(&u.username).strong());
                ui.label(&u.domain);
                ui.label(RichText::new(&u.station).monospace().weak());
                let col = if u.state == "Active" { Color32::from_rgb(34, 197, 94) } else { Color32::from_rgb(148, 163, 184) };
                ui.label(RichText::new(&u.state).color(col));
                ui.end_row();
            }
        });
}
