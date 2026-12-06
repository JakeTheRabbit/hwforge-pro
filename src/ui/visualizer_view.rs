use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::pro::bench::{BenchStressState, SavedBenchmarkRun};
use crate::pro::bluetooth::{BluetoothScannerEngine, BtProtocol};
use crate::pro::flight_recorder::FlightRecorder;
use crate::pro::wifi::{WifiAnalyzerEngine, WifiBand};
use crate::ui::m3::{m3_card, m3_chip, m3_linear_progress, M3Palette};
use egui::{Color32, Pos2, RichText, Stroke, Ui, Vec2};
use egui_plot::{Bar, BarChart, Legend, Line, Plot, PlotPoints};
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VizSubView {
    AllInOne,
    ProcessesAndNet,
    WirelessAndStorage,
    BenchmarkRadar,
}

pub struct VisualizerUiState {
    pub sub_view: VizSubView,
    pub selected_baseline_idx: usize,
}

impl Default for VisualizerUiState {
    fn default() -> Self {
        Self {
            sub_view: VizSubView::AllInOne,
            selected_baseline_idx: 0,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_visualizer(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    flight_recorder: &Arc<RwLock<FlightRecorder>>,
    wifi: &WifiAnalyzerEngine,
    bluetooth: &BluetoothScannerEngine,
    bench: &BenchStressState,
    temp_unit: TemperatureUnit,
    p: M3Palette,
    st: &mut VisualizerUiState,
) {
    // ─── Top Visualizer Control Card ──────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("MISSION CONTROL VISUALIZER & UNIFIED GRAPHICS STUDIO")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let frames = flight_recorder.read().unwrap().frames.len();
                m3_chip(
                    ui,
                    &format!(
                        "{} Sensors • {} Procs • {} Flight Frames • {} Saved Benches",
                        snap.readings.len(),
                        snap.top_processes.len(),
                        frames,
                        bench.saved_runs.len()
                    ),
                    p.surface_container_high,
                    p.on_surface_variant,
                );
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            for (sv, lbl) in [
                (VizSubView::AllInOne, "All-In-One Telemetry"),
                (VizSubView::ProcessesAndNet, "Processes & Network"),
                (VizSubView::WirelessAndStorage, "Wireless, BLE & Storage"),
                (VizSubView::BenchmarkRadar, "Benchmark Radar & Trends"),
            ] {
                let active = st.sub_view == sv;
                let btn = egui::Button::new(
                    RichText::new(lbl)
                        .size(12.0)
                        .strong()
                        .color(if active { p.on_primary } else { p.on_surface_variant }),
                )
                .fill(if active { p.primary } else { p.surface_container_high });
                if ui.add(btn).clicked() {
                    st.sub_view = sv;
                }
            }
        });
    });

    ui.add_space(8.0);

    match st.sub_view {
        VizSubView::AllInOne => render_all_in_one(ui, inv, snap, flight_recorder, temp_unit, p),
        VizSubView::ProcessesAndNet => render_procs_and_net(ui, snap, p),
        VizSubView::WirelessAndStorage => render_wireless_and_storage(ui, inv, wifi, bluetooth, p),
        VizSubView::BenchmarkRadar => render_benchmark_radar(ui, inv, bench, p, st),
    }
}

fn render_all_in_one(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    flight_recorder: &Arc<RwLock<FlightRecorder>>,
    temp_unit: TemperatureUnit,
    p: M3Palette,
) {
    let fr = flight_recorder.read().unwrap();
    let cpu_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, f.cpu_util_pct])
        .collect();
    let gpu_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, f.gpu_util_pct.unwrap_or(0.0)])
        .collect();
    let ram_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, f.mem_load_pct])
        .collect();
    let temp_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, temp_unit.convert(f.gpu_temp_c.unwrap_or(0.0))])
        .collect();
    let power_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, f.gpu_power_w.unwrap_or(0.0)])
        .collect();
    let net_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, f.net_rx_kbps + f.net_tx_kbps])
        .collect();
    let disk_pts: Vec<[f64; 2]> = fr
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| [i as f64, (f.disk_read_mbs + f.disk_write_mbs) * 1024.0])
        .collect();
    drop(fr);

    egui::ScrollArea::vertical().show(ui, |ui| {
        // Row 1: Compute & Thermal Timeline + Per-Core Activity Bar Chart
        ui.columns(2, |cols| {
            m3_card(&mut cols[0], p, "COMPUTE, MEMORY & THERMAL TIMELINE", |ui| {
                Plot::new("viz_compute_timeline")
                    .height(220.0)
                    .legend(Legend::default())
                    .include_y(0.0)
                    .include_y(100.0)
                    .show(ui, |plot_ui| {
                        plot_ui.line(
                            Line::new(PlotPoints::from(cpu_pts))
                                .name("CPU Load %")
                                .color(Color32::from_rgb(56, 189, 248))
                                .width(2.0_f32),
                        );
                        plot_ui.line(
                            Line::new(PlotPoints::from(gpu_pts))
                                .name("GPU Load %")
                                .color(Color32::from_rgb(52, 211, 153))
                                .width(2.0_f32),
                        );
                        plot_ui.line(
                            Line::new(PlotPoints::from(ram_pts))
                                .name("RAM Used %")
                                .color(Color32::from_rgb(167, 139, 250))
                                .width(1.8_f32),
                        );
                        plot_ui.line(
                            Line::new(PlotPoints::from(temp_pts))
                                .name(format!("GPU Temp ({})", temp_unit.symbol()))
                                .color(Color32::from_rgb(251, 191, 36))
                                .width(1.8_f32),
                        );
                    });
            });

            m3_card(&mut cols[1], p, "PER-THREAD CPU LOAD (P-CORE VS E-CORE)", |ui| {
                let n = inv.cpu.logical_processors.min(32);
                let mut p_bars = Vec::new();
                let mut e_bars = Vec::new();
                for i in 0..n {
                    let util = snap
                        .readings
                        .get(&format!("cpu_t{i}_util"))
                        .map(|r| r.current)
                        .unwrap_or(0.0);
                    let is_e = inv
                        .cpu
                        .core_topology
                        .get(i)
                        .map(|t| t.efficiency_class == 0 && inv.cpu.is_hybrid)
                        .unwrap_or(false);
                    if is_e {
                        e_bars.push(Bar::new(i as f64, util).width(0.7));
                    } else {
                        p_bars.push(Bar::new(i as f64, util).width(0.7));
                    }
                }
                Plot::new("viz_per_core_bars")
                    .height(220.0)
                    .legend(Legend::default())
                    .include_y(0.0)
                    .include_y(100.0)
                    .show(ui, |plot_ui| {
                        plot_ui.bar_chart(
                            BarChart::new(p_bars)
                                .name("P-Core Threads")
                                .color(Color32::from_rgb(56, 189, 248)),
                        );
                        if !e_bars.is_empty() {
                            plot_ui.bar_chart(
                                BarChart::new(e_bars)
                                    .name("E-Core Threads")
                                    .color(Color32::from_rgb(52, 211, 153)),
                            );
                        }
                    });
            });
        });

        ui.add_space(8.0);

        // Row 2: Power & I/O Throughput + Resource Capacity Allocation
        ui.columns(2, |cols| {
            m3_card(&mut cols[0], p, "GPU POWER (W), NETWORK & DISK I/O (KB/s)", |ui| {
                Plot::new("viz_power_io_plot")
                    .height(210.0)
                    .legend(Legend::default())
                    .include_y(0.0)
                    .show(ui, |plot_ui| {
                        plot_ui.line(
                            Line::new(PlotPoints::from(power_pts))
                                .name("GPU Power (W)")
                                .color(Color32::from_rgb(251, 146, 60))
                                .width(2.0_f32),
                        );
                        plot_ui.line(
                            Line::new(PlotPoints::from(net_pts))
                                .name("Net Total (KB/s)")
                                .color(Color32::from_rgb(56, 189, 248))
                                .width(1.8_f32),
                        );
                        plot_ui.line(
                            Line::new(PlotPoints::from(disk_pts))
                                .name("Disk I/O (KB/s)")
                                .color(Color32::from_rgb(244, 114, 182))
                                .width(1.8_f32),
                        );
                    });
            });

            m3_card(&mut cols[1], p, "MEMORY, VRAM & STORAGE CAPACITY GAUGES", |ui| {
                let ram_pct = snap.readings.get("mem_load").map(|r| r.current).unwrap_or(0.0);
                let ram_used = snap.readings.get("mem_used").map(|r| r.current).unwrap_or(0.0) / 1024.0;
                let ram_tot = inv.memory.total_physical_bytes as f64 / 1073741824.0;
                m3_linear_progress(
                    ui,
                    p,
                    "System RAM",
                    ram_pct,
                    100.0,
                    &format!("{ram_used:.1} / {ram_tot:.1} GB ({ram_pct:.0}%)"),
                    Color32::from_rgb(167, 139, 250),
                );

                if let Some(gpu) = inv.gpus.iter().find(|g| g.nvml_available).or_else(|| inv.gpus.first()) {
                    let vram_used = snap.readings.get("gpu0_vram_used").map(|r| r.current).unwrap_or(0.0);
                    let vram_tot = gpu.dedicated_vram_mb.max(1) as f64;
                    m3_linear_progress(
                        ui,
                        p,
                        &format!("VRAM ({})", gpu.name),
                        vram_used,
                        vram_tot,
                        &format!("{vram_used:.0} / {vram_tot:.0} MB"),
                        Color32::from_rgb(56, 189, 248),
                    );
                }

                for vol in inv.volumes.iter().take(4) {
                    let tot = vol.total_bytes.max(1) as f64 / 1073741824.0;
                    let used = vol.total_bytes.saturating_sub(vol.free_bytes) as f64 / 1073741824.0;
                    let pct = (used / tot) * 100.0;
                    let col = if pct > 85.0 { p.error } else if pct > 65.0 { p.warning } else { p.success };
                    m3_linear_progress(
                        ui,
                        p,
                        &format!("Volume {} {}", vol.mount_point, vol.label),
                        pct,
                        100.0,
                        &format!("{used:.0} / {tot:.0} GB ({pct:.0}%)"),
                        col,
                    );
                }
            });
        });
    });
}

fn render_procs_and_net(ui: &mut Ui, snap: &TelemetrySnapshot, p: M3Palette) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.columns(2, |cols| {
            // Top 12 Processes by RAM (MB)
            m3_card(&mut cols[0], p, "TOP 12 MEMORY CONSUMERS (MB)", |ui| {
                let mut by_ram = snap.top_processes.clone();
                by_ram.sort_by(|a, b| b.memory_mb.partial_cmp(&a.memory_mb).unwrap_or(std::cmp::Ordering::Equal));
                let top: Vec<_> = by_ram.into_iter().take(12).collect();
                let labels: Vec<String> = top.iter().map(|x| x.name.clone()).collect();
                let bars: Vec<Bar> = top
                    .iter()
                    .enumerate()
                    .map(|(i, x)| Bar::new(i as f64, x.memory_mb).width(0.65).name(&x.name))
                    .collect();

                Plot::new("viz_top_ram_procs")
                    .height(260.0)
                    .x_axis_formatter(move |mark, _| {
                        let i = mark.value.round() as i64;
                        if i >= 0 && (i as usize) < labels.len() {
                            let s = &labels[i as usize];
                            if s.len() > 10 { format!("{}..", &s[..8]) } else { s.clone() }
                        } else {
                            String::new()
                        }
                    })
                    .show(ui, |plot_ui| {
                        plot_ui.bar_chart(
                            BarChart::new(bars)
                                .name("RAM (MB)")
                                .color(Color32::from_rgb(167, 139, 250)),
                        );
                    });
            });

            // Top 12 Processes by Energy / CPU Impact
            m3_card(&mut cols[1], p, "TOP 12 ENERGY IMPACT & CPU CONSUMERS", |ui| {
                let mut by_en = snap.top_processes.clone();
                by_en.sort_by(|a, b| b.energy_impact.partial_cmp(&a.energy_impact).unwrap_or(std::cmp::Ordering::Equal));
                let top: Vec<_> = by_en.into_iter().take(12).collect();
                let labels: Vec<String> = top.iter().map(|x| x.name.clone()).collect();
                let bars: Vec<Bar> = top
                    .iter()
                    .enumerate()
                    .map(|(i, x)| Bar::new(i as f64, x.energy_impact).width(0.65).name(&x.name))
                    .collect();

                Plot::new("viz_top_energy_procs")
                    .height(260.0)
                    .x_axis_formatter(move |mark, _| {
                        let i = mark.value.round() as i64;
                        if i >= 0 && (i as usize) < labels.len() {
                            let s = &labels[i as usize];
                            if s.len() > 10 { format!("{}..", &s[..8]) } else { s.clone() }
                        } else {
                            String::new()
                        }
                    })
                    .show(ui, |plot_ui| {
                        plot_ui.bar_chart(
                            BarChart::new(bars)
                                .name("Energy Score")
                                .color(Color32::from_rgb(251, 191, 36)),
                        );
                    });
            });
        });

        ui.add_space(8.0);

        // Sensor Group Breakdown & Poll Timings Chart
        m3_card(ui, p, "TELEMETRY SUBSYSTEM POLL DURATION (MS)", |ui| {
            let labels: Vec<String> = snap.group_timings.iter().map(|g| g.group.clone()).collect();
            let bars: Vec<Bar> = snap
                .group_timings
                .iter()
                .enumerate()
                .map(|(i, g)| Bar::new(i as f64, g.poll_ms).width(0.55).name(&g.group))
                .collect();
            Plot::new("viz_poll_bars")
                .height(180.0)
                .x_axis_formatter(move |mark, _| {
                    let i = mark.value.round() as i64;
                    if i >= 0 && (i as usize) < labels.len() {
                        labels[i as usize].clone()
                    } else {
                        String::new()
                    }
                })
                .show(ui, |plot_ui| {
                    plot_ui.bar_chart(
                        BarChart::new(bars)
                            .name("Poll Time (ms)")
                            .color(Color32::from_rgb(52, 211, 153)),
                    );
                });
        });
    });
}

fn render_wireless_and_storage(
    ui: &mut Ui,
    inv: &SystemInventory,
    wifi: &WifiAnalyzerEngine,
    bluetooth: &BluetoothScannerEngine,
    p: M3Palette,
) {
    let wsnap = wifi.state.read().unwrap().clone();
    let bsnap = bluetooth.state.read().unwrap().clone();

    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.columns(2, |cols| {
            // Wi-Fi AP RSSI & Band Breakdown
            m3_card(&mut cols[0], p, "WI-FI ACCESS POINTS SIGNAL QUALITY (LIVE)", |ui| {
                if wsnap.networks.is_empty() {
                    ui.label(RichText::new("No Wi-Fi scan data yet — click below to run a quick scan.").size(11.5).color(p.on_surface_variant));
                    if ui.button("Scan Wi-Fi Now").clicked() {
                        wifi.trigger_scan_async(true);
                    }
                } else {
                    let c24 = wsnap.networks.iter().filter(|n| n.band == WifiBand::Band24Ghz).count();
                    let c5 = wsnap.networks.iter().filter(|n| n.band == WifiBand::Band5Ghz).count();
                    let c6 = wsnap.networks.iter().filter(|n| n.band == WifiBand::Band6Ghz).count();
                    ui.horizontal(|ui| {
                        m3_chip(ui, &format!("2.4 GHz: {c24}"), p.surface_container_high, p.on_surface);
                        m3_chip(ui, &format!("5 GHz: {c5}"), p.surface_container_high, p.tertiary);
                        m3_chip(ui, &format!("6 GHz: {c6}"), p.surface_container_high, p.success);
                    });
                    ui.add_space(6.0);
                    let top: Vec<_> = wsnap.networks.iter().take(12).collect();
                    let labels: Vec<String> = top.iter().map(|n| n.ssid.clone()).collect();
                    let bars: Vec<Bar> = top
                        .iter()
                        .enumerate()
                        .map(|(i, n)| Bar::new(i as f64, n.signal_quality as f64).width(0.6).name(&n.ssid))
                        .collect();
                    Plot::new("viz_wifi_bars")
                        .height(210.0)
                        .include_y(0.0)
                        .include_y(100.0)
                        .x_axis_formatter(move |mark, _| {
                            let i = mark.value.round() as i64;
                            if i >= 0 && (i as usize) < labels.len() {
                                let s = &labels[i as usize];
                                if s.len() > 10 { format!("{}..", &s[..8]) } else { s.clone() }
                            } else {
                                String::new()
                            }
                        })
                        .show(ui, |plot_ui| {
                            plot_ui.bar_chart(
                                BarChart::new(bars)
                                    .name("Signal Quality %")
                                    .color(Color32::from_rgb(56, 189, 248)),
                            );
                        });
                }
            });

            // Bluetooth & BLE Signal Distribution
            m3_card(&mut cols[1], p, "BLUETOOTH & BLE SIGNAL DISTRIBUTION (LIVE)", |ui| {
                if bsnap.devices.is_empty() {
                    ui.label(RichText::new("No Bluetooth devices scanned yet — start live BLE scan below.").size(11.5).color(p.on_surface_variant));
                    if ui.button("Start BLE Scan").clicked() {
                        bluetooth.refresh_classic_and_radios_async(false);
                        bluetooth.start_ble_watcher();
                    }
                } else {
                    let ble = bsnap.devices.iter().filter(|d| d.protocol != BtProtocol::Classic).count();
                    let cls = bsnap.devices.iter().filter(|d| d.protocol != BtProtocol::Ble).count();
                    ui.horizontal(|ui| {
                        m3_chip(ui, &format!("BLE: {ble}"), p.surface_container_high, p.tertiary);
                        m3_chip(ui, &format!("Classic: {cls}"), p.surface_container_high, p.on_surface);
                        m3_chip(ui, &format!("Packets: {}", bsnap.ble_packets_total), p.surface_container_high, p.success);
                    });
                    ui.add_space(6.0);
                    let top: Vec<_> = bsnap.devices.iter().filter(|d| d.rssi_dbm.is_some()).take(12).collect();
                    let labels: Vec<String> = top.iter().map(|d| d.name.clone()).collect();
                    let bars: Vec<Bar> = top
                        .iter()
                        .enumerate()
                        .map(|(i, d)| {
                            let strength = (d.rssi_dbm.unwrap_or(-100) + 100).clamp(0, 100) as f64;
                            Bar::new(i as f64, strength).width(0.6).name(&d.name)
                        })
                        .collect();
                    Plot::new("viz_bt_bars")
                        .height(210.0)
                        .include_y(0.0)
                        .include_y(100.0)
                        .x_axis_formatter(move |mark, _| {
                            let i = mark.value.round() as i64;
                            if i >= 0 && (i as usize) < labels.len() {
                                let s = &labels[i as usize];
                                if s.len() > 10 { format!("{}..", &s[..8]) } else { s.clone() }
                            } else {
                                String::new()
                            }
                        })
                        .show(ui, |plot_ui| {
                            plot_ui.bar_chart(
                                BarChart::new(bars)
                                    .name("BLE Signal (RSSI+100)")
                                    .color(Color32::from_rgb(52, 211, 153)),
                            );
                        });
                }
            });
        });

        ui.add_space(8.0);

        // Hardware Inventory Distribution (PCI / USB / Drives / Audio / NICs)
        m3_card(ui, p, "HARDWARE INVENTORY & STORAGE VOLUME BREAKDOWN", |ui| {
            let mut by_bus: BTreeMap<&str, usize> = BTreeMap::new();
            by_bus.insert("PCI/PCIe", inv.pci_devices.len());
            by_bus.insert("USB", inv.usb_devices.len());
            by_bus.insert("Drives", inv.drives.len());
            by_bus.insert("Monitors", inv.monitors.len());
            by_bus.insert("Network", inv.network_adapters.len());
            by_bus.insert("Audio", inv.audio_devices.len());

            let labels: Vec<&str> = by_bus.keys().copied().collect();
            let bars: Vec<Bar> = by_bus
                .values()
                .enumerate()
                .map(|(i, &c)| Bar::new(i as f64, c as f64).width(0.55))
                .collect();

            Plot::new("viz_hw_inventory_bars")
                .height(175.0)
                .x_axis_formatter(move |mark, _| {
                    let i = mark.value.round() as i64;
                    if i >= 0 && (i as usize) < labels.len() {
                        labels[i as usize].to_string()
                    } else {
                        String::new()
                    }
                })
                .show(ui, |plot_ui| {
                    plot_ui.bar_chart(
                        BarChart::new(bars)
                            .name("Detected Hardware Devices")
                            .color(Color32::from_rgb(251, 191, 36)),
                    );
                });
        });
    });
}

fn render_benchmark_radar(
    ui: &mut Ui,
    inv: &SystemInventory,
    bench: &BenchStressState,
    p: M3Palette,
    st: &mut VisualizerUiState,
) {
    let live_run = bench.build_current_snapshot_run("Current Live".into(), String::new(), inv);
    let baseline: Option<&SavedBenchmarkRun> = bench.saved_runs.get(st.selected_baseline_idx);

    ui.columns(2, |cols| {
        // Left: 9-Axis Spider / Radar Polygon Chart
        m3_card(&mut cols[0], p, "9-DOMAIN SYSTEM PERFORMANCE RADAR", |ui| {
            if !bench.saved_runs.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Overlay Saved Baseline:").size(11.0).color(p.on_surface_variant));
                    let sel_txt = baseline.map(|b| b.label.clone()).unwrap_or_else(|| "None".into());
                    egui::ComboBox::from_id_salt("viz_radar_base_cb")
                        .selected_text(sel_txt)
                        .width(180.0)
                        .show_ui(ui, |ui| {
                            for (i, r) in bench.saved_runs.iter().enumerate() {
                                ui.selectable_value(&mut st.selected_baseline_idx, i, format!("{} ({})", r.label, r.overall_score));
                            }
                        });
                });
                ui.add_space(6.0);
            }
            draw_9axis_radar(ui, p, &live_run, baseline);
        });

        // Right: Historical ForgeScore Trend Across Saved Runs
        m3_card(&mut cols[1], p, "HISTORICAL BENCHMARK SCORE TREND", |ui| {
            if bench.saved_runs.is_empty() {
                ui.label(
                    RichText::new("Save benchmark snapshots in the Benchmarks tab to track your system's ForgeScore history over time.")
                        .size(11.5)
                        .color(p.on_surface_variant),
                );
            } else {
                // Reverse so oldest is left, newest is right
                let ordered: Vec<&SavedBenchmarkRun> = bench.saved_runs.iter().rev().collect();
                let labels: Vec<String> = ordered.iter().map(|r| r.label.clone()).collect();
                let pts: Vec<[f64; 2]> = ordered
                    .iter()
                    .enumerate()
                    .map(|(i, r)| [i as f64, r.overall_score as f64])
                    .collect();

                Plot::new("viz_bench_trend")
                    .height(310.0)
                    .legend(Legend::default())
                    .include_y(0.0)
                    .include_y(10000.0)
                    .x_axis_formatter(move |mark, _| {
                        let i = mark.value.round() as i64;
                        if i >= 0 && (i as usize) < labels.len() {
                            labels[i as usize].clone()
                        } else {
                            String::new()
                        }
                    })
                    .show(ui, |plot_ui| {
                        plot_ui.line(
                            Line::new(PlotPoints::from(pts))
                                .name("Overall ForgeScore")
                                .color(Color32::from_rgb(56, 189, 248))
                                .width(2.5_f32),
                        );
                    });
            }
        });
    });
}

fn draw_9axis_radar(
    ui: &mut Ui,
    p: M3Palette,
    live: &SavedBenchmarkRun,
    baseline: Option<&SavedBenchmarkRun>,
) {
    let desired = Vec2::new(ui.available_width().max(280.0), 310.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.surface_container_low);
    let center = rect.center();
    let max_r = (rect.width().min(rect.height()) * 0.38).max(60.0);

    let axes = ["CPU", "RAM", "Disk", "GPU", "Wi-Fi", "BT", "LAN", "WAN", "OS"];
    let n = axes.len();

    let angle_for = |i: usize| -> f32 {
        -std::f32::consts::FRAC_PI_2 + (i as f32) * (std::f32::consts::TAU / n as f32)
    };

    // Grid rings (25, 50, 75, 100)
    for ring in [0.25f32, 0.50, 0.75, 1.0] {
        let mut pts = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let a = angle_for(i % n);
            pts.push(Pos2::new(center.x + a.cos() * max_r * ring, center.y + a.sin() * max_r * ring));
        }
        painter.add(egui::Shape::line(pts, Stroke::new(0.8_f32, p.outline_variant)));
    }

    // Spokes + Axis labels
    for (i, &lbl) in axes.iter().enumerate() {
        let a = angle_for(i);
        let tip = Pos2::new(center.x + a.cos() * max_r, center.y + a.sin() * max_r);
        painter.line_segment([center, tip], Stroke::new(0.7_f32, p.outline_variant));
        let lpos = Pos2::new(center.x + a.cos() * (max_r + 18.0), center.y + a.sin() * (max_r + 18.0));
        painter.text(lpos, egui::Align2::CENTER_CENTER, lbl, egui::FontId::monospace(10.5), p.on_surface_variant);
    }

    let scores_vec = |r: &SavedBenchmarkRun| -> [f64; 9] {
        [
            r.scores.cpu, r.scores.memory, r.scores.storage, r.scores.gpu,
            r.scores.wifi, r.scores.bluetooth, r.scores.lan, r.scores.wan, r.scores.system,
        ]
    };

    // Draw saved baseline polygon first (muted amber)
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

    // Draw live polygon (bright sky)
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
            egui::FontId::proportional(11.5),
            p.on_surface_variant,
        );
    }
}
