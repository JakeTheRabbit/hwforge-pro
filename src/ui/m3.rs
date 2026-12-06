use crate::model::UiTheme;
use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Style, Ui, Vec2, Visuals};

/// shadcn/ui Design System Color Tokens (`https://ui.shadcn.com` — Zinc / Neutral base).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct M3Palette {
    pub surface: Color32,                   // --background
    pub surface_container_low: Color32,     // --sidebar / subtle panel
    pub surface_container: Color32,         // --card
    pub surface_container_high: Color32,    // --muted
    pub surface_container_highest: Color32, // --secondary / --accent
    pub primary: Color32,                   // --primary
    pub on_primary: Color32,                // --primary-foreground
    pub primary_container: Color32,         // badge / highlighted container
    pub on_primary_container: Color32,      // text on primary_container
    pub secondary_container: Color32,       // --accent / active nav item
    pub on_secondary_container: Color32,    // --accent-foreground
    pub tertiary: Color32,                  // chart/data accent
    pub on_surface: Color32,                // --foreground
    pub on_surface_variant: Color32,        // --muted-foreground
    pub outline_variant: Color32,           // --border / --input
    pub success: Color32,                   // emerald-500 / 400
    pub warning: Color32,                   // amber-500 / 400
    pub warning_container: Color32,
    pub on_warning_container: Color32,
    pub error: Color32,                     // --destructive
}

impl M3Palette {
    pub fn for_theme(theme: UiTheme) -> Self {
        match theme {
            // shadcn/ui Dark (Zinc — Default)
            UiTheme::CyberObsidian => Self {
                surface: Color32::from_rgb(9, 9, 11),                    // #09090B zinc-950
                surface_container_low: Color32::from_rgb(12, 12, 15),    // #0C0C0F sidebar
                surface_container: Color32::from_rgb(15, 15, 18),        // #0F0F12 card
                surface_container_high: Color32::from_rgb(24, 24, 27),   // #18181B zinc-900 muted
                surface_container_highest: Color32::from_rgb(39, 39, 42), // #27272A zinc-800 secondary
                primary: Color32::from_rgb(250, 250, 250),               // #FAFAFA zinc-50
                on_primary: Color32::from_rgb(24, 24, 27),               // #18181B zinc-900
                primary_container: Color32::from_rgb(39, 39, 42),        // #27272A zinc-800
                on_primary_container: Color32::from_rgb(250, 250, 250),  // #FAFAFA
                secondary_container: Color32::from_rgb(39, 39, 42),      // #27272A accent
                on_secondary_container: Color32::from_rgb(250, 250, 250), // #FAFAFA
                tertiary: Color32::from_rgb(56, 189, 248),               // #38BDF8 sky-400
                on_surface: Color32::from_rgb(250, 250, 250),            // #FAFAFA zinc-50
                on_surface_variant: Color32::from_rgb(161, 161, 170),    // #A1A1AA zinc-400
                outline_variant: Color32::from_rgb(39, 39, 42),          // #27272A zinc-800 border
                success: Color32::from_rgb(52, 211, 153),                // #34D399 emerald-400
                warning: Color32::from_rgb(251, 191, 36),                // #FBBF24 amber-400
                warning_container: Color32::from_rgb(45, 32, 10),
                on_warning_container: Color32::from_rgb(254, 243, 199),
                error: Color32::from_rgb(248, 113, 113),                 // #F87171 red-400
            },
            // shadcn/ui Light (Zinc)
            UiTheme::LightStudio => Self {
                surface: Color32::from_rgb(255, 255, 255),               // #FFFFFF
                surface_container_low: Color32::from_rgb(250, 250, 250), // #FAFAFA zinc-50
                surface_container: Color32::from_rgb(255, 255, 255),     // #FFFFFF card
                surface_container_high: Color32::from_rgb(244, 244, 245), // #F4F4F5 zinc-100 muted
                surface_container_highest: Color32::from_rgb(228, 228, 231), // #E4E4E7 zinc-200
                primary: Color32::from_rgb(24, 24, 27),                  // #18181B zinc-900
                on_primary: Color32::from_rgb(250, 250, 250),            // #FAFAFA
                primary_container: Color32::from_rgb(244, 244, 245),     // #F4F4F5
                on_primary_container: Color32::from_rgb(24, 24, 27),     // #18181B
                secondary_container: Color32::from_rgb(244, 244, 245),   // #F4F4F5 accent
                on_secondary_container: Color32::from_rgb(9, 9, 11),     // #09090B
                tertiary: Color32::from_rgb(2, 132, 199),                // #0284C7 sky-600
                on_surface: Color32::from_rgb(9, 9, 11),                 // #09090B zinc-950
                on_surface_variant: Color32::from_rgb(113, 113, 122),    // #71717A zinc-500
                outline_variant: Color32::from_rgb(228, 228, 231),       // #E4E4E7 zinc-200 border
                success: Color32::from_rgb(22, 163, 74),                 // #16A34A green-600
                warning: Color32::from_rgb(217, 119, 6),                 // #D97706 amber-600
                warning_container: Color32::from_rgb(254, 243, 199),
                on_warning_container: Color32::from_rgb(120, 53, 15),
                error: Color32::from_rgb(220, 38, 38),                   // #DC2626 red-600
            },
            // shadcn/ui Dark + Emerald Green Accent
            UiTheme::GreenPhosphor => Self {
                surface: Color32::from_rgb(9, 11, 10),
                surface_container_low: Color32::from_rgb(12, 15, 13),
                surface_container: Color32::from_rgb(14, 18, 16),
                surface_container_high: Color32::from_rgb(22, 28, 24),
                surface_container_highest: Color32::from_rgb(32, 42, 36),
                primary: Color32::from_rgb(34, 197, 94),                 // #22C55E green-500
                on_primary: Color32::from_rgb(5, 46, 22),
                primary_container: Color32::from_rgb(20, 52, 33),
                on_primary_container: Color32::from_rgb(134, 239, 172),
                secondary_container: Color32::from_rgb(24, 38, 29),
                on_secondary_container: Color32::from_rgb(220, 252, 231),
                tertiary: Color32::from_rgb(52, 211, 153),
                on_surface: Color32::from_rgb(236, 253, 245),
                on_surface_variant: Color32::from_rgb(134, 168, 146),
                outline_variant: Color32::from_rgb(34, 52, 40),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(250, 204, 21),
                warning_container: Color32::from_rgb(44, 42, 14),
                on_warning_container: Color32::from_rgb(254, 240, 138),
                error: Color32::from_rgb(248, 113, 113),
            },
            // shadcn/ui Dark + Amber Accent
            UiTheme::AmberPhosphor => Self {
                surface: Color32::from_rgb(12, 10, 9),                   // #0C0A09 stone-950
                surface_container_low: Color32::from_rgb(16, 14, 12),
                surface_container: Color32::from_rgb(20, 17, 15),
                surface_container_high: Color32::from_rgb(28, 25, 23),   // #1C1917 stone-900
                surface_container_highest: Color32::from_rgb(41, 37, 36), // #292524 stone-800
                primary: Color32::from_rgb(245, 158, 11),                // #F59E0B amber-500
                on_primary: Color32::from_rgb(28, 25, 23),
                primary_container: Color32::from_rgb(58, 38, 12),
                on_primary_container: Color32::from_rgb(253, 230, 138),
                secondary_container: Color32::from_rgb(41, 37, 36),
                on_secondary_container: Color32::from_rgb(254, 243, 199),
                tertiary: Color32::from_rgb(251, 146, 60),
                on_surface: Color32::from_rgb(250, 250, 249),            // #FAFAF9 stone-50
                on_surface_variant: Color32::from_rgb(168, 162, 158),    // #A8A29E stone-400
                outline_variant: Color32::from_rgb(41, 37, 36),          // #292524 stone-800
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                warning_container: Color32::from_rgb(66, 42, 10),
                on_warning_container: Color32::from_rgb(254, 243, 199),
                error: Color32::from_rgb(248, 113, 113),
            },
            // shadcn/ui Dark + Blue Accent
            UiTheme::BluePhosphor => Self {
                surface: Color32::from_rgb(2, 8, 23),                    // #020817 slate-950
                surface_container_low: Color32::from_rgb(7, 13, 28),
                surface_container: Color32::from_rgb(11, 18, 34),
                surface_container_high: Color32::from_rgb(15, 23, 42),   // #0F172A slate-900
                surface_container_highest: Color32::from_rgb(30, 41, 59), // #1E293B slate-800
                primary: Color32::from_rgb(59, 130, 246),                // #3B82F6 blue-500
                on_primary: Color32::from_rgb(248, 250, 252),
                primary_container: Color32::from_rgb(23, 37, 84),
                on_primary_container: Color32::from_rgb(191, 219, 254),
                secondary_container: Color32::from_rgb(30, 41, 59),
                on_secondary_container: Color32::from_rgb(248, 250, 252),
                tertiary: Color32::from_rgb(56, 189, 248),
                on_surface: Color32::from_rgb(248, 250, 252),            // #F8FAFC slate-50
                on_surface_variant: Color32::from_rgb(148, 163, 184),    // #94A3B8 slate-400
                outline_variant: Color32::from_rgb(30, 41, 59),          // #1E293B slate-800
                success: Color32::from_rgb(52, 211, 153),
                warning: Color32::from_rgb(251, 191, 36),
                warning_container: Color32::from_rgb(48, 38, 14),
                on_warning_container: Color32::from_rgb(254, 243, 199),
                error: Color32::from_rgb(248, 113, 113),
            },
            // shadcn/ui Slate Dark
            UiTheme::Mono => Self {
                surface: Color32::from_rgb(15, 23, 42),                  // #0F172A slate-900
                surface_container_low: Color32::from_rgb(18, 27, 48),
                surface_container: Color32::from_rgb(22, 32, 54),
                surface_container_high: Color32::from_rgb(30, 41, 59),   // #1E293B slate-800
                surface_container_highest: Color32::from_rgb(51, 65, 85), // #334155 slate-700
                primary: Color32::from_rgb(248, 250, 252),               // #F8FAFC slate-50
                on_primary: Color32::from_rgb(15, 23, 42),
                primary_container: Color32::from_rgb(51, 65, 85),
                on_primary_container: Color32::from_rgb(248, 250, 252),
                secondary_container: Color32::from_rgb(30, 41, 59),
                on_secondary_container: Color32::from_rgb(248, 250, 252),
                tertiary: Color32::from_rgb(148, 163, 184),
                on_surface: Color32::from_rgb(248, 250, 252),
                on_surface_variant: Color32::from_rgb(148, 163, 184),
                outline_variant: Color32::from_rgb(51, 65, 85),
                success: Color32::from_rgb(74, 222, 128),
                warning: Color32::from_rgb(251, 191, 36),
                warning_container: Color32::from_rgb(50, 42, 16),
                on_warning_container: Color32::from_rgb(254, 243, 199),
                error: Color32::from_rgb(248, 113, 113),
            },
        }
    }
}

/// Apply shadcn/ui visual tokens (`radius: 6px/8px`, crisp `1px solid border`, high-contrast controls).
pub fn apply_m3_style(ctx: &egui::Context, theme: UiTheme) -> M3Palette {
    let p = M3Palette::for_theme(theme);
    let mut visuals = if theme == UiTheme::LightStudio {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = p.surface;
    visuals.window_fill = p.surface_container;
    visuals.extreme_bg_color = p.surface_container_high;
    visuals.faint_bg_color = p.surface_container_low;
    visuals.override_text_color = Some(p.on_surface);

    // shadcn/ui crisp 6px radius & 1px border widgets (Button, Input, Select, Popover)
    visuals.widgets.noninteractive.bg_fill = p.surface_container;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_container_low;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface_variant);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = p.surface_container_high;
    visuals.widgets.inactive.weak_bg_fill = p.surface_container;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = p.surface_container_highest;
    visuals.widgets.hovered.weak_bg_fill = p.surface_container_highest;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.on_surface_variant.gamma_multiply(0.55));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = p.secondary_container;
    visuals.widgets.active.weak_bg_fill = p.secondary_container;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.on_surface_variant);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = p.secondary_container;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.window_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.striped = true;

    ctx.set_visuals(visuals);

    // shadcn/ui compact, crisp spacing
    let mut style = (*ctx.style()).clone();
    apply_shadcn_spacing(&mut style);
    ctx.set_style(style);

    p
}

fn apply_shadcn_spacing(style: &mut Style) {
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(11.0, 5.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.indent = 16.0;
    style.spacing.slider_width = 120.0;
}

/// shadcn/ui Card (`rounded-lg` = 8px, `border` = 1px solid border, `p-4` = 14px padding).
pub fn m3_card(ui: &mut Ui, p: M3Palette, overline: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(Stroke::new(1.0_f32, p.outline_variant))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !overline.is_empty() {
                ui.label(
                    RichText::new(overline)
                        .size(11.5)
                        .strong()
                        .color(p.on_surface_variant),
                );
                ui.add_space(6.0);
            }
            body(ui);
        });
}

/// shadcn/ui Badge (`rounded-md` = 6px, crisp hairline border, compact padding).
pub fn m3_chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, fg.gamma_multiply(0.18)))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

/// shadcn/ui Progress Bar (slim 6px rounded-full track + crisp indicator).
pub fn m3_linear_progress(
    ui: &mut Ui,
    p: M3Palette,
    label: &str,
    val: f64,
    max: f64,
    right_text: &str,
    active_color: Color32,
) {
    let frac = (val / max.max(1e-6)).clamp(0.0, 1.0) as f32;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(p.on_surface_variant));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(right_text).size(12.0).monospace().strong().color(p.on_surface));
        });
    });
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 6.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, p.surface_container_highest);
    if frac > 0.005 {
        let fill = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.left() + (rect.width() * frac).max(6.0), rect.bottom()),
        );
        painter.rect_filled(fill, 3.0, active_color);
    }
    ui.add_space(6.0);
}

/// shadcn/ui Sidebar Menu Button (`rounded-md` = 6px, strictly left-justified icon + label + optional right badge,
/// or compact centered icon-only square with tooltip when sidebar is minimized).
pub fn shadcn_nav_item(
    ui: &mut Ui,
    p: M3Palette,
    selected: bool,
    collapsed: bool,
    icon: &str,
    label: &str,
    badge: Option<&str>,
) -> bool {
    if collapsed {
        let size = Vec2::new(ui.available_width().min(34.0), 32.0);
        let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
        let bg = if selected {
            p.secondary_container
        } else if resp.hovered() {
            p.surface_container_high
        } else {
            Color32::TRANSPARENT
        };
        let fg = if selected || resp.hovered() {
            p.on_surface
        } else {
            p.on_surface_variant
        };
        let painter = ui.painter();
        if bg != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(6), bg);
        }
        if selected {
            painter.rect_stroke(
                rect,
                CornerRadius::same(6),
                Stroke::new(1.0_f32, p.outline_variant),
                egui::StrokeKind::Inside,
            );
            // Crisp shadcn active left indicator bar
            let ind = egui::Rect::from_min_max(
                egui::pos2(rect.left() + 1.0, rect.top() + 7.0),
                egui::pos2(rect.left() + 3.0, rect.bottom() - 7.0),
            );
            painter.rect_filled(ind, 1.0, p.primary);
        }
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            egui::FontId::proportional(14.5),
            fg,
        );
        let tip = match badge {
            Some(b) => format!("{label} ({b})"),
            None => label.to_string(),
        };
        return resp.on_hover_text(tip).clicked();
    }

    let size = Vec2::new(ui.available_width(), 30.0);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    let bg = if selected {
        p.secondary_container
    } else if resp.hovered() {
        p.surface_container_high
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        p.on_secondary_container
    } else if resp.hovered() {
        p.on_surface
    } else {
        p.on_surface_variant
    };
    let painter = ui.painter();
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(6), bg);
    }
    if selected {
        painter.rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0_f32, p.outline_variant),
            egui::StrokeKind::Inside,
        );
        let ind = egui::Rect::from_min_max(
            egui::pos2(rect.left() + 1.0, rect.top() + 6.0),
            egui::pos2(rect.left() + 3.0, rect.bottom() - 6.0),
        );
        painter.rect_filled(ind, 1.0, p.primary);
    }

    // Fixed-width icon slot (left-justified)
    painter.text(
        egui::pos2(rect.left() + 17.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(13.5),
        fg,
    );

    // Strictly left-justified label text
    painter.text(
        egui::pos2(rect.left() + 33.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        fg,
    );

    // Optional right-aligned subtle count badge
    if let Some(b) = badge {
        let galley = painter.layout_no_wrap(
            b.to_string(),
            egui::FontId::monospace(10.0),
            p.on_surface_variant,
        );
        let bw = galley.size().x + 10.0;
        let bh = 17.0;
        let brect = egui::Rect::from_min_size(
            egui::pos2(rect.right() - bw - 7.0, rect.center().y - bh * 0.5),
            Vec2::new(bw, bh),
        );
        painter.rect_filled(
            brect,
            CornerRadius::same(4),
            if selected {
                p.surface_container_high
            } else {
                p.surface_container_high.gamma_multiply(0.85)
            },
        );
        painter.rect_stroke(
            brect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, p.outline_variant),
            egui::StrokeKind::Inside,
        );
        painter.text(
            brect.center(),
            egui::Align2::CENTER_CENTER,
            b,
            egui::FontId::monospace(10.0),
            if selected { p.on_surface } else { p.on_surface_variant },
        );
    }

    resp.clicked()
}
