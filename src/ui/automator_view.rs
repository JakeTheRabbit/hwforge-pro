use crate::model::{SystemInventory, TelemetrySnapshot};
use crate::pro::automator::{AutomatorEngine, AutomatorRule, CoreAffinityPreset};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use egui::{RichText, Ui};
use std::time::{Duration, Instant};

pub struct AutomatorUiState {
    pub engine: AutomatorEngine,
    pub new_pattern: String,
    pub new_affinity: CoreAffinityPreset,
    pub new_priority: String,
    pub new_plan_guid: Option<String>,
    pub quick_search: String,
    pub toast: Option<(String, Instant)>,
}

impl AutomatorUiState {
    pub fn new(inv: &SystemInventory) -> Self {
        Self {
            engine: AutomatorEngine::new(inv),
            new_pattern: String::new(),
            new_affinity: CoreAffinityPreset::ECoresOnly,
            new_priority: "Below Normal".to_string(),
            new_plan_guid: None,
            quick_search: String::new(),
            toast: None,
        }
    }
}

pub fn render_automator(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    p: M3Palette,
    st: &mut AutomatorUiState,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        // ─── Top Power Plan & Hybrid Affinity Status Card ─────────────────────
        m3_card(ui, p, "", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("POWER PLANS, HYBRID P-CORE / E-CORE AFFINITY & PROCESS LASSO AUTOMATOR")
                        .size(11.0)
                        .strong()
                        .color(p.on_surface_variant),
                );
                eli5_badge(ui, "automator_affinity");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    m3_chip(
                        ui,
                        &format!(
                            "P-Core Mask: 0x{:X} • E-Core Mask: 0x{:X}",
                            st.engine.p_core_mask, st.engine.e_core_mask
                        ),
                        p.surface_container_high,
                        p.tertiary,
                    );
                    ui.checkbox(&mut st.engine.auto_enforce, "Auto-Enforce Rules (3s)")
                        .eli5("automator_rules");
                });
            });

            ui.add_space(6.0);

            // Live Windows Power Plan 1-Click Switcher
            let mut plan_to_set: Option<(String, String)> = None;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Active Windows Power Plan:").size(11.5).color(p.on_surface_variant))
                    .eli5("automator_power_plan");
                for plan in &st.engine.power_plans {
                    let btn = egui::Button::new(
                        RichText::new(&plan.name)
                            .size(11.5)
                            .strong()
                            .color(if plan.active { p.on_primary } else { p.on_surface_variant }),
                    )
                    .fill(if plan.active { p.primary } else { p.surface_container_high });
                    if ui.add(btn).eli5("automator_power_plan").clicked() && !plan.active {
                        plan_to_set = Some((plan.guid.clone(), plan.name.clone()));
                    }
                }
                if ui.small_button("Refresh Plans").eli5("automator_power_plan").clicked() {
                    st.engine.refresh_power_plans();
                }
            });
            if let Some((guid, name)) = plan_to_set {
                match st.engine.set_active_power_plan(&guid, &name) {
                    Ok(()) => st.toast = Some((format!("Switched Power Plan -> {name}"), Instant::now())),
                    Err(e) => st.toast = Some((format!("Power plan error: {e}"), Instant::now())),
                }
            }

            if let Some((ref msg, ts)) = st.toast {
                if ts.elapsed() < Duration::from_secs(5) {
                    ui.add_space(4.0);
                    ui.label(RichText::new(msg).size(11.0).color(p.success));
                }
            }
        });

        ui.add_space(8.0);

        // ─── Per-App Persistent Automation Rules Builder ──────────────────────
        m3_card(ui, p, "AUTOMATED PER-APP CORE PINNING & PRIORITY RULES", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut st.new_pattern)
                        .hint_text("Process match (e.g. chrome.exe, docker)...")
                        .desired_width(210.0),
                )
                .eli5("automator_rules");
                egui::ComboBox::from_id_salt("auto_aff_cb")
                    .selected_text(st.new_affinity.label())
                    .width(175.0)
                    .show_ui(ui, |ui| {
                        for pr in [
                            CoreAffinityPreset::AllCores,
                            CoreAffinityPreset::PCoresOnly,
                            CoreAffinityPreset::ECoresOnly,
                        ] {
                            ui.selectable_value(&mut st.new_affinity, pr, pr.label());
                        }
                    })
                    .response
                    .eli5("automator_affinity");
                egui::ComboBox::from_id_salt("auto_prio_cb")
                    .selected_text(format!("Priority: {}", st.new_priority))
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        for pr in ["Unchanged", "Idle", "Below Normal", "Normal", "Above Normal", "High"] {
                            ui.selectable_value(&mut st.new_priority, pr.to_string(), pr);
                        }
                    })
                    .response
                    .eli5_inline(
                        "Windows Process Priority Class",
                        "Tells Windows how eagerly to give this app CPU time when multiple programs compete ('Idle/Below Normal' yields to other apps; 'High' jumps ahead).",
                        "Setting noisy background tasks (Docker, updaters, browsers) to 'Below Normal' prevents them from ever stealing frames from your game.",
                        "Safe for normal apps. HWForge intentionally omits 'RealTime' to prevent locking up your mouse and keyboard.",
                    );

                let add_btn = egui::Button::new(RichText::new("+ Add Rule").strong().color(p.on_primary)).fill(p.primary);
                if ui.add(add_btn).eli5("automator_rules").clicked() && !st.new_pattern.trim().is_empty() {
                    let pat = st.new_pattern.trim().to_string();
                    st.engine.add_rule(AutomatorRule {
                        id: format!("rule_{}", chrono::Local::now().timestamp_millis()),
                        process_pattern: pat.clone(),
                        affinity: st.new_affinity,
                        priority: st.new_priority.clone(),
                        power_plan_guid: st.new_plan_guid.clone(),
                        enabled: true,
                    });
                    st.new_pattern.clear();
                    st.toast = Some((format!("Added active automation rule for '{pat}'"), Instant::now()));
                }
            });

            ui.add_space(6.0);
            let mut del_id: Option<String> = None;
            let mut changed = false;

            egui::Grid::new("automator_rules_grid")
                .striped(true)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    for h in ["On", "Process Pattern", "CPU Core Affinity", "Priority", "Action"] {
                        ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                    }
                    ui.end_row();
                    for rule in &mut st.engine.rules {
                        if ui.checkbox(&mut rule.enabled, "").changed() {
                            changed = true;
                        }
                        ui.label(RichText::new(&rule.process_pattern).size(11.5).strong().monospace());
                        ui.label(RichText::new(rule.affinity.label()).size(11.0).color(p.tertiary));
                        ui.label(RichText::new(&rule.priority).size(11.0).color(p.on_surface_variant));
                        if ui.small_button("Delete").clicked() {
                            del_id = Some(rule.id.clone());
                        }
                        ui.end_row();
                    }
                });
            if changed {
                st.engine.save_rules();
            }
            if let Some(id) = del_id {
                st.engine.delete_rule(&id);
            }
        });

        ui.add_space(8.0);

        // ─── Bottom 2-Col: Instant 1-Click Core Pinning + Live Action Log ─────
        ui.columns(2, |cols| {
            m3_card(&mut cols[0], p, "1-CLICK LIVE PROCESS CORE PINNING", |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Filter:").size(11.0).color(p.on_surface_variant));
                    ui.add(egui::TextEdit::singleline(&mut st.quick_search).hint_text("process...").desired_width(160.0));
                    if !inv.cpu.is_hybrid {
                        ui.label(RichText::new("(Non-hybrid CPU)").size(10.5).color(p.on_surface_variant));
                    }
                });
                ui.add_space(4.0);
                let q = st.quick_search.trim().to_lowercase();
                let mut pin_req: Option<(u32, String, CoreAffinityPreset)> = None;
                egui::ScrollArea::vertical().id_salt("auto_quick_procs").max_height(240.0).show(ui, |ui| {
                    egui::Grid::new("auto_quick_grid").striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                        for proc in snap
                            .top_processes
                            .iter()
                            .filter(|pr| !pr.is_self && (q.is_empty() || pr.name.to_lowercase().contains(&q)))
                            .take(22)
                        {
                            ui.label(RichText::new(&proc.name).size(11.0).strong());
                            ui.label(RichText::new(format!("{:.1}%", proc.cpu_pct)).size(10.5).monospace().color(p.on_surface_variant));
                            ui.horizontal(|ui| {
                                if ui.small_button("P-Cores").on_hover_text("Pin exclusively to high-performance P-Cores").clicked() {
                                    pin_req = Some((proc.pid, proc.name.clone(), CoreAffinityPreset::PCoresOnly));
                                }
                                if ui.small_button("E-Cores").on_hover_text("Pin to background E-Cores (Eco Mode)").clicked() {
                                    pin_req = Some((proc.pid, proc.name.clone(), CoreAffinityPreset::ECoresOnly));
                                }
                                if ui.small_button("All").clicked() {
                                    pin_req = Some((proc.pid, proc.name.clone(), CoreAffinityPreset::AllCores));
                                }
                            });
                            ui.end_row();
                        }
                    });
                });
                if let Some((pid, name, preset)) = pin_req {
                    match st.engine.apply_affinity_now(pid, &name, preset) {
                        Ok(()) => st.toast = Some((format!("Pinned {name} (PID {pid}) -> {}", preset.label()), Instant::now())),
                        Err(e) => st.toast = Some((e, Instant::now())),
                    }
                }
            });

            m3_card(&mut cols[1], p, "AUTOMATOR ENFORCEMENT LOG", |ui| {
                if st.engine.log.is_empty() {
                    ui.label(RichText::new("No automation actions yet. Enable a rule or pin a process on the left.").size(11.0).color(p.on_surface_variant));
                } else {
                    egui::ScrollArea::vertical().id_salt("auto_log_scroll").max_height(260.0).show(ui, |ui| {
                        egui::Grid::new("auto_log_grid").striped(true).spacing([10.0, 3.0]).show(ui, |ui| {
                            for e in &st.engine.log {
                                ui.label(RichText::new(&e.timestamp).size(10.5).monospace().color(p.on_surface_variant));
                                ui.label(RichText::new(&e.process).size(10.5).strong());
                                ui.label(RichText::new(&e.action).size(10.5).color(p.tertiary));
                                ui.label(RichText::new(&e.result).size(10.5).color(if e.result == "OK" { p.success } else { p.warning }));
                                ui.end_row();
                            }
                        });
                    });
                }
            });
        });
    });
}
