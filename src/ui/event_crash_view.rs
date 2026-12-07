use crate::pro::event_crash::EventCrashEngine;
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use crate::ui::table_kit::{
    render_resizable_table, CellVal, ResizableTableState, TableColDef, TableRowData,
};
use egui::{RichText, Ui};

const EV_COLS: &[TableColDef] = &[
    TableColDef::new("Timestamp", 142.0, false, true),
    TableColDef::new("Level", 70.0, false, true),
    TableColDef::new("Tag", 118.0, false, false),
    TableColDef::new("Log", 78.0, false, false),
    TableColDef::new("ID", 54.0, true, true),
    TableColDef::new("Provider", 165.0, false, false),
    TableColDef::new("Message", 360.0, false, false),
];

pub struct EventCrashUiState {
    pub engine: EventCrashEngine,
    pub initialized: bool,
    pub table: ResizableTableState,
}

impl Default for EventCrashUiState {
    fn default() -> Self {
        Self {
            engine: EventCrashEngine::new(),
            initialized: false,
            table: ResizableTableState::new(EV_COLS, 0, true),
        }
    }
}

pub fn render_event_crash(ui: &mut Ui, p: M3Palette, st: &mut EventCrashUiState) {
    if !st.initialized {
        st.initialized = true;
        st.engine.refresh_async();
    }
    let snap = st.engine.state.read().unwrap().clone();

    // ─── Top Reliability & Crash Header Card ──────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("WINDOWS EVENT LOG, WHEA HARDWARE ERRORS & BSOD CRASH DUMP INSPECTOR")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            eli5_badge(ui, "events_stability");
            eli5_badge(ui, "events_whea");
            eli5_badge(ui, "events_tdr");
            eli5_badge(ui, "events_bsod");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let score_col = if snap.reliability_score >= 8.0 {
                    p.success
                } else if snap.reliability_score >= 5.5 {
                    p.warning
                } else {
                    p.error
                };
                m3_chip(
                    ui,
                    &format!("Stability Score: {:.1} / 10", snap.reliability_score),
                    p.surface_container_high,
                    score_col,
                );
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            let btn = egui::Button::new(
                RichText::new(if snap.scanning { "Scanning Logs..." } else { "Rescan Event Logs & Dumps" })
                    .strong()
                    .color(p.on_primary),
            )
            .fill(p.primary);
            if ui.add_enabled(!snap.scanning, btn).eli5("events_stability").clicked() {
                st.engine.refresh_async();
            }
            if snap.scanning {
                ui.spinner();
            }
            m3_chip(ui, &format!("BSOD Dumps: {}", snap.dumps.len()), p.surface_container_high, if snap.dumps.is_empty() { p.success } else { p.error });
            m3_chip(ui, &format!("WHEA Hardware: {}", snap.whea_count), p.surface_container_high, if snap.whea_count == 0 { p.success } else { p.error });
            m3_chip(ui, &format!("GPU TDRs: {}", snap.gpu_tdr_count), p.surface_container_high, if snap.gpu_tdr_count == 0 { p.success } else { p.warning });
            m3_chip(ui, &format!("Kernel-Power 41: {}", snap.kernel_power_count), p.surface_container_high, if snap.kernel_power_count == 0 { p.success } else { p.error });
            if let Some(ref ts) = snap.last_refreshed {
                ui.label(RichText::new(format!("Updated {ts}")).size(10.5).monospace().color(p.on_surface_variant));
            }
        });
        if let Some(ref err) = snap.error {
            ui.label(RichText::new(err).size(11.0).color(p.error));
        }
    });

    ui.add_space(8.0);

    // ─── BSOD Minidump Panel ──────────────────────────────────────────────────
    m3_card(ui, p, "BSOD CRASH DUMPS (C:\\Windows\\Minidump & MEMORY.DMP)", |ui| {
        if snap.dumps.is_empty() {
            ui.label(RichText::new("No BSOD crash dump files detected — clean kernel stability!").size(11.5).color(p.success));
        } else {
            egui::Grid::new("bsod_dumps_grid")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for h in ["Dump File", "Timestamp", "BugCheck Code", "Stop Code Name", "Parameters", "Size"] {
                        ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                    }
                    ui.end_row();
                    for d in &snap.dumps {
                        ui.label(RichText::new(&d.file_name).size(11.0).strong().monospace());
                        ui.label(RichText::new(&d.timestamp).size(11.0).monospace().color(p.on_surface_variant));
                        ui.label(RichText::new(&d.bugcheck_code).size(11.0).strong().monospace().color(p.error));
                        ui.label(RichText::new(&d.bugcheck_name).size(11.0).color(p.warning));
                        ui.label(RichText::new(&d.params).size(10.5).monospace().color(p.on_surface_variant));
                        ui.label(RichText::new(format!("{} KB", d.size_kb)).size(10.5).monospace().color(p.on_surface_variant));
                        ui.end_row();
                    }
                });
        }
    });

    ui.add_space(8.0);

    // ─── Critical & Error Windows Event Log Table ─────────────────────────────
    m3_card(ui, p, "RECENT CRITICAL & ERROR WINDOWS EVENTS (SYSTEM + APPLICATION)", |ui| {
        let rows: Vec<TableRowData> = snap
            .events
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let lcol = if e.level == "Critical" { p.error } else { p.warning };
                let tcol = match e.tag.as_str() {
                    "WHEA Hardware" | "Kernel-Power" | "BSOD BugCheck" => p.error,
                    "GPU Driver TDR" | "Storage I/O" => p.warning,
                    _ => p.tertiary,
                };
                TableRowData {
                    key: format!("wev_{i}"),
                    cells: vec![
                        CellVal::text(&e.time).color(p.on_surface_variant),
                        CellVal::text(&e.level).color(lcol).bold(),
                        CellVal::text(&e.tag).color(tcol).bold(),
                        CellVal::text(&e.log_name).color(p.on_surface_variant),
                        CellVal::num(e.event_id.to_string(), e.event_id as f64).color(p.on_surface_variant),
                        CellVal::text(&e.provider),
                        CellVal::text(&e.message).color(p.on_surface_variant),
                    ],
                }
            })
            .collect();
        let avail_h = (ui.available_height() - 12.0).max(200.0);
        render_resizable_table(ui, "win_events_tbl", p, EV_COLS, &rows, &mut st.table, avail_h);
    });
}
