use chrono::Local;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use windows::core::GUID;
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS, HANDLE};
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_any, wlan_intf_opcode_current_connection, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanGetAvailableNetworkList, WlanGetNetworkBssList, WlanOpenHandle,
    WlanQueryInterface, WlanScan, DOT11_AUTH_ALGORITHM, DOT11_CIPHER_ALGORITHM, DOT11_PHY_TYPE,
    WLAN_AVAILABLE_NETWORK_LIST, WLAN_BSS_ENTRY, WLAN_BSS_LIST, WLAN_CONNECTION_ATTRIBUTES,
    WLAN_INTERFACE_INFO_LIST,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum WifiBand {
    Band24Ghz,
    Band5Ghz,
    Band6Ghz,
}

impl WifiBand {
    pub fn label(self) -> &'static str {
        match self {
            WifiBand::Band24Ghz => "2.4 GHz",
            WifiBand::Band5Ghz => "5 GHz",
            WifiBand::Band6Ghz => "6 GHz",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DecodedIe {
    pub id: u8,
    pub ext_id: Option<u8>,
    pub name: String,
    pub len: usize,
    pub summary: String,
    pub hex: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiAdapterInfo {
    pub guid_str: String,
    #[serde(skip)]
    pub guid: GUID,
    pub description: String,
    pub state: String,
    pub connected_ssid: Option<String>,
    pub connected_bssid: Option<String>,
    pub rx_rate_mbps: Option<f32>,
    pub tx_rate_mbps: Option<f32>,
    pub signal_quality: Option<u32>,
    pub auth_mode: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WifiNetwork {
    pub bssid: String,
    pub bssid_bytes: [u8; 6],
    pub ssid: String,
    pub hidden: bool,
    pub vendor: String,
    pub router_model: String,
    pub rssi_dbm: i32,
    pub rssi_min: i32,
    pub rssi_max: i32,
    pub signal_quality: u32,
    pub band: WifiBand,
    pub freq_mhz: u32,
    pub channel: u32,
    pub center_channel: u32,
    pub channel_width_mhz: u32,
    pub generation: String, // Wi-Fi 4 (802.11n), Wi-Fi 5 (802.11ac), Wi-Fi 6 (802.11ax), Wi-Fi 6E, Wi-Fi 7 (802.11be)
    pub phy_short: String,
    pub security: String,
    pub cipher: String,
    pub pmf: String, // Required / Capable / None
    pub wps_enabled: bool,
    pub roaming_flags: String, // 802.11k/v/r
    pub country_code: String,
    pub max_rate_mbps: f32,
    pub streams: u8,
    pub bss_clients: Option<u16>,
    pub channel_utilization_pct: Option<u8>,
    pub bss_color: Option<u8>,
    pub beacon_period_ms: u16,
    pub uptime_secs: u64,
    pub capabilities: u16,
    pub is_connected: bool,
    pub detections: u32,
    pub first_seen: String,
    pub last_seen: String,
    #[serde(skip)]
    pub last_seen_instant: Instant,
    #[serde(skip)]
    pub rssi_history: VecDeque<(f64, i32)>,
    #[serde(skip)]
    pub raw_ies: Vec<u8>,
    pub decoded_ies: Vec<DecodedIe>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelRecommendation {
    pub band: WifiBand,
    pub channel: u32,
    pub freq_mhz: u32,
    pub co_channel_aps: usize,
    pub overlapping_aps: usize,
    pub avg_utilization_pct: Option<u8>,
    pub strongest_rssi: Option<i32>,
    pub quality_score: u8, // 0..=100 (100 = completely clean)
}

#[derive(Debug, Clone)]
pub struct WifiScanState {
    pub adapters: Vec<WifiAdapterInfo>,
    pub selected_adapter_idx: usize,
    pub networks: Vec<WifiNetwork>,
    pub recommendations_24: Vec<ChannelRecommendation>,
    pub recommendations_5: Vec<ChannelRecommendation>,
    pub recommendations_6: Vec<ChannelRecommendation>,
    pub scanning: bool,
    pub last_scan_time: Option<String>,
    pub scan_count: u64,
    pub error_message: Option<String>,
    pub start_epoch: Instant,
}

impl Default for WifiScanState {
    fn default() -> Self {
        Self {
            adapters: Vec::new(),
            selected_adapter_idx: 0,
            networks: Vec::new(),
            recommendations_24: Vec::new(),
            recommendations_5: Vec::new(),
            recommendations_6: Vec::new(),
            scanning: false,
            last_scan_time: None,
            scan_count: 0,
            error_message: None,
            start_epoch: Instant::now(),
        }
    }
}

pub struct WifiAnalyzerEngine {
    pub state: Arc<RwLock<WifiScanState>>,
    network_map: Arc<RwLock<HashMap<String, WifiNetwork>>>,
}

impl WifiAnalyzerEngine {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(WifiScanState::default())),
            network_map: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn clear(&self) {
        if let Ok(mut m) = self.network_map.write() {
            m.clear();
        }
        if let Ok(mut s) = self.state.write() {
            s.networks.clear();
            s.recommendations_24.clear();
            s.recommendations_5.clear();
            s.recommendations_6.clear();
        }
    }

    pub fn trigger_scan_async(&self, active_trigger: bool) {
        {
            let mut st = self.state.write().unwrap();
            if st.scanning {
                return;
            }
            st.scanning = true;
            st.error_message = None;
        }
        let state = Arc::clone(&self.state);
        let net_map = Arc::clone(&self.network_map);

        std::thread::spawn(move || {
            let selected_idx = state.read().unwrap().selected_adapter_idx;
            let start_epoch = state.read().unwrap().start_epoch;
            let elapsed_s = start_epoch.elapsed().as_secs_f64();

            match perform_wlan_scan(selected_idx, active_trigger) {
                Ok((adapters, entries, connected_bssid)) => {
                    let now_str = Local::now().format("%H:%M:%S").to_string();
                    let now_inst = Instant::now();

                    let mut map = net_map.write().unwrap();
                    // Mark previously connected flag off first
                    for net in map.values_mut() {
                        net.is_connected = false;
                    }

                    for mut entry in entries {
                        let is_conn = connected_bssid
                            .as_deref()
                            .map(|cb| cb.eq_ignore_ascii_case(&entry.bssid))
                            .unwrap_or(false);
                        entry.is_connected = is_conn;

                        if let Some(existing) = map.get_mut(&entry.bssid) {
                            existing.rssi_dbm = entry.rssi_dbm;
                            existing.rssi_min = existing.rssi_min.min(entry.rssi_dbm);
                            existing.rssi_max = existing.rssi_max.max(entry.rssi_dbm);
                            existing.signal_quality = entry.signal_quality;
                            if !entry.ssid.is_empty() && !entry.hidden {
                                existing.ssid = entry.ssid;
                                existing.hidden = false;
                            }
                            existing.band = entry.band;
                            existing.freq_mhz = entry.freq_mhz;
                            existing.channel = entry.channel;
                            existing.center_channel = entry.center_channel;
                            existing.channel_width_mhz = entry.channel_width_mhz;
                            existing.generation = entry.generation;
                            existing.phy_short = entry.phy_short;
                            if entry.security != "Unknown" {
                                existing.security = entry.security;
                            }
                            if !entry.cipher.is_empty() {
                                existing.cipher = entry.cipher;
                            }
                            existing.pmf = entry.pmf;
                            existing.wps_enabled = entry.wps_enabled;
                            existing.roaming_flags = entry.roaming_flags;
                            if !entry.country_code.is_empty() {
                                existing.country_code = entry.country_code;
                            }
                            if !entry.router_model.is_empty() {
                                existing.router_model = entry.router_model;
                            }
                            existing.max_rate_mbps = entry.max_rate_mbps;
                            existing.streams = entry.streams;
                            existing.bss_clients = entry.bss_clients;
                            existing.channel_utilization_pct = entry.channel_utilization_pct;
                            existing.bss_color = entry.bss_color;
                            existing.beacon_period_ms = entry.beacon_period_ms;
                            existing.uptime_secs = entry.uptime_secs;
                            existing.capabilities = entry.capabilities;
                            existing.is_connected = is_conn;
                            existing.detections += 1;
                            existing.last_seen = now_str.clone();
                            existing.last_seen_instant = now_inst;
                            existing.raw_ies = entry.raw_ies;
                            existing.decoded_ies = entry.decoded_ies;
                            existing.rssi_history.push_back((elapsed_s, entry.rssi_dbm));
                            while existing.rssi_history.len() > 120 {
                                existing.rssi_history.pop_front();
                            }
                        } else {
                            entry.first_seen = now_str.clone();
                            entry.last_seen = now_str.clone();
                            entry.last_seen_instant = now_inst;
                            entry.rssi_history.push_back((elapsed_s, entry.rssi_dbm));
                            map.insert(entry.bssid.clone(), entry);
                        }
                    }

                    let mut networks: Vec<WifiNetwork> = map.values().cloned().collect();
                    networks.sort_by(|a, b| {
                        b.is_connected
                            .cmp(&a.is_connected)
                            .then_with(|| b.rssi_dbm.cmp(&a.rssi_dbm))
                    });

                    let rec24 = compute_channel_recommendations(&networks, WifiBand::Band24Ghz);
                    let rec5 = compute_channel_recommendations(&networks, WifiBand::Band5Ghz);
                    let rec6 = compute_channel_recommendations(&networks, WifiBand::Band6Ghz);

                    let mut st = state.write().unwrap();
                    st.adapters = adapters;
                    if st.selected_adapter_idx >= st.adapters.len() && !st.adapters.is_empty() {
                        st.selected_adapter_idx = 0;
                    }
                    st.networks = networks;
                    st.recommendations_24 = rec24;
                    st.recommendations_5 = rec5;
                    st.recommendations_6 = rec6;
                    st.scanning = false;
                    st.last_scan_time = Some(now_str);
                    st.scan_count += 1;
                    st.error_message = None;
                }
                Err(err) => {
                    let mut st = state.write().unwrap();
                    st.scanning = false;
                    st.error_message = Some(err);
                }
            }
        });
    }
}

fn perform_wlan_scan(
    selected_idx: usize,
    active_trigger: bool,
) -> Result<(Vec<WifiAdapterInfo>, Vec<WifiNetwork>, Option<String>), String> {
    unsafe {
        let mut negotiated_version: u32 = 0;
        let mut client_handle = HANDLE::default();
        let rc = WlanOpenHandle(2, None, &mut negotiated_version, &mut client_handle);
        if rc != ERROR_SUCCESS.0 {
            return Err(format_wlan_error(rc, "WlanOpenHandle"));
        }

        let _guard = WlanHandleGuard(client_handle);

        let mut iface_list_ptr: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
        let rc = WlanEnumInterfaces(client_handle, None, &mut iface_list_ptr);
        if rc != ERROR_SUCCESS.0 || iface_list_ptr.is_null() {
            return Err(format_wlan_error(rc, "WlanEnumInterfaces"));
        }

        let mut adapters = Vec::new();
        {
            let count = (*iface_list_ptr).dwNumberOfItems as usize;
            let first = (*iface_list_ptr).InterfaceInfo.as_ptr();
            for i in 0..count {
                let info = &*first.add(i);
                let desc = utf16_slice_to_string(&info.strInterfaceDescription);
                let state = wlan_iface_state_str(info.isState.0);
                let guid = info.InterfaceGuid;
                let guid_str = format_guid(&guid);

                let (connected_ssid, connected_bssid, rx_rate, tx_rate, sig_q, auth_mode) =
                    query_current_connection(client_handle, &guid);

                adapters.push(WifiAdapterInfo {
                    guid_str,
                    guid,
                    description: desc,
                    state,
                    connected_ssid,
                    connected_bssid,
                    rx_rate_mbps: rx_rate,
                    tx_rate_mbps: tx_rate,
                    signal_quality: sig_q,
                    auth_mode,
                });
            }
        }
        WlanFreeMemory(iface_list_ptr as *const _);

        if adapters.is_empty() {
            return Err("No Windows Wi-Fi adapters detected.".to_string());
        }

        let idx = selected_idx.min(adapters.len() - 1);
        let target_guid = adapters[idx].guid;
        let connected_bssid = adapters[idx].connected_bssid.clone();

        if active_trigger {
            let _ = WlanScan(client_handle, &target_guid, None, None, None);
            // Brief settle for fresh driver BSS cache entries without stalling UI
            std::thread::sleep(Duration::from_millis(250));
        }

        // Correlate SSID -> (Auth, Cipher) from Available Network List
        let mut ssid_sec_map: HashMap<String, (String, String)> = HashMap::new();
        let mut avail_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = std::ptr::null_mut();
        let rc_avail = WlanGetAvailableNetworkList(client_handle, &target_guid, 0x0000_0003, None, &mut avail_ptr);
        if rc_avail == ERROR_SUCCESS.0 && !avail_ptr.is_null() {
            let count = (*avail_ptr).dwNumberOfItems as usize;
            let first = (*avail_ptr).Network.as_ptr();
            for i in 0..count {
                let net = &*first.add(i);
                let len = (net.dot11Ssid.uSSIDLength as usize).min(32);
                let ssid = String::from_utf8_lossy(&net.dot11Ssid.ucSSID[..len]).to_string();
                let auth = auth_algo_str(net.dot11DefaultAuthAlgorithm);
                let cipher = cipher_algo_str(net.dot11DefaultCipherAlgorithm);
                if !ssid.is_empty() {
                    ssid_sec_map.insert(ssid, (auth, cipher));
                }
            }
            WlanFreeMemory(avail_ptr as *const _);
        }

        // Retrieve full BSS list with raw 802.11 Information Elements!
        let mut bss_ptr: *mut WLAN_BSS_LIST = std::ptr::null_mut();
        let rc_bss = WlanGetNetworkBssList(
            client_handle,
            &target_guid,
            None,
            dot11_BSS_type_any,
            false,
            None,
            &mut bss_ptr,
        );
        if rc_bss != ERROR_SUCCESS.0 || bss_ptr.is_null() {
            return Err(format_wlan_error(rc_bss, "WlanGetNetworkBssList"));
        }

        let mut results = Vec::new();
        {
            let total_size = (*bss_ptr).dwTotalSize as usize;
            let count = (*bss_ptr).dwNumberOfItems as usize;
            let first = (*bss_ptr).wlanBssEntries.as_ptr();
            let base_ptr = bss_ptr as *const u8;

            for i in 0..count {
                let entry = &*first.add(i);
                let entry_ptr = (first.add(i)) as *const u8;
                let entry_offset = entry_ptr.offset_from(base_ptr) as usize;
                let ie_off = entry.ulIeOffset as usize;
                let ie_len = entry.ulIeSize as usize;

                let raw_ies = if entry_offset + ie_off + ie_len <= total_size && ie_len <= 8192 {
                    std::slice::from_raw_parts(entry_ptr.add(ie_off), ie_len).to_vec()
                } else {
                    Vec::new()
                };

                results.push(parse_bss_entry(entry, raw_ies, &ssid_sec_map));
            }
        }
        WlanFreeMemory(bss_ptr as *const _);

        Ok((adapters, results, connected_bssid))
    }
}

struct WlanHandleGuard(HANDLE);
impl Drop for WlanHandleGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = WlanCloseHandle(self.0, None);
        }
    }
}

unsafe fn query_current_connection(
    handle: HANDLE,
    guid: &GUID,
) -> (
    Option<String>,
    Option<String>,
    Option<f32>,
    Option<f32>,
    Option<u32>,
    Option<String>,
) {
    let mut data_size: u32 = 0;
    let mut data_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
    let rc = unsafe {
        WlanQueryInterface(
            handle,
            guid,
            wlan_intf_opcode_current_connection,
            None,
            &mut data_size,
            &mut data_ptr,
            None,
        )
    };
    if rc != ERROR_SUCCESS.0 || data_ptr.is_null() {
        return (None, None, None, None, None, None);
    }
    let conn = unsafe { &*(data_ptr as *const WLAN_CONNECTION_ATTRIBUTES) };
    let assoc = &conn.wlanAssociationAttributes;
    let len = (assoc.dot11Ssid.uSSIDLength as usize).min(32);
    let ssid = String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..len]).to_string();
    let b = assoc.dot11Bssid;
    let bssid = format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b[0], b[1], b[2], b[3], b[4], b[5]
    );
    let rx = assoc.ulRxRate as f32 / 1000.0;
    let tx = assoc.ulTxRate as f32 / 1000.0;
    let sig = assoc.wlanSignalQuality;
    let auth = auth_algo_str(conn.wlanSecurityAttributes.dot11AuthAlgorithm);

    unsafe {
        WlanFreeMemory(data_ptr as *const _);
    }
    (
        if ssid.is_empty() { None } else { Some(ssid) },
        Some(bssid),
        Some(rx),
        Some(tx),
        Some(sig),
        Some(auth),
    )
}

fn parse_bss_entry(
    entry: &WLAN_BSS_ENTRY,
    raw_ies: Vec<u8>,
    ssid_sec_map: &HashMap<String, (String, String)>,
) -> WifiNetwork {
    let b = entry.dot11Bssid;
    let bssid = format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        b[0], b[1], b[2], b[3], b[4], b[5]
    );
    let ssid_len = (entry.dot11Ssid.uSSIDLength as usize).min(32);
    let raw_ssid = String::from_utf8_lossy(&entry.dot11Ssid.ucSSID[..ssid_len])
        .trim_end_matches('\0')
        .to_string();
    let hidden = raw_ssid.is_empty();
    let ssid = if hidden {
        "<Hidden Network>".to_string()
    } else {
        raw_ssid.clone()
    };

    let freq_mhz = entry.ulChCenterFrequency / 1000;
    let (band, mut channel) = freq_mhz_to_band_channel(freq_mhz);

    // Parse all 802.11 Information Elements
    let parsed = parse_information_elements(&raw_ies, band, channel);
    if parsed.ds_channel > 0 && band == WifiBand::Band24Ghz {
        channel = parsed.ds_channel;
    }

    let center_channel = if parsed.center_channel > 0 {
        parsed.center_channel
    } else {
        channel
    };

    // Determine Wi-Fi Generation (from IE capabilities + Windows DOT11_PHY_TYPE)
    let (generation, phy_short) = classify_wifi_generation(
        entry.dot11BssPhyType,
        band,
        parsed.has_ht,
        parsed.has_vht,
        parsed.has_he,
        parsed.has_eht,
    );

    // Determine Security + Cipher from RSN IE first, then fallback to AvailableNetworkList + capability bit
    let privacy_bit = (entry.usCapabilityInformation & 0x0010) != 0;
    let (security, cipher) = if !parsed.security.is_empty() {
        (parsed.security.clone(), parsed.cipher.clone())
    } else if let Some((auth, ciph)) = ssid_sec_map.get(&raw_ssid) {
        (auth.clone(), ciph.clone())
    } else if privacy_bit {
        ("WEP / Protected".to_string(), "WEP".to_string())
    } else {
        ("Open".to_string(), "None".to_string())
    };

    let max_rate_mbps = estimate_max_phy_rate(
        &phy_short,
        parsed.channel_width_mhz,
        parsed.streams,
        parsed.max_legacy_rate_mbps,
    );

    let vendor = lookup_wifi_oui_vendor(&b);

    // Uptime from TSF timestamp (microseconds)
    let uptime_secs = entry.ullTimestamp / 1_000_000;

    WifiNetwork {
        bssid,
        bssid_bytes: b,
        ssid,
        hidden,
        vendor,
        router_model: parsed.router_model,
        rssi_dbm: entry.lRssi,
        rssi_min: entry.lRssi,
        rssi_max: entry.lRssi,
        signal_quality: entry.uLinkQuality,
        band,
        freq_mhz,
        channel,
        center_channel,
        channel_width_mhz: parsed.channel_width_mhz,
        generation,
        phy_short,
        security,
        cipher,
        pmf: parsed.pmf,
        wps_enabled: parsed.wps_enabled,
        roaming_flags: parsed.roaming_flags,
        country_code: parsed.country_code,
        max_rate_mbps,
        streams: parsed.streams,
        bss_clients: parsed.bss_clients,
        channel_utilization_pct: parsed.channel_utilization_pct,
        bss_color: parsed.bss_color,
        beacon_period_ms: entry.usBeaconPeriod,
        uptime_secs,
        capabilities: entry.usCapabilityInformation,
        is_connected: false,
        detections: 1,
        first_seen: String::new(),
        last_seen: String::new(),
        last_seen_instant: Instant::now(),
        rssi_history: VecDeque::with_capacity(120),
        raw_ies,
        decoded_ies: parsed.decoded_ies,
    }
}

#[derive(Default)]
pub struct ParsedIes {
    ds_channel: u32,
    center_channel: u32,
    channel_width_mhz: u32,
    has_ht: bool,
    has_vht: bool,
    has_he: bool,
    has_eht: bool,
    streams: u8,
    max_legacy_rate_mbps: f32,
    security: String,
    cipher: String,
    pmf: String,
    wps_enabled: bool,
    roaming_flags: String,
    country_code: String,
    router_model: String,
    bss_clients: Option<u16>,
    channel_utilization_pct: Option<u8>,
    bss_color: Option<u8>,
    decoded_ies: Vec<DecodedIe>,
}

pub fn parse_information_elements(raw: &[u8], band: WifiBand, primary_ch: u32) -> ParsedIes {
    let mut out = ParsedIes {
        channel_width_mhz: 20,
        streams: 1,
        pmf: "None".to_string(),
        ..Default::default()
    };

    let mut has_11k = false;
    let mut has_11v = false;
    let mut has_11r = false;
    let mut has_wpa1 = false;
    let mut rsn_akms: Vec<String> = Vec::new();
    let mut rsn_ciphers: Vec<String> = Vec::new();
    let mut wps_mfg = String::new();
    let mut wps_model = String::new();
    let mut wps_dev = String::new();

    let mut i = 0usize;
    while i + 2 <= raw.len() {
        let id = raw[i];
        let len = raw[i + 1] as usize;
        i += 2;
        if i + len > raw.len() {
            break;
        }
        let body = &raw[i..i + len];
        i += len;

        let mut ext_id = None;
        let name: String;
        let summary: String;

        match id {
            0x00 => {
                name = "SSID".to_string();
                let s = String::from_utf8_lossy(body);
                summary = if s.is_empty() {
                    "<Hidden>".to_string()
                } else {
                    format!("\"{s}\"")
                };
            }
            0x01 | 0x32 => {
                name = if id == 0x01 {
                    "Supported Rates".to_string()
                } else {
                    "Extended Supported Rates".to_string()
                };
                let mut rates = Vec::new();
                for &b in body {
                    let mbps = (b & 0x7F) as f32 * 0.5;
                    if mbps > out.max_legacy_rate_mbps {
                        out.max_legacy_rate_mbps = mbps;
                    }
                    rates.push(format!("{:.1}", mbps));
                }
                summary = format!("{} Mbps", rates.join(", "));
            }
            0x03 => {
                name = "DS Parameter Set".to_string();
                if let Some(&ch) = body.first() {
                    out.ds_channel = ch as u32;
                    summary = format!("Channel {ch}");
                } else {
                    summary = String::new();
                }
            }
            0x05 => {
                name = "TIM (Traffic Indication Map)".to_string();
                if body.len() >= 2 {
                    summary = format!("DTIM Count {}, Period {}", body[0], body[1]);
                } else {
                    summary = String::new();
                }
            }
            0x07 => {
                name = "Country".to_string();
                if body.len() >= 2 {
                    let cc = String::from_utf8_lossy(&body[0..2]).trim().to_string();
                    out.country_code = cc.clone();
                    summary = format!("Region: {cc}");
                } else {
                    summary = String::new();
                }
            }
            0x0B => {
                name = "BSS Load (QBSS)".to_string();
                if body.len() >= 5 {
                    let stations = u16::from_le_bytes([body[0], body[1]]);
                    let util_raw = body[2];
                    let util_pct = ((util_raw as f32 / 255.0) * 100.0).round() as u8;
                    let cap = u16::from_le_bytes([body[3], body[4]]);
                    out.bss_clients = Some(stations);
                    out.channel_utilization_pct = Some(util_pct);
                    summary = format!(
                        "Stations: {stations}, Utilization: {util_pct}% ({util_raw}/255), Avail Cap: {cap}"
                    );
                } else {
                    summary = String::new();
                }
            }
            0x2D => {
                name = "HT Capabilities (802.11n)".to_string();
                out.has_ht = true;
                if body.len() >= 16 {
                    let cap = u16::from_le_bytes([body[0], body[1]]);
                    let supp_40 = (cap & 0x0002) != 0;
                    // Count non-zero Rx MCS bytes (bytes 3..7) -> spatial streams (1..4)
                    let mut nss = 0u8;
                    for &m in &body[3..7] {
                        if m != 0 {
                            nss += 1;
                        }
                    }
                    out.streams = out.streams.max(nss.max(1));
                    summary = format!(
                        "40MHz: {}, ShortGI20: {}, ShortGI40: {}, Streams: {}x{}",
                        supp_40,
                        (cap & 0x0020) != 0,
                        (cap & 0x0040) != 0,
                        out.streams,
                        out.streams
                    );
                } else {
                    summary = "802.11n HT".to_string();
                }
            }
            0x30 => {
                name = "RSN (WPA2 / WPA3)".to_string();
                parse_rsn_ie(body, &mut rsn_akms, &mut rsn_ciphers, &mut out.pmf);
                summary = format!(
                    "AKM: [{}], Ciphers: [{}], PMF: {}",
                    rsn_akms.join(", "),
                    rsn_ciphers.join(", "),
                    out.pmf
                );
            }
            0x36 => {
                name = "Mobility Domain (802.11r)".to_string();
                has_11r = true;
                if body.len() >= 2 {
                    let mdid = u16::from_le_bytes([body[0], body[1]]);
                    summary = format!("Fast BSS Transition MDID=0x{mdid:04X}");
                } else {
                    summary = "Fast Roaming (802.11r)".to_string();
                }
            }
            0x3D => {
                name = "HT Operation (802.11n)".to_string();
                out.has_ht = true;
                if body.len() >= 2 {
                    let pri = body[0] as u32;
                    let sec_offset = body[1] & 0x03; // 0=none, 1=above, 3=below
                    let sta_w = (body[1] & 0x04) != 0;
                    if sta_w && (sec_offset == 1 || sec_offset == 3) {
                        out.channel_width_mhz = out.channel_width_mhz.max(40);
                        if band == WifiBand::Band24Ghz {
                            out.center_channel = if sec_offset == 1 {
                                pri.saturating_add(2)
                            } else {
                                pri.saturating_sub(2)
                            };
                        } else {
                            out.center_channel = if sec_offset == 1 {
                                pri.saturating_add(2)
                            } else {
                                pri.saturating_sub(2)
                            };
                        }
                    }
                    let sec_str = match sec_offset {
                        1 => "Above (+20MHz)",
                        3 => "Below (-20MHz)",
                        _ => "None (20MHz)",
                    };
                    summary = format!("Primary Ch {pri}, Secondary: {sec_str}");
                } else {
                    summary = String::new();
                }
            }
            0x46 => {
                name = "RM Enabled Capabilities (802.11k)".to_string();
                has_11k = true;
                summary = "Radio Resource Management (802.11k)".to_string();
            }
            0x7F => {
                name = "Extended Capabilities".to_string();
                if body.len() >= 3 && (body[2] & 0x08) != 0 {
                    has_11v = true;
                    summary = "BSS Transition Management (802.11v) Supported".to_string();
                } else {
                    summary = format!("{} bytes", body.len());
                }
            }
            0xBF => {
                name = "VHT Capabilities (802.11ac)".to_string();
                out.has_vht = true;
                if body.len() >= 8 {
                    let cap = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
                    let sup_w = (cap >> 2) & 0x03;
                    let rx_mcs = u16::from_le_bytes([body[4], body[5]]);
                    let mut nss = 0u8;
                    for s in 0..8 {
                        if ((rx_mcs >> (s * 2)) & 0x03) != 3 {
                            nss = s + 1;
                        }
                    }
                    out.streams = out.streams.max(nss.max(1));
                    let mu_mimo = (cap & (1 << 19)) != 0;
                    summary = format!(
                        "160MHzCap: {}, MU-MIMO Beamformer: {}, Streams: {}x{}",
                        sup_w > 0,
                        mu_mimo,
                        out.streams,
                        out.streams
                    );
                } else {
                    summary = "802.11ac VHT".to_string();
                }
            }
            0xC0 => {
                name = "VHT Operation (802.11ac)".to_string();
                out.has_vht = true;
                if body.len() >= 3 {
                    let ch_w = body[0];
                    let seg0 = body[1] as u32;
                    let seg1 = body[2] as u32;
                    match ch_w {
                        1 => {
                            if seg1 > 0 && (seg1 as i32 - seg0 as i32).abs() == 8 {
                                out.channel_width_mhz = out.channel_width_mhz.max(160);
                                out.center_channel = seg1;
                            } else {
                                out.channel_width_mhz = out.channel_width_mhz.max(80);
                                if seg0 > 0 {
                                    out.center_channel = seg0;
                                }
                            }
                        }
                        2 | 3 => {
                            out.channel_width_mhz = out.channel_width_mhz.max(160);
                            if seg0 > 0 {
                                out.center_channel = seg0;
                            }
                        }
                        _ => {}
                    }
                    summary = format!(
                        "Width: {} MHz, Center Seg0: {seg0}, Seg1: {seg1}",
                        out.channel_width_mhz
                    );
                } else {
                    summary = String::new();
                }
            }
            0xDD => {
                name = "Vendor Specific".to_string();
                if body.len() >= 4 {
                    let oui = &body[0..3];
                    let vtype = body[3];
                    if oui == [0x00, 0x50, 0xF2] {
                        match vtype {
                            0x01 => {
                                has_wpa1 = true;
                                summary = "Microsoft WPA1".to_string();
                            }
                            0x02 => {
                                summary = "WMM / WME QoS Parameter Element".to_string();
                            }
                            0x04 => {
                                out.wps_enabled = true;
                                parse_wps_ie(&body[4..], &mut wps_mfg, &mut wps_model, &mut wps_dev);
                                summary = format!(
                                    "WPS Enabled{}{}",
                                    if wps_mfg.is_empty() {
                                        "".to_string()
                                    } else {
                                        format!(" • {wps_mfg}")
                                    },
                                    if wps_model.is_empty() {
                                        "".to_string()
                                    } else {
                                        format!(" {wps_model}")
                                    }
                                );
                            }
                            _ => summary = format!("Microsoft OUI type 0x{vtype:02X}"),
                        }
                    } else if oui == [0x50, 0x6F, 0x9A] {
                        summary = format!("Wi-Fi Alliance (P2P / WFD / MBO) type 0x{vtype:02X}");
                    } else {
                        summary = format!(
                            "OUI {:02X}:{:02X}:{:02X} (type 0x{vtype:02X})",
                            oui[0], oui[1], oui[2]
                        );
                    }
                } else {
                    summary = format!("{} bytes", body.len());
                }
            }
            0xFF if !body.is_empty() => {
                let eid = body[0];
                ext_id = Some(eid);
                let ebody = &body[1..];
                match eid {
                    0x23 => {
                        name = "HE Capabilities (802.11ax / Wi-Fi 6)".to_string();
                        out.has_he = true;
                        summary = format!("Wi-Fi 6/6E HE MAC+PHY ({} bytes)", ebody.len());
                    }
                    0x24 => {
                        name = "HE Operation (802.11ax / Wi-Fi 6)".to_string();
                        out.has_he = true;
                        if ebody.len() >= 6 {
                            let bss_color = ebody[3] & 0x3F;
                            let color_disabled = (ebody[3] & 0x80) != 0;
                            if !color_disabled && bss_color > 0 {
                                out.bss_color = Some(bss_color);
                            }
                            // Check 6 GHz Operation Information Present bit (bit 17 of HE Op Params = byte 2 bit 1)
                            let has_6ghz = (ebody[2] & 0x02) != 0;
                            if has_6ghz && ebody.len() >= 10 {
                                let ctrl = ebody[7];
                                let w = match ctrl & 0x03 {
                                    0 => 20,
                                    1 => 40,
                                    2 => 80,
                                    3 => 160,
                                    _ => 20,
                                };
                                out.channel_width_mhz = out.channel_width_mhz.max(w);
                                let seg0 = ebody[8] as u32;
                                if seg0 > 0 {
                                    out.center_channel = seg0;
                                }
                            }
                            summary = format!(
                                "BSS Color: {}, 6GHz Op: {}",
                                if color_disabled {
                                    "Disabled".to_string()
                                } else {
                                    bss_color.to_string()
                                },
                                has_6ghz
                            );
                        } else {
                            summary = "HE Operation".to_string();
                        }
                    }
                    0x6A => {
                        name = "EHT Operation (802.11be / Wi-Fi 7)".to_string();
                        out.has_eht = true;
                        if ebody.len() >= 3 && (ebody[0] & 0x01) != 0 {
                            let w = match ebody[1] & 0x07 {
                                0 => 20,
                                1 => 40,
                                2 => 80,
                                3 => 160,
                                4 => 320,
                                _ => 20,
                            };
                            out.channel_width_mhz = out.channel_width_mhz.max(w);
                            if ebody[2] > 0 {
                                out.center_channel = ebody[2] as u32;
                            }
                        }
                        summary = format!("Wi-Fi 7 EHT Width: {} MHz", out.channel_width_mhz);
                    }
                    0x6C => {
                        name = "EHT Capabilities (802.11be / Wi-Fi 7)".to_string();
                        out.has_eht = true;
                        summary = format!("Wi-Fi 7 802.11be ({} bytes)", ebody.len());
                    }
                    0x6B => {
                        name = "Multi-Link (MLO / Wi-Fi 7)".to_string();
                        out.has_eht = true;
                        summary = "Wi-Fi 7 Multi-Link Operation (MLO)".to_string();
                    }
                    _ => {
                        name = format!("Extension IE (0x{eid:02X})");
                        summary = format!("{} bytes", ebody.len());
                    }
                }
            }
            _ => {
                name = ie_standard_name(id).to_string();
                summary = format!("{} bytes", body.len());
            }
        }

        let hex: String = body
            .iter()
            .take(32)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");
        let hex = if body.len() > 32 {
            format!("{hex} ...")
        } else {
            hex
        };

        out.decoded_ies.push(DecodedIe {
            id,
            ext_id,
            name,
            len,
            summary,
            hex,
        });
    }

    // Build unified security string
    if !rsn_akms.is_empty() {
        let has_sae = rsn_akms.iter().any(|a| a.contains("SAE"));
        let has_psk = rsn_akms.iter().any(|a| a.contains("PSK"));
        let has_8021x = rsn_akms.iter().any(|a| a.contains("802.1X"));
        let has_owe = rsn_akms.iter().any(|a| a.contains("OWE"));
        out.security = if has_sae && has_psk {
            "WPA2/WPA3-Transition".to_string()
        } else if has_sae {
            "WPA3-Personal (SAE)".to_string()
        } else if has_owe {
            "OWE (Enhanced Open)".to_string()
        } else if has_8021x && has_sae {
            "WPA3-Enterprise".to_string()
        } else if has_8021x {
            "WPA2-Enterprise (802.1X)".to_string()
        } else if has_psk && has_wpa1 {
            "WPA/WPA2-Personal".to_string()
        } else if has_psk {
            "WPA2-Personal".to_string()
        } else {
            rsn_akms.join("/")
        };
        out.cipher = rsn_ciphers.join("/");
    } else if has_wpa1 {
        out.security = "WPA-Personal (Legacy)".to_string();
        out.cipher = "TKIP".to_string();
    }

    let mut rf = Vec::new();
    if has_11k {
        rf.push("11k");
    }
    if has_11v {
        rf.push("11v");
    }
    if has_11r {
        rf.push("11r");
    }
    out.roaming_flags = if rf.is_empty() {
        "—".to_string()
    } else {
        rf.join("/")
    };

    let model_parts: Vec<&str> = [wps_mfg.as_str(), wps_model.as_str(), wps_dev.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    out.router_model = model_parts.join(" ");

    if out.center_channel == 0 {
        out.center_channel = primary_ch;
    }
    out
}

fn parse_rsn_ie(
    body: &[u8],
    akms: &mut Vec<String>,
    ciphers: &mut Vec<String>,
    pmf: &mut String,
) {
    if body.len() < 8 {
        return;
    }
    // Version (2) + Group Cipher Suite (4) + Pairwise Count (2)
    let mut pos = 6;
    if pos + 2 > body.len() {
        return;
    }
    let pw_cnt = u16::from_le_bytes([body[pos], body[pos + 1]]) as usize;
    pos += 2;
    for _ in 0..pw_cnt {
        if pos + 4 > body.len() {
            return;
        }
        let suite = body[pos + 3];
        let name = match suite {
            1 => "WEP-40",
            2 => "TKIP",
            4 => "CCMP-128",
            5 => "WEP-104",
            8 => "GCMP-128",
            9 => "GCMP-256",
            10 => "CCMP-256",
            _ => "Other",
        };
        if !ciphers.iter().any(|c| c == name) {
            ciphers.push(name.to_string());
        }
        pos += 4;
    }
    if pos + 2 > body.len() {
        return;
    }
    let akm_cnt = u16::from_le_bytes([body[pos], body[pos + 1]]) as usize;
    pos += 2;
    for _ in 0..akm_cnt {
        if pos + 4 > body.len() {
            return;
        }
        let suite = body[pos + 3];
        let name = match suite {
            1 => "802.1X",
            2 => "PSK",
            3 => "FT-802.1X",
            4 => "FT-PSK",
            5 => "802.1X-SHA256",
            6 => "PSK-SHA256",
            8 => "SAE (WPA3)",
            9 => "FT-SAE (WPA3)",
            12 => "802.1X-SuiteB-192",
            18 => "OWE",
            _ => "AKM-Other",
        };
        if !akms.iter().any(|a| a == name) {
            akms.push(name.to_string());
        }
        pos += 4;
    }
    if pos + 2 <= body.len() {
        let caps = u16::from_le_bytes([body[pos], body[pos + 1]]);
        let mfpr = (caps & 0x0040) != 0;
        let mfpc = (caps & 0x0080) != 0;
        *pmf = if mfpr {
            "Required".to_string()
        } else if mfpc {
            "Capable".to_string()
        } else {
            "None".to_string()
        };
    }
}

fn parse_wps_ie(body: &[u8], mfg: &mut String, model: &mut String, dev: &mut String) {
    let mut pos = 0;
    while pos + 4 <= body.len() {
        let attr_type = u16::from_be_bytes([body[pos], body[pos + 1]]);
        let attr_len = u16::from_be_bytes([body[pos + 2], body[pos + 3]]) as usize;
        pos += 4;
        if pos + attr_len > body.len() {
            break;
        }
        let val = String::from_utf8_lossy(&body[pos..pos + attr_len])
            .trim()
            .to_string();
        match attr_type {
            0x1021 if !val.is_empty() => *mfg = val,
            0x1023 if !val.is_empty() => *model = val,
            0x1011 if !val.is_empty() => *dev = val,
            _ => {}
        }
        pos += attr_len;
    }
}

pub fn freq_mhz_to_band_channel(freq_mhz: u32) -> (WifiBand, u32) {
    if freq_mhz == 2484 {
        (WifiBand::Band24Ghz, 14)
    } else if (2412..=2472).contains(&freq_mhz) {
        (WifiBand::Band24Ghz, (freq_mhz - 2407) / 5)
    } else if (5035..=5895).contains(&freq_mhz) {
        (WifiBand::Band5Ghz, (freq_mhz - 5000) / 5)
    } else if (5955..=7115).contains(&freq_mhz) {
        (WifiBand::Band6Ghz, (freq_mhz - 5950) / 5)
    } else if freq_mhz >= 5900 {
        (WifiBand::Band6Ghz, 1)
    } else if freq_mhz >= 4900 {
        (WifiBand::Band5Ghz, 36)
    } else {
        (WifiBand::Band24Ghz, 1)
    }
}

pub fn channel_to_freq_mhz(band: WifiBand, ch: u32) -> u32 {
    match band {
        WifiBand::Band24Ghz => {
            if ch == 14 {
                2484
            } else {
                2407 + ch * 5
            }
        }
        WifiBand::Band5Ghz => 5000 + ch * 5,
        WifiBand::Band6Ghz => 5950 + ch * 5,
    }
}

fn classify_wifi_generation(
    phy: DOT11_PHY_TYPE,
    band: WifiBand,
    has_ht: bool,
    has_vht: bool,
    has_he: bool,
    has_eht: bool,
) -> (String, String) {
    // Windows DOT11_PHY_TYPE: 4=ofdm(11a), 5=hrdsss(11b), 6=erp(11g), 7=ht(11n), 8=vht(11ac), 9=dmg, 10=he(11ax), 11=eht(11be)
    if has_eht || phy.0 == 11 {
        ("Wi-Fi 7 (802.11be)".to_string(), "11be".to_string())
    } else if has_he || phy.0 == 10 {
        if band == WifiBand::Band6Ghz {
            ("Wi-Fi 6E (802.11ax)".to_string(), "11ax 6E".to_string())
        } else {
            ("Wi-Fi 6 (802.11ax)".to_string(), "11ax".to_string())
        }
    } else if has_vht || phy.0 == 8 {
        ("Wi-Fi 5 (802.11ac)".to_string(), "11ac".to_string())
    } else if has_ht || phy.0 == 7 {
        ("Wi-Fi 4 (802.11n)".to_string(), "11n".to_string())
    } else {
        match phy.0 {
            4 => ("802.11a".to_string(), "11a".to_string()),
            5 => ("802.11b".to_string(), "11b".to_string()),
            6 => ("802.11g".to_string(), "11g".to_string()),
            _ => ("802.11a/g".to_string(), "11g".to_string()),
        }
    }
}

fn estimate_max_phy_rate(phy_short: &str, width_mhz: u32, streams: u8, legacy_max: f32) -> f32 {
    let nss = (streams.clamp(1, 8)) as f32;
    match phy_short {
        "11be" => {
            let per_ss = match width_mhz {
                320 => 1441.0,
                160 => 720.6,
                80 => 360.3,
                40 => 172.1,
                _ => 86.0,
            };
            (per_ss * nss).round()
        }
        "11ax" | "11ax 6E" => {
            let per_ss = match width_mhz {
                160 => 1201.0,
                80 => 600.5,
                40 => 286.8,
                _ => 143.4,
            };
            (per_ss * nss).round()
        }
        "11ac" => {
            let per_ss = match width_mhz {
                160 => 866.7,
                80 => 433.3,
                40 => 200.0,
                _ => 86.7,
            };
            (per_ss * nss).round()
        }
        "11n" => {
            let per_ss = if width_mhz >= 40 { 150.0 } else { 72.2 };
            (per_ss * nss).round()
        }
        _ => legacy_max.max(54.0),
    }
}

/// inSSIDer-style smart channel interference scoring (0..=100, 100 = cleanest).
pub fn compute_channel_recommendations(
    networks: &[WifiNetwork],
    band: WifiBand,
) -> Vec<ChannelRecommendation> {
    let candidate_channels: Vec<u32> = match band {
        WifiBand::Band24Ghz => (1..=13).collect(),
        WifiBand::Band5Ghz => vec![
            36, 40, 44, 48, 52, 56, 60, 64, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140,
            144, 149, 153, 157, 161, 165,
        ],
        WifiBand::Band6Ghz => vec![1, 5, 21, 37, 53, 69, 85, 101, 117, 133, 149, 165, 181, 197, 213],
    };

    let band_nets: Vec<&WifiNetwork> = networks.iter().filter(|n| n.band == band).collect();
    let mut recs = Vec::with_capacity(candidate_channels.len());

    for ch in candidate_channels {
        let freq = channel_to_freq_mhz(band, ch) as f32;
        let mut co_cnt = 0usize;
        let mut ov_cnt = 0usize;
        let mut penalty = 0.0f32;
        let mut strongest: Option<i32> = None;
        let mut util_sum = 0u32;
        let mut util_cnt = 0u32;

        for ap in &band_nets {
            let ap_center_freq = channel_to_freq_mhz(band, ap.center_channel) as f32;
            let half_bw = (ap.channel_width_mhz as f32) * 0.5;
            let dist = (freq - ap_center_freq).abs();

            // Weight stronger signals much more heavily (-30 dBm -> 1.0, -90 dBm -> 0.1)
            let sig_weight = ((ap.rssi_dbm + 100).clamp(5, 75) as f32) / 70.0;

            if ap.channel == ch || dist < 5.0 {
                co_cnt += 1;
                penalty += 24.0 * sig_weight;
                if let Some(u) = ap.channel_utilization_pct {
                    util_sum += u as u32;
                    util_cnt += 1;
                    penalty += (u as f32) * 0.25;
                }
                strongest = Some(strongest.map_or(ap.rssi_dbm, |s| s.max(ap.rssi_dbm)));
            } else if dist < half_bw + 10.0 {
                ov_cnt += 1;
                // Adjacent channel overlap is worse than co-channel on 2.4 GHz!
                let overlap_factor = (1.0 - dist / (half_bw + 10.0)).clamp(0.15, 1.0);
                let mult = if band == WifiBand::Band24Ghz { 28.0 } else { 16.0 };
                penalty += mult * sig_weight * overlap_factor;
                strongest = Some(strongest.map_or(ap.rssi_dbm, |s| s.max(ap.rssi_dbm)));
            }
        }

        // Slight preference for non-overlapping 2.4 GHz channels 1, 6, 11
        if band == WifiBand::Band24Ghz && ch != 1 && ch != 6 && ch != 11 {
            penalty += 6.0;
        }

        let score = (100.0 - penalty).clamp(0.0, 100.0).round() as u8;
        recs.push(ChannelRecommendation {
            band,
            channel: ch,
            freq_mhz: freq as u32,
            co_channel_aps: co_cnt,
            overlapping_aps: ov_cnt,
            avg_utilization_pct: if util_cnt > 0 {
                Some((util_sum / util_cnt) as u8)
            } else {
                None
            },
            strongest_rssi: strongest,
            quality_score: score,
        });
    }

    recs
}

/// Export reconstructed IEEE 802.11 Beacon frames with raw captured Information Elements to a Wireshark .pcap file.
pub fn export_wifi_pcap(networks: &[WifiNetwork]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(24 + networks.len() * 256);
    // PCAP Global Header (Little Endian, v2.4, Snaplen 65535, LinkType 105 = LINKTYPE_IEEE802_11)
    buf.extend_from_slice(&0xA1B2C3D4u32.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&65535u32.to_le_bytes());
    buf.extend_from_slice(&105u32.to_le_bytes());

    let now_unix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);

    for (idx, net) in networks.iter().enumerate() {
        let mut frame = Vec::with_capacity(36 + net.raw_ies.len());
        // 802.11 Management Beacon Header (24 bytes)
        frame.extend_from_slice(&[0x80, 0x00]); // Frame Control: Beacon
        frame.extend_from_slice(&[0x00, 0x00]); // Duration
        frame.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]); // Destination: Broadcast
        frame.extend_from_slice(&net.bssid_bytes); // Source
        frame.extend_from_slice(&net.bssid_bytes); // BSSID
        let seq = ((idx as u16) << 4).to_le_bytes();
        frame.extend_from_slice(&seq);

        // Fixed Beacon Parameters (12 bytes): Timestamp (8), Beacon Interval (2), Capabilities (2)
        let tsf = net.uptime_secs.saturating_mul(1_000_000);
        frame.extend_from_slice(&tsf.to_le_bytes());
        frame.extend_from_slice(&net.beacon_period_ms.to_le_bytes());
        frame.extend_from_slice(&net.capabilities.to_le_bytes());

        // Tagged Information Elements
        frame.extend_from_slice(&net.raw_ies);

        // PCAP Packet Record Header (16 bytes)
        let flen = frame.len() as u32;
        buf.extend_from_slice(&now_unix.to_le_bytes());
        buf.extend_from_slice(&((idx as u32) * 1000).to_le_bytes());
        buf.extend_from_slice(&flen.to_le_bytes());
        buf.extend_from_slice(&flen.to_le_bytes());
        buf.extend_from_slice(&frame);
    }

    buf
}

pub fn export_wifi_csv(networks: &[WifiNetwork]) -> String {
    let mut out = String::from(
        "SSID,BSSID,Vendor,RouterModel,RSSI_dBm,Quality_Pct,Band,Channel,Width_MHz,Generation,Security,Cipher,PMF,WPS,Roaming,Country,MaxRate_Mbps,Clients,ChanUtil_Pct,Uptime_s,FirstSeen,LastSeen\n",
    );
    for n in networks {
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.0},{},{},{},{},{}\n",
            esc(&n.ssid),
            n.bssid,
            esc(&n.vendor),
            esc(&n.router_model),
            n.rssi_dbm,
            n.signal_quality,
            n.band.label(),
            n.channel,
            n.channel_width_mhz,
            esc(&n.generation),
            esc(&n.security),
            esc(&n.cipher),
            n.pmf,
            n.wps_enabled,
            n.roaming_flags,
            n.country_code,
            n.max_rate_mbps,
            n.bss_clients.map(|c| c.to_string()).unwrap_or_default(),
            n.channel_utilization_pct
                .map(|u| u.to_string())
                .unwrap_or_default(),
            n.uptime_secs,
            n.first_seen,
            n.last_seen,
        ));
    }
    out
}

pub fn export_wifi_json(networks: &[WifiNetwork]) -> String {
    serde_json::to_string_pretty(networks).unwrap_or_else(|_| "[]".to_string())
}

fn format_wlan_error(code: u32, op: &str) -> String {
    if code == ERROR_ACCESS_DENIED.0 {
        format!(
            "{op} returned Error 5 (Access Denied). On Windows 11 24H2+, enable Settings -> Privacy & security -> Location -> 'Location services' & 'Let desktop apps access your location'."
        )
    } else {
        format!("{op} failed with Win32 error code {code}")
    }
}

fn utf16_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

fn format_guid(g: &GUID) -> String {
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

fn wlan_iface_state_str(state: i32) -> String {
    match state {
        0 => "Not Ready",
        1 => "Connected",
        2 => "Ad-Hoc Formed",
        3 => "Disconnecting",
        4 => "Disconnected",
        5 => "Associating",
        6 => "Discovering",
        7 => "Authenticating",
        _ => "Unknown",
    }
    .to_string()
}

fn auth_algo_str(auth: DOT11_AUTH_ALGORITHM) -> String {
    match auth.0 {
        1 => "Open",
        2 => "Shared Key (WEP)",
        3 => "WPA-Enterprise",
        4 => "WPA-Personal",
        6 => "WPA2-Enterprise",
        7 => "WPA2-Personal",
        8 => "WPA3-Enterprise 192-bit",
        9 => "WPA3-Personal (SAE)",
        10 => "OWE (Enhanced Open)",
        11 => "WPA3-Enterprise",
        _ => "Unknown",
    }
    .to_string()
}

fn cipher_algo_str(ciph: DOT11_CIPHER_ALGORITHM) -> String {
    match ciph.0 {
        0x00 => "None",
        0x01 => "WEP-40",
        0x02 => "TKIP",
        0x04 => "CCMP-128",
        0x05 => "WEP-104",
        0x08 => "GCMP-128",
        0x09 => "GCMP-256",
        _ => "AES",
    }
    .to_string()
}

fn ie_standard_name(id: u8) -> &'static str {
    match id {
        0x00 => "SSID",
        0x01 => "Supported Rates",
        0x03 => "DS Parameter Set",
        0x05 => "TIM",
        0x07 => "Country",
        0x0B => "BSS Load",
        0x20 => "Power Constraint",
        0x23 => "TPC Report",
        0x2A => "ERP Information",
        0x2D => "HT Capabilities",
        0x30 => "RSN",
        0x32 => "Extended Supported Rates",
        0x36 => "Mobility Domain (11r)",
        0x3B => "Supported Operating Classes",
        0x3D => "HT Operation",
        0x46 => "RM Enabled Capabilities (11k)",
        0x4A => "Overlapping BSS Scan Params",
        0x6B => "Interworking (Hotspot 2.0)",
        0x7F => "Extended Capabilities",
        0xBF => "VHT Capabilities",
        0xC0 => "VHT Operation",
        0xC3 => "VHT Transmit Power Envelope",
        0xDD => "Vendor Specific",
        0xFF => "Extension Element",
        _ => "802.11 Element",
    }
}

pub fn lookup_wifi_oui_vendor(mac: &[u8; 6]) -> String {
    // Check locally administered bit (bit 1 of first octet) -> virtual BSSID / randomized MAC
    let is_local = (mac[0] & 0x02) != 0;
    let prefix = format!("{:02X}:{:02X}:{:02X}", mac[0], mac[1], mac[2]);
    let vendor = match prefix.as_str() {
        "78:8A:20" | "7A:83:C2" | "74:83:C2" | "F0:9F:C2" | "FC:EC:DA" | "18:E8:29"
        | "24:5A:4C" | "68:D7:9A" | "70:A7:41" | "B4:FB:E4" | "D0:21:F9" | "E4:38:83"
        | "80:2A:A8" | "44:D9:E7" | "04:18:D6" | "60:22:32" | "D8:B3:70" => "Ubiquiti UniFi",
        "54:B7:BD" | "90:5C:44" | "18:D6:C7" | "A0:B3:CC" | "50:6A:03" => "Sagemcom / ISP Router",
        "00:1A:1E" | "24:DE:C6" | "9C:1C:12" | "D8:C7:C8" | "00:0B:86" | "AC:A3:1E" => "HPE Aruba",
        "00:1B:D5" | "00:26:CB" | "3C:08:F6" | "58:AC:78" | "70:DF:2F" | "E0:5F:B9"
        | "00:18:0A" | "88:15:44" | "E0:CB:BC" => "Cisco / Meraki",
        "50:C7:BF" | "C0:25:E9" | "98:DA:C4" | "B0:BE:76" | "D8:0D:17" | "E8:48:B8"
        | "14:EB:B6" | "3C:52:A1" | "60:32:B1" | "A8:42:A1" | "1C:61:B4" | "00:31:92" => "TP-Link",
        "04:D9:F5" | "10:7B:44" | "2C:FD:A1" | "38:D5:47" | "50:46:5D" | "AC:9E:17"
        | "B0:6E:BF" | "F0:2F:74" | "08:60:6E" | "24:4B:FE" => "ASUS",
        "00:14:6C" | "20:E5:2A" | "28:80:88" | "44:94:FC" | "6C:B0:CE" | "A0:40:A0"
        | "C4:04:15" | "E0:46:9A" | "C0:3F:0E" | "3C:37:86" => "NETGEAR",
        "4C:5E:0C" | "6C:3B:6B" | "B8:69:F4" | "CC:2D:E0" | "D4:CA:6D" | "E4:8D:8C"
        | "48:8F:5A" | "74:4D:28" | "08:55:31" => "MikroTik",
        "00:11:32" | "90:09:D0" => "Synology",
        "28:C6:8E" | "34:60:F9" | "78:98:E8" | "C8:D7:19" | "60:38:E0" => "Linksys",
        "00:26:5A" | "1C:7E:E5" | "90:94:E4" | "C8:BE:19" | "F0:7D:68" => "D-Link",
        "24:65:11" | "34:31:C4" | "38:10:D5" | "5C:49:79" | "9C:C7:A6" | "C8:0E:14"
        | "E0:28:6D" | "DC:15:C8" => "AVM FRITZ!Box",
        "30:23:03" | "48:5F:99" | "68:FF:7B" | "B8:78:2E" | "F4:92:BF" => "Amazon Eero",
        "3C:28:6D" | "54:60:09" | "6C:AD:F8" | "F4:F5:D8" | "F8:8F:CA" | "94:EB:2C" => "Google Nest",
        "00:0C:43" | "7C:8B:CA" | "98:00:6A" => "Huawei / MediaTek",
        "00:E0:FC" | "24:09:95" | "48:46:FB" | "70:72:3C" | "D4:6A:A8" => "Huawei",
        "28:6C:07" | "34:CE:00" | "50:EC:50" | "64:09:80" | "7C:1D:D9" => "Xiaomi",
        "10:BF:48" | "20:C9:D0" | "3C:07:54" | "A4:5E:60" | "D0:E1:40" | "F0:18:98" => "Apple",
        "14:DD:A9" | "50:32:37" | "70:1A:B8" | "8C:EC:4B" | "A4:34:D9" | "DC:53:60" => "Intel",
        "2C:26:17" | "58:B6:33" | "C4:10:8A" | "F0:B0:52" => "Ruckus Wireless",
        "00:1E:58" | "B0:95:75" | "24:F5:A2" => "Belkin / ISP Router",
        _ => {
            if is_local {
                "Virtual BSSID / Private MAC"
            } else {
                "Unknown Vendor"
            }
        }
    };
    vendor.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_freq_to_band_channel_and_pcap() {
        assert_eq!(freq_mhz_to_band_channel(2437), (WifiBand::Band24Ghz, 6));
        assert_eq!(freq_mhz_to_band_channel(5180), (WifiBand::Band5Ghz, 36));
        assert_eq!(freq_mhz_to_band_channel(5745), (WifiBand::Band5Ghz, 149));
        assert_eq!(freq_mhz_to_band_channel(5955), (WifiBand::Band6Ghz, 1));

        // Synthetic BSS Load + Country + HT Op IE buffer
        let raw_ies = vec![
            0x00, 0x04, b'T', b'e', b's', b't', // SSID = "Test"
            0x07, 0x03, b'N', b'Z', 0x20, // Country = NZ
            0x0B, 0x05, 0x05, 0x00, 0x7F, 0x10, 0x20, // BSS Load: 5 stations, ~50% util
        ];
        let parsed = parse_information_elements(&raw_ies, WifiBand::Band5Ghz, 36);
        assert_eq!(parsed.country_code, "NZ");
        assert_eq!(parsed.bss_clients, Some(5));
        assert!(parsed.channel_utilization_pct.unwrap() >= 49);
    }
}
