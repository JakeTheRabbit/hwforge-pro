use crate::model::{AppConfig, ProcessEntry, TelemetrySnapshot};
use crate::sensors::proc_poll::{
    open_file_location, set_priority_verified, terminate_process_verified,
};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::M3Palette;
use crate::ui::table_kit::{
    render_resizable_table, CellVal, ResizableTableState, TableColDef, TableRowData,
};
use egui::{RichText, Ui};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

const PROC_COLS: &[TableColDef] = &[
    TableColDef::new("Process", 190.0, false, false),
    TableColDef::new("PID", 66.0, true, true),
    TableColDef::new("CPU %", 72.0, true, true),
    TableColDef::new("RAM (MB)", 84.0, true, true),
    TableColDef::new("Disk R/W KB/s", 110.0, true, true),
    TableColDef::new("Energy", 70.0, true, true),
    TableColDef::new("Threads", 66.0, true, true),
    TableColDef::new("Priority", 96.0, false, false),
    TableColDef::new("Executable Path", 260.0, false, true),
];

pub struct ProcessesViewState {
    pub tree_view: bool,
    pub selected: Option<(u32, u64)>, // (pid, creation_time) — TMOG identity-safe!
    pub action_status: Option<String>,
    pub table: ResizableTableState,
}

impl Default for ProcessesViewState {
    fn default() -> Self {
        Self {
            tree_view: false,
            selected: None,
            action_status: None,
            table: ResizableTableState::new(PROC_COLS, 2, true),
        }
    }
}

pub fn render_processes(
    ui: &mut Ui,
    snap: &TelemetrySnapshot,
    config: &Arc<RwLock<AppConfig>>,
    p: M3Palette,
    state: &mut ProcessesViewState,
) {
    // Top Options Row
    ui.horizontal_wrapped(|ui| {
        eli5_badge(ui, "procs_identity_safe");
        ui.toggle_value(&mut state.tree_view, "Hierarchy Tree").eli5_inline(
            "Parent-Child Process Tree View",
            "Groups subprocesses underneath the parent app that launched them (like seeing all 25 Chrome tabs nested under one Chrome root).",
            "Makes it obvious which app actually spawned a mysterious background helper process.",
            "Visual organization only — switches back to flat sortable list anytime.",
        );

        let mut self_mon = config.read().unwrap().self_monitoring;
        if ui
            .checkbox(&mut self_mon, "Self-Monitor HWForge")
            .eli5("procs_self_monitor")
            .changed()
        {
            let mut c = config.write().unwrap();
            c.self_monitoring = self_mon;
            let _ = c.save();
        }
    });

    // Selected Process Identity-Safe Action Bar
    let selected_proc = state.selected.and_then(|(pid, ctime)| {
        snap.top_processes
            .iter()
            .find(|proc| proc.pid == pid && proc.creation_time == ctime)
    });

    if let Some(proc) = selected_proc {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "Selected: {} (PID {} • {})",
                    proc.name, proc.pid, proc.priority
                ))
                .size(11.5)
                .strong()
                .color(p.tertiary),
            );
            if ui.small_button("Copy Info").clicked() {
                let txt = format!(
                    "Process: {}\nPID: {}\nCPU: {:.1}%\nRAM: {:.1} MB\nDisk R/W: {:.0} / {:.0} KB/s\nThreads: {}\nPriority: {}\nPath: {}",
                    proc.name,
                    proc.pid,
                    proc.cpu_pct,
                    proc.memory_mb,
                    proc.io_read_kbps,
                    proc.io_write_kbps,
                    proc.threads,
                    proc.priority,
                    proc.exe_path
                );
                ui.ctx().copy_text(txt);
                state.action_status = Some(format!("Copied {} info to clipboard", proc.name));
            }
            if ui
                .small_button("Open Location")
                .eli5_inline(
                    "Open Executable Folder in Explorer",
                    "Opens Windows File Explorer with this program's .exe file highlighted.",
                    "Great for checking whether a suspicious process lives in a legitimate Program Files folder or a sketchy Temp directory.",
                    "Read-only — just opens File Explorer.",
                )
                .clicked()
            {
                open_file_location(&proc.exe_path);
            }
            egui::ComboBox::from_id_salt("proc_prio_cb")
                .selected_text(format!("Priority: {}", proc.priority))
                .show_ui(ui, |ui| {
                    for lvl in ["Idle", "Below Normal", "Normal", "Above Normal", "High"] {
                        if ui.selectable_label(proc.priority == lvl, lvl).clicked() {
                            match set_priority_verified(proc.pid, proc.creation_time, lvl) {
                                Ok(()) => {
                                    state.action_status =
                                        Some(format!("Set {} (PID {}) priority -> {lvl}", proc.name, proc.pid))
                                }
                                Err(e) => state.action_status = Some(format!("Error: {e}")),
                            }
                        }
                    }
                })
                .response
                .eli5_inline(
                    "Change Live Process Priority (Verified)",
                    "Changes how eagerly Windows schedules CPU time for this specific process, verifying its exact PID + start time first.",
                    "Lower noisy background apps to 'Below Normal'; raise a game or audio app to 'Above Normal' / 'High'.",
                    "Resets when the app closes (use Power & Affinity Automator to make rules permanent).",
                );
            if !proc.is_self
                && ui
                    .small_button(RichText::new("Terminate (Verified)").color(p.error))
                    .eli5("procs_identity_safe")
                    .clicked()
            {
                match terminate_process_verified(proc.pid, proc.creation_time) {
                    Ok(()) => {
                        state.action_status = Some(format!("Terminated {} (PID {})", proc.name, proc.pid));
                        state.selected = None;
                    }
                    Err(e) => state.action_status = Some(format!("Error: {e}")),
                }
            }
        });
    }

    if let Some(ref msg) = state.action_status {
        ui.label(RichText::new(msg).size(11.0).color(p.success));
    }
    ui.add_space(4.0);

    // Build rows (flat or hierarchy-indented)
    let ordered: Vec<(usize, &ProcessEntry)> = if state.tree_view {
        build_hierarchy_order(&snap.top_processes)
    } else {
        snap.top_processes.iter().map(|e| (0, e)).collect()
    };

    let rows: Vec<TableRowData> = ordered
        .into_iter()
        .map(|(depth, proc)| {
            let indent = if depth > 0 {
                format!("{}|- ", "  ".repeat(depth.min(5)))
            } else {
                String::new()
            };
            let display_name = if proc.is_self {
                format!("{indent}{} [HWForge Self]", proc.name)
            } else {
                format!("{indent}{}", proc.name)
            };
            let name_col = if proc.is_self { p.tertiary } else { p.on_surface };
            let cpu_col = if proc.cpu_pct > 25.0 {
                p.error
            } else if proc.cpu_pct > 8.0 {
                p.warning
            } else {
                p.on_surface
            };
            let disk_sum = proc.io_read_kbps + proc.io_write_kbps;
            let energy_col = if proc.energy_impact > 30.0 {
                p.error
            } else if proc.energy_impact > 10.0 {
                p.warning
            } else {
                p.on_surface_variant
            };

            TableRowData {
                key: format!("{}:{}", proc.pid, proc.creation_time),
                cells: vec![
                    CellVal::text(display_name).color(name_col).bold(),
                    CellVal::num(proc.pid.to_string(), proc.pid as f64).color(p.on_surface_variant),
                    CellVal::num(format!("{:.1}%", proc.cpu_pct), proc.cpu_pct).color(cpu_col),
                    CellVal::num(format!("{:.1}", proc.memory_mb), proc.memory_mb),
                    CellVal::num(
                        format!("{:.0} / {:.0}", proc.io_read_kbps, proc.io_write_kbps),
                        disk_sum,
                    )
                    .color(if disk_sum > 500.0 { p.warning } else { p.on_surface_variant }),
                    CellVal::num(format!("{:.1}", proc.energy_impact), proc.energy_impact).color(energy_col),
                    CellVal::num(proc.threads.to_string(), proc.threads as f64).color(p.on_surface_variant),
                    CellVal::text(&proc.priority).color(p.on_surface_variant),
                    CellVal::text(if proc.exe_path.is_empty() { "—" } else { &proc.exe_path })
                        .color(p.on_surface_variant),
                ],
            }
        })
        .collect();

    let avail_h = (ui.available_height() - 10.0).max(200.0);
    if let Some(clicked_key) = render_resizable_table(
        ui,
        "procs_resizable_tbl",
        p,
        PROC_COLS,
        &rows,
        &mut state.table,
        avail_h,
    ) {
        if let Some((pid_s, ct_s)) = clicked_key.split_once(':') {
            if let (Ok(pid), Ok(ct)) = (pid_s.parse::<u32>(), ct_s.parse::<u64>()) {
                state.selected = if state.selected == Some((pid, ct)) {
                    None
                } else {
                    Some((pid, ct))
                };
            }
        }
    }
}

fn build_hierarchy_order(procs: &[ProcessEntry]) -> Vec<(usize, &ProcessEntry)> {
    let pid_set: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
    let mut children: HashMap<u32, Vec<&ProcessEntry>> = HashMap::new();
    let mut roots: Vec<&ProcessEntry> = Vec::new();

    for p in procs {
        if p.parent_pid != 0 && p.parent_pid != p.pid && pid_set.contains(&p.parent_pid) {
            children.entry(p.parent_pid).or_default().push(p);
        } else {
            roots.push(p);
        }
    }
    roots.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));

    let mut out = Vec::with_capacity(procs.len());
    let mut visited = HashSet::new();
    for r in roots {
        dfs_procs(r, 0, &children, &mut visited, &mut out);
    }
    out
}

fn dfs_procs<'a>(
    node: &'a ProcessEntry,
    depth: usize,
    children: &HashMap<u32, Vec<&'a ProcessEntry>>,
    visited: &mut HashSet<u32>,
    out: &mut Vec<(usize, &'a ProcessEntry)>,
) {
    if !visited.insert(node.pid) {
        return;
    }
    out.push((depth, node));
    if let Some(kids) = children.get(&node.pid) {
        for &k in kids {
            dfs_procs(k, depth + 1, children, visited, out);
        }
    }
}
