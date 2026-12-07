use crate::ui::help_kb::{tab_eli5, HELP_CATEGORIES, HELP_ENTRIES};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use crate::ui::{ActiveTab, NAV_CATEGORIES};
use egui::{CornerRadius, Margin, RichText, Stroke, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpSubView {
    Encyclopedia,
    HealthyNumbers,
    AllViewsAndShortcuts,
}

pub struct HelpUiState {
    pub sub_view: HelpSubView,
    pub search: String,
    pub selected_category: usize, // index into HELP_CATEGORIES
}

impl Default for HelpUiState {
    fn default() -> Self {
        Self {
            sub_view: HelpSubView::Encyclopedia,
            search: String::new(),
            selected_category: 0,
        }
    }
}

/// Renders the comprehensive ELI5 Help & Guide center. Returns `Some(ActiveTab)` if the user clicks a "Jump to Feature" button.
pub fn render_help_guide(
    ui: &mut Ui,
    p: M3Palette,
    st: &mut HelpUiState,
) -> Option<ActiveTab> {
    let mut jump_to: Option<ActiveTab> = None;

    // ─── Top Hero & Search Header ─────────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("HWFORGE PRO — COMPREHENSIVE ELI5 HELP CENTER & SETTING ENCYCLOPEDIA")
                    .size(11.0)
                    .strong()
                    .color(p.on_surface_variant),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                m3_chip(
                    ui,
                    &format!("{} ELI5 Guides", HELP_ENTRIES.len()),
                    p.secondary_container,
                    p.on_secondary_container,
                );
                m3_chip(
                    ui,
                    "Hover ANY button/setting for instant ELI5",
                    p.surface_container_high,
                    p.tertiary,
                );
            });
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Every button, toggle, slider, dropdown, and tab in HWForge Pro explains what it measures, why it matters, and what it impacts in plain English when you hover over it. Press F1 anytime to open this guide.",
            )
            .size(11.5)
            .color(p.on_surface_variant),
        );
        ui.add_space(8.0);

        ui.horizontal_wrapped(|ui| {
            for (sv, lbl) in [
                (HelpSubView::Encyclopedia, "Settings & Metrics Encyclopedia"),
                (HelpSubView::HealthyNumbers, "Healthy Numbers Cheat Sheet"),
                (HelpSubView::AllViewsAndShortcuts, "All 25 Tabs & Shortcuts"),
            ] {
                let active = st.sub_view == sv;
                let btn = egui::Button::new(
                    RichText::new(lbl)
                        .strong()
                        .color(if active { p.on_primary } else { p.on_surface }),
                )
                .fill(if active { p.primary } else { p.surface_container_high });
                if ui.add(btn).clicked() {
                    st.sub_view = sv;
                }
            }

            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut st.search)
                    .hint_text("Search any setting, term, or acronym (e.g. XMP, TDR, P-Core, RSSI, SHM)...")
                    .desired_width(340.0),
            );
            if !st.search.is_empty() && ui.button("Clear").clicked() {
                st.search.clear();
            }
        });
    });

    ui.add_space(8.0);

    match st.sub_view {
        HelpSubView::Encyclopedia => {
            // Category pills
            ui.horizontal_wrapped(|ui| {
                for (idx, &cat) in HELP_CATEGORIES.iter().enumerate() {
                    let active = st.selected_category == idx;
                    if ui.selectable_label(active, cat).clicked() {
                        st.selected_category = idx;
                    }
                }
            });
            ui.add_space(8.0);

            let q = st.search.trim().to_lowercase();
            let active_cat = HELP_CATEGORIES[st.selected_category];
            let filtered: Vec<_> = HELP_ENTRIES
                .iter()
                .filter(|e| active_cat == "All" || e.category == active_cat)
                .filter(|e| {
                    q.is_empty()
                        || e.title.to_lowercase().contains(&q)
                        || e.category.to_lowercase().contains(&q)
                        || e.what_it_does.to_lowercase().contains(&q)
                        || e.why_it_matters.to_lowercase().contains(&q)
                        || e.what_it_impacts.to_lowercase().contains(&q)
                })
                .collect();

            egui::ScrollArea::vertical()
                .id_salt("help_encyclopedia_scroll")
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        m3_card(ui, p, "", |ui| {
                            ui.label(
                                RichText::new("No matching help entries. Try clearing the search box or switching to 'All'.")
                                    .color(p.on_surface_variant),
                            );
                        });
                        return;
                    }

                    for entry in filtered {
                        egui::Frame::new()
                            .fill(p.surface_container)
                            .stroke(Stroke::new(1.0_f32, p.outline_variant))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(entry.title)
                                            .size(13.5)
                                            .strong()
                                            .color(p.on_surface),
                                    );
                                    m3_chip(
                                        ui,
                                        entry.category,
                                        p.surface_container_high,
                                        p.on_surface_variant,
                                    );
                                    if let Some(tab) = entry.related_tab {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .small_button(format!(
                                                        "Open {} {} ->",
                                                        tab.icon(),
                                                        tab.title()
                                                    ))
                                                    .clicked()
                                                {
                                                    jump_to = Some(tab);
                                                }
                                            },
                                        );
                                    }
                                });
                                ui.add_space(6.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("What it does (ELI5):")
                                            .size(11.5)
                                            .strong()
                                            .color(p.tertiary),
                                    );
                                    ui.label(
                                        RichText::new(entry.what_it_does)
                                            .size(11.5)
                                            .color(p.on_surface),
                                    );
                                });
                                ui.add_space(3.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Why it matters:")
                                            .size(11.5)
                                            .strong()
                                            .color(p.success),
                                    );
                                    ui.label(
                                        RichText::new(entry.why_it_matters)
                                            .size(11.5)
                                            .color(p.on_surface),
                                    );
                                });
                                ui.add_space(3.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new("Impact & Safe Guide:")
                                            .size(11.5)
                                            .strong()
                                            .color(p.warning),
                                    );
                                    ui.label(
                                        RichText::new(entry.what_it_impacts)
                                            .size(11.5)
                                            .color(p.on_surface_variant),
                                    );
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
        }

        HelpSubView::HealthyNumbers => {
            egui::ScrollArea::vertical()
                .id_salt("help_healthy_scroll")
                .show(ui, |ui| {
                    m3_card(ui, p, "IS MY PC HEALTHY? — PLAIN-ENGLISH REFERENCE NUMBERS", |ui| {
                        let rows = [
                            (
                                "CPU Temperature",
                                "30–50°C idle / 55–82°C load",
                                "83–92°C",
                                "95°C+ (Thermal Throttling)",
                                "Modern CPUs slow themselves down near 95–100°C to avoid damage. Clean dust, check fan curve, or repaste if hitting 95°C.",
                            ),
                            (
                                "GPU Temperature",
                                "30–48°C idle / 60–79°C gaming",
                                "80–86°C",
                                "88°C+ (Clocks drop hard)",
                                "Improve PC case intake airflow or bump fan speed. Hotspot temps can safely run 10–15°C warmer than core.",
                            ),
                            (
                                "NVMe SSD Temp & Wear",
                                "< 55°C • Wear < 50% • 0 Errors",
                                "55–68°C • Wear 50–80%",
                                "70°C+ or Wear > 90% / Errors > 0",
                                "Hot NVMe drives throttle write speed sharply. High wear or non-zero media errors mean back up your files soon!",
                            ),
                            (
                                "RAM Memory Load",
                                "< 75% used",
                                "75–89% used",
                                "90%+ (Pagefile Thrashing)",
                                "Past 90%, Windows spills RAM onto your SSD (paging), causing massive micro-stutters and freezes.",
                            ),
                            (
                                "Wi-Fi Signal (RSSI)",
                                "-30 to -65 dBm",
                                "-66 to -75 dBm",
                                "Below -76 dBm",
                                "Closer to 0 is stronger! Below -75 dBm causes packet retries and rubber-banding in games and calls.",
                            ),
                            (
                                "Wi-Fi Channel Utilization",
                                "< 30% busy",
                                "30–60% busy",
                                "> 60% congested",
                                "Too many neighbors share your radio channel. Use Wi-Fi Analyzer -> Channel Advisor to pick a cleaner channel.",
                            ),
                            (
                                "LAN / WAN Ping & Jitter",
                                "LAN < 2 ms • WAN < 35 ms • 0% loss",
                                "WAN 35–80 ms • Jitter > 10 ms",
                                "Packet Loss > 1% or Jitter > 25 ms",
                                "Even 2% packet loss feels terrible in voice calls and games. Test Wired Ethernet vs Wi-Fi to isolate router vs ISP.",
                            ),
                            (
                                "Windows Stability Score",
                                "8.5 – 10.0 / 10",
                                "5.5 – 8.4 / 10",
                                "< 5.5 / 10",
                                "Check Events & BSOD for GPU TDR (nvlddmkm/amdkmdag), WHEA hardware errors, or Kernel-Power 41 reboots.",
                            ),
                        ];

                        egui::Grid::new("healthy_numbers_grid")
                            .num_columns(5)
                            .striped(true)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                for hdr in ["Metric", "Healthy (Green)", "Watch (Amber)", "Action Needed (Red)", "ELI5 Context & Fix"] {
                                    ui.label(RichText::new(hdr).size(11.0).strong().color(p.on_surface_variant));
                                }
                                ui.end_row();
                                for (m, g, a, r, tip) in rows {
                                    ui.label(RichText::new(m).size(11.5).strong().color(p.on_surface));
                                    ui.label(RichText::new(g).size(11.0).color(p.success));
                                    ui.label(RichText::new(a).size(11.0).color(p.warning));
                                    ui.label(RichText::new(r).size(11.0).color(p.error));
                                    ui.label(RichText::new(tip).size(11.0).color(p.on_surface_variant));
                                    ui.end_row();
                                }
                            });
                    });
                });
        }

        HelpSubView::AllViewsAndShortcuts => {
            egui::ScrollArea::vertical()
                .id_salt("help_views_scroll")
                .show(ui, |ui| {
                    m3_card(ui, p, "KEYBOARD SHORTCUTS & WORKSPACE GESTURES", |ui| {
                        let keys = [
                            ("Ctrl + K", "Open Global Command Palette & Instant Search (views, actions, sensors, apps, Wi-Fi, BLE)"),
                            ("F1", "Open this ELI5 Help Center & Encyclopedia anytime"),
                            ("Ctrl + B", "Minimize or expand the left sidebar to icon-only mode"),
                            ("Ctrl + T", "Open a new browser-style workspace tab"),
                            ("Ctrl + W", "Close the currently focused tab"),
                            ("Ctrl + Tab", "Cycle to the next open workspace tab"),
                            ("Middle-Click Sidebar", "Open any sidebar view directly in a new tab"),
                            ("Right-Click Tab", "Open in 2-Column Split View, Close Tab, or Close Other Tabs"),
                            ("Drag Table Border", "Resize any column width; click 'Column Filters' for per-column search"),
                        ];
                        egui::Grid::new("shortcuts_grid")
                            .num_columns(2)
                            .striped(true)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                for (k, desc) in keys {
                                    ui.label(RichText::new(k).size(11.5).monospace().strong().color(p.tertiary));
                                    ui.label(RichText::new(desc).size(11.5).color(p.on_surface));
                                    ui.end_row();
                                }
                            });
                    });

                    ui.add_space(8.0);

                    let q = st.search.trim().to_lowercase();
                    for &(cat, views) in NAV_CATEGORIES {
                        m3_card(ui, p, &format!("SECTION: {cat}"), |ui| {
                            for &tab in views {
                                let (what, why, impact) = tab_eli5(tab);
                                if !q.is_empty()
                                    && !tab.title().to_lowercase().contains(&q)
                                    && !what.to_lowercase().contains(&q)
                                    && !why.to_lowercase().contains(&q)
                                {
                                    continue;
                                }
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .small_button(format!("{} {}", tab.icon(), tab.title()))
                                        .clicked()
                                    {
                                        jump_to = Some(tab);
                                    }
                                    ui.label(RichText::new(what).size(11.5).color(p.on_surface));
                                });
                                ui.label(
                                    RichText::new(format!("   Why: {why}  |  Impact: {impact}"))
                                        .size(10.5)
                                        .color(p.on_surface_variant),
                                );
                                ui.add_space(4.0);
                            }
                        });
                        ui.add_space(6.0);
                    }
                });
        }
    }

    jump_to
}
