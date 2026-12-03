use crate::model::{AppConfig, TelemetrySnapshot};
use egui::{Color32, Context, CornerRadius, RichText, Stroke, Vec2, ViewportBuilder, ViewportId};
use std::sync::{Arc, RwLock};

/// Renders the unlimited always-on-top translucent Floating OSD HUD window.
pub fn render_osd_viewport(
    ctx: &Context,
    snap: &TelemetrySnapshot,
    config: &Arc<RwLock<AppConfig>>,
) {
    let (visible, opacity, font_size, show_minmax, temp_unit) = {
        let c = config.read().unwrap();
        (c.osd_visible, c.osd_opacity, c.osd_font_size, c.osd_show_minmax, c.temp_unit)
    };
    if !visible {
        return;
    }

    let pinned: Vec<_> = snap
        .readings_order
        .iter()
        .filter_map(|id| snap.readings.get(id))
        .filter(|r| r.pinned_osd)
        .collect();

    let row_h = (font_size + 8.0).max(18.0);
    let width = if show_minmax { 370.0 } else { 300.0 };
    let est_height = (56.0 + pinned.len() as f32 * row_h).clamp(110.0, 680.0);

    ctx.show_viewport_immediate(
        ViewportId::from_hash_of("hwforge_osd_hud"),
        ViewportBuilder::default()
            .with_title("HWForge Pro OSD HUD")
            .with_always_on_top()
            .with_decorations(false)
            .with_transparent(true)
            .with_inner_size(Vec2::new(width, est_height)),
        |ctx, _class| {
            let alpha = (opacity.clamp(0.3, 1.0) * 255.0) as u8;
            let frame = egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(9, 13, 22, alpha))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(56, 189, 248, 180)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(10.0);

            egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                let header_resp = ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("⚡ HWFORGE OSD ({} • Unlimited)", pinned.len()))
                            .size(11.0)
                            .strong()
                            .color(Color32::from_rgb(56, 189, 248)),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("✕").clicked() {
                            let mut c = config.write().unwrap();
                            c.osd_visible = false;
                            let _ = c.save();
                        }
                    });
                });
                if header_resp.response.interact(egui::Sense::drag()).dragged() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                ui.separator();
                if pinned.is_empty() {
                    ui.label(RichText::new("Pin any sensor from the Sensors tab (📌).").small().weak());
                } else {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for r in &pinned {
                            ui.horizontal(|ui| {
                                let col = if r.alert_active {
                                    Color32::from_rgb(248, 113, 113)
                                } else {
                                    Color32::from_rgb(226, 232, 240)
                                };
                                ui.label(RichText::new(&r.label).size(font_size).color(col));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if show_minmax {
                                        ui.label(
                                            RichText::new(format!(
                                                "[{} / {}]",
                                                r.format_val_with_unit(r.min, temp_unit),
                                                r.format_val_with_unit(r.max, temp_unit)
                                            ))
                                            .size((font_size - 2.0).max(9.0))
                                            .monospace()
                                            .weak(),
                                        );
                                    }
                                    ui.label(
                                        RichText::new(r.format_val_with_unit(r.current, temp_unit))
                                            .size(font_size)
                                            .monospace()
                                            .strong()
                                            .color(Color32::from_rgb(56, 189, 248)),
                                    );
                                });
                            });
                        }
                    });
                }
            });
        },
    );
}
