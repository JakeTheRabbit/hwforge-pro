use crate::model::SystemInventory;
use crate::pro::bench::SavedBenchmarkRun;
use crate::pro::drift::{
    capture_live_snapshot, compute_drift_diff, format_drift_markdown, load_drift_snapshots,
    save_drift_snapshots, DiffKind, SystemDriftSnapshot,
};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use crate::ui::table_kit::{
    render_resizable_table, CellVal, ResizableTableState, TableColDef, TableRowData,
};
use egui::{RichText, Ui};
use std::time::{Duration, Instant};

const DRIFT_COLS: &[TableColDef] = &[
    TableColDef::new("Change", 95.0, false, true),
    TableColDef::new("Category", 130.0, false, false),
    TableColDef::new("Item", 230.0, false, false),
    TableColDef::new("Before (Baseline)", 240.0, false, true),
    TableColDef::new("After (Compare)", 240.0, false, true),
];

pub struct DriftUiState {
    pub snapshots: Vec<SystemDriftSnapshot>,
    pub live_snapshot: Option<SystemDriftSnapshot>,
    pub label_input: String,
    pub base_id: String,
    pub compare_id: String, // "LIVE" or snapshot id
    pub table: ResizableTableState,
    pub toast: Option<(String, Instant)>,
    pub initialized: bool,
}

impl Default for DriftUiState {
    fn default() -> Self {
        let snaps = load_drift_snapshots();
        let base_id = snaps.first().map(|s| s.id.clone()).unwrap_or_default();
        Self {
            snapshots: snaps,
            live_snapshot: None,
            label_input: String::new(),
            base_id,
            compare_id: "LIVE".to_string(),
            table: ResizableTableState::new(DRIFT_COLS, 1, false),
            toast: None,
            initialized: false,
        }
    }
}

pub fn render_drift(
    ui: &mut Ui,
    inv: &SystemInventory,
    latest_bench: Option<&SavedBenchmarkRun>,
    p: M3Palette,
    st: &mut DriftUiState,
) {
    if !st.initialized {
        st.initialized = true;
        let live = capture_live_snapshot("Current Live State".into(), inv, latest_bench);
        if st.snapshots.is_empty() {
            let mut base = live.clone();
            base.label = "Initial Auto-Baseline".to_string();
            st.base_id = base.id.clone();
            st.snapshots.push(base);
            let _ = save_drift_snapshots(&st.snapshots);
        }
        st.live_snapshot = Some(live);
    }

    // ─── Top Snapshot Control Card ────────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("HARDWARE & SYSTEM DRIFT DIFF (\"WHAT CHANGED SINCE LAST SNAPSHOT?\")")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            eli5_badge(ui, "drift_snapshots");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                m3_chip(
                    ui,
                    &format!("{} Saved Snapshots", st.snapshots.len()),
                    p.surface_container_high,
                    p.on_surface_variant,
                );
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut st.label_input)
                    .hint_text("Snapshot label (e.g. Before Driver Update)...")
                    .desired_width(230.0),
            )
            .eli5("drift_snapshots");
            let cap_btn = egui::Button::new(
                RichText::new("Capture & Save Snapshot").strong().color(p.on_primary),
            )
            .fill(p.primary);
            if ui.add(cap_btn).eli5("drift_snapshots").clicked() {
                let lbl = if st.label_input.trim().is_empty() {
                    format!("Snapshot #{}", st.snapshots.len() + 1)
                } else {
                    st.label_input.trim().to_string()
                };
                let snap_obj = capture_live_snapshot(lbl.clone(), inv, latest_bench);
                st.live_snapshot = Some(snap_obj.clone());
                st.snapshots.insert(0, snap_obj);
                if st.base_id.is_empty() {
                    st.base_id = st.snapshots[0].id.clone();
                }
                let _ = save_drift_snapshots(&st.snapshots);
                st.label_input.clear();
                st.toast = Some((format!("Saved snapshot '{lbl}' to snapshots.json"), Instant::now()));
            }

            if ui
                .button("Refresh Live State")
                .eli5_inline(
                    "Rescan Current PC State",
                    "Re-enumerates all currently installed apps, startup entries, services, and hardware details to compare against your chosen baseline.",
                    "Click this right after installing a driver, app, or Windows Update to immediately see what changed.",
                    "Read-only scan — does not save a new snapshot until you click 'Capture & Save Snapshot'.",
                )
                .clicked()
            {
                st.live_snapshot = Some(capture_live_snapshot("Current Live State".into(), inv, latest_bench));
                st.toast = Some(("Refreshed live hardware, apps, startup & services state".into(), Instant::now()));
            }
        });

        if let Some((ref msg, ts)) = st.toast {
            if ts.elapsed() < Duration::from_secs(5) {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(11.0).color(p.success));
            }
        }
    });

    ui.add_space(8.0);

    let Some(live) = st.live_snapshot.as_ref() else {
        return;
    };

    // ─── Diff Selector & Changelog Table ──────────────────────────────────────
    let base_snap = st
        .snapshots
        .iter()
        .find(|s| s.id == st.base_id)
        .unwrap_or(live);
    let cmp_snap = if st.compare_id == "LIVE" {
        live
    } else {
        st.snapshots
            .iter()
            .find(|s| s.id == st.compare_id)
            .unwrap_or(live)
    };
    let changes = compute_drift_diff(base_snap, cmp_snap);

    m3_card(ui, p, "GIT-DIFF SYSTEM CHANGELOG", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Baseline:").size(11.5).color(p.on_surface_variant));
            egui::ComboBox::from_id_salt("drift_base_cb")
                .selected_text(format!("{} ({})", base_snap.label, base_snap.timestamp))
                .width(230.0)
                .show_ui(ui, |ui| {
                    for s in &st.snapshots {
                        ui.selectable_value(&mut st.base_id, s.id.clone(), format!("{} ({})", s.label, s.timestamp));
                    }
                });

            ui.label(RichText::new("Compare:").size(11.5).color(p.on_surface_variant));
            let cmp_lbl = if st.compare_id == "LIVE" {
                "Current Live State".to_string()
            } else {
                format!("{} ({})", cmp_snap.label, cmp_snap.timestamp)
            };
            egui::ComboBox::from_id_salt("drift_cmp_cb")
                .selected_text(cmp_lbl)
                .width(220.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut st.compare_id, "LIVE".to_string(), "Current Live State");
                    for s in &st.snapshots {
                        ui.selectable_value(&mut st.compare_id, s.id.clone(), format!("{} ({})", s.label, s.timestamp));
                    }
                });

            if ui.button("Copy Changelog (MD)").clicked() {
                let md = format_drift_markdown(base_snap, cmp_snap, &changes);
                ui.ctx().copy_text(md);
                st.toast = Some((format!("Copied {} drift changes (Markdown)", changes.len()), Instant::now()));
            }

            m3_chip(
                ui,
                &format!("{} Differences", changes.len()),
                p.surface_container_high,
                if changes.is_empty() { p.success } else { p.warning },
            );
        });

        ui.add_space(6.0);

        if changes.is_empty() {
            ui.label(
                RichText::new("No drift detected between selected baseline and compare state. Capture snapshots before/after Windows updates, BIOS flashes, or driver installs to track every change.")
                    .size(11.5)
                    .color(p.success),
            );
        } else {
            let rows: Vec<TableRowData> = changes
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let kcol = match c.kind {
                        DiffKind::Added => p.success,
                        DiffKind::Removed => p.error,
                        DiffKind::Changed => p.warning,
                    };
                    TableRowData {
                        key: format!("dr_{i}"),
                        cells: vec![
                            CellVal::text(c.kind.symbol()).color(kcol).bold(),
                            CellVal::text(&c.category).color(p.tertiary),
                            CellVal::text(&c.item).bold(),
                            CellVal::text(&c.before).color(p.on_surface_variant),
                            CellVal::text(&c.after).color(p.on_surface),
                        ],
                    }
                })
                .collect();
            let h = (ui.available_height() - 12.0).max(200.0);
            render_resizable_table(ui, "drift_diff_tbl", p, DRIFT_COLS, &rows, &mut st.table, h);
        }
    });
}
