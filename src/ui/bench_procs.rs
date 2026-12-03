use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::pro::bench::BenchStressState;
use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use std::sync::atomic::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcSort {
    Cpu,
    Memory,
    Threads,
}

pub struct BenchProcsUiState {
    pub bench: BenchStressState,
    pub proc_sort: ProcSort,
    pub proc_filter: String,
}

impl BenchProcsUiState {
    pub fn new(logical_cores: usize) -> Self {
        Self {
            bench: BenchStressState::new(logical_cores),
            proc_sort: ProcSort::Cpu,
            proc_filter: String::new(),
        }
    }
}

pub fn render_bench_procs(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
    state: &mut BenchProcsUiState,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Top 3-column Diagnostics & Benchmarks row
        ui.columns(3, |cols| {
            // 1. CPU Compute Benchmark
            card(&mut cols[0], "CPU COMPUTE BENCHMARK", |ui| {
                let running = state.bench.cpu_running.load(Ordering::Relaxed);
                ui.label(
                    RichText::new("Deterministic FP64 + 64-bit integer benchmark (Single-Core & All-Core scaling).")
                        .small()
                        .weak(),
                );
                ui.add_space(6.0);
                if running {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Running CPU benchmark (~2s)...").color(Color32::from_rgb(56, 189, 248)));
                    });
                } else if ui.button("▶ Run CPU Benchmark").clicked() {
                    state.bench.start_cpu_benchmark(inv.cpu.logical_processors);
                }
                if let Some(res) = state.bench.cpu_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, "Single-Core", &format!("{:.0} pts", res.single_core_score));
                    kv(ui, "Multi-Core", &format!("{:.0} pts ({} threads)", res.multi_core_score, res.threads_used));
                    kv(ui, "MP Scaling", &format!("{:.2}x", res.scaling_ratio));
                    kv(ui, "Duration", &format!("{:.2} s", res.elapsed_secs));
                }
            });

            // 2. Memory Bandwidth Benchmark
            card(&mut cols[1], "MEMORY BANDWIDTH BENCHMARK", |ui| {
                let running = state.bench.mem_running.load(Ordering::Relaxed);
                ui.label(
                    RichText::new(format!(
                        "64 MB multi-pass sequential Read/Write/Copy test (RAM running @ {} MT/s).",
                        inv.memory.configured_speed_mts
                    ))
                    .small()
                    .weak(),
                );
                ui.add_space(6.0);
                if running {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Measuring RAM bandwidth...").color(Color32::from_rgb(56, 189, 248)));
                    });
                } else if ui.button("▶ Run RAM Bandwidth Test").clicked() {
                    state.bench.start_mem_benchmark();
                }
                if let Some(res) = state.bench.mem_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, "Sequential Read", &format!("{:.2} GB/s", res.read_gbps));
                    kv(ui, "Sequential Write", &format!("{:.2} GB/s", res.write_gbps));
                    kv(ui, "Memory Copy", &format!("{:.2} GB/s", res.copy_gbps));
                    kv(ui, "Buffer Size", &format!("{} MB", res.buffer_mb));
                }
            });

            // 3. Thermal / Boost Stress Generator
            card(&mut cols[2], "CPU THERMAL & BOOST STRESS LAB", |ui| {
                let active = state.bench.stress_active.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    ui.label("Threads:");
                    ui.add_enabled(
                        !active,
                        egui::Slider::new(&mut state.bench.stress_threads, 1..=inv.cpu.logical_processors.max(1)),
                    );
                });
                ui.add_space(4.0);
                let btn_text = if active {
                    RichText::new("⏹ STOP STRESS TEST").strong().color(Color32::from_rgb(248, 113, 113))
                } else {
                    RichText::new("🔥 Start CPU Stress Load").strong()
                };
                if ui.button(btn_text).clicked() {
                    state.bench.toggle_stress();
                }
                ui.separator();
                let cpu_u = snap.readings.get("cpu_total_util").map(|r| r.current).unwrap_or(0.0);
                let clk = snap.readings.get("cpu_eff_clock").map(|r| r.current).unwrap_or(0.0);
                kv(ui, "Live CPU Load", &format!("{cpu_u:.1} %"));
                kv(ui, "Effective Clock", &format!("{clk:.0} MHz"));
                if let Some(gpu_t) = snap.readings.get("gpu0_temp") {
                    kv(ui, "GPU Temp", &gpu_t.format_val_with_unit(gpu_t.current, temp_unit));
                }
                if active {
                    if let Some(t0) = state.bench.stress_started_at {
                        let secs = t0.elapsed().as_secs_f64();
                        let mops = state.bench.stress_ops_counter.load(Ordering::Relaxed) as f64 / 1e6;
                        kv(ui, "Stress Elapsed", &format!("{secs:.1} s ({mops:.1}M ops)"));
                    }
                }
            });
        });

        ui.add_space(10.0);

        // Bottom 2-column: Live Top Processes + Poll Latency Breakdown
        ui.columns(2, |cols| {
            card(&mut cols[0], "LIVE TOP PROCESSES & RESOURCE CONSUMERS", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Filter:");
                    ui.add(egui::TextEdit::singleline(&mut state.proc_filter).desired_width(140.0).hint_text("process name..."));
                    ui.separator();
                    ui.selectable_value(&mut state.proc_sort, ProcSort::Cpu, "Sort: CPU");
                    ui.selectable_value(&mut state.proc_sort, ProcSort::Memory, "Sort: RAM");
                    ui.selectable_value(&mut state.proc_sort, ProcSort::Threads, "Sort: Threads");
                });
                ui.add_space(4.0);

                let q = state.proc_filter.trim().to_lowercase();
                let mut procs = snap.top_processes.clone();
                if !q.is_empty() {
                    procs.retain(|p| p.name.to_lowercase().contains(&q));
                }
                match state.proc_sort {
                    ProcSort::Cpu => procs.sort_by(|a, b| b.cpu_pct.partial_cmp(&a.cpu_pct).unwrap_or(std::cmp::Ordering::Equal)),
                    ProcSort::Memory => procs.sort_by(|a, b| b.memory_mb.partial_cmp(&a.memory_mb).unwrap_or(std::cmp::Ordering::Equal)),
                    ProcSort::Threads => procs.sort_by(|a, b| b.threads.cmp(&a.threads)),
                }

                egui::Grid::new("top_procs_grid")
                    .num_columns(5)
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("PID").small().weak());
                        ui.label(RichText::new("Process").small().weak());
                        ui.label(RichText::new("CPU %").small().weak());
                        ui.label(RichText::new("RAM (MB)").small().weak());
                        ui.label(RichText::new("Threads").small().weak());
                        ui.end_row();

                        for p in procs.iter().take(20) {
                            let cpu_col = if p.cpu_pct > 25.0 {
                                Color32::from_rgb(248, 113, 113)
                            } else if p.cpu_pct > 8.0 {
                                Color32::from_rgb(251, 191, 36)
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.label(RichText::new(p.pid.to_string()).monospace().small().weak());
                            ui.label(RichText::new(&p.name).small().strong());
                            ui.label(RichText::new(format!("{:.1}%", p.cpu_pct)).monospace().small().color(cpu_col));
                            ui.label(RichText::new(format!("{:.1}", p.memory_mb)).monospace().small());
                            ui.label(RichText::new(p.threads.to_string()).monospace().small().weak());
                            ui.end_row();
                        }
                    });
            });

            card(&mut cols[1], "TELEMETRY ENGINE POLL TIMING DIAGNOSTICS", |ui| {
                ui.label(
                    RichText::new("Per-subsystem poll duration (matches HWiNFO Pro poll-time diagnostics to spot slow hardware probes).")
                        .small()
                        .weak(),
                );
                ui.add_space(6.0);
                egui::Grid::new("poll_diag_grid")
                    .num_columns(2)
                    .striped(true)
                    .spacing([16.0, 5.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Subsystem").small().weak());
                        ui.label(RichText::new("Duration").small().weak());
                        ui.end_row();
                        for gt in &snap.group_timings {
                            ui.label(RichText::new(&gt.group).small());
                            let col = if gt.poll_ms > 40.0 {
                                Color32::from_rgb(251, 191, 36)
                            } else {
                                Color32::from_rgb(34, 197, 94)
                            };
                            ui.label(RichText::new(format!("{:.2} ms", gt.poll_ms)).monospace().small().color(col));
                            ui.end_row();
                        }
                        ui.label(RichText::new("Total Cycle").small().strong());
                        ui.label(RichText::new(format!("{:.2} ms", snap.poll_duration_ms)).monospace().small().strong());
                        ui.end_row();
                    });
            });
        });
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

fn kv(ui: &mut Ui, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{k}:")).small().weak());
        ui.label(RichText::new(v).small().monospace().strong());
    });
}
