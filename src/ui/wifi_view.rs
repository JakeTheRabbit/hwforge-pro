use crate::pro::wifi::{
    export_wifi_csv, export_wifi_json, export_wifi_pcap, ChannelRecommendation, WifiAnalyzerEngine,
    WifiBand, WifiNetwork,
};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use egui::{Color32, Pos2, Rect, RichText, Stroke, Vec2};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSubView {
    NetworksAndSpectrum,
    SignalTimeline,
    ChannelAdvisor,
    SummaryMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiBandFilter {
    All,
    Band24,
    Band5,
    Band6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSortCol {
    Rssi,
    Ssid,
    Channel,
    Width,
    Security,
    Util,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WifiSummaryGroup {
    Channel,
    Vendor,
    Generation,
    Security,
}

pub struct WifiUiState {
    pub engine: WifiAnalyzerEngine,
    pub initialized: bool,
    pub auto_scan: bool,
    pub last_auto_trigger: Instant,
    pub sub_view: WifiSubView,
    pub band_filter: WifiBandFilter,
    pub spectrum_band: WifiBand,
    pub sort_col: WifiSortCol,
    pub search: String,
    pub selected_bssid: Option<String>,
    pub summary_group: WifiSummaryGroup,
    pub export_status: Option<(String, Instant)>,
}

impl Default for WifiUiState {
    fn default() -> Self {
        Self {
            engine: WifiAnalyzerEngine::new(),
            initialized: false,
            auto_scan: true,
            last_auto_trigger: Instant::now(),
            sub_view: WifiSubView::NetworksAndSpectrum,
            band_filter: WifiBandFilter::All,
            spectrum_band: WifiBand::Band5Ghz,
            sort_col: WifiSortCol::Rssi,
            search: String::new(),
            selected_bssid: None,
            summary_group: WifiSummaryGroup::Channel,
            export_status: None,
        }
    }
}

pub fn render_wifi_analyzer(ui: &mut egui::Ui, p: M3Palette, st: &mut WifiUiState) {
    if !st.initialized {
        st.initialized = true;
        st.engine.trigger_scan_async(true);
        st.last_auto_trigger = Instant::now();
    } else if st.auto_scan && st.last_auto_trigger.elapsed() >= Duration::from_secs(4) {
        st.engine.trigger_scan_async(false);
        st.last_auto_trigger = Instant::now();
    }

    let snap = st.engine.state.read().unwrap().clone();

    // Auto-pick spectrum band with APs on first scan if 5GHz has none
    if snap.scan_count == 1 && !snap.networks.is_empty() {
        let has_5 = snap.networks.iter().any(|n| n.band == WifiBand::Band5Ghz);
        let has_24 = snap.networks.iter().any(|n| n.band == WifiBand::Band24Ghz);
        if !has_5 && has_24 {
            st.spectrum_band = WifiBand::Band24Ghz;
        }
    }

    // ─── Top Control Card ─────────────────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("WI-FI 6E / 7 RF ANALYZER & IE DISSECTOR (INSSIDER + NETSPOT + WINFI + WIFIINFOVIEW ENGINE)")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let c24 = snap.networks.iter().filter(|n| n.band == WifiBand::Band24Ghz).count();
                let c5 = snap.networks.iter().filter(|n| n.band == WifiBand::Band5Ghz).count();
                let c6 = snap.networks.iter().filter(|n| n.band == WifiBand::Band6Ghz).count();
                m3_chip(
                    ui,
                    &format!("{} APs  ({c24}×2.4G • {c5}×5G • {c6}×6G)", snap.networks.len()),
                    p.secondary_container,
                    p.on_secondary_container,
                );
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            // Adapter info & selector
            if let Some(ad) = snap.adapters.get(snap.selected_adapter_idx) {
                ui.label(RichText::new("Adapter:").size(11.5).color(p.on_surface_variant));
                let mut idx = snap.selected_adapter_idx;
                egui::ComboBox::from_id_salt("wifi_adapter_cb")
                    .selected_text(&ad.description)
                    .width(240.0)
                    .show_ui(ui, |ui| {
                        for (i, a) in snap.adapters.iter().enumerate() {
                            ui.selectable_value(&mut idx, i, &a.description);
                        }
                    });
                if idx != snap.selected_adapter_idx {
                    st.engine.state.write().unwrap().selected_adapter_idx = idx;
                    st.engine.trigger_scan_async(true);
                }

                let state_col = if ad.state == "Connected" { p.success } else { p.on_surface_variant };
                let conn_lbl = if let Some(ref ssid) = ad.connected_ssid {
                    format!(
                        "Connected: {} ({:.0}/{:.0} Mbps)",
                        ssid,
                        ad.rx_rate_mbps.unwrap_or(0.0),
                        ad.tx_rate_mbps.unwrap_or(0.0)
                    )
                } else {
                    ad.state.clone()
                };
                m3_chip(ui, &conn_lbl, p.surface_container_highest, state_col);
            }

            let scan_btn = egui::Button::new(
                RichText::new(if snap.scanning { "Scanning..." } else { "Active Scan" })
                    .color(p.on_primary)
                    .strong(),
            )
            .fill(p.primary);
            if ui.add_enabled(!snap.scanning, scan_btn).clicked() {
                st.engine.trigger_scan_async(true);
                st.last_auto_trigger = Instant::now();
            }

            ui.checkbox(&mut st.auto_scan, "Auto (4s)");

            if ui.button("Clear").clicked() {
                st.engine.clear();
                st.selected_bssid = None;
            }

            ui.separator();
            ui.label(RichText::new("Export:").size(11.5).color(p.on_surface_variant));
            if ui.button("Wireshark .pcap").on_hover_text("Export IEEE 802.11 Beacon frames with raw IEs to Desktop").clicked() {
                let bytes = export_wifi_pcap(&snap.networks);
                st.export_status = Some((save_export_bytes("hwforge_wifi_beacons.pcap", &bytes), Instant::now()));
            }
            if ui.button("CSV").clicked() {
                let csv = export_wifi_csv(&snap.networks);
                st.export_status = Some((save_export_bytes("hwforge_wifi_scan.csv", csv.as_bytes()), Instant::now()));
            }
            if ui.button("JSON").clicked() {
                let json = export_wifi_json(&snap.networks);
                st.export_status = Some((save_export_bytes("hwforge_wifi_scan.json", json.as_bytes()), Instant::now()));
            }
        });

        if let Some(ref err) = snap.error_message {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Warning: {err}")).size(11.5).color(p.error));
        }
        if let Some((ref msg, ts)) = st.export_status {
            if ts.elapsed() < Duration::from_secs(6) {
                ui.add_space(4.0);
                ui.label(RichText::new(msg).size(11.5).color(p.success));
            }
        }
    });

    ui.add_space(8.0);

    // ─── Sub-view Segmented Pills ─────────────────────────────────────────────
    ui.horizontal_wrapped(|ui| {
        for (sv, lbl) in [
            (WifiSubView::NetworksAndSpectrum, "Networks & RF Spectrum"),
            (WifiSubView::SignalTimeline, "RSSI Signal Over Time"),
            (WifiSubView::ChannelAdvisor, "Channel Advisor & Score"),
            (WifiSubView::SummaryMode, "Summary Breakdown"),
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

        if let Some(ref ts) = snap.last_scan_time {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("Last scan: {ts} (#{})", snap.scan_count))
                        .size(11.0)
                        .monospace()
                        .color(p.on_surface_variant),
                );
            });
        }
    });

    ui.add_space(8.0);

    match st.sub_view {
        WifiSubView::NetworksAndSpectrum => render_networks_and_spectrum(ui, p, st, &snap.networks),
        WifiSubView::SignalTimeline => render_signal_timeline(ui, p, st, &snap.networks),
        WifiSubView::ChannelAdvisor => render_channel_advisor(
            ui,
            p,
            &snap.recommendations_24,
            &snap.recommendations_5,
            &snap.recommendations_6,
        ),
        WifiSubView::SummaryMode => render_summary_mode(ui, p, st, &snap.networks),
    }
}

fn render_networks_and_spectrum(
    ui: &mut egui::Ui,
    p: M3Palette,
    st: &mut WifiUiState,
    networks: &[WifiNetwork],
) {
    // ─── Top RF Channel Spectrum Overlap Graph ────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("RF CHANNEL SPECTRUM & OVERLAP ANALYZER")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            ui.add_space(8.0);
            for (b, lbl) in [
                (WifiBand::Band24Ghz, "2.4 GHz (Ch 1-14)"),
                (WifiBand::Band5Ghz, "5 GHz (Ch 36-165)"),
                (WifiBand::Band6Ghz, "6 GHz (Wi-Fi 6E)"),
            ] {
                let sel = st.spectrum_band == b;
                let btn = egui::Button::new(
                    RichText::new(lbl)
                        .size(11.0)
                        .color(if sel { p.on_primary_container } else { p.on_surface_variant }),
                )
                .fill(if sel { p.primary_container } else { p.surface_container_highest });
                if ui.add(btn).clicked() {
                    st.spectrum_band = b;
                }
            }
        });
        ui.add_space(4.0);
        draw_rf_spectrum_canvas(ui, p, networks, st.spectrum_band, st.selected_bssid.as_deref());
    });

    ui.add_space(8.0);

    // ─── Filter & Sort Bar ────────────────────────────────────────────────────
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Filter:").size(11.5).color(p.on_surface_variant));
        ui.add(
            egui::TextEdit::singleline(&mut st.search)
                .hint_text("SSID, BSSID, vendor, channel, security...")
                .desired_width(210.0),
        );
        for (bf, lbl) in [
            (WifiBandFilter::All, "All Bands"),
            (WifiBandFilter::Band24, "2.4 GHz"),
            (WifiBandFilter::Band5, "5 GHz"),
            (WifiBandFilter::Band6, "6 GHz"),
        ] {
            if ui.selectable_label(st.band_filter == bf, lbl).clicked() {
                st.band_filter = bf;
            }
        }
        ui.separator();
        ui.label(RichText::new("Sort:").size(11.5).color(p.on_surface_variant));
        for (sc, lbl) in [
            (WifiSortCol::Rssi, "RSSI"),
            (WifiSortCol::Ssid, "SSID"),
            (WifiSortCol::Channel, "Ch"),
            (WifiSortCol::Width, "Width"),
            (WifiSortCol::Util, "Util%"),
            (WifiSortCol::Security, "Sec"),
        ] {
            if ui.selectable_label(st.sort_col == sc, lbl).clicked() {
                st.sort_col = sc;
            }
        }
    });

    ui.add_space(6.0);

    let q = st.search.trim().to_lowercase();
    let mut filtered: Vec<&WifiNetwork> = networks
        .iter()
        .filter(|n| match st.band_filter {
            WifiBandFilter::All => true,
            WifiBandFilter::Band24 => n.band == WifiBand::Band24Ghz,
            WifiBandFilter::Band5 => n.band == WifiBand::Band5Ghz,
            WifiBandFilter::Band6 => n.band == WifiBand::Band6Ghz,
        })
        .filter(|n| {
            q.is_empty()
                || n.ssid.to_lowercase().contains(&q)
                || n.bssid.to_lowercase().contains(&q)
                || n.vendor.to_lowercase().contains(&q)
                || n.security.to_lowercase().contains(&q)
                || n.channel.to_string().contains(&q)
                || n.generation.to_lowercase().contains(&q)
        })
        .collect();

    filtered.sort_by(|a, b| match st.sort_col {
        WifiSortCol::Rssi => b.rssi_dbm.cmp(&a.rssi_dbm),
        WifiSortCol::Ssid => a.ssid.to_lowercase().cmp(&b.ssid.to_lowercase()),
        WifiSortCol::Channel => a.freq_mhz.cmp(&b.freq_mhz),
        WifiSortCol::Width => b.channel_width_mhz.cmp(&a.channel_width_mhz),
        WifiSortCol::Security => a.security.cmp(&b.security),
        WifiSortCol::Util => b
            .channel_utilization_pct
            .unwrap_or(0)
            .cmp(&a.channel_utilization_pct.unwrap_or(0)),
    });

    // ─── Access Point Table ───────────────────────────────────────────────────
    let table_h = if st.selected_bssid.is_some() { 200.0 } else { 320.0 };
    m3_card(ui, p, "", |ui| {
        egui::ScrollArea::both()
            .id_salt("wifi_ap_table")
            .max_height(table_h)
            .show(ui, |ui| {
                egui::Grid::new("wifi_ap_grid")
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for h in [
                            "SSID",
                            "Signal",
                            "Ch / Width",
                            "Standard",
                            "Security / PMF",
                            "BSS Load",
                            "Max PHY",
                            "Roaming",
                            "BSSID",
                            "Vendor / Model",
                        ] {
                            ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                        }
                        ui.end_row();

                        for ap in &filtered {
                            let is_sel = st.selected_bssid.as_deref() == Some(ap.bssid.as_str());
                            let ssid_text = if ap.is_connected {
                                format!("* {}", ap.ssid)
                            } else {
                                ap.ssid.clone()
                            };
                            let ssid_col = if ap.is_connected {
                                p.success
                            } else if ap.hidden {
                                p.on_surface_variant
                            } else {
                                p.on_surface
                            };
                            if ui
                                .selectable_label(
                                    is_sel,
                                    RichText::new(ssid_text).size(11.5).strong().color(ssid_col),
                                )
                                .clicked()
                            {
                                st.selected_bssid = if is_sel { None } else { Some(ap.bssid.clone()) };
                                st.spectrum_band = ap.band;
                            }

                            let sig_col = rssi_color(ap.rssi_dbm, p);
                            ui.label(
                                RichText::new(format!("{} dBm ({}%)", ap.rssi_dbm, ap.signal_quality))
                                    .size(11.5)
                                    .monospace()
                                    .color(sig_col),
                            );

                            ui.label(
                                RichText::new(format!(
                                    "{} Ch {} ({}MHz)",
                                    ap.band.label(),
                                    ap.channel,
                                    ap.channel_width_mhz
                                ))
                                .size(11.0)
                                .monospace()
                                .color(p.on_surface),
                            );

                            ui.label(
                                RichText::new(format!("{} ({}x{})", ap.phy_short, ap.streams, ap.streams))
                                    .size(11.0)
                                    .color(p.primary),
                            );

                            let sec_col = if ap.security.contains("WPA3") {
                                p.success
                            } else if ap.security == "Open" || ap.security.contains("WEP") {
                                p.error
                            } else {
                                p.on_surface
                            };
                            let sec_lbl = if ap.wps_enabled {
                                format!("{} [WPS]", ap.security)
                            } else if ap.pmf != "None" {
                                format!("{} [PMF:{}]", ap.security, &ap.pmf[..3])
                            } else {
                                ap.security.clone()
                            };
                            ui.label(RichText::new(sec_lbl).size(11.0).color(sec_col));

                            let load_lbl = match (ap.bss_clients, ap.channel_utilization_pct) {
                                (Some(c), Some(u)) => format!("{c} sta / {u}%"),
                                _ => "—".to_string(),
                            };
                            let load_col = match ap.channel_utilization_pct {
                                Some(u) if u >= 65 => p.error,
                                Some(u) if u >= 35 => p.warning,
                                Some(_) => p.success,
                                None => p.on_surface_variant,
                            };
                            ui.label(RichText::new(load_lbl).size(11.0).monospace().color(load_col));

                            ui.label(
                                RichText::new(format!("{:.0} Mbps", ap.max_rate_mbps))
                                    .size(11.0)
                                    .monospace()
                                    .color(p.on_surface_variant),
                            );

                            ui.label(
                                RichText::new(&ap.roaming_flags)
                                    .size(11.0)
                                    .monospace()
                                    .color(p.on_surface_variant),
                            );

                            ui.label(
                                RichText::new(&ap.bssid)
                                    .size(11.0)
                                    .monospace()
                                    .color(p.on_surface_variant),
                            );

                            let vm = if ap.router_model.is_empty() {
                                ap.vendor.clone()
                            } else {
                                format!("{} ({})", ap.vendor, ap.router_model)
                            };
                            ui.label(RichText::new(vm).size(11.0).color(p.on_surface));

                            ui.end_row();
                        }
                    });
            });
    });

    // ─── Lower Detail Pane: 802.11 Information Elements (IE) Dissector ────────
    if let Some(sel_bssid) = st.selected_bssid.as_deref() {
        if let Some(ap) = networks.iter().find(|n| n.bssid == sel_bssid) {
            ui.add_space(8.0);
            m3_card(ui, p, "", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "802.11 BEACON & INFORMATION ELEMENTS — {} ({})",
                            ap.ssid, ap.bssid
                        ))
                        .size(11.0)
                        .strong()
                        .color(p.primary),
                    );
                    m3_chip(
                        ui,
                        &format!(
                            "Freq {} MHz • Beacon {} ms • Uptime {} • Country {} • {} IEs ({} B)",
                            ap.freq_mhz,
                            ap.beacon_period_ms,
                            format_uptime(ap.uptime_secs),
                            if ap.country_code.is_empty() { "—" } else { &ap.country_code },
                            ap.decoded_ies.len(),
                            ap.raw_ies.len()
                        ),
                        p.surface_container_highest,
                        p.on_surface_variant,
                    );
                    if let Some(bc) = ap.bss_color {
                        m3_chip(ui, &format!("BSS Color {bc}"), p.secondary_container, p.on_secondary_container);
                    }
                });
                ui.add_space(4.0);

                egui::ScrollArea::both()
                    .id_salt("wifi_ie_scroll")
                    .max_height(150.0)
                    .show(ui, |ui| {
                        egui::Grid::new("wifi_ie_grid")
                            .striped(true)
                            .spacing([12.0, 3.0])
                            .show(ui, |ui| {
                                for h in ["ID", "Element Name", "Len", "Decoded Fields", "Raw Hex"] {
                                    ui.label(RichText::new(h).size(10.5).strong().color(p.on_surface_variant));
                                }
                                ui.end_row();
                                for ie in &ap.decoded_ies {
                                    let id_lbl = if let Some(ext) = ie.ext_id {
                                        format!("0x{:02X}/0x{:02X}", ie.id, ext)
                                    } else {
                                        format!("0x{:02X} ({})", ie.id, ie.id)
                                    };
                                    ui.label(RichText::new(id_lbl).size(10.5).monospace().color(p.primary));
                                    ui.label(RichText::new(&ie.name).size(10.5).strong().color(p.on_surface));
                                    ui.label(RichText::new(format!("{} B", ie.len)).size(10.5).monospace().color(p.on_surface_variant));
                                    ui.label(RichText::new(&ie.summary).size(10.5).color(p.on_surface));
                                    ui.label(RichText::new(&ie.hex).size(10.0).monospace().color(p.on_surface_variant));
                                    ui.end_row();
                                }
                            });
                    });
            });
        }
    }
}

fn draw_rf_spectrum_canvas(
    ui: &mut egui::Ui,
    p: M3Palette,
    networks: &[WifiNetwork],
    band: WifiBand,
    selected_bssid: Option<&str>,
) {
    let desired = Vec2::new(ui.available_width().max(400.0), 175.0);
    let (rect, _resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.surface_container_low);
    painter.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0_f32, p.outline_variant.gamma_multiply(0.45)),
        egui::StrokeKind::Inside,
    );

    let pad_l = 42.0;
    let pad_r = 14.0;
    let pad_t = 14.0;
    let pad_b = 24.0;
    let plot = Rect::from_min_max(
        Pos2::new(rect.min.x + pad_l, rect.min.y + pad_t),
        Pos2::new(rect.max.x - pad_r, rect.max.y - pad_b),
    );

    let (x_min, x_max, ticks): (f32, f32, Vec<(f32, String)>) = match band {
        WifiBand::Band24Ghz => (
            2395.0,
            2495.0,
            (1..=13)
                .map(|c| ((2407 + c * 5) as f32, c.to_string()))
                .collect(),
        ),
        WifiBand::Band5Ghz => (
            5150.0,
            5860.0,
            vec![36, 44, 52, 60, 100, 108, 116, 124, 132, 140, 149, 157, 165]
                .into_iter()
                .map(|c| ((5000 + c * 5) as f32, c.to_string()))
                .collect(),
        ),
        WifiBand::Band6Ghz => (
            5930.0,
            7130.0,
            vec![1, 21, 37, 53, 69, 85, 101, 117, 133, 149, 165, 181, 197, 213]
                .into_iter()
                .map(|c| ((5950 + c * 5) as f32, c.to_string()))
                .collect(),
        ),
    };

    let y_min_dbm = -100.0f32;
    let y_max_dbm = -20.0f32;

    let map_x = |freq: f32| -> f32 {
        plot.min.x + ((freq - x_min) / (x_max - x_min)).clamp(0.0, 1.0) * plot.width()
    };
    let map_y = |dbm: f32| -> f32 {
        plot.max.y - ((dbm - y_min_dbm) / (y_max_dbm - y_min_dbm)).clamp(0.0, 1.0) * plot.height()
    };

    // Horizontal dBm grid
    for dbm in [-90, -75, -60, -45, -30] {
        let y = map_y(dbm as f32);
        painter.line_segment(
            [Pos2::new(plot.min.x, y), Pos2::new(plot.max.x, y)],
            Stroke::new(0.7_f32, p.outline_variant.gamma_multiply(0.28)),
        );
        painter.text(
            Pos2::new(rect.min.x + 6.0, y),
            egui::Align2::LEFT_CENTER,
            format!("{dbm}"),
            egui::FontId::monospace(9.5),
            p.on_surface_variant,
        );
    }

    // Vertical channel grid
    for (freq, lbl) in &ticks {
        let x = map_x(*freq);
        painter.line_segment(
            [Pos2::new(x, plot.min.y), Pos2::new(x, plot.max.y)],
            Stroke::new(0.6_f32, p.outline_variant.gamma_multiply(0.2)),
        );
        painter.text(
            Pos2::new(x, plot.max.y + 11.0),
            egui::Align2::CENTER_CENTER,
            lbl,
            egui::FontId::monospace(9.5),
            p.on_surface_variant,
        );
    }

    let palette_cols = [
        Color32::from_rgb(96, 165, 250),
        Color32::from_rgb(52, 211, 153),
        Color32::from_rgb(251, 191, 36),
        Color32::from_rgb(244, 114, 182),
        Color32::from_rgb(167, 139, 250),
        Color32::from_rgb(56, 189, 248),
        Color32::from_rgb(251, 146, 60),
        Color32::from_rgb(163, 230, 53),
    ];

    let band_aps: Vec<&WifiNetwork> = networks.iter().filter(|n| n.band == band).collect();
    if band_aps.is_empty() {
        painter.text(
            plot.center(),
            egui::Align2::CENTER_CENTER,
            format!("No {} access points currently detected", band.label()),
            egui::FontId::proportional(12.5),
            p.on_surface_variant,
        );
        return;
    }

    let mut placed_labels: Vec<Pos2> = Vec::new();

    for (idx, ap) in band_aps.iter().enumerate() {
        let col = palette_cols[idx % palette_cols.len()];
        let is_sel = selected_bssid == Some(ap.bssid.as_str());
        let center_freq = crate::pro::wifi::channel_to_freq_mhz(band, ap.center_channel) as f32;
        let half_bw = (ap.channel_width_mhz as f32 * 0.5).max(10.0);
        let peak_dbm = (ap.rssi_dbm as f32).clamp(y_min_dbm + 4.0, y_max_dbm - 2.0);

        // Smooth RF spectral mask polygon (raised-cosine flat-top OFDM curve)
        let steps = 28usize;
        let mut pts = Vec::with_capacity(steps + 3);
        let f_start = center_freq - half_bw;
        let f_end = center_freq + half_bw;
        pts.push(Pos2::new(map_x(f_start), plot.max.y));
        for s in 0..=steps {
            let t = s as f32 / steps as f32; // 0..1
            let f = f_start + t * (f_end - f_start);
            let norm = (t * 2.0 - 1.0).abs(); // 0 at center, 1 at edge
            // Flat top over inner 65%, smooth cosine rolloff on outer 35%
            let shape = if norm <= 0.65 {
                1.0
            } else {
                let u = (norm - 0.65) / 0.35;
                0.5 * (1.0 + (u * std::f32::consts::PI).cos())
            };
            let dbm = y_min_dbm + (peak_dbm - y_min_dbm) * shape;
            pts.push(Pos2::new(map_x(f), map_y(dbm)));
        }
        pts.push(Pos2::new(map_x(f_end), plot.max.y));

        let fill_alpha = if is_sel { 0.30 } else { 0.13 };
        let stroke_w = if is_sel { 2.6_f32 } else { 1.6_f32 };
        painter.add(egui::Shape::convex_polygon(
            pts.clone(),
            col.gamma_multiply(fill_alpha),
            Stroke::NONE,
        ));
        painter.add(egui::Shape::line(
            pts[1..pts.len() - 1].to_vec(),
            Stroke::new(stroke_w, col),
        ));

        // Non-overlapping peak label (skip or nudge vertically if colliding)
        let mut peak_pos = Pos2::new(map_x(center_freq), map_y(peak_dbm) - 8.0);
        let mut collided = false;
        for prev in &placed_labels {
            if (prev.x - peak_pos.x).abs() < 78.0 && (prev.y - peak_pos.y).abs() < 12.0 {
                peak_pos.y = (peak_pos.y - 12.0).max(plot.min.y + 8.0);
                if (prev.y - peak_pos.y).abs() < 11.0 {
                    collided = true;
                }
            }
        }
        if !collided || is_sel {
            placed_labels.push(peak_pos);
            let short_ssid = if ap.ssid.len() > 14 {
                format!("{}..", &ap.ssid[..12])
            } else {
                ap.ssid.clone()
            };
            painter.text(
                peak_pos,
                egui::Align2::CENTER_CENTER,
                format!("{short_ssid} ({})", ap.rssi_dbm),
                egui::FontId::proportional(if is_sel { 10.5 } else { 9.5 }),
                col,
            );
        }
    }
}

fn render_signal_timeline(
    ui: &mut egui::Ui,
    p: M3Palette,
    st: &mut WifiUiState,
    networks: &[WifiNetwork],
) {
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("LIVE SIGNAL STRENGTH OVER TIME (dBm)")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            for (bf, lbl) in [
                (WifiBandFilter::All, "All"),
                (WifiBandFilter::Band24, "2.4 GHz"),
                (WifiBandFilter::Band5, "5 GHz"),
                (WifiBandFilter::Band6, "6 GHz"),
            ] {
                if ui.selectable_label(st.band_filter == bf, lbl).clicked() {
                    st.band_filter = bf;
                }
            }
        });
        ui.add_space(6.0);

        let plot_nets: Vec<&WifiNetwork> = networks
            .iter()
            .filter(|n| match st.band_filter {
                WifiBandFilter::All => true,
                WifiBandFilter::Band24 => n.band == WifiBand::Band24Ghz,
                WifiBandFilter::Band5 => n.band == WifiBand::Band5Ghz,
                WifiBandFilter::Band6 => n.band == WifiBand::Band6Ghz,
            })
            .take(12)
            .collect();

        Plot::new("wifi_rssi_time_plot")
            .height(380.0)
            .legend(Legend::default())
            .include_y(-100.0)
            .include_y(-25.0)
            .y_axis_label("RSSI (dBm)")
            .x_axis_label("Elapsed (s)")
            .show(ui, |plot_ui| {
                for ap in plot_nets {
                    let pts: PlotPoints = ap
                        .rssi_history
                        .iter()
                        .map(|&(t, r)| [t, r as f64])
                        .collect();
                    let name = format!("{} (Ch {})", ap.ssid, ap.channel);
                    plot_ui.line(Line::new(pts).name(name).width(2.0_f32));
                }
            });
    });
}

fn render_channel_advisor(
    ui: &mut egui::Ui,
    p: M3Palette,
    rec24: &[ChannelRecommendation],
    rec5: &[ChannelRecommendation],
    rec6: &[ChannelRecommendation],
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (title, recs) in [
            ("2.4 GHz CHANNEL INTERFERENCE & RECOMMENDATIONS", rec24),
            ("5 GHz CHANNEL INTERFERENCE & RECOMMENDATIONS", rec5),
            ("6 GHz (Wi-Fi 6E) CLEAN CHANNELS", rec6),
        ] {
            m3_card(ui, p, "", |ui| {
                let best = recs.iter().max_by_key(|r| r.quality_score);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(title).size(11.0).strong().color(p.primary));
                    if let Some(b) = best {
                        m3_chip(
                            ui,
                            &format!(
                                "Best Channel: Ch {} ({} MHz) — Score {}/100",
                                b.channel, b.freq_mhz, b.quality_score
                            ),
                            p.primary_container,
                            p.on_primary_container,
                        );
                    }
                });
                ui.add_space(6.0);

                egui::Grid::new(format!("ch_adv_{title}"))
                    .striped(true)
                    .spacing([12.0, 4.0])
                    .show(ui, |ui| {
                        for h in ["Ch", "Freq", "Co-Ch APs", "Overlap APs", "Strongest", "Util%", "Score"] {
                            ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                        }
                        ui.end_row();
                        for r in recs {
                            ui.label(RichText::new(format!("Ch {}", r.channel)).size(11.5).strong().monospace());
                            ui.label(RichText::new(format!("{} MHz", r.freq_mhz)).size(11.0).monospace().color(p.on_surface_variant));
                            ui.label(RichText::new(r.co_channel_aps.to_string()).size(11.0).monospace());
                            ui.label(RichText::new(r.overlapping_aps.to_string()).size(11.0).monospace());
                            ui.label(
                                RichText::new(
                                    r.strongest_rssi
                                        .map(|v| format!("{v} dBm"))
                                        .unwrap_or_else(|| "—".to_string()),
                                )
                                .size(11.0)
                                .monospace(),
                            );
                            ui.label(
                                RichText::new(
                                    r.avg_utilization_pct
                                        .map(|u| format!("{u}%"))
                                        .unwrap_or_else(|| "—".to_string()),
                                )
                                .size(11.0)
                                .monospace(),
                            );
                            let sc_col = if r.quality_score >= 80 {
                                p.success
                            } else if r.quality_score >= 50 {
                                p.warning
                            } else {
                                p.error
                            };
                            ui.horizontal(|ui| {
                                let bar = egui::ProgressBar::new(r.quality_score as f32 / 100.0)
                                    .desired_width(110.0)
                                    .fill(sc_col)
                                    .text(format!("{}/100", r.quality_score));
                                ui.add(bar);
                            });
                            ui.end_row();
                        }
                    });
            });
            ui.add_space(8.0);
        }
    });
}

fn render_summary_mode(
    ui: &mut egui::Ui,
    p: M3Palette,
    st: &mut WifiUiState,
    networks: &[WifiNetwork],
) {
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("SUMMARY BREAKDOWN (WIFIINFOVIEW SUMMARY MODE)")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            for (g, lbl) in [
                (WifiSummaryGroup::Channel, "By Channel"),
                (WifiSummaryGroup::Vendor, "By Vendor"),
                (WifiSummaryGroup::Generation, "By Wi-Fi Gen"),
                (WifiSummaryGroup::Security, "By Security"),
            ] {
                if ui.selectable_label(st.summary_group == g, lbl).clicked() {
                    st.summary_group = g;
                }
            }
        });
        ui.add_space(8.0);

        let mut groups: BTreeMap<String, Vec<&WifiNetwork>> = BTreeMap::new();
        for n in networks {
            let key = match st.summary_group {
                WifiSummaryGroup::Channel => format!("{} — Ch {:03}", n.band.label(), n.channel),
                WifiSummaryGroup::Vendor => n.vendor.clone(),
                WifiSummaryGroup::Generation => n.generation.clone(),
                WifiSummaryGroup::Security => n.security.clone(),
            };
            groups.entry(key).or_default().push(n);
        }

        let mut rows: Vec<(String, Vec<&WifiNetwork>)> = groups.into_iter().collect();
        rows.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        egui::Grid::new("wifi_summary_grid")
            .striped(true)
            .spacing([16.0, 5.0])
            .show(ui, |ui| {
                for h in ["Group", "AP Count", "Share", "Avg RSSI", "Strongest RSSI", "Sample SSIDs"] {
                    ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                }
                ui.end_row();
                let total = networks.len().max(1) as f32;
                for (key, aps) in rows {
                    let cnt = aps.len();
                    let avg_rssi = aps.iter().map(|a| a.rssi_dbm as f32).sum::<f32>() / cnt as f32;
                    let max_rssi = aps.iter().map(|a| a.rssi_dbm).max().unwrap_or(-100);
                    let samples: String = aps
                        .iter()
                        .take(3)
                        .map(|a| a.ssid.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.label(RichText::new(key).size(11.5).strong().color(p.on_surface));
                    ui.label(RichText::new(cnt.to_string()).size(11.5).monospace().color(p.primary));
                    ui.add(
                        egui::ProgressBar::new(cnt as f32 / total)
                            .desired_width(90.0)
                            .fill(p.primary)
                            .text(format!("{:.0}%", (cnt as f32 / total) * 100.0)),
                    );
                    ui.label(RichText::new(format!("{avg_rssi:.0} dBm")).size(11.0).monospace());
                    ui.label(
                        RichText::new(format!("{max_rssi} dBm"))
                            .size(11.0)
                            .monospace()
                            .color(rssi_color(max_rssi, p)),
                    );
                    ui.label(RichText::new(samples).size(11.0).color(p.on_surface_variant));
                    ui.end_row();
                }
            });
    });
}

fn rssi_color(rssi: i32, p: M3Palette) -> Color32 {
    if rssi >= -55 {
        p.success
    } else if rssi >= -72 {
        p.warning
    } else {
        p.error
    }
}

fn format_uptime(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

fn save_export_bytes(filename: &str, data: &[u8]) -> String {
    let base = std::env::var("USERPROFILE")
        .map(|u| std::path::PathBuf::from(u).join("Desktop"))
        .unwrap_or_else(|_| std::env::temp_dir());
    let path = base.join(filename);
    match std::fs::write(&path, data) {
        Ok(_) => format!("Saved to {}", path.display()),
        Err(e) => format!("Export failed: {e}"),
    }
}
