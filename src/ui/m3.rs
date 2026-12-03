use crate::model::UiTheme;
use egui::{Color32, CornerRadius, Margin, RichText, Stroke, Style, Ui, Vec2, Visuals};

/// Material Design 3 (Material You) Tonal Color System (`https://m3.material.io`)
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct M3Palette {
    pub surface: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline_variant: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub warning_container: Color32,
    pub on_warning_container: Color32,
    pub error: Color32,
}

impl M3Palette {
    pub fn for_theme(theme: UiTheme) -> Self {
        match theme {
            // Material 3 Dark (Tonal Sky/Blue Seed — Default)
            UiTheme::CyberObsidian => Self {
                surface: Color32::from_rgb(17, 19, 24),                 // #111318
                surface_container_low: Color32::from_rgb(25, 28, 34),   // #191C22
                surface_container: Color32::from_rgb(29, 32, 39),       // #1D2027
                surface_container_high: Color32::from_rgb(39, 42, 49),  // #272A31
                surface_container_highest: Color32::from_rgb(50, 53, 61), // #32353D
                primary: Color32::from_rgb(168, 199, 250),              // #A8C7FA
                on_primary: Color32::from_rgb(6, 46, 111),              // #062E6F
                primary_container: Color32::from_rgb(8, 66, 160),       // #0842A0
                on_primary_container: Color32::from_rgb(211, 227, 253), // #D3E3FD
                secondary_container: Color32::from_rgb(55, 68, 88),     // #374458
                on_secondary_container: Color32::from_rgb(213, 227, 255), // #D5E3FF
                tertiary: Color32::from_rgb(208, 188, 255),             // #D0BCFF
                on_surface: Color32::from_rgb(226, 226, 233),           // #E2E2E9
                on_surface_variant: Color32::from_rgb(195, 198, 207),   // #C3C6CF
                outline_variant: Color32::from_rgb(67, 71, 78),         // #43474E
                success: Color32::from_rgb(129, 201, 149),              // #81C995
                warning: Color32::from_rgb(253, 214, 99),               // #FDD663
                warning_container: Color32::from_rgb(66, 48, 8),
                on_warning_container: Color32::from_rgb(254, 240, 199),
                error: Color32::from_rgb(242, 184, 181),                // #F2B8B5
            },
            // Material 3 Light (Tonal Blue/Lavender Seed)
            UiTheme::LightStudio => Self {
                surface: Color32::from_rgb(249, 249, 255),              // #F9F9FF
                surface_container_low: Color32::from_rgb(243, 243, 250), // #F3F3FA
                surface_container: Color32::from_rgb(237, 237, 244),    // #EDEDF4
                surface_container_high: Color32::from_rgb(231, 231, 238), // #E7E7EE
                surface_container_highest: Color32::from_rgb(225, 226, 233), // #E1E2E9
                primary: Color32::from_rgb(37, 94, 168),                // #255EA8
                on_primary: Color32::WHITE,
                primary_container: Color32::from_rgb(214, 227, 255),    // #D6E3FF
                on_primary_container: Color32::from_rgb(0, 27, 62),     // #001B3E
                secondary_container: Color32::from_rgb(218, 226, 249),  // #DAE2F9
                on_secondary_container: Color32::from_rgb(19, 28, 43),  // #131C2B
                tertiary: Color32::from_rgb(107, 87, 120),              // #6B5778
                on_surface: Color32::from_rgb(26, 28, 32),              // #1A1C20
                on_surface_variant: Color32::from_rgb(68, 71, 79),      // #44474F
                outline_variant: Color32::from_rgb(196, 198, 208),      // #C4C6D0
                success: Color32::from_rgb(20, 108, 46),                // #146C2E
                warning: Color32::from_rgb(161, 98, 7),
                warning_container: Color32::from_rgb(255, 243, 205),
                on_warning_container: Color32::from_rgb(78, 52, 0),
                error: Color32::from_rgb(179, 38, 30),                  // #B3261E
            },
            // Material 3 Tonal Green Phosphor
            UiTheme::GreenPhosphor => Self {
                surface: Color32::from_rgb(9, 16, 11),
                surface_container_low: Color32::from_rgb(13, 22, 16),
                surface_container: Color32::from_rgb(17, 29, 20),
                surface_container_high: Color32::from_rgb(24, 39, 28),
                surface_container_highest: Color32::from_rgb(32, 52, 37),
                primary: Color32::from_rgb(109, 245, 148),
                on_primary: Color32::from_rgb(0, 57, 22),
                primary_container: Color32::from_rgb(0, 83, 34),
                on_primary_container: Color32::from_rgb(176, 255, 196),
                secondary_container: Color32::from_rgb(28, 61, 38),
                on_secondary_container: Color32::from_rgb(194, 245, 206),
                tertiary: Color32::from_rgb(165, 230, 195),
                on_surface: Color32::from_rgb(198, 246, 209),
                on_surface_variant: Color32::from_rgb(138, 196, 152),
                outline_variant: Color32::from_rgb(44, 86, 56),
                success: Color32::from_rgb(109, 245, 148),
                warning: Color32::from_rgb(218, 245, 110),
                warning_container: Color32::from_rgb(44, 56, 16),
                on_warning_container: Color32::from_rgb(235, 250, 175),
                error: Color32::from_rgb(255, 166, 158),
            },
            // Material 3 Tonal Amber Phosphor
            UiTheme::AmberPhosphor => Self {
                surface: Color32::from_rgb(20, 14, 8),
                surface_container_low: Color32::from_rgb(28, 20, 11),
                surface_container: Color32::from_rgb(35, 25, 14),
                surface_container_high: Color32::from_rgb(46, 33, 18),
                surface_container_highest: Color32::from_rgb(59, 43, 24),
                primary: Color32::from_rgb(255, 196, 92),
                on_primary: Color32::from_rgb(66, 40, 0),
                primary_container: Color32::from_rgb(98, 62, 0),
                on_primary_container: Color32::from_rgb(255, 224, 166),
                secondary_container: Color32::from_rgb(76, 54, 24),
                on_secondary_container: Color32::from_rgb(255, 226, 180),
                tertiary: Color32::from_rgb(245, 182, 132),
                on_surface: Color32::from_rgb(255, 224, 172),
                on_surface_variant: Color32::from_rgb(208, 172, 120),
                outline_variant: Color32::from_rgb(96, 70, 38),
                success: Color32::from_rgb(214, 220, 120),
                warning: Color32::from_rgb(255, 204, 102),
                warning_container: Color32::from_rgb(78, 52, 10),
                on_warning_container: Color32::from_rgb(255, 232, 178),
                error: Color32::from_rgb(255, 156, 128),
            },
            // Material 3 Tonal Blue Phosphor
            UiTheme::BluePhosphor => Self {
                surface: Color32::from_rgb(9, 15, 24),
                surface_container_low: Color32::from_rgb(13, 21, 34),
                surface_container: Color32::from_rgb(17, 28, 44),
                surface_container_high: Color32::from_rgb(24, 38, 58),
                surface_container_highest: Color32::from_rgb(33, 50, 74),
                primary: Color32::from_rgb(122, 208, 255),
                on_primary: Color32::from_rgb(0, 51, 82),
                primary_container: Color32::from_rgb(0, 75, 118),
                on_primary_container: Color32::from_rgb(200, 234, 255),
                secondary_container: Color32::from_rgb(30, 58, 86),
                on_secondary_container: Color32::from_rgb(204, 234, 255),
                tertiary: Color32::from_rgb(168, 198, 255),
                on_surface: Color32::from_rgb(208, 234, 255),
                on_surface_variant: Color32::from_rgb(144, 184, 214),
                outline_variant: Color32::from_rgb(46, 78, 112),
                success: Color32::from_rgb(112, 230, 210),
                warning: Color32::from_rgb(250, 216, 128),
                warning_container: Color32::from_rgb(56, 46, 18),
                on_warning_container: Color32::from_rgb(255, 238, 185),
                error: Color32::from_rgb(255, 172, 172),
            },
            // Material 3 Monochrome (Saturation 0)
            UiTheme::Mono => Self {
                surface: Color32::from_rgb(18, 18, 18),
                surface_container_low: Color32::from_rgb(24, 24, 24),
                surface_container: Color32::from_rgb(30, 30, 30),
                surface_container_high: Color32::from_rgb(40, 40, 40),
                surface_container_highest: Color32::from_rgb(52, 52, 52),
                primary: Color32::from_rgb(230, 230, 230),
                on_primary: Color32::from_rgb(20, 20, 20),
                primary_container: Color32::from_rgb(66, 66, 66),
                on_primary_container: Color32::from_rgb(242, 242, 242),
                secondary_container: Color32::from_rgb(56, 56, 56),
                on_secondary_container: Color32::from_rgb(235, 235, 235),
                tertiary: Color32::from_rgb(190, 190, 190),
                on_surface: Color32::from_rgb(232, 232, 232),
                on_surface_variant: Color32::from_rgb(174, 174, 174),
                outline_variant: Color32::from_rgb(72, 72, 72),
                success: Color32::from_rgb(218, 218, 218),
                warning: Color32::from_rgb(200, 200, 200),
                warning_container: Color32::from_rgb(48, 48, 48),
                on_warning_container: Color32::from_rgb(235, 235, 235),
                error: Color32::from_rgb(220, 220, 220),
            },
        }
    }
}

pub fn apply_m3_style(ctx: &egui::Context, theme: UiTheme) -> M3Palette {
    let p = M3Palette::for_theme(theme);
    let mut visuals = if theme == UiTheme::LightStudio {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = p.surface;
    visuals.window_fill = p.surface_container_low;
    visuals.extreme_bg_color = p.surface_container;
    visuals.faint_bg_color = p.surface_container_low;
    visuals.override_text_color = Some(p.on_surface);

    // M3 Pill/Rounded Widgets
    visuals.widgets.noninteractive.bg_fill = p.surface_container;
    visuals.widgets.noninteractive.weak_bg_fill = p.surface_container_low;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.on_surface_variant);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(12);

    visuals.widgets.inactive.bg_fill = p.surface_container_high;
    visuals.widgets.inactive.weak_bg_fill = p.surface_container_high;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.outline_variant);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.on_surface);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(16);

    visuals.widgets.hovered.bg_fill = p.secondary_container;
    visuals.widgets.hovered.weak_bg_fill = p.secondary_container;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.on_secondary_container);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(16);

    visuals.widgets.active.bg_fill = p.primary_container;
    visuals.widgets.active.weak_bg_fill = p.primary_container;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.on_primary_container);
    visuals.widgets.active.corner_radius = CornerRadius::same(16);

    visuals.selection.bg_fill = p.primary_container;
    visuals.selection.stroke = Stroke::new(1.0_f32, p.primary);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(12);
    visuals.striped = true;

    ctx.set_visuals(visuals);

    // M3 Expressive Spacing
    let mut style = (*ctx.style()).clone();
    apply_m3_spacing(&mut style);
    ctx.set_style(style);

    p
}

fn apply_m3_spacing(style: &mut Style) {
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 6.0);
    style.spacing.window_margin = Margin::same(14);
    style.spacing.indent = 18.0;
    style.spacing.slider_width = 120.0;
}

/// Official Material Design 3 Elevated Tonal Surface Card (`CornerRadius = 16`, `16px` padding).
pub fn m3_card(ui: &mut Ui, p: M3Palette, overline: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(p.surface_container)
        .stroke(Stroke::new(1.0_f32, p.outline_variant.gamma_multiply(0.55)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(overline)
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            ui.add_space(6.0);
            body(ui);
        });
}

/// Material Design 3 Tonal Assist / Status Chip (`CornerRadius = 8`).
pub fn m3_chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

/// Material Design 3 Linear Progress Indicator (pill-rounded track & active indicator).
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
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, p.surface_container_highest);
    if frac > 0.005 {
        let fill = egui::Rect::from_min_max(
            rect.min,
            egui::pos2(rect.left() + (rect.width() * frac).max(8.0), rect.bottom()),
        );
        painter.rect_filled(fill, 4.0, active_color);
    }
    ui.add_space(6.0);
}

/// Material Design 3 Navigation Drawer Pill Item (`CornerRadius = 20`, tonal `secondary_container` indicator).
pub fn m3_nav_item(ui: &mut Ui, p: M3Palette, selected: bool, label: &str) -> bool {
    let bg = if selected {
        p.secondary_container
    } else {
        Color32::TRANSPARENT
    };
    let fg = if selected {
        p.on_secondary_container
    } else {
        p.on_surface_variant
    };
    let text = if selected {
        RichText::new(label).size(13.0).strong().color(fg)
    } else {
        RichText::new(label).size(13.0).color(fg)
    };

    ui.add_sized(
        [ui.available_width(), 34.0],
        egui::Button::new(text)
            .fill(bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(18)),
    )
    .clicked()
}
