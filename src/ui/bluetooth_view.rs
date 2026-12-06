use crate::pro::bluetooth::{
    export_bt_csv, export_bt_json, BluetoothScannerEngine, BtDevice, BtProtocol, GattInspectionResult,
};
use crate::ui::m3::{m3_card, m3_chip, M3Palette};
use egui::{Color32, Pos2, RichText, Stroke, Vec2};
use egui_plot::{Legend, Line, Plot, PlotPoints};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtSubView {
    DevicesAndGatt,
    SignalAndRadar,
    ActivityLog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtFilter {
    All,
    BleOnly,
    ClassicOnly,
    NamedOnly,
    Connectable,
    Beacons,
    HidePaired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BtSortCol {
    Rssi,
    Name,
    Packets,
    Distance,
    LastSeen,
}

pub struct BluetoothUiState {
    pub engine: BluetoothScannerEngine,
    pub initialized: bool,
    pub sub_view: BtSubView,
    pub filter: BtFilter,
    pub sort_col: BtSortCol,
    pub search: String,
    pub selected_addr: Option<u64>,
    pub export_status: Option<(String, Instant)>,
}

impl Default for BluetoothUiState {
    fn default() -> Self {
        Self {
            engine: BluetoothScannerEngine::new(),
            initialized: false,
            sub_view: BtSubView::DevicesAndGatt,
            filter: BtFilter::All,
            sort_col: BtSortCol::Rssi,
            search: String::new(),
            selected_addr: None,
            export_status: None,
        }
    }
}

pub fn render_bluetooth_scanner(ui: &mut egui::Ui, p: M3Palette, st: &mut BluetoothUiState) {
    if !st.initialized {
        st.initialized = true;
        st.engine.refresh_classic_and_radios_async(false);
        st.engine.start_ble_watcher();
    }

    let snap = st.engine.state.read().unwrap().clone();

    // ─── Top Radio & Controls Card ────────────────────────────────────────────
    m3_card(ui, p, "", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("BLUETOOTH CLASSIC & BLE ANALYZER + GATT EXPLORER (NRF CONNECT + MS BLE + BLUETOOTHVIEW)")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ble_cnt = snap.devices.iter().filter(|d| d.protocol != BtProtocol::Classic).count();
                let cls_cnt = snap.devices.iter().filter(|d| d.protocol != BtProtocol::Ble).count();
                m3_chip(
                    ui,
                    &format!("{} Devices ({ble_cnt} BLE • {cls_cnt} Classic • {} pkts)", snap.devices.len(), snap.ble_packets_total),
                    p.secondary_container,
                    p.on_secondary_container,
                );
            });
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if let Some(radio) = snap.radios.first() {
                m3_chip(
                    ui,
                    &format!(
                        "Radio: {} ({}) • {}",
                        radio.name, radio.address, radio.manufacturer
                    ),
                    p.surface_container_highest,
                    p.on_surface,
                );
            } else {
                m3_chip(ui, "Radio: Windows Bluetooth Stack", p.surface_container_highest, p.on_surface_variant);
            }

            if snap.ble_watching {
                let stop_btn = egui::Button::new(RichText::new("Stop BLE Scan").color(Color32::from_rgb(20, 20, 24)).strong())
                    .fill(p.error);
                if ui.add(stop_btn).clicked() {
                    st.engine.stop_ble_watcher();
                }
            } else {
                let start_btn = egui::Button::new(RichText::new("Start Live BLE Scan").color(p.on_primary).strong())
                    .fill(p.primary);
                if ui.add(start_btn).clicked() {
                    st.engine.start_ble_watcher();
                }
            }

            if ui.button("Refresh Classic").on_hover_text("Re-enumerate paired & nearby BR/EDR Classic devices").clicked() {
                st.engine.refresh_classic_and_radios_async(true);
            }

            if ui.button("Clear").clicked() {
                st.engine.clear();
                st.selected_addr = None;
            }

            ui.separator();
            ui.label(RichText::new("Export:").size(11.5).color(p.on_surface_variant));
            if ui.button("CSV").clicked() {
                let csv = export_bt_csv(&snap.devices);
                st.export_status = Some((save_bt_export("hwforge_bluetooth_scan.csv", csv.as_bytes()), Instant::now()));
            }
            if ui.button("JSON").clicked() {
                let json = export_bt_json(&snap.devices);
                st.export_status = Some((save_bt_export("hwforge_bluetooth_scan.json", json.as_bytes()), Instant::now()));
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

    // ─── Sub-View Segmented Pills ─────────────────────────────────────────────
    ui.horizontal_wrapped(|ui| {
        for (sv, lbl) in [
            (BtSubView::DevicesAndGatt, "Devices & GATT Explorer"),
            (BtSubView::SignalAndRadar, "BLE Signal & Proximity Radar"),
            (BtSubView::ActivityLog, "Arrival & Activity Log"),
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

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let status_txt = if snap.ble_watching { "LIVE BLE ACTIVE" } else { "BLE PAUSED" };
            let status_col = if snap.ble_watching { p.success } else { p.on_surface_variant };
            ui.label(RichText::new(status_txt).size(11.0).strong().color(status_col));
        });
    });

    ui.add_space(8.0);

    match st.sub_view {
        BtSubView::DevicesAndGatt => render_devices_and_gatt(
            ui,
            p,
            st,
            &snap.devices,
            snap.gatt_loading,
            snap.gatt_result.as_ref(),
        ),
        BtSubView::SignalAndRadar => render_signal_and_radar(ui, p, &snap.devices, st.selected_addr),
        BtSubView::ActivityLog => render_activity_log(ui, p, &snap.events),
    }
}

fn render_devices_and_gatt(
    ui: &mut egui::Ui,
    p: M3Palette,
    st: &mut BluetoothUiState,
    devices: &[BtDevice],
    gatt_loading: bool,
    gatt_result: Option<&GattInspectionResult>,
) {
    // Filter + Sort Row
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Filter:").size(11.5).color(p.on_surface_variant));
        ui.add(
            egui::TextEdit::singleline(&mut st.search)
                .hint_text("Name, MAC, vendor, beacon, service...")
                .desired_width(210.0),
        );
        for (f, lbl) in [
            (BtFilter::All, "All"),
            (BtFilter::BleOnly, "BLE"),
            (BtFilter::ClassicOnly, "Classic"),
            (BtFilter::NamedOnly, "Named"),
            (BtFilter::Connectable, "Connectable"),
            (BtFilter::Beacons, "Beacons"),
            (BtFilter::HidePaired, "Hide Paired"),
        ] {
            if ui.selectable_label(st.filter == f, lbl).clicked() {
                st.filter = f;
            }
        }
        ui.separator();
        ui.label(RichText::new("Sort:").size(11.5).color(p.on_surface_variant));
        for (sc, lbl) in [
            (BtSortCol::Rssi, "RSSI"),
            (BtSortCol::Distance, "Dist"),
            (BtSortCol::Packets, "Pkts"),
            (BtSortCol::Name, "Name"),
            (BtSortCol::LastSeen, "Seen"),
        ] {
            if ui.selectable_label(st.sort_col == sc, lbl).clicked() {
                st.sort_col = sc;
            }
        }
    });

    ui.add_space(6.0);

    let q = st.search.trim().to_lowercase();
    let mut filtered: Vec<&BtDevice> = devices
        .iter()
        .filter(|d| match st.filter {
            BtFilter::All => true,
            BtFilter::BleOnly => d.protocol == BtProtocol::Ble || d.protocol == BtProtocol::DualMode,
            BtFilter::ClassicOnly => d.protocol == BtProtocol::Classic || d.protocol == BtProtocol::DualMode,
            BtFilter::NamedOnly => !d.name.starts_with("BLE ") && !d.name.starts_with("Apple ") && !d.name.starts_with("Microsoft "),
            BtFilter::Connectable => d.connectable,
            BtFilter::Beacons => d.beacon_protocol != "—",
            BtFilter::HidePaired => !d.paired,
        })
        .filter(|d| {
            q.is_empty()
                || d.name.to_lowercase().contains(&q)
                || d.address.to_lowercase().contains(&q)
                || d.manufacturer.to_lowercase().contains(&q)
                || d.beacon_protocol.to_lowercase().contains(&q)
                || d.major_class.to_lowercase().contains(&q)
                || d.service_uuids.iter().any(|u| u.to_lowercase().contains(&q))
        })
        .collect();

    filtered.sort_by(|a, b| match st.sort_col {
        BtSortCol::Rssi => b.rssi_dbm.unwrap_or(-127).cmp(&a.rssi_dbm.unwrap_or(-127)),
        BtSortCol::Distance => a
            .estimated_distance_m
            .unwrap_or(999.0)
            .partial_cmp(&b.estimated_distance_m.unwrap_or(999.0))
            .unwrap_or(std::cmp::Ordering::Equal),
        BtSortCol::Packets => b.packet_count.cmp(&a.packet_count),
        BtSortCol::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        BtSortCol::LastSeen => b.last_seen.cmp(&a.last_seen),
    });

    let show_lower = st.selected_addr.is_some() || gatt_loading || gatt_result.is_some();
    let table_h = if show_lower { 230.0 } else { 420.0 };

    m3_card(ui, p, "", |ui| {
        egui::ScrollArea::both()
            .id_salt("bt_devices_scroll")
            .max_height(table_h)
            .show(ui, |ui| {
                egui::Grid::new("bt_devices_grid")
                    .striped(true)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        for h in [
                            "Proto",
                            "Device Name",
                            "RSSI",
                            "Dist",
                            "Vendor",
                            "Beacon / Class",
                            "MAC Address",
                            "Type",
                            "Pkts",
                            "GATT",
                        ] {
                            ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                        }
                        ui.end_row();

                        for dev in &filtered {
                            let is_sel = st.selected_addr == Some(dev.address_u64);
                            let pcol = match dev.protocol {
                                BtProtocol::Ble => p.primary,
                                BtProtocol::Classic => p.tertiary,
                                BtProtocol::DualMode => p.success,
                            };
                            ui.label(RichText::new(dev.protocol.label()).size(10.5).strong().color(pcol));

                            let name_col = if dev.connected { p.success } else { p.on_surface };
                            if ui
                                .selectable_label(
                                    is_sel,
                                    RichText::new(&dev.name).size(11.5).strong().color(name_col),
                                )
                                .clicked()
                            {
                                st.selected_addr = if is_sel { None } else { Some(dev.address_u64) };
                            }

                            if let Some(rssi) = dev.rssi_dbm {
                                let rcol = if rssi >= -60 {
                                    p.success
                                } else if rssi >= -78 {
                                    p.warning
                                } else {
                                    p.error
                                };
                                ui.label(RichText::new(format!("{rssi} dBm")).size(11.0).monospace().color(rcol));
                            } else {
                                ui.label(RichText::new("—").size(11.0).color(p.on_surface_variant));
                            }

                            if let Some(m) = dev.estimated_distance_m {
                                ui.label(RichText::new(format!("~{m:.1} m")).size(11.0).monospace().color(p.on_surface));
                            } else {
                                ui.label(RichText::new("—").size(11.0).color(p.on_surface_variant));
                            }

                            ui.label(RichText::new(&dev.manufacturer).size(11.0).color(p.on_surface));

                            let bcls = if dev.beacon_protocol != "—" {
                                if dev.beacon_detail.is_empty() {
                                    dev.beacon_protocol.clone()
                                } else {
                                    format!("{} ({})", dev.beacon_protocol, dev.beacon_detail)
                                }
                            } else if !dev.minor_class.is_empty() {
                                format!("{} / {}", dev.major_class, dev.minor_class)
                            } else {
                                dev.major_class.clone()
                            };
                            ui.label(RichText::new(bcls).size(11.0).color(p.on_surface_variant));

                            ui.label(
                                RichText::new(format!("{} ({})", dev.address, if dev.address_type.starts_with("Pub") { "Pub" } else { "Rnd" }))
                                    .size(10.5)
                                    .monospace()
                                    .color(p.on_surface_variant),
                            );

                            let status = if dev.connected {
                                "Connected".to_string()
                            } else if dev.paired {
                                "Paired".to_string()
                            } else {
                                dev.adv_type.clone()
                            };
                            ui.label(
                                RichText::new(status)
                                    .size(10.5)
                                    .color(if dev.connected { p.success } else { p.on_surface_variant }),
                            );

                            ui.label(RichText::new(dev.packet_count.to_string()).size(10.5).monospace().color(p.on_surface_variant));

                            if dev.protocol != BtProtocol::Classic && dev.connectable {
                                if ui.small_button("GATT").on_hover_text("Connect and inspect live GATT services & characteristics").clicked() {
                                    st.selected_addr = Some(dev.address_u64);
                                    st.engine.inspect_gatt_async(dev.address_u64, dev.name.clone());
                                }
                            } else {
                                ui.label(RichText::new("—").size(10.5).color(p.on_surface_variant));
                            }

                            ui.end_row();
                        }
                    });
            });
    });

    // ─── Lower Inspector: Advertisement Payload + Live GATT Explorer ──────────
    if show_lower {
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            // Left: Selected Device Advertisement / Classic Metadata
            m3_card(&mut cols[0], p, "", |ui| {
                ui.label(
                    RichText::new("ADVERTISEMENT PAYLOAD & DEVICE DETAILS")
                        .size(11.0)
                        .strong()
                        .color(p.primary),
                );
                ui.add_space(4.0);
                if let Some(addr) = st.selected_addr {
                    if let Some(dev) = devices.iter().find(|d| d.address_u64 == addr) {
                        egui::Grid::new("bt_detail_kv")
                            .spacing([10.0, 3.0])
                            .show(ui, |ui| {
                                let rows: Vec<(&str, String)> = vec![
                                    ("Name", dev.name.clone()),
                                    ("Address", format!("{} ({})", dev.address, dev.address_type)),
                                    ("Manufacturer", format!("{}{}", dev.manufacturer, dev.company_id.map(|c| format!(" (0x{c:04X})")).unwrap_or_default())),
                                    ("RSSI (Min/Max)", format!(
                                        "{} dBm  ({} .. {})",
                                        dev.rssi_dbm.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                        dev.rssi_min.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                        dev.rssi_max.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
                                    )),
                                    ("TxPower / Dist", format!(
                                        "{} / {}",
                                        dev.tx_power_dbm.map(|t| format!("{t} dBm")).unwrap_or_else(|| "—".into()),
                                        dev.estimated_distance_m.map(|m| format!("~{m:.1} m")).unwrap_or_else(|| "—".into())
                                    )),
                                    ("Adv Flags", if dev.adv_flags.is_empty() { "—".into() } else { dev.adv_flags.clone() }),
                                    ("Service UUIDs", if dev.service_uuids.is_empty() { "—".into() } else { dev.service_uuids.join(", ") }),
                                    ("Mfg Data (Hex)", if dev.manufacturer_hex.is_empty() { "—".into() } else { dev.manufacturer_hex.clone() }),
                                    ("Class of Device", if dev.raw_cod == 0 { "—".into() } else { format!("0x{:06X} ({} / {} • {})", dev.raw_cod, dev.major_class, dev.minor_class, dev.service_classes) }),
                                    ("Seen", format!("First {} • Last {} ({} pkts)", dev.first_seen, dev.last_seen, dev.packet_count)),
                                ];
                                for (k, v) in rows {
                                    ui.label(RichText::new(k).size(10.5).strong().color(p.on_surface_variant));
                                    ui.label(RichText::new(v).size(10.5).monospace().color(p.on_surface));
                                    ui.end_row();
                                }
                            });
                    }
                } else {
                    ui.label(RichText::new("Select any Bluetooth or BLE device above to inspect its packet payload.").size(11.0).color(p.on_surface_variant));
                }
            });

            // Right: Live GATT Service & Characteristic Explorer
            m3_card(&mut cols[1], p, "", |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("LIVE GATT SERVICES & CHARACTERISTICS")
                            .size(11.0)
                            .strong()
                            .color(p.primary),
                    );
                    if let Some(res) = gatt_result {
                        if let Some(batt) = res.battery_pct {
                            m3_chip(ui, &format!("Battery: {batt}%"), p.primary_container, p.on_primary_container);
                        }
                    }
                });
                ui.add_space(4.0);

                if gatt_loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new("Connecting over BLE and enumerating GATT services...").size(11.5).color(p.primary));
                    });
                } else if let Some(res) = gatt_result {
                    ui.label(
                        RichText::new(format!(
                            "{} ({}) — {} at {}",
                            res.device_name, res.address, res.connection_status, res.inspected_at
                        ))
                        .size(10.5)
                        .color(p.on_surface_variant),
                    );
                    if let Some(ref e) = res.error {
                        ui.label(RichText::new(e).size(11.0).color(p.error));
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt("gatt_services_scroll")
                            .max_height(170.0)
                            .show(ui, |ui| {
                                for svc in &res.services {
                                    egui::CollapsingHeader::new(
                                        RichText::new(format!("{}  [{}] ({} chars)", svc.name, svc.uuid, svc.characteristics.len()))
                                            .size(11.0)
                                            .strong()
                                            .color(p.on_surface),
                                    )
                                    .default_open(svc.uuid == "0x1800" || svc.uuid == "0x180F" || svc.uuid == "0x180A")
                                    .show(ui, |ui| {
                                        for ch in &svc.characteristics {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(RichText::new(&ch.uuid).size(10.0).monospace().color(p.primary));
                                                ui.label(RichText::new(&ch.name).size(10.5).strong().color(p.on_surface));
                                                ui.label(RichText::new(format!("[{}]", ch.properties)).size(9.5).color(p.on_surface_variant));
                                                if let Some(ref val) = ch.value_decoded {
                                                    ui.label(RichText::new(format!("= {val}")).size(10.5).monospace().color(p.success));
                                                }
                                            });
                                        }
                                    });
                                }
                            });
                    }
                } else {
                    ui.label(
                        RichText::new("Click 'Inspect GATT' on any connectable BLE device to connect and read live GATT services, device info, and battery level.")
                            .size(11.0)
                            .color(p.on_surface_variant),
                    );
                }
            });
        });
    }
}

fn render_signal_and_radar(
    ui: &mut egui::Ui,
    p: M3Palette,
    devices: &[BtDevice],
    selected_addr: Option<u64>,
) {
    ui.columns(2, |cols| {
        // Left: Live RSSI Time-Series Plot
        m3_card(&mut cols[0], p, "", |ui| {
            ui.label(
                RichText::new("BLE RSSI SIGNAL STRENGTH OVER TIME (dBm)")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            ui.add_space(6.0);

            let ble_devs: Vec<&BtDevice> = devices
                .iter()
                .filter(|d| !d.rssi_history.is_empty())
                .take(10)
                .collect();

            Plot::new("ble_rssi_plot")
                .height(340.0)
                .legend(Legend::default())
                .include_y(-105.0)
                .include_y(-30.0)
                .y_axis_label("RSSI (dBm)")
                .x_axis_label("Elapsed (s)")
                .show(ui, |plot_ui| {
                    for dev in ble_devs {
                        let pts: PlotPoints = dev
                            .rssi_history
                            .iter()
                            .map(|&(t, r)| [t, r as f64])
                            .collect();
                        plot_ui.line(Line::new(pts).name(dev.name.clone()).width(2.0_f32));
                    }
                });
        });

        // Right: Concentric Proximity Radar
        m3_card(&mut cols[1], p, "", |ui| {
            ui.label(
                RichText::new("PROXIMITY DISTANCE RADAR (ESTIMATED METERS)")
                    .size(11.0)
                    .strong()
                    .color(p.primary),
            );
            ui.add_space(6.0);
            draw_ble_radar(ui, p, devices, selected_addr);
        });
    });
}

fn draw_ble_radar(
    ui: &mut egui::Ui,
    p: M3Palette,
    devices: &[BtDevice],
    selected_addr: Option<u64>,
) {
    let desired = Vec2::new(ui.available_width().max(280.0), 340.0);
    let (rect, _resp) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, 8.0, p.surface_container_low);
    let center = rect.center();
    let max_r = (rect.width().min(rect.height()) * 0.44).max(60.0);

    // Concentric distance rings: 1m, 3m, 8m, 20m
    for (frac, lbl) in [(0.25, "1m"), (0.50, "3m"), (0.75, "8m"), (1.0, "20m+")] {
        let r = max_r * frac;
        painter.circle_stroke(center, r, Stroke::new(1.0_f32, p.outline_variant.gamma_multiply(0.35)));
        painter.text(
            Pos2::new(center.x + 4.0, center.y - r + 8.0),
            egui::Align2::LEFT_CENTER,
            lbl,
            egui::FontId::monospace(9.5),
            p.on_surface_variant,
        );
    }
    // Crosshairs
    painter.line_segment(
        [Pos2::new(center.x - max_r, center.y), Pos2::new(center.x + max_r, center.y)],
        Stroke::new(0.7_f32, p.outline_variant.gamma_multiply(0.25)),
    );
    painter.line_segment(
        [Pos2::new(center.x, center.y - max_r), Pos2::new(center.x, center.y + max_r)],
        Stroke::new(0.7_f32, p.outline_variant.gamma_multiply(0.25)),
    );
    // Center PC dot
    painter.circle_filled(center, 5.0, p.primary);
    painter.text(
        Pos2::new(center.x, center.y + 12.0),
        egui::Align2::CENTER_CENTER,
        "THIS PC",
        egui::FontId::monospace(9.0),
        p.primary,
    );

    let ble_with_dist: Vec<&BtDevice> = devices
        .iter()
        .filter(|d| d.estimated_distance_m.is_some())
        .take(24)
        .collect();

    for dev in ble_with_dist {
        let dist = dev.estimated_distance_m.unwrap_or(10.0);
        // Log-scaled radius so 0.5m..25m distributes nicely
        let norm_r = ((dist + 0.5).ln() / (25.0f32).ln()).clamp(0.10, 0.96);
        // Deterministic angle from MAC address hash so dots don't jump around
        let angle = ((dev.address_u64 % 360) as f32).to_radians();
        let pos = Pos2::new(
            center.x + angle.cos() * max_r * norm_r,
            center.y + angle.sin() * max_r * norm_r,
        );
        let is_sel = selected_addr == Some(dev.address_u64);
        let col = if dev.beacon_protocol != "—" {
            Color32::from_rgb(251, 191, 36)
        } else if dev.connectable {
            Color32::from_rgb(52, 211, 153)
        } else {
            Color32::from_rgb(96, 165, 250)
        };
        painter.circle_filled(pos, if is_sel { 6.5 } else { 4.5 }, col);
        let short_name = if dev.name.len() > 14 {
            format!("{}..", &dev.name[..12])
        } else {
            dev.name.clone()
        };
        painter.text(
            Pos2::new(pos.x, pos.y - 10.0),
            egui::Align2::CENTER_CENTER,
            format!("{short_name} ({:.1}m)", dist),
            egui::FontId::proportional(9.0),
            col,
        );
    }
}

fn render_activity_log(
    ui: &mut egui::Ui,
    p: M3Palette,
    events: &std::collections::VecDeque<crate::pro::bluetooth::BtActivityEvent>,
) {
    m3_card(ui, p, "", |ui| {
        ui.label(
            RichText::new("BLUETOOTH DEVICE ARRIVAL & GATT EVENT LOG (BLUETOOTHVIEW MONITOR)")
                .size(11.0)
                .strong()
                .color(p.primary),
        );
        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("bt_events_scroll")
            .max_height(420.0)
            .show(ui, |ui| {
                egui::Grid::new("bt_events_grid")
                    .striped(true)
                    .spacing([14.0, 4.0])
                    .show(ui, |ui| {
                        for h in ["Time", "Event", "MAC Address", "Device Name", "Detail"] {
                            ui.label(RichText::new(h).size(11.0).strong().color(p.on_surface_variant));
                        }
                        ui.end_row();
                        for ev in events {
                            ui.label(RichText::new(&ev.timestamp).size(11.0).monospace().color(p.on_surface_variant));
                            let ecol = if ev.event == "GATT" { p.primary } else { p.success };
                            ui.label(RichText::new(&ev.event).size(11.0).strong().color(ecol));
                            ui.label(RichText::new(&ev.address).size(11.0).monospace().color(p.on_surface_variant));
                            ui.label(RichText::new(&ev.name).size(11.0).strong().color(p.on_surface));
                            ui.label(RichText::new(&ev.detail).size(11.0).color(p.on_surface));
                            ui.end_row();
                        }
                    });
            });
    });
}

fn save_bt_export(filename: &str, data: &[u8]) -> String {
    let base = std::env::var("USERPROFILE")
        .map(|u| std::path::PathBuf::from(u).join("Desktop"))
        .unwrap_or_else(|_| std::env::temp_dir());
    let path = base.join(filename);
    match std::fs::write(&path, data) {
        Ok(_) => format!("Saved to {}", path.display()),
        Err(e) => format!("Export failed: {e}"),
    }
}
