use crate::model::{
    AlertCondition, AlertRule, AppConfig, CustomSensorDef, SensorKind, TelemetrySnapshot,
};
use crate::sensors::formula::evaluate_formula;
use crate::ui::help_kb::Eli5Ext;
use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub struct CustomAlertsState {
    pub new_c_name: String,
    pub new_c_unit: String,
    pub new_c_expr: String,
    pub new_c_kind: SensorKind,
    pub new_a_name: String,
    pub new_a_sensor: String,
    pub new_a_cond: AlertCondition,
    pub new_a_thresh: String,
    pub new_a_cooldown: u64,
    pub new_a_sound: bool,
    pub new_a_cmd: String,
}

impl Default for CustomAlertsState {
    fn default() -> Self {
        Self {
            new_c_name: "Combined Compute Index".to_string(),
            new_c_unit: "%".to_string(),
            new_c_expr: "avg(cpu_total_util, gpu0_util)".to_string(),
            new_c_kind: SensorKind::Usage,
            new_a_name: "CPU High Load".to_string(),
            new_a_sensor: "cpu_total_util".to_string(),
            new_a_cond: AlertCondition::GreaterThan,
            new_a_thresh: "90.0".to_string(),
            new_a_cooldown: 30,
            new_a_sound: true,
            new_a_cmd: String::new(),
        }
    }
}

pub fn render_custom_alerts(
    ui: &mut Ui,
    snap: &TelemetrySnapshot,
    config: &Arc<RwLock<AppConfig>>,
    state: &mut CustomAlertsState,
) {
    let vars: HashMap<String, f64> = snap
        .readings
        .iter()
        .map(|(k, r)| (k.clone(), r.current))
        .collect();

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.columns(2, |cols| {
            // LEFT: Custom User Formula Sensors
            panel_box(&mut cols[0], "CUSTOM USER FORMULA SENSORS (NO REGISTRY EDITING)", |ui| {
                ui.label(
                    RichText::new(
                        "Create derived sensors using math (+ - * /), parentheses, and functions: min(), max(), avg(), abs(), clamp(), round(), sqrt().",
                    )
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);

                // Quick variable chips
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Insert ID:").small().weak());
                    for id in [
                        "cpu_total_util",
                        "cpu_eff_clock",
                        "gpu0_temp",
                        "gpu0_power",
                        "gpu0_util",
                        "gpu0_vram_used",
                        "mem_load",
                    ] {
                        if snap.readings.contains_key(id) && ui.small_button(id).clicked() {
                            if !state.new_c_expr.is_empty() && !state.new_c_expr.ends_with(' ') && !state.new_c_expr.ends_with('(') {
                                state.new_c_expr.push(' ');
                            }
                            state.new_c_expr.push_str(id);
                        }
                    }
                });
                ui.add_space(4.0);

                egui::Grid::new("new_custom_form").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("Sensor Name:");
                    ui.text_edit_singleline(&mut state.new_c_name);
                    ui.end_row();

                    ui.label("Unit / Kind:");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut state.new_c_unit).desired_width(60.0));
                        egui::ComboBox::from_id_salt("custom_kind_cb")
                            .selected_text(state.new_c_kind.label())
                            .show_ui(ui, |ui| {
                                for k in [
                                    SensorKind::Temperature,
                                    SensorKind::Power,
                                    SensorKind::Clock,
                                    SensorKind::Usage,
                                    SensorKind::Voltage,
                                    SensorKind::Fan,
                                    SensorKind::Other,
                                ] {
                                    ui.selectable_value(&mut state.new_c_kind, k, k.label());
                                }
                            });
                    });
                    ui.end_row();

                    ui.label("Formula:").eli5("custom_formula");
                    ui.text_edit_singleline(&mut state.new_c_expr).eli5("custom_formula");
                    ui.end_row();
                });

                // Live Preview
                match evaluate_formula(&state.new_c_expr, &vars) {
                    Ok(v) => {
                        ui.label(
                            RichText::new(format!("Live Preview: {:.2} {}", v, state.new_c_unit))
                                .color(Color32::from_rgb(34, 197, 94))
                                .monospace()
                                .strong(),
                        );
                    }
                    Err(e) => {
                        ui.label(RichText::new(format!("Preview Error: {e}")).color(Color32::from_rgb(248, 113, 113)).small());
                    }
                }

                if ui.button("➕ Add Custom Sensor").eli5("custom_formula").clicked() && !state.new_c_name.trim().is_empty() {
                    let slug = state
                        .new_c_name
                        .to_lowercase()
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                        .collect::<String>();
                    let id = format!("custom_{}_{}", slug, chrono::Utc::now().timestamp() % 10000);
                    let mut c = config.write().unwrap();
                    c.custom_sensors.push(CustomSensorDef {
                        id,
                        name: state.new_c_name.trim().to_string(),
                        group_name: "Custom User Sensors".to_string(),
                        unit: state.new_c_unit.trim().to_string(),
                        kind: state.new_c_kind,
                        expression: state.new_c_expr.trim().to_string(),
                        enabled: true,
                        last_error: None,
                    });
                    let _ = c.save();
                }

                ui.separator();
                ui.label(RichText::new("Active Custom Sensors").strong());
                let mut remove_idx = None;
                {
                    let mut cfg = config.write().unwrap();
                    for (idx, c) in cfg.custom_sensors.iter_mut().enumerate() {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(17, 24, 39))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(8.0)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut c.enabled, "");
                                    ui.label(RichText::new(&c.name).strong());
                                    if let Some(r) = snap.readings.get(&c.id) {
                                        ui.label(RichText::new(r.format_val(r.current)).monospace().color(Color32::from_rgb(56, 189, 248)));
                                    }
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("🗑").clicked() {
                                            remove_idx = Some(idx);
                                        }
                                    });
                                });
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Expr:").small().weak());
                                    ui.text_edit_singleline(&mut c.expression);
                                });
                                if let Some(ref e) = c.last_error {
                                    ui.label(RichText::new(e).small().color(Color32::from_rgb(248, 113, 113)));
                                }
                            });
                        ui.add_space(4.0);
                    }
                    if let Some(i) = remove_idx {
                        cfg.custom_sensors.remove(i);
                        let _ = cfg.save();
                    }
                }
            });

            // RIGHT: Unlimited Threshold Alerts & Event Log
            panel_box(&mut cols[1], "UNLIMITED ALERTS & THRESHOLD AUTOMATION", |ui| {
                egui::Grid::new("new_alert_form").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    ui.label("Rule Name:");
                    ui.text_edit_singleline(&mut state.new_a_name);
                    ui.end_row();

                    ui.label("Sensor ID:");
                    egui::ComboBox::from_id_salt("alert_sensor_cb")
                        .selected_text(&state.new_a_sensor)
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for id in &snap.readings_order {
                                if let Some(r) = snap.readings.get(id) {
                                    ui.selectable_value(
                                        &mut state.new_a_sensor,
                                        id.clone(),
                                        format!("{} ({})", r.label, id),
                                    );
                                }
                            }
                        });
                    ui.end_row();

                    ui.label("Condition:").eli5("custom_alerts");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut state.new_a_cond, AlertCondition::GreaterThan, "> Greater Than")
                            .eli5("custom_alerts");
                        ui.selectable_value(&mut state.new_a_cond, AlertCondition::LessThan, "< Less Than")
                            .eli5("custom_alerts");
                        ui.add(egui::TextEdit::singleline(&mut state.new_a_thresh).desired_width(70.0))
                            .eli5("custom_alerts");
                    });
                    ui.end_row();

                    ui.label("Cooldown / Audio:").eli5("custom_alerts");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut state.new_a_cooldown).range(5..=3600).suffix(" s"))
                            .eli5("custom_alerts");
                        ui.checkbox(&mut state.new_a_sound, "Beep").eli5("custom_alerts");
                    });
                    ui.end_row();

                    ui.label("Command (opt):").eli5("custom_alerts");
                    ui.add(egui::TextEdit::singleline(&mut state.new_a_cmd).hint_text("e.g. curl ... {sensor} {value}"))
                        .eli5("custom_alerts");
                    ui.end_row();
                });

                if ui.button("➕ Add Alert Rule").eli5("custom_alerts").clicked() {
                    if let Ok(th) = state.new_a_thresh.trim().parse::<f64>() {
                        let mut c = config.write().unwrap();
                        c.alert_rules.push(AlertRule {
                            id: format!("alert_{}", chrono::Utc::now().timestamp_millis()),
                            name: state.new_a_name.trim().to_string(),
                            sensor_id: state.new_a_sensor.clone(),
                            condition: state.new_a_cond,
                            threshold: th,
                            cooldown_secs: state.new_a_cooldown,
                            play_sound: state.new_a_sound,
                            run_command: state.new_a_cmd.trim().to_string(),
                            enabled: true,
                            last_triggered_epoch: None,
                        });
                        let _ = c.save();
                    }
                }

                ui.separator();
                ui.label(RichText::new("Configured Rules").strong());
                let mut rm_rule = None;
                {
                    let mut cfg = config.write().unwrap();
                    for (idx, rule) in cfg.alert_rules.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut rule.enabled, "");
                            ui.label(RichText::new(&rule.name).strong());
                            ui.label(
                                RichText::new(format!(
                                    "{} {} {:.1}",
                                    rule.sensor_id,
                                    rule.condition.symbol(),
                                    rule.threshold
                                ))
                                .monospace()
                                .small(),
                            );
                            if ui.small_button("🗑").clicked() {
                                rm_rule = Some(idx);
                            }
                        });
                    }
                    if let Some(i) = rm_rule {
                        cfg.alert_rules.remove(i);
                        let _ = cfg.save();
                    }
                }

                ui.separator();
                ui.label(RichText::new(format!("Triggered Event Log ({})", snap.alert_events.len())).strong());
                if snap.alert_events.is_empty() {
                    ui.label(RichText::new("No alerts triggered yet — all sensors nominal.").small().weak());
                } else {
                    for ev in snap.alert_events.iter().rev().take(20) {
                        ui.label(
                            RichText::new(format!(
                                "[{}] {} — {}: {:.1} {} ({} {:.1})",
                                ev.timestamp.format("%H:%M:%S"),
                                ev.rule_name,
                                ev.sensor_label,
                                ev.value,
                                ev.unit,
                                ev.condition.symbol(),
                                ev.threshold
                            ))
                            .small()
                            .color(Color32::from_rgb(251, 191, 36)),
                        );
                    }
                }
            });
        });
    });
}

fn panel_box(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color)
        .stroke(Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(11.0).strong().color(ui.visuals().selection.stroke.color));
            ui.add_space(6.0);
            body(ui);
        });
}
