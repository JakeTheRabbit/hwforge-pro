use crate::model::{
    AppConfig, BaselineSnapshot, SensorKind, SensorOverride, TelemetrySnapshot,
};
use crate::sensors::TelemetryController;
use crate::ui::help_kb::Eli5Ext;
use chrono::Local;
use egui::{Color32, CornerRadius, RichText, Stroke, Ui, Vec2};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, RwLock};

pub struct SensorsViewState {
    pub search: String,
    pub kind_filter: Option<SensorKind>,
    pub plotted_ids: HashSet<String>,
    pub show_plot: bool,
    pub log_path_input: String,
    pub log_format: u8,
    pub log_error: Option<String>,
    pub baseline: Option<BaselineSnapshot>,
    pub editing_sensor_id: Option<String>,
    pub edit_label: String,
    pub edit_scale: String,
    pub edit_offset: String,
    pub edit_hidden: bool,
}

impl Default for SensorsViewState {
    fn default() -> Self {
        let mut plotted = HashSet::new();
        plotted.insert("cpu_total_util".to_string());
        plotted.insert("gpu0_temp".to_string());
        plotted.insert("gpu0_util".to_string());
        Self {
            search: String::new(),
            kind_filter: None,
            plotted_ids: plotted,
            show_plot: true,
            log_path_input: "hwforge_sensors.csv".to_string(),
            log_format: 1,
            log_error: None,
            baseline: None,
            editing_sensor_id: None,
            edit_label: String::new(),
            edit_scale: "1.0".to_string(),
            edit_offset: "0.0".to_string(),
            edit_hidden: false,
        }
    }
}

pub fn render_sensors(
    ui: &mut Ui,
    snap: &TelemetrySnapshot,
    config: &Arc<RwLock<AppConfig>>,
    controller: &Arc<TelemetryController>,
    state: &mut SensorsViewState,
) {
    let (temp_unit, show_hidden, overrides) = {
        let c = config.read().unwrap();
        (c.temp_unit, c.show_hidden_sensors, c.sensor_overrides.clone())
    };

    // Top Control Toolbar
    ui.horizontal_wrapped(|ui| {
        ui.label("Search:");
        ui.add(egui::TextEdit::singleline(&mut state.search).desired_width(180.0).hint_text("GPU, Core, Temp, RAM..."));

        ui.separator();
        ui.selectable_value(&mut state.kind_filter, None, "All");
        for kind in [
            SensorKind::Temperature,
            SensorKind::Power,
            SensorKind::Clock,
            SensorKind::Usage,
            SensorKind::Fan,
            SensorKind::Other,
        ] {
            ui.selectable_value(&mut state.kind_filter, Some(kind), kind.label());
        }

        ui.separator();
        let mut poll_ms = config.read().unwrap().poll_interval_ms;
        ui.label("Poll:").eli5("sensor_poll_rate");
        if ui
            .add(egui::Slider::new(&mut poll_ms, 200..=3000).suffix(" ms"))
            .eli5("sensor_poll_rate")
            .changed()
        {
            let mut c = config.write().unwrap();
            c.poll_interval_ms = poll_ms;
            let _ = c.save();
        }

        ui.separator();
        ui.toggle_value(&mut state.show_plot, "📈 Chart").eli5_inline(
            "Multi-Series Live Sensor Chart",
            "Toggles the interactive live graph above the sensor table showing every sensor you checked under 'Plot'.",
            "Lets you compare temperatures, clocks, and Watts over time on one shared timeline.",
            "Visual only — drag to zoom, double-click to reset axes.",
        );

        let mut sh = show_hidden;
        if ui
            .toggle_value(&mut sh, "👁 Show Hidden")
            .eli5("sensor_customize")
            .changed()
        {
            let mut c = config.write().unwrap();
            c.show_hidden_sensors = sh;
            let _ = c.save();
        }
    });

    // Logging + Baseline Diff Bar
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Logger:").small().strong()).eli5("sensor_logging");
        ui.add(egui::TextEdit::singleline(&mut state.log_path_input).desired_width(180.0))
            .eli5("sensor_logging");
        egui::ComboBox::from_id_salt("log_fmt_cb")
            .selected_text(if state.log_format == 1 { "Fmt 1 (Sensor|Label)" } else { "Fmt 0 (Std)" })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.log_format, 1, "Format 1 (Sensor|Label)");
                ui.selectable_value(&mut state.log_format, 0, "Format 0 (HWiNFO Std)");
            })
            .response
            .eli5("sensor_logging");

        if snap.logging_active {
            if ui
                .button(RichText::new("⏹ Stop Log").color(Color32::from_rgb(248, 113, 113)))
                .eli5("sensor_logging")
                .clicked()
            {
                controller.stop_logging();
            }
            ui.label(
                RichText::new(format!("● {} rows", snap.logging_rows_written))
                    .small()
                    .color(Color32::from_rgb(34, 197, 94)),
            );
        } else if ui.button("⏺ Log CSV/JSONL").eli5("sensor_logging").clicked() {
            match controller.start_logging(&state.log_path_input, state.log_format) {
                Ok(()) => state.log_error = None,
                Err(e) => state.log_error = Some(e),
            }
        }
        if let Some(ref err) = state.log_error {
            ui.label(RichText::new(err).small().color(Color32::from_rgb(248, 113, 113)));
        }

        ui.separator();
        // Baseline Snapshot & Live Delta Comparison
        if ui.button("📸 Capture Baseline (Δ)").eli5("sensor_baseline").clicked() {
            let values: HashMap<String, f64> = snap
                .readings
                .iter()
                .map(|(k, r)| (k.clone(), r.current))
                .collect();
            state.baseline = Some(BaselineSnapshot {
                label: Local::now().format("%H:%M:%S").to_string(),
                captured_at: Local::now(),
                values,
            });
        }
        if let Some(ref base) = state.baseline {
            ui.label(RichText::new(format!("Baseline @ {}", base.label)).small().color(Color32::from_rgb(56, 189, 248)));
            if ui.small_button("✕ Clear Δ").eli5("sensor_baseline").clicked() {
                state.baseline = None;
            }
        }
    });

    // Inline Sensor Customization Bar (Rename / Calibrate / Hide)
    if let Some(edit_id) = state.editing_sensor_id.clone() {
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(Color32::from_rgb(17, 30, 48))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248)))
            .corner_radius(CornerRadius::same(6))
            .inner_margin(8.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Customize [{edit_id}]:")).strong().small())
                        .eli5("sensor_customize");
                    ui.label(RichText::new("Name:").small());
                    ui.add(egui::TextEdit::singleline(&mut state.edit_label).desired_width(170.0))
                        .eli5("sensor_customize");
                    ui.label(RichText::new("Scale:").small());
                    ui.add(egui::TextEdit::singleline(&mut state.edit_scale).desired_width(50.0))
                        .eli5("sensor_customize");
                    ui.label(RichText::new("Offset:").small());
                    ui.add(egui::TextEdit::singleline(&mut state.edit_offset).desired_width(50.0))
                        .eli5("sensor_customize");
                    ui.checkbox(&mut state.edit_hidden, "Hidden").eli5("sensor_customize");

                    if ui.button("💾 Save").eli5("sensor_customize").clicked() {
                        let scale = state.edit_scale.trim().parse::<f64>().unwrap_or(1.0);
                        let offset = state.edit_offset.trim().parse::<f64>().unwrap_or(0.0);
                        let custom_label = if state.edit_label.trim().is_empty() {
                            None
                        } else {
                            Some(state.edit_label.trim().to_string())
                        };
                        let mut c = config.write().unwrap();
                        c.sensor_overrides.insert(
                            edit_id.clone(),
                            SensorOverride {
                                custom_label,
                                hidden: state.edit_hidden,
                                offset,
                                scale,
                            },
                        );
                        let _ = c.save();
                        state.editing_sensor_id = None;
                    }
                    if ui.button("↺ Default").clicked() {
                        let mut c = config.write().unwrap();
                        c.sensor_overrides.remove(&edit_id);
                        let _ = c.save();
                        state.editing_sensor_id = None;
                    }
                    if ui.small_button("✕").clicked() {
                        state.editing_sensor_id = None;
                    }
                });
            });
    }

    ui.separator();

    // Optional Interactive Multi-Series Plot at bottom
    if state.show_plot {
        egui::TopBottomPanel::bottom("sensor_live_plot")
            .resizable(true)
            .default_height(200.0)
            .min_height(130.0)
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("REAL-TIME MULTI-SENSOR PLOT").size(11.0).strong().color(Color32::from_rgb(56, 189, 248)));
                    ui.label(RichText::new(format!("({} series plotted)", state.plotted_ids.len())).small().weak());
                    if ui.small_button("Clear Plot").clicked() {
                        state.plotted_ids.clear();
                    }
                });
                let palette = [
                    Color32::from_rgb(56, 189, 248),
                    Color32::from_rgb(34, 197, 94),
                    Color32::from_rgb(245, 158, 11),
                    Color32::from_rgb(168, 85, 247),
                    Color32::from_rgb(244, 63, 94),
                    Color32::from_rgb(45, 212, 191),
                ];
                Plot::new("hwforge_main_plot")
                    .legend(Legend::default())
                    .x_axis_label("Elapsed Time (s)")
                    .show(ui, |plot_ui| {
                        let mut cidx = 0usize;
                        for id in &snap.readings_order {
                            if !state.plotted_ids.contains(id) {
                                continue;
                            }
                            if let Some(r) = snap.readings.get(id) {
                                let pts: PlotPoints = r
                                    .history
                                    .iter()
                                    .map(|&(t, v)| [t, r.display_value(v, temp_unit)])
                                    .collect();
                                let color = palette[cidx % palette.len()];
                                cidx += 1;
                                let u_str = if r.kind == SensorKind::Temperature && r.unit == "°C" {
                                    temp_unit.symbol()
                                } else {
                                    &r.unit
                                };
                                plot_ui.line(
                                    Line::new(pts)
                                        .name(format!("{} ({u_str})", r.label))
                                        .color(color)
                                        .width(2.0_f32),
                                );
                            }
                        }
                    });
            });
    }

    // Group sensors preserving insertion order
    let q = state.search.trim().to_lowercase();
    let mut groups: BTreeMap<(usize, String), Vec<&crate::model::SensorReading>> = BTreeMap::new();
    let mut group_order = HashMap::<String, usize>::new();

    for id in &snap.readings_order {
        let Some(r) = snap.readings.get(id) else { continue };
        let is_hidden = overrides.get(id).map(|o| o.hidden).unwrap_or(false);
        if is_hidden && !show_hidden {
            continue;
        }
        if let Some(kf) = state.kind_filter {
            if r.kind != kf {
                continue;
            }
        }
        if !q.is_empty()
            && !r.label.to_lowercase().contains(&q)
            && !r.group_name.to_lowercase().contains(&q)
            && !r.id.to_lowercase().contains(&q)
        {
            continue;
        }
        let next_idx = group_order.len();
        let ord = *group_order.entry(r.group_name.clone()).or_insert(next_idx);
        groups.entry((ord, r.group_name.clone())).or_default().push(r);
    }

    let has_baseline = state.baseline.is_some();

    egui::ScrollArea::vertical().show(ui, |ui| {
        for ((_, group_name), items) in groups {
            let default_open = !group_name.contains("Per-Thread");
            egui::CollapsingHeader::new(
                RichText::new(format!("{group_name}  ({})", items.len()))
                    .strong()
                    .color(Color32::from_rgb(56, 189, 248)),
            )
            .default_open(default_open)
            .show(ui, |ui| {
                let cols = if has_baseline { 10 } else { 9 };
                egui::Grid::new(format!("grp_grid_{group_name}"))
                    .num_columns(cols)
                    .striped(true)
                    .spacing([10.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Plot").small().weak());
                        ui.label(RichText::new("OSD").small().weak());
                        ui.label(RichText::new("Edit").small().weak());
                        ui.label(RichText::new("Sensor").small().weak());
                        ui.label(RichText::new("Current").small().weak());
                        if has_baseline {
                            ui.label(RichText::new("Δ Base").small().weak());
                        }
                        ui.label(RichText::new("Minimum").small().weak());
                        ui.label(RichText::new("Maximum").small().weak());
                        ui.label(RichText::new("Average").small().weak());
                        ui.label(RichText::new("Trend").small().weak());
                        ui.end_row();

                        for r in items {
                            let is_hidden = overrides.get(&r.id).map(|o| o.hidden).unwrap_or(false);

                            let mut plotted = state.plotted_ids.contains(&r.id);
                            if ui.checkbox(&mut plotted, "").changed() {
                                if plotted {
                                    state.plotted_ids.insert(r.id.clone());
                                } else {
                                    state.plotted_ids.remove(&r.id);
                                }
                            }

                            let pin_lbl = if r.pinned_osd { "📌" } else { "○" };
                            if ui.small_button(pin_lbl).on_hover_text("Pin/Unpin to OSD HUD & RTSS").clicked() {
                                controller.toggle_pin(&r.id);
                            }

                            if ui.small_button("✏").on_hover_text("Rename / Calibrate / Hide Sensor").clicked() {
                                let ov = overrides.get(&r.id).cloned().unwrap_or_default();
                                state.editing_sensor_id = Some(r.id.clone());
                                state.edit_label = ov.custom_label.unwrap_or_else(|| r.label.clone());
                                state.edit_scale = format!("{}", ov.scale);
                                state.edit_offset = format!("{}", ov.offset);
                                state.edit_hidden = ov.hidden;
                            }

                            let lbl_color = if r.alert_active {
                                Color32::from_rgb(248, 113, 113)
                            } else if is_hidden {
                                Color32::from_rgb(100, 116, 139)
                            } else {
                                ui.visuals().text_color()
                            };
                            let lbl_display = if is_hidden {
                                format!("{} [hidden]", r.label)
                            } else {
                                r.label.clone()
                            };
                            ui.label(RichText::new(lbl_display).color(lbl_color))
                                .on_hover_text(format!("Sensor ID: {}", r.id));

                            ui.label(
                                RichText::new(r.format_val_with_unit(r.current, temp_unit))
                                    .monospace()
                                    .strong()
                                    .color(lbl_color),
                            );

                            if let Some(ref base) = state.baseline {
                                if let Some(&bv) = base.values.get(&r.id) {
                                    let raw_d = r.current - bv;
                                    let d = if r.kind == SensorKind::Temperature && r.unit == "°C" {
                                        temp_unit.delta(raw_d)
                                    } else {
                                        raw_d
                                    };
                                    let dcol = if d > 0.5 {
                                        Color32::from_rgb(251, 191, 36)
                                    } else if d < -0.5 {
                                        Color32::from_rgb(34, 197, 94)
                                    } else {
                                        Color32::from_rgb(148, 163, 184)
                                    };
                                    ui.label(RichText::new(format!("{d:+.1}")).monospace().small().color(dcol));
                                } else {
                                    ui.label(RichText::new("—").weak());
                                }
                            }

                            ui.label(RichText::new(r.format_val_with_unit(r.min, temp_unit)).monospace().weak());
                            ui.label(RichText::new(r.format_val_with_unit(r.max, temp_unit)).monospace().weak());
                            ui.label(RichText::new(r.format_val_with_unit(r.avg, temp_unit)).monospace().weak());

                            draw_sparkline(ui, &r.history, r.alert_active);
                            ui.end_row();
                        }
                    });
            });
            ui.add_space(4.0);
        }
    });
}

fn draw_sparkline(ui: &mut Ui, hist: &std::collections::VecDeque<(f64, f64)>, alert: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(72.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 2.0, Color32::from_rgb(15, 23, 42));
    if hist.len() < 2 {
        return;
    }
    let min_v = hist.iter().map(|&(_, v)| v).fold(f64::INFINITY, f64::min);
    let max_v = hist.iter().map(|&(_, v)| v).fold(f64::NEG_INFINITY, f64::max);
    let span = (max_v - min_v).max(1e-3);

    let color = if alert {
        Color32::from_rgb(248, 113, 113)
    } else {
        Color32::from_rgb(56, 189, 248)
    };
    let n = (hist.len() - 1) as f32;
    let pts: Vec<egui::Pos2> = hist
        .iter()
        .enumerate()
        .map(|(i, &(_, v))| {
            let x = rect.left() + 2.0 + (i as f32 / n) * (rect.width() - 4.0);
            let norm = ((v - min_v) / span) as f32;
            let y = rect.bottom() - 2.0 - norm * (rect.height() - 4.0);
            egui::pos2(x, y)
        })
        .collect();
    p.add(egui::Shape::line(pts, Stroke::new(1.3_f32, color)));
}
