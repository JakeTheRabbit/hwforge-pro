use crate::model::{AppConfig, ProcessEntry, TelemetrySnapshot};
use crate::sensors::proc_poll::{
    open_file_location, set_priority_verified, terminate_process_verified,
};
use egui::{Color32, RichText, Ui};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcSortCol {
    Cpu,
    Memory,
    DiskIo,
    Energy,
    Threads,
    Name,
}

pub struct ProcessesViewState {
    pub search: String,
    pub sort: ProcSortCol,
    pub tree_view: bool,
    pub selected: Option<(u32, u64)>, // (pid, creation_time) — TMOG identity-safe!
    pub action_status: Option<String>,
}

impl Default for ProcessesViewState {
    fn default() -> Self {
        Self {
            search: String::new(),
            sort: ProcSortCol::Cpu,
            tree_view: false,
            selected: None,
            action_status: None,
        }
    }
}

pub fn render_processes(
    ui: &mut Ui,
    snap: &TelemetrySnapshot,
    config: &Arc<RwLock<AppConfig>>,
    state: &mut ProcessesViewState,
) {
    // Top Toolbar
    ui.horizontal_wrapped(|ui| {
        ui.label("Filter:");
        ui.add(egui::TextEdit::singleline(&mut state.search).desired_width(180.0).hint_text("name, PID, path..."));

        ui.separator();
        ui.toggle_value(&mut state.tree_view, "🌳 Hierarchy Tree");

        let mut self_mon = config.read().unwrap().self_monitoring;
        if ui.checkbox(&mut self_mon, "🔍 Self-Monitor HWForge").changed() {
            let mut c = config.write().unwrap();
            c.self_monitoring = self_mon;
            let _ = c.save();
        }

        ui.separator();
        ui.label("Sort:");
        ui.selectable_value(&mut state.sort, ProcSortCol::Cpu, "CPU");
        ui.selectable_value(&mut state.sort, ProcSortCol::Memory, "RAM");
        ui.selectable_value(&mut state.sort, ProcSortCol::DiskIo, "Disk I/O");
        ui.selectable_value(&mut state.sort, ProcSortCol::Energy, "Energy");
        ui.selectable_value(&mut state.sort, ProcSortCol::Threads, "Threads");
        ui.selectable_value(&mut state.sort, ProcSortCol::Name, "Name");
    });

    // Selected Process Identity-Safe Action Bar
    let selected_proc = state.selected.and_then(|(pid, ctime)| {
        snap.top_processes
            .iter()
            .find(|p| p.pid == pid && p.creation_time == ctime)
    });

    if let Some(p) = selected_proc {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "Selected: {} (PID {} • ID 0x{:X} • {})",
                    p.name, p.pid, p.creation_time, p.priority
                ))
                .small()
                .strong()
                .color(Color32::from_rgb(56, 189, 248)),
            );
            if ui.button("📂 Open Location").clicked() {
                open_file_location(&p.exe_path);
            }
            egui::ComboBox::from_id_salt("proc_prio_cb")
                .selected_text(format!("Priority: {}", p.priority))
                .show_ui(ui, |ui| {
                    for lvl in ["Idle", "Below Normal", "Normal", "Above Normal", "High"] {
                        if ui.selectable_label(p.priority == lvl, lvl).clicked() {
                            match set_priority_verified(p.pid, p.creation_time, lvl) {
                                Ok(()) => state.action_status = Some(format!("✅ Set {} (PID {}) priority -> {lvl}", p.name, p.pid)),
                                Err(e) => state.action_status = Some(format!("❌ {e}")),
                            }
                        }
                    }
                });
            if !p.is_self && ui.button(RichText::new("⛔ Terminate (PID+Time Verified)").color(Color32::from_rgb(248, 113, 113))).clicked() {
                match terminate_process_verified(p.pid, p.creation_time) {
                    Ok(()) => {
                        state.action_status = Some(format!("✅ Terminated {} (PID {})", p.name, p.pid));
                        state.selected = None;
                    }
                    Err(e) => state.action_status = Some(format!("❌ {e}")),
                }
            }
        });
    }

    if let Some(ref msg) = state.action_status {
        ui.label(RichText::new(msg).small());
    }
    ui.separator();

    // Filter & sort or build hierarchy
    let q = state.search.trim().to_lowercase();
    let mut rows: Vec<(usize, &ProcessEntry)> = if state.tree_view && q.is_empty() {
        build_tree_order(&snap.top_processes)
    } else {
        let mut filtered: Vec<&ProcessEntry> = snap
            .top_processes
            .iter()
            .filter(|p| {
                q.is_empty()
                    || p.name.to_lowercase().contains(&q)
                    || p.pid.to_string().contains(&q)
                    || p.exe_path.to_lowercase().contains(&q)
            })
            .collect();
        match state.sort {
            ProcSortCol::Cpu => filtered.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal)),
            ProcSortCol::Memory => filtered.sort_by(|a, b| b.memory_mb.partial_cmp(&a.memory_mb).unwrap_or(std::cmp::Ordering::Equal)),
            ProcSortCol::DiskIo => filtered.sort_by(|a, b| (b.io_read_kbps + b.io_write_kbps).partial_cmp(&(a.io_read_kbps + a.io_write_kbps)).unwrap_or(std::cmp::Ordering::Equal)),
            ProcSortCol::Energy => filtered.sort_by(|a, b| b.energy_impact.partial_cmp(&a.energy_impact).unwrap_or(std::cmp::Ordering::Equal)),
            ProcSortCol::Threads => filtered.sort_by(|a, b| b.threads.cmp(&a.threads)),
            ProcSortCol::Name => filtered.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        }
        filtered.into_iter().map(|p| (0, p)).collect()
    };

    rows.truncate(250);

    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Grid::new("tmog_procs_table")
            .num_columns(8)
            .striped(true)
            .spacing([12.0, 4.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Process").small().weak());
                ui.label(RichText::new("PID").small().weak());
                ui.label(RichText::new("CPU %").small().weak());
                ui.label(RichText::new("RAM (MB)").small().weak());
                ui.label(RichText::new("Disk R/W KB/s").small().weak());
                ui.label(RichText::new("Energy").small().weak());
                ui.label(RichText::new("Threads").small().weak());
                ui.label(RichText::new("Priority").small().weak());
                ui.end_row();

                for (depth, p) in rows {
                    let is_sel = state.selected == Some((p.pid, p.creation_time));
                    let indent = if depth > 0 {
                        format!("{}└ ", "  ".repeat(depth.min(5)))
                    } else {
                        String::new()
                    };
                    let display = if p.is_self {
                        format!("{indent}{} [HWForge Self]", p.name)
                    } else {
                        format!("{indent}{}", p.name)
                    };
                    let name_col = if p.is_self {
                        Color32::from_rgb(56, 189, 248)
                    } else {
                        ui.visuals().text_color()
                    };
                    if ui
                        .selectable_label(is_sel, RichText::new(display).small().color(name_col))
                        .on_hover_text(&p.exe_path)
                        .clicked()
                    {
                        state.selected = Some((p.pid, p.creation_time));
                    }

                    ui.label(RichText::new(p.pid.to_string()).monospace().small().weak());

                    let cpu_col = if p.cpu_pct > 25.0 {
                        Color32::from_rgb(248, 113, 113)
                    } else if p.cpu_pct > 8.0 {
                        Color32::from_rgb(251, 191, 36)
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.label(RichText::new(format!("{:.1}%", p.cpu_pct)).monospace().small().color(cpu_col));
                    ui.label(RichText::new(format!("{:.1}", p.memory_mb)).monospace().small());
                    ui.label(
                        RichText::new(format!("{:.0} / {:.0}", p.io_read_kbps, p.io_write_kbps))
                            .monospace()
                            .small()
                            .weak(),
                    );
                    ui.label(RichText::new(format!("{:.1}", p.energy_impact)).monospace().small());
                    ui.label(RichText::new(p.threads.to_string()).monospace().small().weak());
                    ui.label(RichText::new(&p.priority).small().weak());
                    ui.end_row();
                }
            });
    });
}

fn build_tree_order(procs: &[ProcessEntry]) -> Vec<(usize, &ProcessEntry)> {
    let pid_set: HashSet<u32> = procs.iter().map(|p| p.pid).collect();
    let mut children: HashMap<u32, Vec<&ProcessEntry>> = HashMap::new();
    let mut roots: Vec<&ProcessEntry> = Vec::new();

    for p in procs {
        if p.parent_pid != p.pid && pid_set.contains(&p.parent_pid) {
            children.entry(p.parent_pid).or_default().push(p);
        } else {
            roots.push(p);
        }
    }

    let mut out = Vec::with_capacity(procs.len());
    let mut visited = HashSet::new();

    fn walk<'a>(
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
        if let Some(ch) = children.get(&node.pid) {
            for c in ch {
                walk(c, depth + 1, children, visited, out);
            }
        }
    }

    for r in roots {
        walk(r, 0, &children, &mut visited, &mut out);
    }
    out
}
