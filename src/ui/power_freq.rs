use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use egui::{Color32, CornerRadius, RichText, Stroke, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreViewMode {
    HybridSplit,
    AllLogical,
}

pub struct PowerFreqState {
    pub mode: CoreViewMode,
}

impl Default for PowerFreqState {
    fn default() -> Self {
        Self {
            mode: CoreViewMode::HybridSplit,
        }
    }
}

pub fn render_power_freq(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
    state: &mut PowerFreqState,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Header & Core View Selector
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("⚡ POWER, FREQUENCY & P/E CORE TOPOLOGY").strong().color(Color32::from_rgb(56, 189, 248)));
            eli5_badge(ui, "hw_cpu_topology");
            ui.separator();
            ui.selectable_value(&mut state.mode, CoreViewMode::HybridSplit, "P-Core vs E-Core Split")
                .eli5("hw_cpu_topology");
            ui.selectable_value(&mut state.mode, CoreViewMode::AllLogical, "All Logical Threads Grid")
                .eli5_inline(
                    "All Logical Threads View",
                    "Shows every individual hardware thread side-by-side in one flat numbered grid.",
                    "Great for spotting whether a single thread is pegged at 100% (classic single-threaded game bottleneck) while the rest sit idle.",
                    "Display mode only.",
                );
        });
        ui.add_space(6.0);

        // Top 3 Power & Energy Summary Cards
        ui.columns(3, |cols| {
            card(&mut cols[0], "CPU FREQUENCY & BOOST", |ui| {
                let eff = snap.readings.get("cpu_eff_clock").map(|r| r.current).unwrap_or(0.0);
                let util = snap.readings.get("cpu_total_util").map(|r| r.current).unwrap_or(0.0);
                ui.label(RichText::new(format!("{eff:.0} MHz")).size(24.0).monospace().strong().color(Color32::from_rgb(56, 189, 248)));
                ui.label(RichText::new(format!("Base {} MHz • Max {} MHz • Load {util:.1}%", inv.cpu.base_clock_mhz, inv.cpu.max_clock_mhz)).small().weak());
                if inv.cpu.is_hybrid {
                    ui.label(RichText::new(format!("Hybrid: {} P-Cores + {} E-Cores", inv.cpu.performance_cores, inv.cpu.efficiency_cores)).small().color(Color32::from_rgb(129, 140, 248)));
                }
            });

            card(&mut cols[1], "GPU INSTANTANEOUS WATTS", |ui| {
                if let Some(pw) = snap.readings.get("gpu0_power") {
                    let lim = inv.gpus.first().and_then(|g| g.power_limit_default_w).unwrap_or(0.0);
                    let pct = snap.readings.get("gpu0_power_pct").map(|r| r.current).unwrap_or(0.0);
                    ui.label(RichText::new(format!("{:.1} W", pw.current)).size(24.0).monospace().strong().color(Color32::from_rgb(245, 158, 11)));
                    ui.label(RichText::new(format!("Limit: {lim:.0} W ({pct:.0}%) • Min {:.1}W / Max {:.1}W", pw.min, pw.max)).small().weak());
                    if let Some(gt) = snap.readings.get("gpu0_temp") {
                        ui.label(RichText::new(format!("GPU Temp: {}", gt.format_val_with_unit(gt.current, temp_unit))).small());
                    }
                } else {
                    ui.label(RichText::new("Unavailable").size(20.0).weak());
                    ui.label(RichText::new("No NVML power telemetry reported.").small().weak());
                }
            });

            card(&mut cols[2], "SYSTEM POWER STATE", |ui| {
                ui.label(RichText::new(&inv.os.power_plan).size(22.0).strong().color(Color32::from_rgb(34, 197, 94)));
                let batt = if inv.os.battery_present {
                    format!("Battery: {}%", inv.os.battery_percent.unwrap_or(0))
                } else {
                    "Desktop AC Power (No Battery)".to_string()
                };
                ui.label(RichText::new(batt).small().weak());
                let hrs = snap.readings.get("sys_uptime_hrs").map(|r| r.current).unwrap_or(0.0);
                ui.label(RichText::new(format!("Session Uptime: {hrs:.1} hrs")).small().weak());
            });
        });

        ui.add_space(10.0);

        // Color-Coded P-Core vs E-Core Live Tile Matrix (TMOG Signature Feature!)
        card(ui, "PER-CORE LIVE FREQUENCY & UTILIZATION MATRIX (P-CORE = CYAN/INDIGO • E-CORE = EMERALD)", |ui| {
            let max_eff = inv.cpu.core_topology.iter().map(|c| c.efficiency_class).max().unwrap_or(0);
            let min_eff = inv.cpu.core_topology.iter().map(|c| c.efficiency_class).min().unwrap_or(0);
            let hybrid = inv.cpu.is_hybrid && max_eff > min_eff;

            if state.mode == CoreViewMode::HybridSplit && hybrid {
                ui.label(RichText::new("Performance Cores (P-Cores)").small().strong().color(Color32::from_rgb(168, 199, 250)));
                ui.add_space(4.0);
                render_core_tiles(
                    ui,
                    "p_cores_grid",
                    snap,
                    inv.cpu.core_topology.iter().filter(|c| c.efficiency_class == max_eff),
                    Color32::from_rgb(168, 199, 250),
                );
                ui.add_space(10.0);
                ui.label(RichText::new("Efficiency Cores (E-Cores)").small().strong().color(Color32::from_rgb(129, 201, 149)));
                ui.add_space(4.0);
                render_core_tiles(
                    ui,
                    "e_cores_grid",
                    snap,
                    inv.cpu.core_topology.iter().filter(|c| c.efficiency_class != max_eff),
                    Color32::from_rgb(129, 201, 149),
                );
            } else {
                render_core_tiles(
                    ui,
                    "all_cores_grid",
                    snap,
                    inv.cpu.core_topology.iter(),
                    Color32::from_rgb(168, 199, 250),
                );
            }
        });

        ui.add_space(10.0);

        // Top Energy-Spending Processes (TMOG: "Energy has a cause")
        card(ui, "TOP ENERGY IMPACT PROCESSES (WHO IS SPENDING YOUR POWER?)", |ui| {
            let mut by_energy = snap.top_processes.clone();
            by_energy.sort_by(|a, b| b.energy_impact.partial_cmp(&a.energy_impact).unwrap_or(std::cmp::Ordering::Equal));

            egui::Grid::new("energy_procs_grid")
                .num_columns(6)
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Process").small().weak());
                    ui.label(RichText::new("PID").small().weak());
                    ui.label(RichText::new("Energy Impact").small().weak());
                    ui.label(RichText::new("CPU %").small().weak());
                    ui.label(RichText::new("Disk I/O KB/s").small().weak());
                    ui.label(RichText::new("RAM MB").small().weak());
                    ui.end_row();
                    for p in by_energy.iter().take(12) {
                        let col = if p.energy_impact > 30.0 {
                            Color32::from_rgb(248, 113, 113)
                        } else if p.energy_impact > 8.0 {
                            Color32::from_rgb(251, 191, 36)
                        } else {
                            ui.visuals().text_color()
                        };
                        ui.label(RichText::new(&p.name).small().strong());
                        ui.label(RichText::new(p.pid.to_string()).monospace().small().weak());
                        ui.label(RichText::new(format!("{:.1}", p.energy_impact)).monospace().small().strong().color(col));
                        ui.label(RichText::new(format!("{:.1}%", p.cpu_pct)).monospace().small());
                        ui.label(RichText::new(format!("{:.0}", p.io_read_kbps + p.io_write_kbps)).monospace().small());
                        ui.label(RichText::new(format!("{:.0}", p.memory_mb)).monospace().small().weak());
                        ui.end_row();
                    }
                });
        });
    });
}

fn render_core_tiles<'a>(
    ui: &mut Ui,
    grid_id: &str,
    snap: &TelemetrySnapshot,
    cores: impl Iterator<Item = &'a crate::model::CoreTopologyEntry>,
    accent: Color32,
) {
    let list: Vec<_> = cores.collect();
    let cols = ((ui.available_width() / 150.0).floor() as usize).clamp(3, 8);
    egui::Grid::new(grid_id)
        .num_columns(cols)
        .spacing([8.0, 8.0])
        .show(ui, |ui| {
            for (idx, c) in list.iter().enumerate() {
                let u = snap
                    .readings
                    .get(&format!("cpu_t{}_util", c.logical_index))
                    .map(|r| r.current)
                    .unwrap_or(0.0);
                let clk = snap
                    .readings
                    .get(&format!("cpu_t{}_clk", c.logical_index))
                    .map(|r| r.current)
                    .unwrap_or(0.0);

                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.4)))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(8.0)
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(124.0, 48.0));
                        ui.set_max_size(Vec2::new(136.0, 56.0));
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&c.label).size(10.5).strong().color(accent));
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(format!("{u:.0}%")).monospace().size(12.5).strong());
                                ui.label(RichText::new(format!("{clk:.0} MHz")).monospace().size(10.0).weak());
                            });
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(118.0, 6.0), egui::Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(rect, 3.0, Color32::from_rgb(38, 42, 50));
                            let fill = egui::Rect::from_min_max(
                                rect.min,
                                egui::pos2(rect.left() + (rect.width() * (u as f32 / 100.0).clamp(0.0, 1.0)).max(3.0), rect.bottom()),
                            );
                            let bar_col = if u > 80.0 { Color32::from_rgb(242, 184, 181) } else { accent };
                            p.rect_filled(fill, 3.0, bar_col);
                        });
                    });

                if (idx + 1) % cols == 0 {
                    ui.end_row();
                }
            }
        });
}

fn card(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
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
