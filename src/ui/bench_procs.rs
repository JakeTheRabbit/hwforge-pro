use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::pro::bench::{BenchStressState, SavedBenchmarkRun};
use crate::ui::help_kb::{eli5_badge, Eli5Ext};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use egui::{Color32, RichText, Ui};
use egui_plot::{Bar, BarChart, Legend, Plot};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchSubView {
    SuiteGrid,
    CompareHistory,
    StressAndDiag,
}

pub struct BenchProcsUiState {
    pub bench: BenchStressState,
    pub sub_view: BenchSubView,
    pub selected_drive: String,
    pub lan_target_ip: String,
    pub save_label: String,
    pub save_notes: String,
    pub save_toast: Option<(String, Instant)>,
    pub compare_a_id: String,
    pub compare_b_id: String, // "LIVE" or saved run id
}

impl BenchProcsUiState {
    pub fn new(logical_cores: usize) -> Self {
        let bench = BenchStressState::new(logical_cores);
        let first_id = bench.saved_runs.first().map(|r| r.id.clone()).unwrap_or_default();
        Self {
            bench,
            sub_view: BenchSubView::SuiteGrid,
            selected_drive: "C:\\".to_string(),
            lan_target_ip: "127.0.0.1".to_string(),
            save_label: String::new(),
            save_notes: String::new(),
            save_toast: None,
            compare_a_id: first_id,
            compare_b_id: "LIVE".to_string(),
        }
    }
}

pub fn render_bench_procs(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
    p: M3Palette,
    state: &mut BenchProcsUiState,
) {
    // Auto-detect sensible default LAN IP once from active adapter
    if state.lan_target_ip == "127.0.0.1" {
        if let Some(ip) = inv.network_adapters.iter().find_map(|a| {
            a.ipv4_addresses.iter().find(|ip| !ip.starts_with("127.") && !ip.starts_with("169.254.")).cloned()
        }) {
            let parts: Vec<&str> = ip.split('.').collect();
            if parts.len() == 4 {
                state.lan_target_ip = format!("{}.{}.{}.1", parts[0], parts[1], parts[2]);
            }
        }
    }

    let live_run = state.bench.build_current_snapshot_run(
        "Current Live Session".to_string(),
        String::new(),
        inv,
    );
    let any_running = state.bench.any_running();
    let suite_running = state.bench.suite_running.load(Ordering::Relaxed);
    let suite_step = state.bench.suite_step.lock().unwrap().clone();

    // ─── Top Suite Header & Save Bar ──────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("FULL-SYSTEM BENCHMARK LAB (CPU • RAM • STORAGE • GPU • WI-FI • BLUETOOTH • LAN • WAN • OS)")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                m3_chip(
                    ui,
                    &format!("ForgeScore: {} / 10000", live_run.overall_score),
                    p.secondary_container,
                    p.on_secondary_container,
                );
                m3_chip(
                    ui,
                    &format!("{} Saved Runs", state.bench.saved_runs.len()),
                    p.surface_container_high,
                    p.on_surface_variant,
                );
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            let run_all_btn = egui::Button::new(
                RichText::new(if suite_running { "Running Suite..." } else { "Run Full 9-Domain Suite" })
                    .strong()
                    .color(p.on_primary),
            )
            .fill(p.primary);
            if ui
                .add_enabled(!any_running, run_all_btn)
                .eli5("bench_9domain")
                .clicked()
            {
                state.bench.start_full_suite(
                    inv,
                    snap,
                    state.selected_drive.clone(),
                    state.lan_target_ip.clone(),
                );
            }

            if suite_running {
                ui.spinner();
                ui.label(RichText::new(&suite_step).size(11.5).color(p.tertiary));
            } else if !suite_step.is_empty() {
                ui.label(RichText::new(&suite_step).size(11.5).color(p.success));
            }

            ui.separator();
            eli5_badge(ui, "bench_9domain");
            ui.label(RichText::new("Save Run:").size(11.5).color(p.on_surface_variant));
            ui.add(
                egui::TextEdit::singleline(&mut state.save_label)
                    .hint_text("Label (e.g. XMP 3200 / Wi-Fi 5GHz)...")
                    .desired_width(190.0),
            )
            .eli5_inline(
                "Save Benchmark Snapshot for Later Comparison",
                "Stores all 9 domain scores plus your hardware specs into %APPDATA%\\HWForge\\benchmarks.json under a custom label.",
                "Run once before an upgrade/tweak (e.g. 'Before XMP' or 'Old Router') and once after to see exact % speedups!",
                "Writes one local JSON record.",
            );
            if ui
                .add_enabled(live_run.overall_score > 0 && !any_running, egui::Button::new("Save Snapshot"))
                .eli5("bench_9domain")
                .clicked()
            {
                let lbl = if state.save_label.trim().is_empty() {
                    format!("Run #{}", state.bench.saved_runs.len() + 1)
                } else {
                    state.save_label.trim().to_string()
                };
                match state.bench.save_current_run(lbl, state.save_notes.trim().to_string(), inv) {
                    Ok(saved) => {
                        if state.compare_a_id.is_empty() {
                            state.compare_a_id = saved.id.clone();
                        }
                        state.save_label.clear();
                        state.save_notes.clear();
                        state.save_toast = Some((
                            format!("Saved '{}' (Score {}) to benchmarks.json", saved.label, saved.overall_score),
                            Instant::now(),
                        ));
                    }
                    Err(e) => {
                        state.save_toast = Some((format!("Save failed: {e}"), Instant::now()));
                    }
                }
            }
        });

        if let Some((ref msg, ts)) = state.save_toast {
            if ts.elapsed() < Duration::from_secs(6) {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(11.0).color(p.success));
            }
        }
    });

    ui.add_space(8.0);

    // ─── Sub-View Switcher ────────────────────────────────────────────────────
    ui.horizontal_wrapped(|ui| {
        for (sv, lbl, key) in [
            (BenchSubView::SuiteGrid, "All 9 Hardware & Network Tests", "bench_9domain"),
            (BenchSubView::CompareHistory, "Compare & Saved History", "bench_9domain"),
            (BenchSubView::StressAndDiag, "Thermal Stress Lab & Poll Timing", "bench_stress"),
        ] {
            let active = state.sub_view == sv;
            let btn = egui::Button::new(
                RichText::new(lbl)
                    .size(12.0)
                    .strong()
                    .color(if active { p.on_primary } else { p.on_surface_variant }),
            )
            .fill(if active { p.primary } else { p.surface_container_high });
            if ui.add(btn).eli5(key).clicked() {
                state.sub_view = sv;
            }
        }
    });

    ui.add_space(8.0);

    match state.sub_view {
        BenchSubView::SuiteGrid => render_suite_grid(ui, inv, snap, p, state),
        BenchSubView::CompareHistory => render_compare_history(ui, p, state, &live_run),
        BenchSubView::StressAndDiag => render_stress_and_diag(ui, inv, snap, temp_unit, p, state),
    }
}

fn render_suite_grid(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    p: M3Palette,
    state: &mut BenchProcsUiState,
) {
    let any_suite = state.bench.suite_running.load(Ordering::Relaxed);

    egui::ScrollArea::vertical().show(ui, |ui| {
        // ─── ROW 1: CPU, Memory, Storage ──────────────────────────────────────
        ui.columns(3, |cols| {
            // 1. CPU
            m3_card(&mut cols[0], p, "1. CPU COMPUTE & CRYPTO", |ui| {
                let running = state.bench.cpu_running.load(Ordering::Relaxed);
                ui.label(RichText::new("FP64 + INT64 Single/Multi-Core + 16 MB Hash Stream.").size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Benchmarking CPU..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run CPU Test")).clicked() {
                    state.bench.start_cpu_benchmark(inv.cpu.logical_processors);
                }
                if let Some(r) = state.bench.cpu_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Single-Core", &format!("{:.0} pts", r.single_core_score));
                    kv(ui, p, "Multi-Core", &format!("{:.0} pts ({}T)", r.multi_core_score, r.threads_used));
                    kv(ui, p, "Crypto Hash", &format!("{:.0} MB/s", r.crypto_hash_mbps));
                    kv(ui, p, "MP Scaling", &format!("{:.2}x", r.scaling_ratio));
                }
            });

            // 2. Memory
            m3_card(&mut cols[1], p, "2. MEMORY BANDWIDTH & LATENCY", |ui| {
                let running = state.bench.mem_running.load(Ordering::Relaxed);
                ui.label(RichText::new(format!("64 MB Read/Write/Copy + DRAM pointer-chase ({} MT/s).", inv.memory.configured_speed_mts)).size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Testing RAM..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run Memory Test")).clicked() {
                    state.bench.start_mem_benchmark();
                }
                if let Some(r) = state.bench.mem_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Seq Read / Write", &format!("{:.1} / {:.1} GB/s", r.read_gbps, r.write_gbps));
                    kv(ui, p, "Memory Copy", &format!("{:.1} GB/s", r.copy_gbps));
                    kv(ui, p, "Random Latency", &format!("{:.1} ns", r.random_latency_ns));
                }
            });

            // 3. Storage / Disk
            m3_card(&mut cols[2], p, "3. STORAGE SEQ & 4K IOPS", |ui| {
                let running = state.bench.disk_running.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Drive:").size(11.0).color(p.on_surface_variant));
                    egui::ComboBox::from_id_salt("bench_drive_cb")
                        .selected_text(&state.selected_drive)
                        .width(80.0)
                        .show_ui(ui, |ui| {
                            for v in &inv.volumes {
                                ui.selectable_value(&mut state.selected_drive, v.mount_point.clone(), &v.mount_point);
                            }
                            if inv.volumes.is_empty() {
                                ui.selectable_value(&mut state.selected_drive, "C:\\".to_string(), "C:\\");
                            }
                        });
                    if running {
                        ui.spinner();
                    } else if ui.add_enabled(!any_suite, egui::Button::new("Run Disk Test")).clicked() {
                        state.bench.start_disk_benchmark(state.selected_drive.clone());
                    }
                });
                if let Some(r) = state.bench.disk_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Seq Read / Write", &format!("{:.0} / {:.0} MB/s", r.seq_read_mbps, r.seq_write_mbps));
                    kv(ui, p, "4K Read / Write", &format!("{:.0} / {:.0} IOPS", r.rand_4k_read_iops, r.rand_4k_write_iops));
                    kv(ui, p, "Avg 4K Latency", &format!("{:.1} us", r.avg_4k_latency_us));
                }
            });
        });

        ui.add_space(8.0);

        // ─── ROW 2: GPU, Wi-Fi, Bluetooth ─────────────────────────────────────
        ui.columns(3, |cols| {
            // 4. GPU
            m3_card(&mut cols[0], p, "4. GPU COMPUTE & RASTER", |ui| {
                let running = state.bench.gpu_running.load(Ordering::Relaxed);
                ui.label(RichText::new("FP32 Shader/Matrix + 1080p RGBA Raster + Live NVML Clocks.").size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Benchmarking GPU..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run GPU Test")).clicked() {
                    state.bench.start_gpu_benchmark(inv, snap);
                }
                if let Some(r) = state.bench.gpu_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Raster Fill", &format!("{:.0} MPix/s", r.raster_mpix_s));
                    kv(ui, p, "FP32 Kernel", &format!("{:.1} GFLOPS", r.matrix_gflops));
                    kv(ui, p, "Clocks / Temp", &format!("{:.0} MHz • {:.0} C", r.core_clock_mhz, r.temp_c));
                }
            });

            // 5. Wi-Fi
            m3_card(&mut cols[1], p, "5. WI-FI 6E / 7 RF BENCHMARK", |ui| {
                let running = state.bench.wifi_running.load(Ordering::Relaxed);
                ui.label(RichText::new("Active WLAN scan latency, PHY link rate & channel cleanliness.").size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Scanning Wi-Fi RF..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run Wi-Fi Test")).clicked() {
                    state.bench.start_wifi_benchmark();
                }
                if let Some(r) = state.bench.wifi_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Scan Latency", &format!("{:.0} ms ({} APs)", r.scan_latency_ms, r.aps_detected));
                    kv(ui, p, "Strongest AP", &r.strongest_rssi_dbm.map(|v| format!("{v} dBm")).unwrap_or_else(|| "—".into()));
                    kv(ui, p, "Link Rx / Tx", &format!("{:.0} / {:.0} Mbps", r.connected_rx_mbps, r.connected_tx_mbps));
                    kv(ui, p, "Cleanest Ch", &format!("{}/100", r.best_channel_score));
                }
            });

            // 6. Bluetooth / BLE
            m3_card(&mut cols[2], p, "6. BLUETOOTH & BLE RADIO", |ui| {
                let running = state.bench.bt_running.load(Ordering::Relaxed);
                ui.label(RichText::new("Classic radio enum + 2.5s active BLE packet throughput.").size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Capturing BLE (2.5s)..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run Bluetooth Test")).clicked() {
                    state.bench.start_bt_benchmark();
                }
                if let Some(r) = state.bench.bt_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "BLE Capture", &format!("{:.1} pkts/s ({} devs)", r.ble_packets_per_sec, r.ble_devices_found));
                    kv(ui, p, "Strongest BLE", &r.strongest_ble_rssi.map(|v| format!("{v} dBm")).unwrap_or_else(|| "—".into()));
                    kv(ui, p, "Classic / Enum", &format!("{} paired ({:.0} ms)", r.classic_devices, r.classic_enum_ms));
                }
            });
        });

        ui.add_space(8.0);

        // ─── ROW 3: LAN, WAN, OS System ───────────────────────────────────────
        ui.columns(3, |cols| {
            // 7. LAN
            m3_card(&mut cols[0], p, "7. LAN GATEWAY PING & JITTER", |ui| {
                let running = state.bench.lan_running.load(Ordering::Relaxed);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut state.lan_target_ip).desired_width(105.0).hint_text("Gateway IP"));
                    if running {
                        ui.spinner();
                    } else if ui.add_enabled(!any_suite, egui::Button::new("Run LAN Test")).clicked() {
                        state.bench.start_lan_benchmark(state.lan_target_ip.clone());
                    }
                });
                if let Some(r) = state.bench.lan_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Avg / Min / Max", &format!("{:.2} / {:.2} / {:.2} ms", r.ping_avg_ms, r.ping_min_ms, r.ping_max_ms));
                    kv(ui, p, "Jitter / Loss", &format!("{:.2} ms • {:.0}%", r.jitter_ms, r.packet_loss_pct));
                    kv(ui, p, "ARP Resolve", &format!("{:.2} ms", r.arp_latency_ms));
                }
            });

            // 8. WAN
            m3_card(&mut cols[1], p, "8. WAN INTERNET SPEED & DNS", |ui| {
                let running = state.bench.wan_running.load(Ordering::Relaxed);
                ui.label(RichText::new("DNS resolve + 1.1.1.1 ping/jitter + Cloudflare 5 MB download.").size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Measuring WAN speed..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run WAN Test")).clicked() {
                    state.bench.start_wan_benchmark();
                }
                if let Some(r) = state.bench.wan_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Download", &format!("{:.1} Mbps", r.download_mbps));
                    kv(ui, p, "WAN Ping / Jitter", &format!("{:.1} ms / {:.1} ms", r.wan_ping_ms, r.wan_jitter_ms));
                    kv(ui, p, "DNS / TTFB", &format!("{:.1} ms / {:.0} ms", r.dns_ms, r.http_ttfb_ms));
                }
            });

            // 9. OS Responsiveness
            m3_card(&mut cols[2], p, "9. OS SCHEDULER & FS STAT", |ui| {
                let running = state.bench.sys_running.load(Ordering::Relaxed);
                ui.label(RichText::new("Win32 thread spawn latency, FS metadata ops & timer jitter.").size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                if running {
                    ui.horizontal(|ui| { ui.spinner(); ui.label("Testing OS latency..."); });
                } else if ui.add_enabled(!any_suite, egui::Button::new("Run OS Test")).clicked() {
                    state.bench.start_sys_benchmark(snap.poll_duration_ms);
                }
                if let Some(r) = state.bench.sys_result.lock().unwrap().clone() {
                    ui.separator();
                    kv(ui, p, "Thread Spawn", &format!("{:.1} us", r.thread_spawn_us));
                    kv(ui, p, "FS Stat Rate", &format!("{:.0} ops/s", r.fs_stat_ops_s));
                    kv(ui, p, "Timer Jitter", &format!("{:.0} us", r.timer_jitter_us));
                }
            });
        });
    });
}

fn render_compare_history(
    ui: &mut Ui,
    p: M3Palette,
    state: &mut BenchProcsUiState,
    live_run: &SavedBenchmarkRun,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        // ─── Side-by-Side Comparison Selector & Chart ─────────────────────────
        m3_card(ui, p, "SIDE-BY-SIDE BENCHMARK COMPARISON", |ui| {
            let runs = &state.bench.saved_runs;
            if runs.is_empty() && live_run.overall_score == 0 {
                ui.label(RichText::new("Run at least one benchmark and click 'Save Snapshot' to store and compare runs over time.").size(12.0).color(p.on_surface_variant));
                return;
            }

            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Baseline (A):").size(11.5).strong().color(p.on_surface_variant));
                let lbl_a = runs
                    .iter()
                    .find(|r| r.id == state.compare_a_id)
                    .map(|r| format!("{} ({})", r.label, r.overall_score))
                    .unwrap_or_else(|| "Current Live".to_string());
                egui::ComboBox::from_id_salt("cmp_a_cb")
                    .selected_text(lbl_a)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.compare_a_id, "LIVE".to_string(), format!("Current Live ({})", live_run.overall_score));
                        for r in runs {
                            ui.selectable_value(&mut state.compare_a_id, r.id.clone(), format!("{} — {} ({})", r.label, r.timestamp, r.overall_score));
                        }
                    });

                ui.add_space(12.0);
                ui.label(RichText::new("Compare (B):").size(11.5).strong().color(p.on_surface_variant));
                let lbl_b = if state.compare_b_id == "LIVE" {
                    format!("Current Live ({})", live_run.overall_score)
                } else {
                    runs.iter()
                        .find(|r| r.id == state.compare_b_id)
                        .map(|r| format!("{} ({})", r.label, r.overall_score))
                        .unwrap_or_else(|| "Select Run".to_string())
                };
                egui::ComboBox::from_id_salt("cmp_b_cb")
                    .selected_text(lbl_b)
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.compare_b_id, "LIVE".to_string(), format!("Current Live ({})", live_run.overall_score));
                        for r in runs {
                            ui.selectable_value(&mut state.compare_b_id, r.id.clone(), format!("{} — {} ({})", r.label, r.timestamp, r.overall_score));
                        }
                    });
            });

            let run_a = if state.compare_a_id == "LIVE" {
                live_run
            } else {
                runs.iter().find(|r| r.id == state.compare_a_id).unwrap_or(live_run)
            };
            let run_b = if state.compare_b_id == "LIVE" {
                live_run
            } else {
                runs.iter().find(|r| r.id == state.compare_b_id).unwrap_or(live_run)
            };

            ui.add_space(8.0);
            let cats = ["CPU", "RAM", "Disk", "GPU", "Wi-Fi", "BT", "LAN", "WAN", "OS"];
            let sa = [
                run_a.scores.cpu, run_a.scores.memory, run_a.scores.storage, run_a.scores.gpu,
                run_a.scores.wifi, run_a.scores.bluetooth, run_a.scores.lan, run_a.scores.wan, run_a.scores.system,
            ];
            let sb = [
                run_b.scores.cpu, run_b.scores.memory, run_b.scores.storage, run_b.scores.gpu,
                run_b.scores.wifi, run_b.scores.bluetooth, run_b.scores.lan, run_b.scores.wan, run_b.scores.system,
            ];

            Plot::new("bench_compare_bars")
                .height(210.0)
                .legend(Legend::default())
                .include_y(0.0)
                .include_y(105.0)
                .x_axis_formatter(move |mark, _range| {
                    let i = mark.value.round() as i64;
                    if (0..9).contains(&i) {
                        cats[i as usize].to_string()
                    } else {
                        String::new()
                    }
                })
                .show(ui, |plot_ui| {
                    let bars_a: Vec<Bar> = sa
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| Bar::new(i as f64 - 0.18, v).width(0.32))
                        .collect();
                    let bars_b: Vec<Bar> = sb
                        .iter()
                        .enumerate()
                        .map(|(i, &v)| Bar::new(i as f64 + 0.18, v).width(0.32))
                        .collect();
                    plot_ui.bar_chart(
                        BarChart::new(bars_a)
                            .name(format!("A: {}", run_a.label))
                            .color(Color32::from_rgb(161, 161, 170)),
                    );
                    plot_ui.bar_chart(
                        BarChart::new(bars_b)
                            .name(format!("B: {}", run_b.label))
                            .color(Color32::from_rgb(56, 189, 248)),
                    );
                });

            ui.add_space(8.0);
            egui::Grid::new("bench_delta_grid")
                .striped(true)
                .spacing([14.0, 4.0])
                .show(ui, |ui| {
                    for h in ["Metric", "Run A (Baseline)", "Run B (Compare)", "Delta (B vs A)"] {
                        ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                    }
                    ui.end_row();

                    let rows: Vec<(&str, Option<f64>, Option<f64>, &str, bool)> = vec![
                        ("Overall ForgeScore", Some(run_a.overall_score as f64), Some(run_b.overall_score as f64), "pts", true),
                        ("CPU Single-Core", run_a.cpu.as_ref().map(|x| x.single_core_score), run_b.cpu.as_ref().map(|x| x.single_core_score), "pts", true),
                        ("CPU Multi-Core", run_a.cpu.as_ref().map(|x| x.multi_core_score), run_b.cpu.as_ref().map(|x| x.multi_core_score), "pts", true),
                        ("RAM Seq Read", run_a.mem.as_ref().map(|x| x.read_gbps), run_b.mem.as_ref().map(|x| x.read_gbps), "GB/s", true),
                        ("RAM Random Latency", run_a.mem.as_ref().map(|x| x.random_latency_ns), run_b.mem.as_ref().map(|x| x.random_latency_ns), "ns", false),
                        ("Disk Seq Read", run_a.disk.as_ref().map(|x| x.seq_read_mbps), run_b.disk.as_ref().map(|x| x.seq_read_mbps), "MB/s", true),
                        ("Disk 4K Read IOPS", run_a.disk.as_ref().map(|x| x.rand_4k_read_iops), run_b.disk.as_ref().map(|x| x.rand_4k_read_iops), "IOPS", true),
                        ("GPU Raster Fill", run_a.gpu.as_ref().map(|x| x.raster_mpix_s), run_b.gpu.as_ref().map(|x| x.raster_mpix_s), "MPix/s", true),
                        ("Wi-Fi Scan Latency", run_a.wifi.as_ref().map(|x| x.scan_latency_ms), run_b.wifi.as_ref().map(|x| x.scan_latency_ms), "ms", false),
                        ("Bluetooth BLE Rate", run_a.bluetooth.as_ref().map(|x| x.ble_packets_per_sec), run_b.bluetooth.as_ref().map(|x| x.ble_packets_per_sec), "pkt/s", true),
                        ("LAN Ping Avg", run_a.lan.as_ref().map(|x| x.ping_avg_ms), run_b.lan.as_ref().map(|x| x.ping_avg_ms), "ms", false),
                        ("WAN Download", run_a.wan.as_ref().map(|x| x.download_mbps), run_b.wan.as_ref().map(|x| x.download_mbps), "Mbps", true),
                        ("WAN Ping", run_a.wan.as_ref().map(|x| x.wan_ping_ms), run_b.wan.as_ref().map(|x| x.wan_ping_ms), "ms", false),
                        ("OS Thread Spawn", run_a.system.as_ref().map(|x| x.thread_spawn_us), run_b.system.as_ref().map(|x| x.thread_spawn_us), "us", false),
                    ];

                    for (name, va, vb, unit, higher_better) in rows {
                        ui.label(RichText::new(name).size(11.0).strong().color(p.on_surface));
                        ui.label(
                            RichText::new(va.map(|v| format!("{v:.1} {unit}")).unwrap_or_else(|| "—".into()))
                                .size(11.0)
                                .monospace()
                                .color(p.on_surface_variant),
                        );
                        ui.label(
                            RichText::new(vb.map(|v| format!("{v:.1} {unit}")).unwrap_or_else(|| "—".into()))
                                .size(11.0)
                                .monospace()
                                .color(p.on_surface),
                        );
                        if let (Some(a), Some(b)) = (va, vb) {
                            if a.abs() > 1e-6 {
                                let pct = ((b - a) / a) * 100.0;
                                let improved = if higher_better { pct > 0.5 } else { pct < -0.5 };
                                let regressed = if higher_better { pct < -0.5 } else { pct > 0.5 };
                                let col = if improved {
                                    p.success
                                } else if regressed {
                                    p.error
                                } else {
                                    p.on_surface_variant
                                };
                                ui.label(RichText::new(format!("{pct:+.1}%")).size(11.0).strong().monospace().color(col));
                            } else {
                                ui.label(RichText::new("—").size(11.0).color(p.on_surface_variant));
                            }
                        } else {
                            ui.label(RichText::new("—").size(11.0).color(p.on_surface_variant));
                        }
                        ui.end_row();
                    }
                });
        });

        ui.add_space(10.0);

        // ─── Stored Runs Library ──────────────────────────────────────────────
        m3_card(ui, p, "SAVED BENCHMARK HISTORY (%APPDATA%\\HWForge\\benchmarks.json)", |ui| {
            let mut to_delete: Option<String> = None;
            if state.bench.saved_runs.is_empty() {
                ui.label(RichText::new("No saved benchmark runs yet.").size(11.5).color(p.on_surface_variant));
            } else {
                egui::Grid::new("saved_runs_grid")
                    .striped(true)
                    .spacing([12.0, 5.0])
                    .show(ui, |ui| {
                        for h in ["Label", "Timestamp", "ForgeScore", "Hardware", "Actions"] {
                            ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                        }
                        ui.end_row();
                        for r in &state.bench.saved_runs {
                            ui.label(RichText::new(&r.label).size(11.5).strong().color(p.on_surface));
                            ui.label(RichText::new(&r.timestamp).size(10.5).monospace().color(p.on_surface_variant));
                            ui.label(RichText::new(format!("{} pts", r.overall_score)).size(11.5).strong().monospace().color(p.tertiary));
                            ui.label(RichText::new(format!("{} • {}", r.ram_summary, r.gpu_model)).size(10.5).color(p.on_surface_variant));
                            ui.horizontal(|ui| {
                                if ui.small_button("Set A").clicked() {
                                    state.compare_a_id = r.id.clone();
                                }
                                if ui.small_button("Set B").clicked() {
                                    state.compare_b_id = r.id.clone();
                                }
                                if ui.small_button("Delete").clicked() {
                                    to_delete = Some(r.id.clone());
                                }
                            });
                            ui.end_row();
                        }
                    });
            }
            if let Some(id) = to_delete {
                state.bench.delete_saved_run(&id);
            }
        });
    });
}

fn render_stress_and_diag(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
    p: M3Palette,
    state: &mut BenchProcsUiState,
) {
    ui.columns(2, |cols| {
        m3_card(&mut cols[0], p, "CPU THERMAL & BOOST STRESS LAB", |ui| {
            let active = state.bench.stress_active.load(Ordering::Relaxed);
            ui.horizontal(|ui| {
                ui.label("Threads:");
                ui.add_enabled(
                    !active,
                    egui::Slider::new(&mut state.bench.stress_threads, 1..=inv.cpu.logical_processors.max(1)),
                );
            });
            ui.add_space(6.0);
            let btn = if active {
                egui::Button::new(RichText::new("Stop CPU Stress Test").strong().color(Color32::from_rgb(20, 20, 24))).fill(p.error)
            } else {
                egui::Button::new(RichText::new("Start CPU Stress Load").strong().color(p.on_primary)).fill(p.primary)
            };
            if ui.add(btn).clicked() {
                state.bench.toggle_stress();
            }
            ui.separator();
            let cpu_u = snap.readings.get("cpu_total_util").map(|r| r.current).unwrap_or(0.0);
            let clk = snap.readings.get("cpu_eff_clock").map(|r| r.current).unwrap_or(0.0);
            kv(ui, p, "Live CPU Load", &format!("{cpu_u:.1} %"));
            kv(ui, p, "Effective Clock", &format!("{clk:.0} MHz"));
            if let Some(gpu_t) = snap.readings.get("gpu0_temp") {
                kv(ui, p, "GPU Temp", &gpu_t.format_val_with_unit(gpu_t.current, temp_unit));
            }
            if active {
                if let Some(t0) = state.bench.stress_started_at {
                    let secs = t0.elapsed().as_secs_f64();
                    let mops = state.bench.stress_ops_counter.load(Ordering::Relaxed) as f64 / 1e6;
                    kv(ui, p, "Stress Elapsed", &format!("{secs:.1} s ({mops:.1}M ops)"));
                }
            }
        });

        m3_card(&mut cols[1], p, "TELEMETRY ENGINE POLL TIMING DIAGNOSTICS", |ui| {
            ui.label(RichText::new("Per-subsystem poll duration to spot slow hardware probes.").size(11.0).color(p.on_surface_variant));
            ui.add_space(6.0);
            egui::Grid::new("poll_diag_grid")
                .num_columns(2)
                .striped(true)
                .spacing([16.0, 5.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Subsystem").size(11.0).strong().color(p.on_surface_variant));
                    ui.label(RichText::new("Duration").size(11.0).strong().color(p.on_surface_variant));
                    ui.end_row();
                    for gt in &snap.group_timings {
                        ui.label(RichText::new(&gt.group).size(11.0).color(p.on_surface));
                        let col = if gt.poll_ms > 40.0 { p.warning } else { p.success };
                        ui.label(RichText::new(format!("{:.2} ms", gt.poll_ms)).size(11.0).monospace().color(col));
                        ui.end_row();
                    }
                    ui.label(RichText::new("Total Cycle").size(11.0).strong().color(p.on_surface));
                    ui.label(RichText::new(format!("{:.2} ms", snap.poll_duration_ms)).size(11.0).monospace().strong().color(p.tertiary));
                    ui.end_row();
                });
        });
    });
}

fn kv(ui: &mut Ui, p: M3Palette, k: &str, v: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{k}:")).size(11.0).color(p.on_surface_variant));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(v).size(11.0).monospace().strong().color(p.on_surface));
        });
    });
}
