use chrono::Local;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use windows_ble::core::GUID;
use windows_ble::Devices::Bluetooth::Advertisement::{
    BluetoothLEAdvertisementDataSection, BluetoothLEAdvertisementFlags,
    BluetoothLEAdvertisementReceivedEventArgs, BluetoothLEAdvertisementType,
    BluetoothLEAdvertisementWatcher, BluetoothLEScanningMode,
};
use windows_ble::Devices::Bluetooth::GenericAttributeProfile::{
    GattCharacteristicProperties, GattCommunicationStatus,
};
use windows_ble::Devices::Bluetooth::{BluetoothAddressType, BluetoothLEDevice};
use windows_ble::Foundation::TypedEventHandler;
use windows_ble::Storage::Streams::DataReader;
use windows::Win32::Devices::Bluetooth::{
    BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindFirstRadio,
    BluetoothFindNextDevice, BluetoothFindRadioClose, BluetoothGetRadioInfo,
    BluetoothIsConnectable, BluetoothIsDiscoverable, BLUETOOTH_DEVICE_INFO,
    BLUETOOTH_DEVICE_SEARCH_PARAMS, BLUETOOTH_FIND_RADIO_PARAMS, BLUETOOTH_RADIO_INFO,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BtProtocol {
    Ble,
    Classic,
    DualMode,
}

impl BtProtocol {
    pub fn label(self) -> &'static str {
        match self {
            BtProtocol::Ble => "BLE",
            BtProtocol::Classic => "Classic",
            BtProtocol::DualMode => "Dual",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct BtRadioInfo {
    pub name: String,
    pub address: String,
    pub manufacturer: String,
    pub lmp_subversion: u16,
    pub class_of_device: u32,
    pub connectable: bool,
    pub discoverable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GattCharInfo {
    pub uuid: String,
    pub name: String,
    pub properties: String,
    pub value_decoded: Option<String>,
    pub value_hex: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GattServiceInfo {
    pub uuid: String,
    pub name: String,
    pub characteristics: Vec<GattCharInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GattInspectionResult {
    pub address: String,
    pub device_name: String,
    pub connection_status: String,
    pub battery_pct: Option<u8>,
    pub services: Vec<GattServiceInfo>,
    pub error: Option<String>,
    pub inspected_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BtActivityEvent {
    pub timestamp: String,
    pub event: String, // "Arrived" / "Updated" / "GATT"
    pub address: String,
    pub name: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BtDevice {
    pub address: String,
    pub address_u64: u64,
    pub address_type: String,
    pub protocol: BtProtocol,
    pub name: String,
    pub manufacturer: String,
    pub company_id: Option<u16>,
    pub beacon_protocol: String,
    pub beacon_detail: String,
    pub major_class: String,
    pub minor_class: String,
    pub raw_cod: u32,
    pub service_classes: String,
    pub rssi_dbm: Option<i16>,
    pub rssi_min: Option<i16>,
    pub rssi_max: Option<i16>,
    pub tx_power_dbm: Option<i16>,
    pub estimated_distance_m: Option<f32>,
    pub adv_type: String,
    pub adv_flags: String,
    pub connectable: bool,
    pub paired: bool,
    pub connected: bool,
    pub authenticated: bool,
    pub service_uuids: Vec<String>,
    pub manufacturer_hex: String,
    pub packet_count: u64,
    pub first_seen: String,
    pub last_seen: String,
    #[serde(skip)]
    pub last_seen_instant: Instant,
    #[serde(skip)]
    pub rssi_history: VecDeque<(f64, i16)>,
}

#[derive(Debug, Clone)]
pub struct BtScannerState {
    pub radios: Vec<BtRadioInfo>,
    pub devices: Vec<BtDevice>,
    pub events: VecDeque<BtActivityEvent>,
    pub ble_watching: bool,
    pub ble_packets_total: u64,
    pub gatt_loading: bool,
    pub gatt_result: Option<GattInspectionResult>,
    pub error_message: Option<String>,
    pub start_epoch: Instant,
}

impl Default for BtScannerState {
    fn default() -> Self {
        Self {
            radios: Vec::new(),
            devices: Vec::new(),
            events: VecDeque::with_capacity(200),
            ble_watching: false,
            ble_packets_total: 0,
            gatt_loading: false,
            gatt_result: None,
            error_message: None,
            start_epoch: Instant::now(),
        }
    }
}

pub struct BluetoothScannerEngine {
    pub state: Arc<RwLock<BtScannerState>>,
    device_map: Arc<RwLock<HashMap<u64, BtDevice>>>,
    stop_watcher: Arc<AtomicBool>,
}

impl BluetoothScannerEngine {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(BtScannerState::default())),
            device_map: Arc::new(RwLock::new(HashMap::new())),
            stop_watcher: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn clear(&self) {
        if let Ok(mut m) = self.device_map.write() {
            m.clear();
        }
        if let Ok(mut s) = self.state.write() {
            s.devices.clear();
            s.events.clear();
            s.ble_packets_total = 0;
        }
    }

    pub fn refresh_classic_and_radios_async(&self, active_inquiry: bool) {
        let state = Arc::clone(&self.state);
        let dev_map = Arc::clone(&self.device_map);

        std::thread::spawn(move || {
            let radios = enumerate_bt_radios();
            let classic_devs = enumerate_classic_devices(active_inquiry);
            let now_str = Local::now().format("%H:%M:%S").to_string();
            let now_inst = Instant::now();

            {
                let mut map = dev_map.write().unwrap();
                for mut d in classic_devs {
                    if let Some(existing) = map.get_mut(&d.address_u64) {
                        if existing.protocol == BtProtocol::Ble {
                            existing.protocol = BtProtocol::DualMode;
                        }
                        if !d.name.is_empty() && existing.name.starts_with("BLE ") {
                            existing.name = d.name;
                        }
                        existing.paired = d.paired;
                        existing.connected = d.connected;
                        existing.authenticated = d.authenticated;
                        if d.raw_cod != 0 {
                            existing.raw_cod = d.raw_cod;
                            existing.major_class = d.major_class;
                            existing.minor_class = d.minor_class;
                            existing.service_classes = d.service_classes;
                        }
                        existing.last_seen = now_str.clone();
                        existing.last_seen_instant = now_inst;
                    } else {
                        d.first_seen = now_str.clone();
                        d.last_seen = now_str.clone();
                        d.last_seen_instant = now_inst;
                        map.insert(d.address_u64, d);
                    }
                }
            }

            sync_devices_snapshot(&state, &dev_map, Some(radios));
        });
    }

    pub fn start_ble_watcher(&self) {
        {
            let mut st = self.state.write().unwrap();
            if st.ble_watching {
                return;
            }
            st.ble_watching = true;
            st.error_message = None;
        }
        self.stop_watcher.store(false, Ordering::Release);

        let state = Arc::clone(&self.state);
        let dev_map = Arc::clone(&self.device_map);
        let stop_flag = Arc::clone(&self.stop_watcher);

        std::thread::spawn(move || {
            if let Err(err) = run_ble_watcher_loop(Arc::clone(&state), dev_map, stop_flag) {
                let mut st = state.write().unwrap();
                st.error_message = Some(err);
                st.ble_watching = false;
            } else {
                let mut st = state.write().unwrap();
                st.ble_watching = false;
            }
        });
    }

    pub fn stop_ble_watcher(&self) {
        self.stop_watcher.store(true, Ordering::Release);
    }

    pub fn inspect_gatt_async(&self, address_u64: u64, fallback_name: String) {
        {
            let mut st = self.state.write().unwrap();
            if st.gatt_loading {
                return;
            }
            st.gatt_loading = true;
            st.gatt_result = None;
        }
        let state = Arc::clone(&self.state);
        std::thread::spawn(move || {
            let res = perform_gatt_inspection(address_u64, &fallback_name);
            let mut st = state.write().unwrap();
            st.events.push_front(BtActivityEvent {
                timestamp: Local::now().format("%H:%M:%S").to_string(),
                event: "GATT".to_string(),
                address: res.address.clone(),
                name: res.device_name.clone(),
                detail: if let Some(ref e) = res.error {
                    format!("Error: {e}")
                } else {
                    format!(
                        "{} services{}",
                        res.services.len(),
                        res.battery_pct
                            .map(|b| format!(" • Battery {b}%"))
                            .unwrap_or_default()
                    )
                },
            });
            while st.events.len() > 150 {
                st.events.pop_back();
            }
            st.gatt_result = Some(res);
            st.gatt_loading = false;
        });
    }
}

impl Drop for BluetoothScannerEngine {
    fn drop(&mut self) {
        self.stop_watcher.store(true, Ordering::Release);
    }
}

fn sync_devices_snapshot(
    state: &Arc<RwLock<BtScannerState>>,
    dev_map: &Arc<RwLock<HashMap<u64, BtDevice>>>,
    radios: Option<Vec<BtRadioInfo>>,
) {
    let mut list: Vec<BtDevice> = dev_map.read().unwrap().values().cloned().collect();
    list.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.rssi_dbm.unwrap_or(-127).cmp(&a.rssi_dbm.unwrap_or(-127)))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let mut st = state.write().unwrap();
    if let Some(r) = radios {
        st.radios = r;
    }
    st.devices = list;
}

fn run_ble_watcher_loop(
    state: Arc<RwLock<BtScannerState>>,
    dev_map: Arc<RwLock<HashMap<u64, BtDevice>>>,
    stop_flag: Arc<AtomicBool>,
) -> Result<(), String> {
    let watcher = BluetoothLEAdvertisementWatcher::new()
        .map_err(|e| format!("Failed to create BLE Watcher: {e}"))?;
    let _ = watcher.SetScanningMode(BluetoothLEScanningMode::Active);
    let _ = watcher.SetAllowExtendedAdvertisements(true);

    let state_cb = Arc::clone(&state);
    let map_cb = Arc::clone(&dev_map);
    let start_epoch = state.read().unwrap().start_epoch;

    let handler = TypedEventHandler::<
        BluetoothLEAdvertisementWatcher,
        BluetoothLEAdvertisementReceivedEventArgs,
    >::new(move |_watcher, args| {
        let Some(args) = args else {
            return Ok(());
        };
        handle_ble_advertisement(args, &state_cb, &map_cb, start_epoch);
        Ok(())
    });

    let token = watcher
        .Received(&handler)
        .map_err(|e| format!("Failed to attach BLE Received handler: {e}"))?;
    watcher
        .Start()
        .map_err(|e| format!("Failed to start BLE Advertisement Watcher: {e}"))?;

    while !stop_flag.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(350));
        sync_devices_snapshot(&state, &dev_map, None);
    }

    let _ = watcher.Stop();
    let _ = watcher.RemoveReceived(token);
    Ok(())
}

fn handle_ble_advertisement(
    args: &BluetoothLEAdvertisementReceivedEventArgs,
    state: &Arc<RwLock<BtScannerState>>,
    dev_map: &Arc<RwLock<HashMap<u64, BtDevice>>>,
    start_epoch: Instant,
) {
    let Ok(addr_u64) = args.BluetoothAddress() else {
        return;
    };
    let rssi = args.RawSignalStrengthInDBm().unwrap_or(-100);
    let adv_type = args
        .AdvertisementType()
        .unwrap_or(BluetoothLEAdvertisementType::NonConnectableUndirected);
    let addr_type = args
        .BluetoothAddressType()
        .unwrap_or(BluetoothAddressType::Unspecified);
    let tx_power = args
        .TransmitPowerLevelInDBm()
        .ok()
        .and_then(|r| r.Value().ok());
    let is_connectable = args.IsConnectable().unwrap_or(matches!(
        adv_type,
        BluetoothLEAdvertisementType::ConnectableUndirected
            | BluetoothLEAdvertisementType::ConnectableDirected
    ));

    let addr_str = format_bt_mac(addr_u64);
    let mut local_name = String::new();
    let mut flags_str = String::new();
    let mut company_id: Option<u16> = None;
    let mut mfg_bytes: Vec<u8> = Vec::new();
    let mut svc_uuids: Vec<String> = Vec::new();
    let mut raw_sections: Vec<(u8, Vec<u8>)> = Vec::new();

    if let Ok(adv) = args.Advertisement() {
        if let Ok(n) = adv.LocalName() {
            local_name = n.to_string().trim().to_string();
        }
        if let Ok(fref) = adv.Flags() {
            if let Ok(fl) = fref.Value() {
                flags_str = format_adv_flags(fl);
            }
        }
        if let Ok(uuids) = adv.ServiceUuids() {
            if let Ok(cnt) = uuids.Size() {
                for i in 0..cnt {
                    if let Ok(g) = uuids.GetAt(i) {
                        svc_uuids.push(format_gatt_uuid_short(&g));
                    }
                }
            }
        }
        if let Ok(mdata) = adv.ManufacturerData() {
            if let Ok(cnt) = mdata.Size() {
                if cnt > 0 {
                    if let Ok(md) = mdata.GetAt(0) {
                        company_id = md.CompanyId().ok();
                        if let Ok(buf) = md.Data() {
                            mfg_bytes = ibuffer_to_vec(&buf);
                        }
                    }
                }
            }
        }
        if let Ok(sections) = adv.DataSections() {
            if let Ok(cnt) = sections.Size() {
                for i in 0..cnt {
                    if let Ok(sec) = sections.GetAt(i) {
                        let dt = sec.DataType().unwrap_or(0);
                        let bytes = sec
                            .Data()
                            .ok()
                            .map(|b| ibuffer_to_vec(&b))
                            .unwrap_or_default();
                        raw_sections.push((dt, bytes));
                    }
                }
            }
        }
    }

    let (beacon_protocol, beacon_detail, beacon_tx) =
        decode_ble_beacon(company_id, &mfg_bytes, &svc_uuids, &raw_sections);
    let effective_tx = tx_power.or(beacon_tx);
    let dist_m = estimate_ble_distance_m(rssi, effective_tx);

    let mfg_name = company_id
        .map(lookup_bt_company_id)
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if addr_type == BluetoothAddressType::Random {
                "Random / Private BLE".to_string()
            } else {
                "Unknown".to_string()
            }
        });

    let mfg_hex = if mfg_bytes.is_empty() {
        String::new()
    } else {
        mfg_bytes
            .iter()
            .take(24)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ")
    };

    let now_str = Local::now().format("%H:%M:%S").to_string();
    let now_inst = Instant::now();
    let elapsed_s = start_epoch.elapsed().as_secs_f64();

    let mut is_new = false;
    let display_name;

    {
        let mut map = dev_map.write().unwrap();
        if let Some(existing) = map.get_mut(&addr_u64) {
            if existing.protocol == BtProtocol::Classic {
                existing.protocol = BtProtocol::DualMode;
            }
            if !local_name.is_empty() {
                existing.name = local_name.clone();
            }
            existing.rssi_dbm = Some(rssi);
            existing.rssi_min = Some(existing.rssi_min.map_or(rssi, |m| m.min(rssi)));
            existing.rssi_max = Some(existing.rssi_max.map_or(rssi, |m| m.max(rssi)));
            if effective_tx.is_some() {
                existing.tx_power_dbm = effective_tx;
            }
            existing.estimated_distance_m = dist_m;
            existing.connectable = existing.connectable || is_connectable;
            if company_id.is_some() {
                existing.company_id = company_id;
                existing.manufacturer = mfg_name.clone();
            }
            if !beacon_protocol.is_empty() && beacon_protocol != "—" {
                existing.beacon_protocol = beacon_protocol.clone();
                existing.beacon_detail = beacon_detail.clone();
            }
            if !mfg_hex.is_empty() {
                existing.manufacturer_hex = mfg_hex;
            }
            if !flags_str.is_empty() {
                existing.adv_flags = flags_str;
            }
            for u in svc_uuids {
                if !existing.service_uuids.contains(&u) {
                    existing.service_uuids.push(u);
                }
            }
            existing.adv_type = format_adv_type(adv_type).to_string();
            existing.packet_count += 1;
            existing.last_seen = now_str.clone();
            existing.last_seen_instant = now_inst;
            existing.rssi_history.push_back((elapsed_s, rssi));
            while existing.rssi_history.len() > 120 {
                existing.rssi_history.pop_front();
            }
            display_name = existing.name.clone();
        } else {
            is_new = true;
            let name = if !local_name.is_empty() {
                local_name
            } else if !beacon_protocol.is_empty() && beacon_protocol != "—" {
                format!("{beacon_protocol} ({})", &addr_str[9..])
            } else if let Some(cid) = company_id {
                format!("{} BLE ({})", lookup_bt_company_id(cid), &addr_str[9..])
            } else {
                format!("BLE {}", &addr_str[9..])
            };
            display_name = name.clone();
            let mut hist = VecDeque::with_capacity(120);
            hist.push_back((elapsed_s, rssi));
            map.insert(
                addr_u64,
                BtDevice {
                    address: addr_str.clone(),
                    address_u64: addr_u64,
                    address_type: format_addr_type(addr_type).to_string(),
                    protocol: BtProtocol::Ble,
                    name,
                    manufacturer: mfg_name,
                    company_id,
                    beacon_protocol,
                    beacon_detail: beacon_detail.clone(),
                    major_class: "BLE Peripheral".to_string(),
                    minor_class: String::new(),
                    raw_cod: 0,
                    service_classes: String::new(),
                    rssi_dbm: Some(rssi),
                    rssi_min: Some(rssi),
                    rssi_max: Some(rssi),
                    tx_power_dbm: effective_tx,
                    estimated_distance_m: dist_m,
                    adv_type: format_adv_type(adv_type).to_string(),
                    adv_flags: flags_str,
                    connectable: is_connectable,
                    paired: false,
                    connected: false,
                    authenticated: false,
                    service_uuids: svc_uuids,
                    manufacturer_hex: mfg_hex,
                    packet_count: 1,
                    first_seen: now_str.clone(),
                    last_seen: now_str.clone(),
                    last_seen_instant: now_inst,
                    rssi_history: hist,
                },
            );
        }
    }

    if let Ok(mut st) = state.write() {
        st.ble_packets_total += 1;
        if is_new {
            st.events.push_front(BtActivityEvent {
                timestamp: now_str,
                event: "Arrived".to_string(),
                address: addr_str,
                name: display_name,
                detail: format!(
                    "{rssi} dBm{}",
                    if beacon_detail.is_empty() {
                        String::new()
                    } else {
                        format!(" • {beacon_detail}")
                    }
                ),
            });
            while st.events.len() > 150 {
                st.events.pop_back();
            }
        }
    }
}

fn perform_gatt_inspection(address_u64: u64, fallback_name: &str) -> GattInspectionResult {
    let addr_str = format_bt_mac(address_u64);
    let now_str = Local::now().format("%H:%M:%S").to_string();

    let device = match BluetoothLEDevice::FromBluetoothAddressAsync(address_u64)
        .and_then(|op| op.get())
    {
        Ok(d) => d,
        Err(e) => {
            return GattInspectionResult {
                address: addr_str,
                device_name: fallback_name.to_string(),
                connection_status: "Failed".to_string(),
                battery_pct: None,
                services: Vec::new(),
                error: Some(format!("Could not connect to BLE device: {e}")),
                inspected_at: now_str,
            };
        }
    };

    let dev_name = device
        .Name()
        .ok()
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());

    let conn_status = device
        .ConnectionStatus()
        .map(|s| if s.0 == 1 { "Connected" } else { "Disconnected" }.to_string())
        .unwrap_or_else(|_| "Unknown".to_string());

    let svc_res = match device.GetGattServicesAsync().and_then(|op| op.get()) {
        Ok(r) => r,
        Err(e) => {
            return GattInspectionResult {
                address: addr_str,
                device_name: dev_name,
                connection_status: conn_status,
                battery_pct: None,
                services: Vec::new(),
                error: Some(format!("GetGattServicesAsync failed: {e}")),
                inspected_at: now_str,
            };
        }
    };

    if svc_res.Status().ok() != Some(GattCommunicationStatus::Success) {
        return GattInspectionResult {
            address: addr_str,
            device_name: dev_name,
            connection_status: conn_status,
            battery_pct: None,
            services: Vec::new(),
            error: Some(format!(
                "GATT device unreachable or refused connection (status {:?})",
                svc_res.Status().ok()
            )),
            inspected_at: now_str,
        };
    }

    let mut services_out = Vec::new();
    let mut battery_pct = None;

    if let Ok(svcs) = svc_res.Services() {
        let count = svcs.Size().unwrap_or(0);
        for i in 0..count {
            let Ok(svc) = svcs.GetAt(i) else {
                continue;
            };
            let svc_guid = svc.Uuid().unwrap_or_default();
            let svc_uuid_short = format_gatt_uuid_short(&svc_guid);
            let svc_name = lookup_gatt_service_name(&svc_guid);

            let mut chars_out = Vec::new();
            if let Ok(ch_res) = svc.GetCharacteristicsAsync().and_then(|op| op.get()) {
                if ch_res.Status().ok() == Some(GattCommunicationStatus::Success) {
                    if let Ok(chars) = ch_res.Characteristics() {
                        let ccount = chars.Size().unwrap_or(0);
                        for j in 0..ccount {
                            let Ok(ch) = chars.GetAt(j) else {
                                continue;
                            };
                            let cguid = ch.Uuid().unwrap_or_default();
                            let cuuid_short = format_gatt_uuid_short(&cguid);
                            let cname = lookup_gatt_char_name(&cguid);
                            let props = ch
                                .CharacteristicProperties()
                                .unwrap_or(GattCharacteristicProperties::None);
                            let prop_str = format_gatt_props(props);

                            let mut val_dec = None;
                            let mut val_hex = None;
                            if (props.0 & GattCharacteristicProperties::Read.0) != 0 {
                                if let Ok(rres) = ch.ReadValueAsync().and_then(|op| op.get()) {
                                    if rres.Status().ok() == Some(GattCommunicationStatus::Success) {
                                        if let Ok(buf) = rres.Value() {
                                            let bytes = ibuffer_to_vec(&buf);
                                            if !bytes.is_empty() {
                                                val_hex = Some(
                                                    bytes
                                                        .iter()
                                                        .take(32)
                                                        .map(|b| format!("{b:02X}"))
                                                        .collect::<Vec<_>>()
                                                        .join(" "),
                                                );
                                                val_dec = Some(decode_gatt_value(&cguid, &bytes));
                                                if is_sig_uuid16(&cguid, 0x2A19) {
                                                    battery_pct = Some(bytes[0]);
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            chars_out.push(GattCharInfo {
                                uuid: cuuid_short,
                                name: cname,
                                properties: prop_str,
                                value_decoded: val_dec,
                                value_hex: val_hex,
                            });
                        }
                    }
                }
            }

            services_out.push(GattServiceInfo {
                uuid: svc_uuid_short,
                name: svc_name,
                characteristics: chars_out,
            });
        }
    }

    let _ = device.Close();

    GattInspectionResult {
        address: addr_str,
        device_name: dev_name,
        connection_status: "Connected (Inspected)".to_string(),
        battery_pct,
        services: services_out,
        error: None,
        inspected_at: now_str,
    }
}

fn enumerate_bt_radios() -> Vec<BtRadioInfo> {
    let mut radios = Vec::new();
    unsafe {
        let params = BLUETOOTH_FIND_RADIO_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32,
        };
        let mut hradio = HANDLE::default();
        if let Ok(hfind) = BluetoothFindFirstRadio(&params, &mut hradio) {
            loop {
                if !hradio.is_invalid() {
                    let mut info = BLUETOOTH_RADIO_INFO {
                        dwSize: std::mem::size_of::<BLUETOOTH_RADIO_INFO>() as u32,
                        ..Default::default()
                    };
                    if BluetoothGetRadioInfo(hradio, &mut info) == 0 {
                        let addr = info.address.Anonymous.ullLong;
                        let name = utf16_to_string(&info.szName);
                        let connectable = BluetoothIsConnectable(hradio).as_bool();
                        let discoverable = BluetoothIsDiscoverable(hradio).as_bool();
                        radios.push(BtRadioInfo {
                            name,
                            address: format_bt_mac(addr),
                            manufacturer: lookup_bt_company_id(info.manufacturer).to_string(),
                            lmp_subversion: info.lmpSubversion,
                            class_of_device: info.ulClassofDevice,
                            connectable,
                            discoverable,
                        });
                    }
                    let _ = CloseHandle(hradio);
                }
                break; // Most PCs have 1 primary radio; avoids extra handle leaks
            }
            let _ = BluetoothFindRadioClose(hfind);
        }
    }
    radios
}

fn enumerate_classic_devices(active_inquiry: bool) -> Vec<BtDevice> {
    let mut out = Vec::new();
    unsafe {
        let params = BLUETOOTH_DEVICE_SEARCH_PARAMS {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
            fReturnAuthenticated: true.into(),
            fReturnRemembered: true.into(),
            fReturnUnknown: active_inquiry.into(),
            fReturnConnected: true.into(),
            fIssueInquiry: active_inquiry.into(),
            cTimeoutMultiplier: if active_inquiry { 2 } else { 0 },
            hRadio: HANDLE::default(),
        };
        let mut info = BLUETOOTH_DEVICE_INFO {
            dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
            ..Default::default()
        };
        if let Ok(hfind) = BluetoothFindFirstDevice(&params, &mut info) {
            loop {
                let addr = info.Address.Anonymous.ullLong;
                let addr_str = format_bt_mac(addr);
                let name = utf16_to_string(&info.szName);
                let cod = info.ulClassofDevice;
                let (major, minor, services) = decode_class_of_device(cod);
                out.push(BtDevice {
                    address: addr_str,
                    address_u64: addr,
                    address_type: "Public (BR/EDR)".to_string(),
                    protocol: BtProtocol::Classic,
                    name: if name.is_empty() {
                        "Bluetooth Device".to_string()
                    } else {
                        name
                    },
                    manufacturer: lookup_bt_oui_vendor(addr),
                    company_id: None,
                    beacon_protocol: "—".to_string(),
                    beacon_detail: String::new(),
                    major_class: major.to_string(),
                    minor_class: minor.to_string(),
                    raw_cod: cod,
                    service_classes: services,
                    rssi_dbm: None,
                    rssi_min: None,
                    rssi_max: None,
                    tx_power_dbm: None,
                    estimated_distance_m: None,
                    adv_type: "BR/EDR Classic".to_string(),
                    adv_flags: String::new(),
                    connectable: true,
                    paired: info.fRemembered.as_bool() || info.fAuthenticated.as_bool(),
                    connected: info.fConnected.as_bool(),
                    authenticated: info.fAuthenticated.as_bool(),
                    service_uuids: Vec::new(),
                    manufacturer_hex: String::new(),
                    packet_count: 1,
                    first_seen: String::new(),
                    last_seen: String::new(),
                    last_seen_instant: Instant::now(),
                    rssi_history: VecDeque::new(),
                });

                info = BLUETOOTH_DEVICE_INFO {
                    dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
                    ..Default::default()
                };
                if BluetoothFindNextDevice(hfind, &mut info).is_err() {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(hfind);
        }
    }
    out
}

pub fn decode_ble_beacon(
    company_id: Option<u16>,
    mfg_data: &[u8],
    svc_uuids: &[String],
    _sections: &[(u8, Vec<u8>)],
) -> (String, String, Option<i16>) {
    // Apple Continuity / iBeacon / AirPods / Find My / AirTag (Company ID 0x004C)
    if company_id == Some(0x004C) && mfg_data.len() >= 2 {
        match mfg_data[0] {
            0x02 if mfg_data.len() >= 23 && mfg_data[1] == 0x15 => {
                let major = u16::from_be_bytes([mfg_data[18], mfg_data[19]]);
                let minor = u16::from_be_bytes([mfg_data[20], mfg_data[21]]);
                let tx = (mfg_data[22] as i8) as i16;
                return (
                    "Apple iBeacon".to_string(),
                    format!("Major {major}, Minor {minor}, Tx {tx} dBm"),
                    Some(tx),
                );
            }
            0x07 => {
                return (
                    "Apple AirPods/Beats".to_string(),
                    "Proximity Pairing".to_string(),
                    None,
                );
            }
            0x09 => {
                return (
                    "Apple AirPlay".to_string(),
                    "AirPlay Target".to_string(),
                    None,
                );
            }
            0x0C => {
                return (
                    "Apple Handoff".to_string(),
                    "Continuity Handoff".to_string(),
                    None,
                );
            }
            0x10 => {
                return (
                    "Apple Nearby".to_string(),
                    "iOS/macOS Continuity".to_string(),
                    None,
                );
            }
            0x12 => {
                return (
                    "Apple Find My / AirTag".to_string(),
                    "Offline Finding Beacon".to_string(),
                    None,
                );
            }
            _ => {
                return (
                    "Apple Continuity".to_string(),
                    format!("Type 0x{:02X}", mfg_data[0]),
                    None,
                );
            }
        }
    }

    // Microsoft Swift Pair / CDP (Company ID 0x0006)
    if company_id == Some(0x0006) && !mfg_data.is_empty() {
        return match mfg_data[0] {
            0x01 => (
                "Microsoft CDP".to_string(),
                "Windows Nearby Share / Device".to_string(),
                None,
            ),
            0x03 => (
                "Microsoft Swift Pair".to_string(),
                "Quick Pair Beacon".to_string(),
                None,
            ),
            _ => (
                "Microsoft BLE".to_string(),
                format!("Scenario 0x{:02X}", mfg_data[0]),
                None,
            ),
        };
    }

    // Service UUID based beacons (Google Fast Pair, Eddystone, Tile, SmartTag, Exposure)
    for u in svc_uuids {
        match u.as_str() {
            "0xFEAA" => return ("Google Eddystone".to_string(), "Eddystone Beacon".to_string(), None),
            "0xFE2C" => return ("Google Fast Pair".to_string(), "Fast Pair Accessory".to_string(), None),
            "0xFEED" => return ("Tile Tracker".to_string(), "Tile Finding Tag".to_string(), None),
            "0xFD5A" => return ("Samsung SmartTag".to_string(), "SmartThings Find".to_string(), None),
            "0xFD6F" => return ("Exposure Notif".to_string(), "GAEN Beacon".to_string(), None),
            "0xFEF3" => return ("Google Nearby".to_string(), "Chromecast / Nest".to_string(), None),
            _ => {}
        }
    }

    ("—".to_string(), String::new(), None)
}

/// Log-distance path loss approximation in meters.
pub fn estimate_ble_distance_m(rssi_dbm: i16, tx_power_dbm: Option<i16>) -> Option<f32> {
    if rssi_dbm >= 0 || rssi_dbm < -120 {
        return None;
    }
    let tx_at_1m = tx_power_dbm.unwrap_or(-59) as f32;
    let n = 2.4f32; // Typical indoor RF path-loss exponent
    let exp = (tx_at_1m - rssi_dbm as f32) / (10.0 * n);
    Some(10.0f32.powf(exp).clamp(0.1, 100.0))
}

pub fn decode_class_of_device(cod: u32) -> (&'static str, &'static str, String) {
    let major_code = (cod >> 8) & 0x1F;
    let minor_code = (cod >> 2) & 0x3F;

    let major = match major_code {
        1 => "Computer",
        2 => "Phone",
        3 => "LAN / Network AP",
        4 => "Audio / Video",
        5 => "Peripheral",
        6 => "Imaging",
        7 => "Wearable",
        8 => "Toy",
        9 => "Health",
        _ => "Miscellaneous",
    };

    let minor = match (major_code, minor_code) {
        (1, 1) => "Desktop",
        (1, 3) => "Laptop",
        (2, 3) => "Smartphone",
        (4, 1) => "Headset",
        (4, 2) => "Hands-Free",
        (4, 5) => "Loudspeaker",
        (4, 6) => "Headphones",
        (4, 7) => "Portable Audio",
        (4, 10) => "HiFi Audio",
        (5, 16) => "Keyboard",
        (5, 32) => "Mouse",
        (5, 48) => "Combo KB/Mouse",
        (5, 1) | (5, 2) => "Gamepad / Joystick",
        (6, m) if (m & 0x20) != 0 => "Printer",
        (6, m) if (m & 0x10) != 0 => "Scanner",
        (7, 1) => "Smartwatch",
        _ => "Standard",
    };

    let mut svcs = Vec::new();
    if (cod & (1 << 16)) != 0 { svcs.push("Positioning"); }
    if (cod & (1 << 17)) != 0 { svcs.push("Networking"); }
    if (cod & (1 << 18)) != 0 { svcs.push("Rendering"); }
    if (cod & (1 << 19)) != 0 { svcs.push("Capturing"); }
    if (cod & (1 << 20)) != 0 { svcs.push("Object Transfer"); }
    if (cod & (1 << 21)) != 0 { svcs.push("Audio"); }
    if (cod & (1 << 22)) != 0 { svcs.push("Telephony"); }
    if (cod & (1 << 23)) != 0 { svcs.push("Information"); }

    (major, minor, svcs.join(", "))
}

pub fn export_bt_csv(devices: &[BtDevice]) -> String {
    let mut out = String::from(
        "Address,AddressType,Protocol,Name,Manufacturer,BeaconProtocol,BeaconDetail,MajorClass,MinorClass,RSSI_dBm,MinRSSI,MaxRSSI,EstDistance_m,Connectable,Paired,Connected,Packets,Services,FirstSeen,LastSeen\n",
    );
    for d in devices {
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            d.address,
            esc(&d.address_type),
            d.protocol.label(),
            esc(&d.name),
            esc(&d.manufacturer),
            esc(&d.beacon_protocol),
            esc(&d.beacon_detail),
            esc(&d.major_class),
            esc(&d.minor_class),
            d.rssi_dbm.map(|v| v.to_string()).unwrap_or_default(),
            d.rssi_min.map(|v| v.to_string()).unwrap_or_default(),
            d.rssi_max.map(|v| v.to_string()).unwrap_or_default(),
            d.estimated_distance_m
                .map(|m| format!("{m:.1}"))
                .unwrap_or_default(),
            d.connectable,
            d.paired,
            d.connected,
            d.packet_count,
            esc(&d.service_uuids.join(";")),
            d.first_seen,
            d.last_seen,
        ));
    }
    out
}

pub fn export_bt_json(devices: &[BtDevice]) -> String {
    serde_json::to_string_pretty(devices).unwrap_or_else(|_| "[]".to_string())
}

fn ibuffer_to_vec(buf: &windows_ble::Storage::Streams::IBuffer) -> Vec<u8> {
    let Ok(len) = buf.Length() else {
        return Vec::new();
    };
    if len == 0 || len > 4096 {
        return Vec::new();
    }
    let Ok(reader) = DataReader::FromBuffer(buf) else {
        return Vec::new();
    };
    let mut out = vec![0u8; len as usize];
    if reader.ReadBytes(&mut out).is_ok() {
        out
    } else {
        Vec::new()
    }
}

pub fn format_bt_mac(addr: u64) -> String {
    format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        (addr >> 40) & 0xFF,
        (addr >> 32) & 0xFF,
        (addr >> 24) & 0xFF,
        (addr >> 16) & 0xFF,
        (addr >> 8) & 0xFF,
        addr & 0xFF
    )
}

fn format_adv_type(t: BluetoothLEAdvertisementType) -> &'static str {
    match t {
        BluetoothLEAdvertisementType::ConnectableUndirected => "Connectable",
        BluetoothLEAdvertisementType::ConnectableDirected => "Directed",
        BluetoothLEAdvertisementType::ScannableUndirected => "Scannable",
        BluetoothLEAdvertisementType::NonConnectableUndirected => "Beacon (Non-Conn)",
        BluetoothLEAdvertisementType::ScanResponse => "Scan Response",
        BluetoothLEAdvertisementType::Extended => "Extended BLE 5",
        _ => "BLE",
    }
}

fn format_addr_type(t: BluetoothAddressType) -> &'static str {
    match t {
        BluetoothAddressType::Public => "Public",
        BluetoothAddressType::Random => "Random",
        _ => "Unspecified",
    }
}

fn format_adv_flags(f: BluetoothLEAdvertisementFlags) -> String {
    let mut parts = Vec::new();
    if (f.0 & 0x01) != 0 { parts.push("Limited Disc"); }
    if (f.0 & 0x02) != 0 { parts.push("General Disc"); }
    if (f.0 & 0x04) != 0 { parts.push("BLE-Only"); }
    if (f.0 & 0x08) != 0 { parts.push("Dual-Ctrl"); }
    if (f.0 & 0x10) != 0 { parts.push("Dual-Host"); }
    parts.join(", ")
}

fn format_gatt_props(p: GattCharacteristicProperties) -> String {
    let mut parts = Vec::new();
    if (p.0 & GattCharacteristicProperties::Read.0) != 0 { parts.push("Read"); }
    if (p.0 & GattCharacteristicProperties::Write.0) != 0 { parts.push("Write"); }
    if (p.0 & GattCharacteristicProperties::WriteWithoutResponse.0) != 0 { parts.push("WriteNoRsp"); }
    if (p.0 & GattCharacteristicProperties::Notify.0) != 0 { parts.push("Notify"); }
    if (p.0 & GattCharacteristicProperties::Indicate.0) != 0 { parts.push("Indicate"); }
    if (p.0 & GattCharacteristicProperties::Broadcast.0) != 0 { parts.push("Broadcast"); }
    if parts.is_empty() {
        "—".to_string()
    } else {
        parts.join(" | ")
    }
}

fn is_bt_base_uuid(g: &GUID) -> bool {
    g.data2 == 0x0000
        && g.data3 == 0x1000
        && g.data4 == [0x80, 0x00, 0x00, 0x80, 0x5F, 0x9B, 0x34, 0xFB]
}

fn is_sig_uuid16(g: &GUID, id16: u16) -> bool {
    is_bt_base_uuid(g) && g.data1 == (id16 as u32)
}

fn format_gatt_uuid_short(g: &GUID) -> String {
    if is_bt_base_uuid(g) && g.data1 <= 0xFFFF {
        format!("0x{:04X}", g.data1)
    } else {
        format!(
            "{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
            g.data1,
            g.data2,
            g.data3,
            g.data4[0],
            g.data4[1],
            g.data4[2],
            g.data4[3],
            g.data4[4],
            g.data4[5],
            g.data4[6],
            g.data4[7]
        )
    }
}

fn lookup_gatt_service_name(g: &GUID) -> String {
    if is_bt_base_uuid(g) {
        let name = match g.data1 {
            0x1800 => "Generic Access (GAP)",
            0x1801 => "Generic Attribute (GATT)",
            0x1802 => "Immediate Alert",
            0x1803 => "Link Loss",
            0x1804 => "Tx Power",
            0x1805 => "Current Time",
            0x180A => "Device Information",
            0x180D => "Heart Rate",
            0x180F => "Battery Service",
            0x1812 => "Human Interface Device (HID)",
            0x1813 => "Scan Parameters",
            0x181A => "Environmental Sensing",
            0x181C => "User Data",
            0x184E => "Audio Stream Control (LE Audio)",
            0x1850 => "Published Audio Capabilities",
            0x1853 => "Common Audio Service",
            0xFE2C => "Google Fast Pair",
            0xFEAA => "Google Eddystone",
            0xFEED => "Tile Service",
            _ => "Custom / Vendor Service",
        };
        return name.to_string();
    }
    "Vendor Custom Service".to_string()
}

fn lookup_gatt_char_name(g: &GUID) -> String {
    if is_bt_base_uuid(g) {
        let name = match g.data1 {
            0x2A00 => "Device Name",
            0x2A01 => "Appearance",
            0x2A04 => "Peripheral Preferred Conn Params",
            0x2A05 => "Service Changed",
            0x2A19 => "Battery Level",
            0x2A24 => "Model Number String",
            0x2A25 => "Serial Number String",
            0x2A26 => "Firmware Revision String",
            0x2A27 => "Hardware Revision String",
            0x2A28 => "Software Revision String",
            0x2A29 => "Manufacturer Name String",
            0x2A37 => "Heart Rate Measurement",
            0x2A4A => "HID Information",
            0x2A4B => "HID Report Map",
            0x2A4D => "HID Report",
            0x2A50 => "PnP ID",
            _ => "GATT Characteristic",
        };
        return name.to_string();
    }
    "Vendor Characteristic".to_string()
}

fn decode_gatt_value(g: &GUID, bytes: &[u8]) -> String {
    if is_sig_uuid16(g, 0x2A19) && !bytes.is_empty() {
        return format!("{}%", bytes[0]);
    }
    if is_sig_uuid16(g, 0x2A01) && bytes.len() >= 2 {
        let app = u16::from_le_bytes([bytes[0], bytes[1]]);
        return format!("Appearance 0x{app:04X}");
    }
    if bytes
        .iter()
        .all(|&b| b == 0 || (0x20..=0x7E).contains(&b))
    {
        let s = String::from_utf8_lossy(bytes).trim_matches('\0').trim().to_string();
        if !s.is_empty() {
            return format!("\"{s}\"");
        }
    }
    format!("{} bytes", bytes.len())
}

pub fn lookup_bt_company_id(id: u16) -> &'static str {
    match id {
        0x0001 => "Nokia",
        0x0002 => "Intel Corp.",
        0x0006 => "Microsoft",
        0x000A => "Qualcomm",
        0x000F => "Broadcom",
        0x001D => "Qualcomm Tech.",
        0x004C => "Apple Inc.",
        0x0059 => "Nordic Semiconductor",
        0x005D => "Realtek Semiconductor",
        0x0075 => "Samsung Electronics",
        0x0087 => "Garmin",
        0x009E => "Bose Corp.",
        0x00E0 => "Google LLC",
        0x010F => "Harman / JBL",
        0x012D => "Sony Corp.",
        0x0131 => "Cypress / Infineon",
        0x0157 => "Anhui Huami / Amazfit",
        0x0171 => "Amazon.com",
        0x01DA => "Logitech",
        0x027D => "Huawei",
        0x02E5 => "Espressif Systems",
        0x0310 => "Sisl / Oura",
        0x038F => "Xiaomi Inc.",
        0x0494 => "Sennheiser",
        0x0499 => "Ruuvi Innovations",
        0x058E => "Meta / Oculus",
        0x060F => "Signify / Philips Hue",
        0x0767 => "Anker / Soundcore",
        0x0822 => "Shenzhen Shokz",
        0x0969 => "SwitchBot",
        0x0A00 => "Govee",
        0x0D00 => "Technics / Panasonic",
        _ => "Bluetooth SIG Vendor",
    }
}

fn lookup_bt_oui_vendor(addr: u64) -> String {
    let prefix = format!(
        "{:02X}:{:02X}:{:02X}",
        (addr >> 40) & 0xFF,
        (addr >> 32) & 0xFF,
        (addr >> 24) & 0xFF
    );
    match prefix.as_str() {
        "D0:26:71" | "C8:DB:26" | "E8:AB:FA" => "Logitech",
        "80:C3:BA" | "00:1B:66" => "Sennheiser",
        "20:74:CF" => "Shokz",
        "B8:20:8E" => "Panasonic / Technics",
        "E8:B1:8E" => "PreSonus Audio",
        "AC:4D:16" => "Brother Industries",
        "70:1A:B8" | "A4:34:D9" => "Intel",
        _ => "Bluetooth Device",
    }
    .to_string()
}

fn utf16_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

#[allow(dead_code)]
fn _touch_section_type(_: &BluetoothLEAdvertisementDataSection) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bt_mac_beacon_and_distance() {
        assert_eq!(format_bt_mac(0xD02671F9FD9A), "D0:26:71:F9:FD:9A");
        assert_eq!(lookup_bt_company_id(0x004C), "Apple Inc.");
        let dist = estimate_ble_distance_m(-59, Some(-59)).unwrap();
        assert!((dist - 1.0).abs() < 0.05);

        let ibeacon = [
            0x02, 0x15, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 0x00, 0x0A, 0x00,
            0x14, 0xC5,
        ];
        let (proto, det, tx) = decode_ble_beacon(Some(0x004C), &ibeacon, &[], &[]);
        assert_eq!(proto, "Apple iBeacon");
        assert!(det.contains("Major 10"));
        assert_eq!(tx, Some(-59));
    }
}
