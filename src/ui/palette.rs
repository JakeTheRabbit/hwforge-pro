use crate::model::{TelemetrySnapshot, TemperatureUnit, UiTheme};
use crate::pro::bluetooth::BluetoothScannerEngine;
use crate::pro::wifi::WifiAnalyzerEngine;
use crate::ui::help_kb::HELP_ENTRIES;
use crate::ui::m3::M3Palette;
use crate::ui::{ActiveTab, SplitLayout, NAV_CATEGORIES};
use egui::{Align2, Color32, CornerRadius, Key, Margin, RichText, Sense, Stroke, Vec2};

#[derive(Debug, Clone)]
pub enum PaletteAction {
    Navigate(ActiveTab, bool), // (view, open_new_tab)
    SetSplit(SplitLayout),
    ToggleSidebar,
    ToggleOsd,
    TogglePause,
    ToggleTempUnit,
    SetTheme(UiTheme),
    CopyText(String, String), // (text, toast_label)
    ExportDossierMarkdown,
    ExportDossierHtml,
    RunFullBenchmark,
    QuitApp,
}

pub struct PaletteItem {
    pub category: &'static str,
    pub title: String,
    pub subtitle: String,
    pub action: PaletteAction,
}

#[derive(Default)]
pub struct CommandPaletteState {
    pub open: bool,
    pub query: String,
    pub selected_idx: usize,
    pub request_focus: bool,
}

impl CommandPaletteState {
    pub fn open_palette(&mut self) {
        self.open = true;
        self.query.clear();
        self.selected_idx = 0;
        self.request_focus = true;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_command_palette(
    ctx: &egui::Context,
    p: M3Palette,
    snap: &TelemetrySnapshot,
    wifi: &WifiAnalyzerEngine,
    bt: &BluetoothScannerEngine,
    temp_unit: TemperatureUnit,
    st: &mut CommandPaletteState,
) -> Option<PaletteAction> {
    if !st.open {
        return None;
    }

    let (esc, down, up, enter, shift) = ctx.input(|i| {
        (
            i.key_pressed(Key::Escape),
            i.key_pressed(Key::ArrowDown),
            i.key_pressed(Key::ArrowUp),
            i.key_pressed(Key::Enter),
            i.modifiers.shift,
        )
    });

    if esc {
        st.open = false;
        return None;
    }

    // Build searchable items
    let mut all_items: Vec<PaletteItem> = Vec::with_capacity(180);

    // 1. All Views
    for &(cat, views) in NAV_CATEGORIES {
        for &v in views {
            all_items.push(PaletteItem {
                category: "View",
                title: format!("{} {}", v.icon(), v.title()),
                subtitle: format!("{cat} • Shift+Enter opens in new tab"),
                action: PaletteAction::Navigate(v, shift),
            });
        }
    }

    // 2. Quick Actions & Split Layouts
    let quick_actions: Vec<(&str, &str, PaletteAction)> = vec![
        ("Export Diagnostic Dossier (Copy Markdown)", "Ready for Reddit / Discord / GitHub Issues", PaletteAction::ExportDossierMarkdown),
        ("Export Diagnostic Dossier (Save HTML Report)", "Self-contained shadcn Dark HTML on Desktop", PaletteAction::ExportDossierHtml),
        ("Run Full 9-Domain Benchmark Suite", "CPU, RAM, Disk, GPU, Wi-Fi, BT, LAN, WAN, OS", PaletteAction::RunFullBenchmark),
        ("Split Screen: 2 Columns", "Side-by-side multi-pane workspace", PaletteAction::SetSplit(SplitLayout::TwoCols)),
        ("Split Screen: 2 Rows", "Top & bottom multi-pane workspace", PaletteAction::SetSplit(SplitLayout::TwoRows)),
        ("Split Screen: 3 Columns", "Triple-pane workspace", PaletteAction::SetSplit(SplitLayout::ThreeCols)),
        ("Split Screen: 2x2 Grid (4 Panes)", "Quad-pane mission control", PaletteAction::SetSplit(SplitLayout::Grid2x2)),
        ("Split Screen: Single Pane", "Return to full-screen single pane", PaletteAction::SetSplit(SplitLayout::Single)),
        ("Toggle Sidebar Collapse / Expand", "Shortcut: Ctrl+B", PaletteAction::ToggleSidebar),
        ("Toggle Floating OSD HUD", "Always-on-top sensor overlay", PaletteAction::ToggleOsd),
        ("Pause / Resume Telemetry", "Freeze live polling", PaletteAction::TogglePause),
        ("Toggle Temperature Unit (°C / °F)", "Switch Celsius and Fahrenheit", PaletteAction::ToggleTempUnit),
        ("Theme: shadcn Dark (Zinc)", "Default dark mode", PaletteAction::SetTheme(UiTheme::CyberObsidian)),
        ("Theme: shadcn Light", "Clean light studio mode", PaletteAction::SetTheme(UiTheme::LightStudio)),
        ("Theme: shadcn Green", "Emerald dark theme", PaletteAction::SetTheme(UiTheme::GreenPhosphor)),
        ("Theme: shadcn Amber", "Warm amber dark theme", PaletteAction::SetTheme(UiTheme::AmberPhosphor)),
        ("Theme: shadcn Blue", "Cobalt slate dark theme", PaletteAction::SetTheme(UiTheme::BluePhosphor)),
        ("Theme: shadcn Slate", "Cool slate monochrome", PaletteAction::SetTheme(UiTheme::Mono)),
        ("Quit HWForge Pro Completely", "Exit app & remove system tray icon", PaletteAction::QuitApp),
    ];
    for (t, s, a) in quick_actions {
        all_items.push(PaletteItem {
            category: "Action",
            title: t.to_string(),
            subtitle: s.to_string(),
            action: a,
        });
    }

    // 3. Live Sensors & ELI5 Help Entries (when typing a query)
    let q_trimmed = st.query.trim().to_lowercase();
    if !q_trimmed.is_empty() {
        for entry in HELP_ENTRIES {
            if entry.title.to_lowercase().contains(&q_trimmed)
                || entry.what_it_does.to_lowercase().contains(&q_trimmed)
                || entry.category.to_lowercase().contains(&q_trimmed)
            {
                all_items.push(PaletteItem {
                    category: "ELI5 Help",
                    title: entry.title.to_string(),
                    subtitle: entry.what_it_does.to_string(),
                    action: PaletteAction::Navigate(
                        entry.related_tab.unwrap_or(ActiveTab::HelpGuide),
                        shift,
                    ),
                });
            }
        }
        for r in snap.readings.values() {
            let val_str = r.format_val_with_unit(r.current, temp_unit);
            all_items.push(PaletteItem {
                category: "Sensor",
                title: format!("{} — {}", r.label, val_str),
                subtitle: format!("{} • Press Enter to copy", r.group_name),
                action: PaletteAction::CopyText(
                    format!("{}: {}", r.label, val_str),
                    r.label.clone(),
                ),
            });
        }

        // 4. Top Processes
        for proc in snap.top_processes.iter().take(40) {
            let line = format!(
                "{} (PID {} • CPU {:.1}% • RAM {:.0} MB)",
                proc.name, proc.pid, proc.cpu_pct, proc.memory_mb
            );
            all_items.push(PaletteItem {
                category: "Process",
                title: line.clone(),
                subtitle: "Press Enter to copy process info".to_string(),
                action: PaletteAction::CopyText(line, proc.name.clone()),
            });
        }

        // 5. Wi-Fi APs
        let wsnap = wifi.state.read().unwrap();
        for ap in wsnap.networks.iter().take(20) {
            let info = format!(
                "{} ({}) — {} dBm • {} Ch {} ({}MHz) • {}",
                ap.ssid, ap.bssid, ap.rssi_dbm, ap.band.label(), ap.channel, ap.channel_width_mhz, ap.security
            );
            all_items.push(PaletteItem {
                category: "Wi-Fi",
                title: format!("{} ({} dBm • Ch {})", ap.ssid, ap.rssi_dbm, ap.channel),
                subtitle: format!("{} • {} • Enter to copy", ap.bssid, ap.vendor),
                action: PaletteAction::CopyText(info, ap.ssid.clone()),
            });
        }

        // 6. Bluetooth / BLE devices
        let bsnap = bt.state.read().unwrap();
        for dev in bsnap.devices.iter().take(20) {
            let info = format!(
                "{} [{}] {} • {} ({})",
                dev.name,
                dev.protocol.label(),
                dev.address,
                dev.manufacturer,
                dev.rssi_dbm.map(|r| format!("{r} dBm")).unwrap_or_else(|| "Paired".into())
            );
            all_items.push(PaletteItem {
                category: "Bluetooth",
                title: format!("{} ({})", dev.name, dev.address),
                subtitle: format!("{} • {} • Enter to copy", dev.protocol.label(), dev.manufacturer),
                action: PaletteAction::CopyText(info, dev.name.clone()),
            });
        }
    }

    let matches: Vec<&PaletteItem> = all_items
        .iter()
        .filter(|it| {
            q_trimmed.is_empty()
                || it.title.to_lowercase().contains(&q_trimmed)
                || it.subtitle.to_lowercase().contains(&q_trimmed)
                || it.category.to_lowercase().contains(&q_trimmed)
        })
        .take(18)
        .collect();

    if matches.is_empty() {
        st.selected_idx = 0;
    } else if st.selected_idx >= matches.len() {
        st.selected_idx = matches.len() - 1;
    }
    if down && !matches.is_empty() {
        st.selected_idx = (st.selected_idx + 1) % matches.len();
    }
    if up && !matches.is_empty() {
        st.selected_idx = (st.selected_idx + matches.len() - 1) % matches.len();
    }

    let mut chosen: Option<PaletteAction> = None;
    if enter {
        if let Some(it) = matches.get(st.selected_idx) {
            chosen = Some(it.action.clone());
            st.open = false;
        }
    }

    // Dim backdrop
    let screen = ctx.screen_rect();
    egui::Area::new(egui::Id::new("cmd_palette_backdrop"))
        .fixed_pos(screen.min)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen, 0.0, Color32::from_black_alpha(150));
            if resp.clicked() {
                st.open = false;
            }
        });

    // Centered shadcn Command Dialog
    egui::Window::new("Command Palette")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 88.0))
        .min_width(580.0)
        .max_width(580.0)
        .frame(
            egui::Frame::new()
                .fill(p.surface_container)
                .stroke(Stroke::new(1.0_f32, p.outline_variant))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(12)),
        )
        .order(egui::Order::Tooltip)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Ctrl+K").size(10.5).monospace().color(p.on_surface_variant));
                let edit = ui.add_sized(
                    [ui.available_width() - 36.0, 28.0],
                    egui::TextEdit::singleline(&mut st.query)
                        .hint_text("Type a view, action, sensor, process, Wi-Fi SSID, or BLE device..."),
                );
                if st.request_focus {
                    edit.request_focus();
                    st.request_focus = false;
                }
                if edit.changed() {
                    st.selected_idx = 0;
                }
                if ui.small_button("Esc").clicked() {
                    st.open = false;
                }
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .id_salt("cmd_palette_results")
                .max_height(360.0)
                .show(ui, |ui| {
                    if matches.is_empty() {
                        ui.label(RichText::new("No matching commands, sensors, or devices.").size(12.0).color(p.on_surface_variant));
                    }
                    for (i, item) in matches.iter().enumerate() {
                        let is_sel = i == st.selected_idx;
                        let bg = if is_sel { p.secondary_container } else { Color32::TRANSPARENT };
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 38.0),
                            Sense::click(),
                        );
                        if bg != Color32::TRANSPARENT || resp.hovered() {
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(6),
                                if is_sel { bg } else { p.surface_container_high },
                            );
                        }
                        if resp.hovered() {
                            st.selected_idx = i;
                        }
                        let painter = ui.painter();
                        painter.text(
                            egui::pos2(rect.left() + 10.0, rect.top() + 12.0),
                            Align2::LEFT_CENTER,
                            &item.title,
                            egui::FontId::proportional(12.0),
                            p.on_surface,
                        );
                        painter.text(
                            egui::pos2(rect.left() + 10.0, rect.bottom() - 10.0),
                            Align2::LEFT_CENTER,
                            &item.subtitle,
                            egui::FontId::proportional(10.0),
                            p.on_surface_variant,
                        );
                        painter.text(
                            egui::pos2(rect.right() - 10.0, rect.center().y),
                            Align2::RIGHT_CENTER,
                            item.category,
                            egui::FontId::monospace(10.0),
                            p.tertiary,
                        );
                        if resp.clicked() {
                            chosen = Some(item.action.clone());
                            st.open = false;
                        }
                    }
                });
        });

    chosen
}
