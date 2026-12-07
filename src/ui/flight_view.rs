use crate::model::{AppConfig, FlightFrame, SystemInventory, TemperatureUnit};
use crate::pro::flight_recorder::FlightRecorder;
use crate::ui::help_kb::Eli5Ext;
use egui::{Color32, CornerRadius, RichText, Stroke, Ui};
use egui_plot::{Legend, Line, Plot, PlotPoints, VLine};
use std::sync::{Arc, RwLock};

pub struct FlightViewState {
    pub live_follow: bool,
    pub scrub_idx: usize,
    pub loaded_trace_frames: Option<(String, Vec<FlightFrame>)>,
    pub file_path_input: String,
    pub status_msg: Option<String>,
}

impl Default for FlightViewState {
    fn default() -> Self {
        Self {
            live_follow: true,
            scrub_idx: 0,
            loaded_trace_frames: None,
            file_path_input: "capture.hwtrace".to_string(),
            status_msg: None,
        }
    }
}

pub fn render_flight_recorder(
    ui: &mut Ui,
    inv: &SystemInventory,
    recorder: &Arc<RwLock<FlightRecorder>>,
    config: &Arc<RwLock<AppConfig>>,
    temp_unit: TemperatureUnit,
    state: &mut FlightViewState,
) {
    // Top Control Bar
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new("📼 FLIGHT RECORDER (TMOG PRO TIME-TRAVEL TELEMETRY)")
                .strong()
                .color(ui.visuals().selection.bg_fill),
        );
        ui.separator();

        let mut rec_en = config.read().unwrap().flight_recorder_enabled;
        if ui
            .checkbox(&mut rec_en, "⏺ Record Live Ring (up to 3600s)")
            .eli5("flight_recorder")
            .changed()
        {
            let mut c = config.write().unwrap();
            c.flight_recorder_enabled = rec_en;
            let _ = c.save();
        }

        if ui
            .button("🗑 Clear Buffer")
            .eli5_inline(
                "Clear Flight Recorder Memory",
                "Erases all recorded timeline frames in memory and starts recording fresh from right now.",
                "Useful before starting a clean game or benchmark session.",
                "Clears in-RAM ring buffer only — does not delete saved .hwtrace files on disk.",
            )
            .clicked()
        {
            recorder.write().unwrap().clear();
            state.loaded_trace_frames = None;
            state.scrub_idx = 0;
            state.live_follow = true;
        }

        ui.separator();
        ui.add(egui::TextEdit::singleline(&mut state.file_path_input).desired_width(160.0))
            .eli5("flight_recorder");
        if ui.button("💾 Save .hwtrace").eli5("flight_recorder").clicked() {
            let rec = recorder.read().unwrap();
            match rec.save_trace(state.file_path_input.trim(), inv) {
                Ok(n) => state.status_msg = Some(format!("✅ Saved {n} frames -> {}", state.file_path_input)),
                Err(e) => state.status_msg = Some(format!("❌ {e}")),
            }
        }
        if ui.button("📂 Load .hwtrace").eli5("flight_recorder").clicked() {
            match FlightRecorder::load_trace(state.file_path_input.trim()) {
                Ok(tf) => {
                    let count = tf.frames.len();
                    state.status_msg = Some(format!("✅ Loaded {count} frames from {} ({})", tf.hostname, tf.cpu_brand));
                    state.loaded_trace_frames = Some((tf.hostname, tf.frames));
                    state.live_follow = false;
                    state.scrub_idx = 0;
                }
                Err(e) => state.status_msg = Some(format!("❌ {e}")),
            }
        }
        if state.loaded_trace_frames.is_some() && ui.button("↩ Return to Live").clicked() {
            state.loaded_trace_frames = None;
            state.live_follow = true;
        }
    });

    if let Some(ref msg) = state.status_msg {
        ui.label(RichText::new(msg).small());
    }
    ui.separator();

    let live_frames: Vec<FlightFrame> = if state.loaded_trace_frames.is_none() {
        recorder.read().unwrap().frames.iter().cloned().collect()
    } else {
        Vec::new()
    };

    let frames: &[FlightFrame] = match &state.loaded_trace_frames {
        Some((_, f)) => f.as_slice(),
        None => live_frames.as_slice(),
    };

    if frames.is_empty() {
        ui.label("Waiting for Flight Recorder frames...");
        return;
    }

    let max_idx = frames.len() - 1;
    if state.live_follow && state.loaded_trace_frames.is_none() {
        state.scrub_idx = max_idx;
    } else {
        state.scrub_idx = state.scrub_idx.min(max_idx);
    }

    // Scrubber Controls
    ui.horizontal_wrapped(|ui| {
        if ui.button("⏮ Start").clicked() {
            state.live_follow = false;
            state.scrub_idx = 0;
        }
        if ui.button("⏪ -10").clicked() {
            state.live_follow = false;
            state.scrub_idx = state.scrub_idx.saturating_sub(10);
        }
        if ui.button("◀ -1").clicked() {
            state.live_follow = false;
            state.scrub_idx = state.scrub_idx.saturating_sub(1);
        }
        if ui.button("+1 ▶").clicked() {
            state.live_follow = false;
            state.scrub_idx = (state.scrub_idx + 1).min(max_idx);
        }
        if ui.button("+10 ⏩").clicked() {
            state.live_follow = false;
            state.scrub_idx = (state.scrub_idx + 10).min(max_idx);
        }
        if state.loaded_trace_frames.is_none() {
            let live_lbl = if state.live_follow { "● LIVE" } else { "⏭ Jump to Live" };
            if ui.selectable_label(state.live_follow, RichText::new(live_lbl).strong()).clicked() {
                state.live_follow = true;
                state.scrub_idx = max_idx;
            }
        }

        ui.separator();
        let mut idx = state.scrub_idx;
        if ui
            .add(
                egui::Slider::new(&mut idx, 0..=max_idx)
                    .text(format!("Frame {}/{}", state.scrub_idx + 1, frames.len())),
            )
            .changed()
        {
            state.live_follow = false;
            state.scrub_idx = idx;
        }
    });

    let cur = &frames[state.scrub_idx];
    ui.label(
        RichText::new(format!(
            "Inspecting: {} (t = {:.1}s){}",
            cur.timestamp.format("%Y-%m-%d %H:%M:%S"),
            cur.elapsed_secs,
            if cur.paused_gap { "  [AFTER PAUSE GAP]" } else { "" }
        ))
        .monospace()
        .strong(),
    );

    // Timeline Plot with genuine gap splits (TMOG precision rule: never draw lines through paused gaps!)
    let mut cpu_segs: Vec<Vec<[f64; 2]>> = vec![Vec::new()];
    let mut gpu_segs: Vec<Vec<[f64; 2]>> = vec![Vec::new()];
    let mut mem_segs: Vec<Vec<[f64; 2]>> = vec![Vec::new()];
    let mut gtemp_segs: Vec<Vec<[f64; 2]>> = vec![Vec::new()];

    for (i, f) in frames.iter().enumerate() {
        let x = i as f64;
        if f.paused_gap {
            cpu_segs.push(Vec::new());
            gpu_segs.push(Vec::new());
            mem_segs.push(Vec::new());
            gtemp_segs.push(Vec::new());
        }
        cpu_segs.last_mut().unwrap().push([x, f.cpu_util_pct]);
        mem_segs.last_mut().unwrap().push([x, f.mem_load_pct]);
        if let Some(gu) = f.gpu_util_pct {
            gpu_segs.last_mut().unwrap().push([x, gu]);
        }
        if let Some(gt) = f.gpu_temp_c {
            gtemp_segs.last_mut().unwrap().push([x, temp_unit.convert(gt)]);
        }
    }

    Plot::new("flight_recorder_timeline")
        .height(210.0)
        .legend(Legend::default())
        .x_axis_label("Recorded Frame Index")
        .show(ui, |plot_ui| {
            for (s, seg) in cpu_segs.into_iter().enumerate() {
                if !seg.is_empty() {
                    let mut l = Line::new(PlotPoints::from(seg)).color(Color32::from_rgb(56, 189, 248)).width(2.0_f32);
                    if s == 0 { l = l.name("CPU Load (%)"); }
                    plot_ui.line(l);
                }
            }
            for (s, seg) in gpu_segs.into_iter().enumerate() {
                if !seg.is_empty() {
                    let mut l = Line::new(PlotPoints::from(seg)).color(Color32::from_rgb(34, 197, 94)).width(2.0_f32);
                    if s == 0 { l = l.name("GPU Load (%)"); }
                    plot_ui.line(l);
                }
            }
            for (s, seg) in mem_segs.into_iter().enumerate() {
                if !seg.is_empty() {
                    let mut l = Line::new(PlotPoints::from(seg)).color(Color32::from_rgb(168, 85, 247)).width(1.6_f32);
                    if s == 0 { l = l.name("RAM Load (%)"); }
                    plot_ui.line(l);
                }
            }
            for (s, seg) in gtemp_segs.into_iter().enumerate() {
                if !seg.is_empty() {
                    let mut l = Line::new(PlotPoints::from(seg)).color(Color32::from_rgb(245, 158, 11)).width(1.6_f32);
                    if s == 0 { l = l.name(format!("GPU Temp ({})", temp_unit.symbol())); }
                    plot_ui.line(l);
                }
            }
            plot_ui.vline(
                VLine::new(state.scrub_idx as f64)
                    .color(Color32::from_rgb(244, 63, 94))
                    .width(2.0_f32),
            );
        });

    ui.add_space(8.0);

    // Synchronized Telemetry Snapshot + Top Processes at Scrubbed Frame!
    ui.columns(2, |cols| {
        box_frame(&mut cols[0], "SNAPSHOT AT SELECTED FRAME", |ui| {
            kv(ui, "CPU Load / Clock", &format!("{:.1}% • {:.0} MHz", cur.cpu_util_pct, cur.cpu_clock_mhz));
            kv(
                ui,
                "GPU Temp / Load",
                &format!(
                    "{} • {}",
                    cur.gpu_temp_c
                        .map(|t| format!("{:.1} {}", temp_unit.convert(t), temp_unit.symbol()))
                        .unwrap_or_else(|| "Unavailable".into()),
                    cur.gpu_util_pct
                        .map(|u| format!("{u:.0}%"))
                        .unwrap_or_else(|| "Unavailable".into())
                ),
            );
            kv(
                ui,
                "GPU Power / VRAM",
                &format!(
                    "{} • {}",
                    cur.gpu_power_w.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "Unavailable".into()),
                    cur.gpu_vram_mb.map(|m| format!("{m:.0} MB")).unwrap_or_else(|| "Unavailable".into())
                ),
            );
            kv(ui, "RAM Pressure", &format!("{:.1}%", cur.mem_load_pct));
            kv(ui, "Disk Read / Write", &format!("{:.2} / {:.2} MB/s", cur.disk_read_mbs, cur.disk_write_mbs));
            kv(ui, "Network DL / UL", &format!("{:.1} / {:.1} KB/s", cur.net_rx_kbps, cur.net_tx_kbps));
        });

        box_frame(&mut cols[1], "WHO CAUSED THE SPIKE? (PROCESSES AT THIS EXACT FRAME)", |ui| {
            egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                egui::Grid::new("flight_procs_grid")
                    .num_columns(5)
                    .striped(true)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Process").small().weak());
                        ui.label(RichText::new("PID").small().weak());
                        ui.label(RichText::new("CPU").small().weak());
                        ui.label(RichText::new("RAM").small().weak());
                        ui.label(RichText::new("I/O KB/s").small().weak());
                        ui.end_row();
                        for p in &cur.top_processes {
                            ui.label(RichText::new(&p.name).small().strong());
                            ui.label(RichText::new(p.pid.to_string()).monospace().small().weak());
                            ui.label(RichText::new(format!("{:.1}%", p.cpu_pct)).monospace().small());
                            ui.label(RichText::new(format!("{:.0}M", p.memory_mb)).monospace().small());
                            ui.label(RichText::new(format!("{:.0}", p.io_read_kbps + p.io_write_kbps)).monospace().small().weak());
                            ui.end_row();
                        }
                    });
            });
        });
    });
}

fn box_frame(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui)) {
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
