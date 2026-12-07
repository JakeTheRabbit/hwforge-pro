use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::pro::bench::{BenchStressState, SavedBenchmarkRun};
use crate::pro::bluetooth::BluetoothScannerEngine;
use crate::pro::flight_recorder::FlightRecorder;
use crate::pro::wifi::WifiAnalyzerEngine;
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use egui::{Color32, Pos2, RichText, Stroke, Ui, Vec2};
use egui_plot::{Bar, BarChart, HLine, Legend, Line, Plot, PlotPoints, Points};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartKind {
    Line,
    Area,
    BarSnapshot,
    ScatterXY,
    BenchmarkRadar,
}

impl ChartKind {
    pub fn label(self) -> &'static str {
        match self {
            ChartKind::Line => "Line (Time-Series)",
            ChartKind::Area => "Area (Filled)",
            ChartKind::BarSnapshot => "Bar (Live Compare)",
            ChartKind::ScatterXY => "Scatter (X vs Y)",
            ChartKind::BenchmarkRadar => "9-Axis Bench Radar",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeWindow {
    Sec30,
    Min2,
    Min10,
    All,
}

impl TimeWindow {
    pub fn label(self) -> &'static str {
        match self {
            TimeWindow::Sec30 => "30s",
            TimeWindow::Min2 => "2m",
            TimeWindow::Min10 => "10m",
            TimeWindow::All => "All",
        }
    }

    pub fn max_points(self) -> usize {
        match self {
            TimeWindow::Sec30 => 30,
            TimeWindow::Min2 => 120,
            TimeWindow::Min10 => 600,
            TimeWindow::All => 3600,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomChartConfig {
    pub id: String,
    pub title: String,
    pub kind: ChartKind,
    pub sensor_ids: Vec<String>,
    pub window: TimeWindow,
    pub threshold: Option<f64>,
    pub threshold_label: String,
    pub height_px: f32,
}

pub struct VisualizerUiState {
    pub charts: Vec<CustomChartConfig>,
    pub two_column_layout: bool,
    pub editing_chart_id: Option<String>,
    pub sensor_picker_search: String,
    pub threshold_input: String,
    pub selected_baseline_idx: usize,
    pub toast: Option<(String, Instant)>,
    pub loaded: bool,
}

impl Default for VisualizerUiState {
    fn default() -> Self {
        Self {
            charts: Vec::new(),
            two_column_layout: true,
            editing_chart_id: None,
            sensor_picker_search: String::new(),
            threshold_input: String::new(),
            selected_baseline_idx: 0,
            toast: None,
            loaded: false,
        }
    }
}

fn graphs_store_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .or_else(|_| std::env::var("LOCALAPPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("HWForge").join("graphs.json")
}

fn load_saved_charts() -> Option<Vec<CustomChartConfig>> {
    let txt = std::fs::read_to_string(graphs_store_path()).ok()?;
    let charts: Vec<CustomChartConfig> = serde_json::from_str(&txt).ok()?;
    if charts.is_empty() { None } else { Some(charts) }
}

fn persist_charts(charts: &[CustomChartConfig]) {
    let path = graphs_store_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(charts) {
        let _ = std::fs::write(path, json);
    }
}

fn default_starter_charts(snap: &TelemetrySnapshot) -> Vec<CustomChartConfig> {
    let has = |id: &str| snap.readings.contains_key(id);
    let mut thermals = Vec::new();
    if has("gpu0_temp") { thermals.push("gpu0_temp".to_string()); }
    if has("gpu0_power") { thermals.push("gpu0_power".to_string()); }
    for id in snap.readings.keys() {
        if id.contains("nvme") && id.contains("temp") && thermals.len() < 4 {
            thermals.push(id.clone());
        }
    }
    if thermals.is_empty() {
        thermals.push("cpu_total_util".to_string());
    }

    let mut compute = vec!["cpu_total_util".to_string(), "mem_load".to_string()];
    if has("gpu0_util") { compute.push("gpu0_util".to_string()); }

    let mut core_ids: Vec<String> = (0..12)
        .map(|i| format!("cpu_t{i}_util"))
        .filter(|id| has(id))
        .collect();
    if core_ids.is_empty() {
        core_ids.push("cpu_total_util".to_string());
    }

    let mut scatter = Vec::new();
    if has("gpu0_power") && has("gpu0_temp") {
        scatter.push("gpu0_power".to_string());
        scatter.push("gpu0_temp".to_string());
    } else {
        scatter.push("cpu_total_util".to_string());
        scatter.push("mem_load".to_string());
    }

    vec![
        CustomChartConfig {
            id: "chart_thermals".into(),
            title: "Thermals & Board Power".into(),
            kind: ChartKind::Area,
            sensor_ids: thermals,
            window: TimeWindow::Min2,
            threshold: Some(85.0),
            threshold_label: "85C Thermal Limit".into(),
            height_px: 225.0,
        },
        CustomChartConfig {
            id: "chart_compute".into(),
            title: "CPU, GPU & Memory Load (%)".into(),
            kind: ChartKind::Line,
            sensor_ids: compute,
            window: TimeWindow::Min2,
            threshold: Some(90.0),
            threshold_label: "90% Saturation".into(),
            height_px: 225.0,
        },
        CustomChartConfig {
            id: "chart_cores".into(),
            title: "Per-Thread Live Utilization Snapshot".into(),
            kind: ChartKind::BarSnapshot,
            sensor_ids: core_ids,
            window: TimeWindow::Sec30,
            threshold: None,
            threshold_label: String::new(),
            height_px: 215.0,
        },
        CustomChartConfig {
            id: "chart_scatter".into(),
            title: "Correlation Scatter (X vs Y)".into(),
            kind: ChartKind::ScatterXY,
            sensor_ids: scatter,
            window: TimeWindow::Min10,
            threshold: None,
            threshold_label: String::new(),
            height_px: 215.0,
        },
    ]
}

const SERIES_PALETTE: [Color32; 8] = [
    Color32::from_rgb(56, 189, 248),  // sky-400
    Color32::from_rgb(52, 211, 153),  // emerald-400
    Color32::from_rgb(251, 191, 36),  // amber-400
    Color32::from_rgb(244, 114, 182), // pink-400
    Color32::from_rgb(167, 139, 250), // violet-400
    Color32::from_rgb(251, 146, 60),  // orange-400
    Color32::from_rgb(45, 212, 191),  // teal-400
    Color32::from_rgb(248, 113, 113), // red-400
];

#[allow(clippy::too_many_arguments)]
pub fn render_visualizer(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    _flight_recorder: &Arc<RwLock<FlightRecorder>>,
    _wifi: &WifiAnalyzerEngine,
    _bluetooth: &BluetoothScannerEngine,
    bench: &BenchStressState,
    temp_unit: TemperatureUnit,
    p: M3Palette,
    st: &mut VisualizerUiState,
) {
    if !st.loaded {
        st.loaded = true;
        st.charts = load_saved_charts().unwrap_or_else(|| default_starter_charts(snap));
    }

    // ─── Top Graph Builder Studio Bar ─────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("INTERACTIVE GRAPH BUILDER & TELEMETRY DASHBOARD STUDIO")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            eli5_badge(ui, "visualizer_studio");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                m3_chip(
                    ui,
                    &format!("{} Charts • {} Live Sensors Available", st.charts.len(), snap.readings.len()),
                    p.surface_container_high,
                    p.on_surface_variant,
                );
                if let Some((ref msg, ts)) = st.toast {
                    if ts.elapsed() < Duration::from_secs(4) {
                        ui.label(RichText::new(msg).size(11.0).strong().color(p.success));
                    }
                }
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            let new_btn = egui::Button::new(
                RichText::new("+ New Custom Graph").strong().color(p.on_primary),
            )
            .fill(p.primary);
            if ui.add(new_btn).eli5("visualizer_studio").clicked() {
                let id = format!("chart_{}", std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0));
                let default_s = snap.readings.keys().take(2).cloned().collect();
                st.charts.insert(
                    0,
                    CustomChartConfig {
                        id: id.clone(),
                        title: format!("Custom Graph #{}", st.charts.len() + 1),
                        kind: ChartKind::Line,
                        sensor_ids: default_s,
                        window: TimeWindow::Min2,
                        threshold: None,
                        threshold_label: String::new(),
                        height_px: 230.0,
                    },
                );
                st.editing_chart_id = Some(id);
                st.threshold_input.clear();
                persist_charts(&st.charts);
            }

            if ui.button("+ Bench Radar").clicked() {
                let id = format!("radar_{}", st.charts.len() + 1);
                st.charts.push(CustomChartConfig {
                    id,
                    title: "9-Domain Benchmark Performance Radar".into(),
                    kind: ChartKind::BenchmarkRadar,
                    sensor_ids: Vec::new(),
                    window: TimeWindow::All,
                    threshold: None,
                    threshold_label: String::new(),
                    height_px: 270.0,
                });
                persist_charts(&st.charts);
            }

            if ui.button("Reset Presets").on_hover_text("Restore default high-signal telemetry graphs").clicked() {
                st.charts = default_starter_charts(snap);
                st.editing_chart_id = None;
                persist_charts(&st.charts);
            }

            ui.separator();
            ui.label(RichText::new("Layout:").size(11.0).color(p.on_surface_variant));
            if ui.selectable_label(!st.two_column_layout, "1 Column (Wide)").clicked() {
                st.two_column_layout = false;
            }
            if ui.selectable_label(st.two_column_layout, "2 Columns (Grid)").clicked() {
                st.two_column_layout = true;
            }
        });
    });

    ui.add_space(8.0);

    // ─── Optional Inline Chart Editor Drawer ──────────────────────────────────
    if let Some(edit_id) = st.editing_chart_id.clone() {
        if let Some(chart_idx) = st.charts.iter().position(|c| c.id == edit_id) {
            let mut close_editor = false;
            let mut changed = false;
            m3_card(ui, p, "GRAPH BUILDER INSPECTOR — PICK ANY METRICS, CHART TYPE & THRESHOLD", |ui| {
                let chart = &mut st.charts[chart_idx];
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Title:").size(11.5).color(p.on_surface_variant));
                    if ui.add(egui::TextEdit::singleline(&mut chart.title).desired_width(210.0)).changed() {
                        changed = true;
                    }

                    ui.label(RichText::new("Type:").size(11.5).color(p.on_surface_variant));
                    let old_k = chart.kind;
                    egui::ComboBox::from_id_salt("gb_kind_cb")
                        .selected_text(chart.kind.label())
                        .width(150.0)
                        .show_ui(ui, |ui| {
                            for k in [
                                ChartKind::Line,
                                ChartKind::Area,
                                ChartKind::BarSnapshot,
                                ChartKind::ScatterXY,
                                ChartKind::BenchmarkRadar,
                            ] {
                                ui.selectable_value(&mut chart.kind, k, k.label());
                            }
                        });
                    if chart.kind != old_k { changed = true; }

                    ui.label(RichText::new("Window:").size(11.5).color(p.on_surface_variant));
                    for w in [TimeWindow::Sec30, TimeWindow::Min2, TimeWindow::Min10, TimeWindow::All] {
                        if ui.selectable_label(chart.window == w, w.label()).clicked() {
                            chart.window = w;
                            changed = true;
                        }
                    }

                    ui.label(RichText::new("Threshold:").size(11.5).color(p.on_surface_variant));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut st.threshold_input)
                                .hint_text("e.g. 85")
                                .desired_width(58.0),
                        )
                        .changed()
                    {
                        chart.threshold = st.threshold_input.trim().parse::<f64>().ok();
                        if let Some(v) = chart.threshold {
                            chart.threshold_label = format!("Limit {v:.0}");
                        }
                        changed = true;
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let done_btn = egui::Button::new(RichText::new("Done Editing").strong().color(p.on_primary)).fill(p.primary);
                        if ui.add(done_btn).clicked() {
                            close_editor = true;
                        }
                    });
                });

                if chart.kind != ChartKind::BenchmarkRadar {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Select Metrics (click to toggle):").size(11.0).strong().color(p.on_surface_variant));
                        ui.add(
                            egui::TextEdit::singleline(&mut st.sensor_picker_search)
                                .hint_text("Search 100+ sensors (gpu, cpu, nvme, ram, net, disk)...")
                                .desired_width(260.0),
                        );
                        if ui.small_button("Clear Series").clicked() {
                            chart.sensor_ids.clear();
                            changed = true;
                        }
                        if chart.kind == ChartKind::ScatterXY {
                            ui.label(RichText::new("(Pick 2 metrics: 1st = X axis, 2nd = Y axis)").size(10.5).color(p.warning));
                        }
                    });
                    ui.add_space(4.0);

                    let q = st.sensor_picker_search.trim().to_lowercase();
                    let mut all_sensors: Vec<(&String, &crate::model::SensorReading)> =
                        snap.readings.iter().collect();
                    all_sensors.sort_by(|a, b| a.1.group_name.cmp(&b.1.group_name).then_with(|| a.1.label.cmp(&b.1.label)));

                    egui::ScrollArea::vertical()
                        .id_salt("gb_sensor_picker")
                        .max_height(135.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (sid, r) in all_sensors {
                                    if !q.is_empty()
                                        && !sid.to_lowercase().contains(&q)
                                        && !r.label.to_lowercase().contains(&q)
                                        && !r.group_name.to_lowercase().contains(&q)
                                    {
                                        continue;
                                    }
                                    let is_on = chart.sensor_ids.contains(sid);
                                    let lbl = format!("{} ({})", r.label, r.unit);
                                    if ui.selectable_label(is_on, RichText::new(lbl).size(10.5)).clicked() {
                                        if is_on {
                                            chart.sensor_ids.retain(|x| x != sid);
                                        } else {
                                            chart.sensor_ids.push(sid.clone());
                                        }
                                        changed = true;
                                    }
                                }
                            });
                        });
                }
            });
            if changed {
                persist_charts(&st.charts);
            }
            if close_editor {
                st.editing_chart_id = None;
            }
            ui.add_space(8.0);
        }
    }

    // ─── Render User's Built Charts (Auto-Responsive to Split Pane Width!) ────
    let use_two_cols = st.two_column_layout && ui.available_width() >= 760.0;
    let mut action_edit: Option<String> = None;
    let mut action_delete: Option<String> = None;
    let mut action_dup: Option<usize> = None;
    let mut action_copy: Option<(String, String)> = None;

    let chart_count = st.charts.len();
    egui::ScrollArea::vertical()
        .id_salt("gb_canvas_scroll")
        .show(ui, |ui| {
            if use_two_cols {
                let mut i = 0;
                while i < chart_count {
                    ui.columns(2, |cols| {
                        render_single_chart_card(
                            &mut cols[0],
                            &st.charts[i],
                            i,
                            inv,
                            snap,
                            bench,
                            temp_unit,
                            p,
                            &mut st.selected_baseline_idx,
                            &mut action_edit,
                            &mut action_delete,
                            &mut action_dup,
                            &mut action_copy,
                        );
                        if i + 1 < chart_count {
                            render_single_chart_card(
                                &mut cols[1],
                                &st.charts[i + 1],
                                i + 1,
                                inv,
                                snap,
                                bench,
                                temp_unit,
                                p,
                                &mut st.selected_baseline_idx,
                                &mut action_edit,
                                &mut action_delete,
                                &mut action_dup,
                                &mut action_copy,
                            );
                        }
                    });
                    ui.add_space(8.0);
                    i += 2;
                }
            } else {
                for i in 0..chart_count {
                    render_single_chart_card(
                        ui,
                        &st.charts[i],
                        i,
                        inv,
                        snap,
                        bench,
                        temp_unit,
                        p,
                        &mut st.selected_baseline_idx,
                        &mut action_edit,
                        &mut action_delete,
                        &mut action_dup,
                        &mut action_copy,
                    );
                    ui.add_space(8.0);
                }
            }
        });

    if let Some(id) = action_edit {
        if let Some(c) = st.charts.iter().find(|x| x.id == id) {
            st.threshold_input = c.threshold.map(|v| format!("{v}")).unwrap_or_default();
        }
        st.editing_chart_id = Some(id);
    }
    if let Some(idx) = action_dup {
        if let Some(mut clone) = st.charts.get(idx).cloned() {
            clone.id = format!("chart_dup_{}", std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0));
            clone.title = format!("{} (Copy)", clone.title);
            st.charts.insert(idx + 1, clone);
            persist_charts(&st.charts);
        }
    }
    if let Some(id) = action_delete {
        st.charts.retain(|c| c.id != id);
        if st.editing_chart_id.as_deref() == Some(id.as_str()) {
            st.editing_chart_id = None;
        }
        persist_charts(&st.charts);
    }
    if let Some((txt, lbl)) = action_copy {
        ui.ctx().copy_text(txt);
        st.toast = Some((format!("Copied {lbl}"), Instant::now()));
    }
}

#[allow(clippy::too_many_arguments)]
fn render_single_chart_card(
    ui: &mut Ui,
    chart: &CustomChartConfig,
    idx: usize,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    bench: &BenchStressState,
    temp_unit: TemperatureUnit,
    p: M3Palette,
    selected_baseline_idx: &mut usize,
    action_edit: &mut Option<String>,
    action_delete: &mut Option<String>,
    action_dup: &mut Option<usize>,
    action_copy: &mut Option<(String, String)>,
) {
    m3_card(ui, p, "", |ui| {
        // Card Header Row with Title, Kind Badge, Edit, Copy Stats, Duplicate, Delete
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&chart.title).size(12.5).strong().color(p.on_surface));
            m3_chip(
                ui,
                &format!("{} • {}", chart.kind.label(), chart.window.label()),
                p.surface_container_high,
                p.on_surface_variant,
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("×").on_hover_text("Remove chart").clicked() {
                    *action_delete = Some(chart.id.clone());
                }
                if ui.small_button("Dup").on_hover_text("Duplicate chart").clicked() {
                    *action_dup = Some(idx);
                }
                if ui.small_button("Copy").on_hover_text("Copy chart statistics nicely formatted for pasting").clicked() {
                    let report = build_chart_copy_summary(chart, snap, temp_unit);
                    *action_copy = Some((report, format!("'{}' stats", chart.title)));
                }
                if ui.small_button("Edit").on_hover_text("Customize metrics, chart type, window & threshold").clicked() {
                    *action_edit = Some(chart.id.clone());
                }
            });
        });

        ui.add_space(4.0);

        // Rich Meaningful Stats Strip (Cur / Min / Avg / Max / P95) right above the plot!
        if chart.kind != ChartKind::BenchmarkRadar && !chart.sensor_ids.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (si, sid) in chart.sensor_ids.iter().take(4).enumerate() {
                    if let Some(r) = snap.readings.get(sid) {
                        let col = SERIES_PALETTE[si % SERIES_PALETTE.len()];
                        let vals: Vec<f64> = r.history.iter().map(|&(_, v)| display_val(r, v, temp_unit)).collect();
                        let cur = display_val(r, r.current, temp_unit);
                        let p95 = percentile(&vals, 0.95).unwrap_or(cur);
                        let avg = if vals.is_empty() {
                            cur
                        } else {
                            vals.iter().sum::<f64>() / vals.len() as f64
                        };
                        let min_v = display_val(r, r.min, temp_unit);
                        let max_v = display_val(r, r.max, temp_unit);
                        let unit = display_unit(r, temp_unit);
                        let stat_txt = format!(
                            "{}: {:.1}{}  (avg {:.1} • p95 {:.1} • {:.1}..{:.1})",
                            short_label(&r.label, 16),
                            cur,
                            unit,
                            avg,
                            p95,
                            min_v,
                            max_v
                        );
                        let resp = ui.add(
                            egui::Label::new(RichText::new(stat_txt).size(10.5).monospace().color(col))
                                .sense(egui::Sense::click()),
                        );
                        if resp.on_hover_text("Click to copy this metric's live stats").clicked() {
                            *action_copy = Some((
                                format!(
                                    "{}: Current {:.1}{u} | Avg {:.1}{u} | P95 {:.1}{u} | Min {:.1}{u} | Max {:.1}{u}",
                                    r.label, cur, avg, p95, min_v, max_v, u = unit
                                ),
                                r.label.clone(),
                            ));
                        }
                    }
                }
            });
            ui.add_space(4.0);
        }

        // Plot Canvas
        let h = chart.height_px.clamp(160.0, 420.0);
        match chart.kind {
            ChartKind::Line | ChartKind::Area => {
                let filled = chart.kind == ChartKind::Area;
                let max_pts = chart.window.max_points();
                Plot::new(format!("gb_plot_{}", chart.id))
                    .height(h)
                    .legend(Legend::default())
                    .show_axes(true)
                    .show_grid(true)
                    .show(ui, |plot_ui| {
                        for (si, sid) in chart.sensor_ids.iter().enumerate() {
                            if let Some(r) = snap.readings.get(sid) {
                                let col = SERIES_PALETTE[si % SERIES_PALETTE.len()];
                                let skip = r.history.len().saturating_sub(max_pts);
                                let pts: PlotPoints = r
                                    .history
                                    .iter()
                                    .skip(skip)
                                    .map(|&(t, v)| [t, display_val(r, v, temp_unit)])
                                    .collect();
                                let mut line = Line::new(pts)
                                    .name(format!("{} ({})", r.label, display_unit(r, temp_unit)))
                                    .color(col)
                                    .width(2.0_f32);
                                if filled {
                                    line = line.fill(0.0_f32);
                                }
                                plot_ui.line(line);
                            }
                        }
                        if let Some(th) = chart.threshold {
                            plot_ui.hline(
                                HLine::new(th)
                                    .name(&chart.threshold_label)
                                    .color(p.error)
                                    .style(egui_plot::LineStyle::dashed_dense())
                                    .width(1.5_f32),
                            );
                        }
                    });
            }
            ChartKind::BarSnapshot => {
                let mut labels = Vec::new();
                let mut bars = Vec::new();
                for (si, sid) in chart.sensor_ids.iter().enumerate() {
                    if let Some(r) = snap.readings.get(sid) {
                        let v = display_val(r, r.current, temp_unit);
                        labels.push(short_label(&r.label, 11));
                        bars.push(
                            Bar::new(si as f64, v)
                                .width(0.65)
                                .name(format!("{}: {:.1} {}", r.label, v, display_unit(r, temp_unit)))
                                .fill(SERIES_PALETTE[si % SERIES_PALETTE.len()]),
                        );
                    }
                }
                Plot::new(format!("gb_bar_{}", chart.id))
                    .height(h)
                    .include_y(0.0)
                    .x_axis_formatter(move |mark, _| {
                        let i = mark.value.round() as i64;
                        if i >= 0 && (i as usize) < labels.len() {
                            labels[i as usize].clone()
                        } else {
                            String::new()
                        }
                    })
                    .show(ui, |plot_ui| {
                        plot_ui.bar_chart(BarChart::new(bars).name(&chart.title));
                        if let Some(th) = chart.threshold {
                            plot_ui.hline(
                                HLine::new(th)
                                    .color(p.error)
                                    .style(egui_plot::LineStyle::dashed_dense()),
                            );
                        }
                    });
            }
            ChartKind::ScatterXY => {
                if chart.sensor_ids.len() < 2 {
                    ui.label(RichText::new("Click 'Edit' and select 2 sensors (1st = X axis, 2nd = Y axis).").size(11.5).color(p.on_surface_variant));
                } else if let (Some(rx), Some(ry)) = (
                    snap.readings.get(&chart.sensor_ids[0]),
                    snap.readings.get(&chart.sensor_ids[1]),
                ) {
                    let max_pts = chart.window.max_points();
                    let n = rx.history.len().min(ry.history.len()).min(max_pts);
                    let sx = rx.history.len().saturating_sub(n);
                    let sy = ry.history.len().saturating_sub(n);
                    let pts: PlotPoints = (0..n)
                        .map(|i| {
                            [
                                display_val(rx, rx.history[sx + i].1, temp_unit),
                                display_val(ry, ry.history[sy + i].1, temp_unit),
                            ]
                        })
                        .collect();
                    Plot::new(format!("gb_scatter_{}", chart.id))
                        .height(h)
                        .x_axis_label(format!("{} ({})", rx.label, display_unit(rx, temp_unit)))
                        .y_axis_label(format!("{} ({})", ry.label, display_unit(ry, temp_unit)))
                        .legend(Legend::default())
                        .show(ui, |plot_ui| {
                            plot_ui.points(
                                Points::new(pts)
                                    .name(format!("{} vs {}", rx.label, ry.label))
                                    .radius(3.5_f32)
                                    .color(SERIES_PALETTE[0]),
                            );
                        });
                }
            }
            ChartKind::BenchmarkRadar => {
                let live_run = bench.build_current_snapshot_run("Current Live".into(), String::new(), inv);
                let baseline = bench.saved_runs.get(*selected_baseline_idx);
                if !bench.saved_runs.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Overlay Baseline:").size(10.5).color(p.on_surface_variant));
                        let sel_txt = baseline.map(|b| b.label.clone()).unwrap_or_else(|| "None".into());
                        egui::ComboBox::from_id_salt(format!("radar_cb_{}", chart.id))
                            .selected_text(sel_txt)
                            .width(160.0)
                            .show_ui(ui, |ui| {
                                for (ri, r) in bench.saved_runs.iter().enumerate() {
                                    ui.selectable_value(selected_baseline_idx, ri, format!("{} ({})", r.label, r.overall_score));
                                }
                            });
                    });
                }
                draw_9axis_radar(ui, p, &live_run, baseline, h);
            }
        }
    });
}

fn display_val(r: &crate::model::SensorReading, raw: f64, unit: TemperatureUnit) -> f64 {
    if r.kind == crate::model::SensorKind::Temperature {
        unit.convert(raw)
    } else {
        raw
    }
}

fn display_unit(r: &crate::model::SensorReading, unit: TemperatureUnit) -> String {
    if r.kind == crate::model::SensorKind::Temperature {
        unit.symbol().to_string()
    } else {
        r.unit.clone()
    }
}

fn percentile(vals: &[f64], q: f64) -> Option<f64> {
    if vals.is_empty() {
        return None;
    }
    let mut sorted = vals.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted.get(idx).copied()
}

fn short_label(s: &str, max: usize) -> String {
    if s.len() > max {
        format!("{}..", &s[..max.saturating_sub(2)])
    } else {
        s.to_string()
    }
}

fn build_chart_copy_summary(
    chart: &CustomChartConfig,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
) -> String {
    let mut out = format!("=== {} ({}) ===\n", chart.title, chart.kind.label());
    for sid in &chart.sensor_ids {
        if let Some(r) = snap.readings.get(sid) {
            let vals: Vec<f64> = r.history.iter().map(|&(_, v)| display_val(r, v, temp_unit)).collect();
            let cur = display_val(r, r.current, temp_unit);
            let avg = if vals.is_empty() { cur } else { vals.iter().sum::<f64>() / vals.len() as f64 };
            let p95 = percentile(&vals, 0.95).unwrap_or(cur);
            let u = display_unit(r, temp_unit);
            out.push_str(&format!(
                "- {}: Current {:.1}{u} | Avg {:.1}{u} | P95 {:.1}{u} | Min {:.1}{u} | Max {:.1}{u}\n",
                r.label,
                cur,
                avg,
                p95,
                display_val(r, r.min, temp_unit),
                display_val(r, r.max, temp_unit)
            ));
        }
    }
    out.trim_end().to_string()
}

fn draw_9axis_radar(
    ui: &mut Ui,
    p: M3Palette,
    live: &SavedBenchmarkRun,
    baseline: Option<&SavedBenchmarkRun>,
    height: f32,
) {
    let desired = Vec2::new(ui.available_width().max(240.0), height);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.surface_container_low);
    let center = rect.center();
    let max_r = (rect.width().min(rect.height()) * 0.36).max(55.0);

    let axes = ["CPU", "RAM", "Disk", "GPU", "Wi-Fi", "BT", "LAN", "WAN", "OS"];
    let n = axes.len();
    let angle_for = |i: usize| -> f32 {
        -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::TAU / n as f32)
    };

    for ring in [0.25f32, 0.50, 0.75, 1.0] {
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let a = angle_for(i % n);
            pts.push(Pos2::new(center.x + a.cos() * max_r * ring, center.y + a.sin() * max_r * ring));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(0.8_f32, p.outline_variant)));
    }
    for (i, &lbl) in axes.iter().enumerate() {
        let a = angle_for(i);
        let tip = Pos2::new(center.x + a.cos() * max_r, center.y + a.sin() * max_r);
        painter.line_segment([center, tip], Stroke::new(0.7_f32, p.outline_variant));
        let lpos = Pos2::new(center.x + a.cos() * (max_r + 16.0), center.y + a.sin() * (max_r + 16.0));
        painter.text(lpos, egui::Align2::CENTER_CENTER, lbl, egui::FontId::monospace(10.0), p.on_surface_variant);
    }

    let scores_vec = |r: &SavedBenchmarkRun| -> [f64; 9] {
        [
            r.scores.cpu, r.scores.memory, r.scores.storage, r.scores.gpu,
            r.scores.wifi, r.scores.bluetooth, r.scores.lan, r.scores.wan, r.scores.system,
        ]
    };

    if let Some(base) = baseline {
        let vals = scores_vec(base);
        let pts: Vec<Pos2> = vals
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let a = angle_for(i);
                let r = max_r * (v as f32 / 100.0).clamp(0.06, 1.0);
                Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r)
            })
            .collect();
        let col = Color32::from_rgb(251, 191, 36);
        painter.add(egui::Shape::convex_polygon(pts.clone(), col.gamma_multiply(0.14), Stroke::NONE));
        let mut closed = pts;
        closed.push(closed[0]);
        painter.add(egui::Shape::line(closed, Stroke::new(1.8_f32, col)));
    }

    let live_vals = scores_vec(live);
    if live_vals.iter().any(|&v| v > 0.0) {
        let pts: Vec<Pos2> = live_vals
            .iter()
            .enumerate()
            .map(|(i, &v)| {
                let a = angle_for(i);
                let r = max_r * (v as f32 / 100.0).clamp(0.06, 1.0);
                Pos2::new(center.x + a.cos() * r, center.y + a.sin() * r)
            })
            .collect();
        let col = Color32::from_rgb(56, 189, 248);
        painter.add(egui::Shape::convex_polygon(pts.clone(), col.gamma_multiply(0.22), Stroke::NONE));
        let mut closed = pts;
        closed.push(closed[0]);
        painter.add(egui::Shape::line(closed, Stroke::new(2.2_f32, col)));
    } else if baseline.is_none() {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            "Run benchmarks to plot 9-axis radar",
            egui::FontId::proportional(11.0),
            p.on_surface_variant,
        );
    }
}
