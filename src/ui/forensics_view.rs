use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::pro::bench::SavedBenchmarkRun;
use crate::pro::dossier::{export_diagnostic_html, generate_diagnostic_markdown};
use crate::pro::event_crash::EventCrashState;
use crate::pro::forensics::{AnomalySeverity, ForensicsEngine};
use crate::pro::wifi::WifiScanState;
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, m3_linear_progress, M3Palette};
use crate::ui::table_kit::{
    render_resizable_table, CellVal, ResizableTableState, TableColDef, TableRowData,
};
use egui::{RichText, Ui};
use std::time::{Duration, Instant};

const FORENSICS_COLS: &[TableColDef] = &[
    TableColDef::new("Time", 76.0, false, true),
    TableColDef::new("Severity", 82.0, false, true),
    TableColDef::new("Category", 118.0, false, false),
    TableColDef::new("Event", 185.0, false, false),
    TableColDef::new("Culprit", 180.0, false, true),
    TableColDef::new("Root Cause & Fix", 320.0, false, false),
];

pub struct ForensicsUiState {
    pub table: ResizableTableState,
    pub toast: Option<(String, Instant)>,
}

impl Default for ForensicsUiState {
    fn default() -> Self {
        Self {
            table: ResizableTableState::new(FORENSICS_COLS, 0, true),
            toast: None,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_forensics(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    engine: &mut ForensicsEngine,
    ev_crash: &EventCrashState,
    wifi: &WifiScanState,
    latest_bench: Option<&SavedBenchmarkRun>,
    temp_unit: TemperatureUnit,
    p: M3Palette,
    st: &mut ForensicsUiState,
) {
    // ─── Top Bottleneck Verdict & 1-Click Dossier Export Card ─────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("REAL-TIME BOTTLENECK & STUTTER FORENSICS (\"WHY DID MY PC LAG?\")")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            eli5_badge(ui, "forensics_verdict");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let verdict_col = if engine.summary.status.contains("Healthy") {
                    p.success
                } else if engine.summary.status.contains("Thermal") || engine.summary.status.contains("Memory") {
                    p.error
                } else {
                    p.warning
                };
                m3_chip(
                    ui,
                    &format!("Verdict: {}", engine.summary.status),
                    p.surface_container_high,
                    verdict_col,
                );
                m3_chip(
                    ui,
                    &format!("{} Anomalies Logged", engine.events.len()),
                    p.surface_container_high,
                    p.on_surface_variant,
                );
            });
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Active Culprit:").size(11.5).color(p.on_surface_variant));
            ui.label(RichText::new(&engine.summary.top_culprit).size(12.0).strong().color(p.on_surface));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Clear Log")
                    .eli5_inline(
                        "Clear Anomaly Timeline",
                        "Wipes the recorded list of lag spikes, thermal throttles, and I/O stalls from this session.",
                        "Useful right before testing a fix so you only see fresh anomalies.",
                        "In-memory list only — never changes system settings.",
                    )
                    .clicked()
                {
                    engine.clear();
                }
                if ui
                    .button("Save HTML Dossier")
                    .eli5("top_dossier")
                    .clicked()
                {
                    let md = generate_diagnostic_markdown(inv, snap, engine, ev_crash, wifi, latest_bench, temp_unit);
                    match export_diagnostic_html(&md, &inv.computer_name) {
                        Ok(path) => {
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", &path.display().to_string()])
                                .spawn();
                            st.toast = Some((format!("Saved & opened {}", path.display()), Instant::now()));
                        }
                        Err(e) => st.toast = Some((format!("Export failed: {e}"), Instant::now())),
                    }
                }
                let md_btn = egui::Button::new(
                    RichText::new("Copy Diagnostic Dossier (MD)").strong().color(p.on_primary),
                )
                .fill(p.primary);
                if ui
                    .add(md_btn)
                    .eli5_inline(
                        "Copy Diagnostic Dossier (Markdown)",
                        "Copies a complete plain-text Markdown health report (specs, NVMe SMART, bottleneck verdict, crashes, Wi-Fi, benchmarks) to your clipboard.",
                        "Paste directly into Reddit, Discord, or GitHub Issues so helpers instantly have all the facts.",
                        "Clipboard only — zero data uploaded.",
                    )
                    .clicked()
                {
                    let md = generate_diagnostic_markdown(inv, snap, engine, ev_crash, wifi, latest_bench, temp_unit);
                    ui.ctx().copy_text(md);
                    st.toast = Some(("Copied complete Diagnostic Dossier (Markdown) to clipboard".into(), Instant::now()));
                }
            });
        });

        if let Some((ref msg, ts)) = st.toast {
            if ts.elapsed() < Duration::from_secs(5) {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(11.0).strong().color(p.success));
            }
        }
    });

    ui.add_space(8.0);

    // ─── Live 5-Axis Pressure Gauges ──────────────────────────────────────────
    m3_card(ui, p, "LIVE SUBSYSTEM PRESSURE & BOTTLENECK METERS", |ui| {
        let s = &engine.summary;
        let gauge_col = |v: f64| {
            if v >= 85.0 { p.error } else if v >= 60.0 { p.warning } else { p.success }
        };
        if ui.available_width() >= 680.0 {
            ui.columns(2, |cols| {
                m3_linear_progress(&mut cols[0], p, "CPU Saturation", s.cpu_pressure, 100.0, &format!("{:.1}%", s.cpu_pressure), gauge_col(s.cpu_pressure));
                m3_linear_progress(&mut cols[0], p, "GPU Load", s.gpu_pressure, 100.0, &format!("{:.1}%", s.gpu_pressure), gauge_col(s.gpu_pressure));
                m3_linear_progress(&mut cols[0], p, "Memory Pressure", s.ram_pressure, 100.0, &format!("{:.1}%", s.ram_pressure), gauge_col(s.ram_pressure));
                m3_linear_progress(&mut cols[1], p, "Disk I/O Pressure", s.disk_pressure, 100.0, &format!("{:.0}%", s.disk_pressure), gauge_col(s.disk_pressure));
                m3_linear_progress(&mut cols[1], p, "Thermal Headroom Stress", s.thermal_pressure, 100.0, &format!("{:.0}%", s.thermal_pressure), gauge_col(s.thermal_pressure));
            });
        } else {
            m3_linear_progress(ui, p, "CPU Saturation", s.cpu_pressure, 100.0, &format!("{:.1}%", s.cpu_pressure), gauge_col(s.cpu_pressure));
            m3_linear_progress(ui, p, "GPU Load", s.gpu_pressure, 100.0, &format!("{:.1}%", s.gpu_pressure), gauge_col(s.gpu_pressure));
            m3_linear_progress(ui, p, "Memory Pressure", s.ram_pressure, 100.0, &format!("{:.1}%", s.ram_pressure), gauge_col(s.ram_pressure));
            m3_linear_progress(ui, p, "Disk I/O Pressure", s.disk_pressure, 100.0, &format!("{:.0}%", s.disk_pressure), gauge_col(s.disk_pressure));
            m3_linear_progress(ui, p, "Thermal Stress", s.thermal_pressure, 100.0, &format!("{:.0}%", s.thermal_pressure), gauge_col(s.thermal_pressure));
        }
    });

    ui.add_space(8.0);

    // ─── Resizable, Multi-Filterable Forensic Anomaly Log ─────────────────────
    m3_card(ui, p, "DETECTED ANOMALY & STUTTER TIMELINE", |ui| {
        if engine.events.is_empty() {
            ui.label(
                RichText::new("No lag spikes, thermal throttling, memory thrashing, or I/O storms detected yet. HWForge monitors continuously in the background.")
                    .size(11.5)
                    .color(p.on_surface_variant),
            );
        } else {
            let rows: Vec<TableRowData> = engine
                .events
                .iter()
                .enumerate()
                .map(|(i, ev)| {
                    let scol = match ev.severity {
                        AnomalySeverity::Critical => p.error,
                        AnomalySeverity::Warning => p.warning,
                        AnomalySeverity::Info => p.tertiary,
                    };
                    TableRowData {
                        key: format!("fev_{i}"),
                        cells: vec![
                            CellVal::text(&ev.timestamp).color(p.on_surface_variant),
                            CellVal::text(ev.severity.label()).color(scol).bold(),
                            CellVal::text(&ev.category),
                            CellVal::text(&ev.title).bold(),
                            CellVal::text(&ev.culprit).color(p.tertiary),
                            CellVal::text(format!("{} | Fix: {}", ev.explanation, ev.recommendation))
                                .color(p.on_surface_variant),
                        ],
                    }
                })
                .collect();
            let avail_h = (ui.available_height() - 12.0).max(180.0);
            render_resizable_table(ui, "forensics_tbl", p, FORENSICS_COLS, &rows, &mut st.table, avail_h);
        }
    });
}
