use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

pub const MAX_HISTORY_POINTS: usize = 300;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInventory {
    pub computer_name: String,
    pub captured_at: DateTime<Local>,
    pub is_elevated: bool,
    pub cpu: CpuInfo,
    pub bios: BiosInfo,
    pub motherboard: MotherboardInfo,
    pub memory: MemoryInfo,
    pub gpus: Vec<GpuInfo>,
    pub monitors: Vec<MonitorInfo>,
    pub drives: Vec<StorageDrive>,
    pub volumes: Vec<LogicalVolume>,
    pub network_adapters: Vec<NetworkAdapterInfo>,
    pub pci_devices: Vec<PciDeviceInfo>,
    pub usb_devices: Vec<UsbDeviceInfo>,
    pub audio_devices: Vec<AudioDeviceInfo>,
    pub os: OsSystemInfo,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PciDeviceInfo {
    pub name: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub device_id: String,
    pub class: String,
    pub location: String,
    pub driver_service: String,
    pub hardware_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsbDeviceInfo {
    pub name: String,
    pub vendor_id: String,
    pub vendor_name: String,
    pub product_id: String,
    pub manufacturer: String,
    pub class: String,
    pub service: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub name: String,
    pub provider: String,
    pub driver_version: String,
    pub driver_date: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuInfo {
    pub brand: String,
    pub vendor: String,
    pub family: u32,
    pub model: u32,
    pub stepping: u32,
    pub socket: String,
    pub physical_cores: usize,
    pub logical_processors: usize,
    pub performance_cores: usize,
    pub efficiency_cores: usize,
    pub is_hybrid: bool,
    pub base_clock_mhz: u32,
    pub max_clock_mhz: u32,
    pub external_clock_mhz: u32,
    pub l1_data_kb: usize,
    pub l1_inst_kb: usize,
    pub l2_total_kb: usize,
    pub l3_total_kb: usize,
    pub instruction_sets: Vec<String>,
    pub core_topology: Vec<CoreTopologyEntry>,
    pub virtualization_supported: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoreTopologyEntry {
    pub logical_index: usize,
    pub core_index: usize,
    pub efficiency_class: u8,
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BiosInfo {
    pub vendor: String,
    pub version: String,
    pub release_date: String,
    pub uefi_supported: bool,
    pub rom_size_kb: u32,
    pub smbios_version: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MotherboardInfo {
    pub manufacturer: String,
    pub product: String,
    pub version: String,
    pub serial_number: String,
    pub system_manufacturer: String,
    pub system_product: String,
    pub system_sku: String,
    pub chassis_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryInfo {
    pub total_physical_bytes: u64,
    pub total_smbios_bytes: u64,
    pub max_capacity_gb: u64,
    pub slots_total: usize,
    pub slots_used: usize,
    pub memory_type: String,
    pub configured_speed_mts: u32,
    pub max_rated_speed_mts: u32,
    pub xmp_warning: Option<String>,
    pub dimms: Vec<MemoryDimm>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemoryDimm {
    pub locator: String,
    pub bank_locator: String,
    pub size_mb: u64,
    pub memory_type: String,
    pub form_factor: String,
    pub rated_speed_mts: u32,
    pub configured_speed_mts: u32,
    pub voltage_mv: u32,
    pub manufacturer: String,
    pub part_number: String,
    pub serial_number: String,
    pub data_width_bits: u16,
    pub total_width_bits: u16,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuInfo {
    pub index: usize,
    pub name: String,
    pub vendor: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_vram_mb: u64,
    pub shared_memory_mb: u64,
    pub driver_version: String,
    pub vbios_version: String,
    pub pcie_gen_current: Option<u32>,
    pub pcie_gen_max: Option<u32>,
    pub pcie_width_current: Option<u32>,
    pub pcie_width_max: Option<u32>,
    pub power_limit_default_w: Option<f64>,
    pub power_limit_max_w: Option<f64>,
    pub nvml_available: bool,
    pub cuda_compute: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub name: String,
    pub device_name: String,
    pub manufacturer_id: String,
    pub serial: String,
    pub manufacture_year: Option<u16>,
    pub width_px: u32,
    pub height_px: u32,
    pub refresh_hz: u32,
    pub bits_per_pixel: u32,
    pub physical_width_mm: Option<u32>,
    pub physical_height_mm: Option<u32>,
    pub diagonal_inches: Option<f64>,
    pub ppi: Option<f64>,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StorageDrive {
    pub index: usize,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub bus_type: String,
    pub media_type: String,
    pub size_bytes: u64,
    pub health_status: String,
    pub temperature_c: Option<f64>,
    pub wear_percent: Option<u8>,
    pub available_spare_percent: Option<u8>,
    pub power_on_hours: Option<u64>,
    pub data_read_gb: Option<f64>,
    pub data_written_gb: Option<f64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LogicalVolume {
    pub mount_point: String,
    pub label: String,
    pub filesystem: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkAdapterInfo {
    pub name: String,
    pub description: String,
    pub interface_luid: u64,
    pub mac_address: String,
    pub ipv4_addresses: Vec<String>,
    pub ipv6_addresses: Vec<String>,
    pub link_speed_mbps: u64,
    pub is_up: bool,
    pub adapter_type: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OsSystemInfo {
    pub os_name: String,
    pub build_number: String,
    pub architecture: String,
    pub kernel_version: String,
    pub uptime_seconds: u64,
    pub secure_boot: Option<bool>,
    pub vbs_enabled: Option<bool>,
    pub battery_present: bool,
    pub ac_online: bool,
    pub battery_percent: Option<u8>,
    pub power_plan: String,
}

/// Matches HWiNFO Shared Memory v2 SENSOR_READING_TYPE enum values!
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u32)]
pub enum SensorKind {
    None = 0,
    Temperature = 1,
    Voltage = 2,
    Fan = 3,
    Current = 4,
    Power = 5,
    Clock = 6,
    Usage = 7,
    Other = 8,
}

impl SensorKind {
    pub fn label(self) -> &'static str {
        match self {
            SensorKind::None => "Other",
            SensorKind::Temperature => "Temp",
            SensorKind::Voltage => "Volt",
            SensorKind::Fan => "Fan",
            SensorKind::Current => "Curr",
            SensorKind::Power => "Power",
            SensorKind::Clock => "Clock",
            SensorKind::Usage => "Usage",
            SensorKind::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TemperatureUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

impl TemperatureUnit {
    pub fn convert(self, celsius: f64) -> f64 {
        match self {
            TemperatureUnit::Celsius => celsius,
            TemperatureUnit::Fahrenheit => celsius * 9.0 / 5.0 + 32.0,
        }
    }

    pub fn delta(self, delta_c: f64) -> f64 {
        match self {
            TemperatureUnit::Celsius => delta_c,
            TemperatureUnit::Fahrenheit => delta_c * 9.0 / 5.0,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            TemperatureUnit::Celsius => "°C",
            TemperatureUnit::Fahrenheit => "°F",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorOverride {
    pub custom_label: Option<String>,
    pub hidden: bool,
    pub offset: f64,
    pub scale: f64,
}

impl Default for SensorOverride {
    fn default() -> Self {
        Self {
            custom_label: None,
            hidden: false,
            offset: 0.0,
            scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReading {
    pub id: String,
    pub group_id: String,
    pub group_name: String,
    pub label: String,
    pub unit: String,
    pub kind: SensorKind,
    pub current: f64,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
    pub sample_count: u64,
    pub sum: f64,
    pub source: String,
    pub pinned_osd: bool,
    pub alert_active: bool,
    #[serde(skip)]
    pub history: VecDeque<(f64, f64)>,
}

impl SensorReading {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: impl Into<String>,
        group_id: impl Into<String>,
        group_name: impl Into<String>,
        label: impl Into<String>,
        unit: impl Into<String>,
        kind: SensorKind,
        value: f64,
        elapsed_secs: f64,
        source: impl Into<String>,
    ) -> Self {
        let mut history = VecDeque::with_capacity(MAX_HISTORY_POINTS);
        history.push_back((elapsed_secs, value));
        Self {
            id: id.into(),
            group_id: group_id.into(),
            group_name: group_name.into(),
            label: label.into(),
            unit: unit.into(),
            kind,
            current: value,
            min: value,
            max: value,
            avg: value,
            sample_count: 1,
            sum: value,
            source: source.into(),
            pinned_osd: false,
            alert_active: false,
            history,
        }
    }

    pub fn update(&mut self, value: f64, elapsed_secs: f64) {
        self.current = value;
        if value < self.min {
            self.min = value;
        }
        if value > self.max {
            self.max = value;
        }
        self.sample_count += 1;
        self.sum += value;
        self.avg = self.sum / self.sample_count as f64;
        if self.history.len() >= MAX_HISTORY_POINTS {
            self.history.pop_front();
        }
        self.history.push_back((elapsed_secs, value));
    }

    pub fn reset_stats(&mut self) {
        self.min = self.current;
        self.max = self.current;
        self.avg = self.current;
        self.sum = self.current;
        self.sample_count = 1;
    }

    pub fn format_val(&self, v: f64) -> String {
        self.format_val_with_unit(v, TemperatureUnit::Celsius)
    }

    pub fn format_val_with_unit(&self, v: f64, temp_unit: TemperatureUnit) -> String {
        if self.kind == SensorKind::Temperature && (self.unit == "°C" || self.unit == "C") {
            let conv = temp_unit.convert(v);
            return format!("{conv:.1} {}", temp_unit.symbol());
        }
        if self.unit == "RPM" || self.unit == "MHz" || self.unit == "MB" || self.unit == "Count" || self.unit == "P-State" {
            format!("{:.0} {}", v, self.unit)
        } else if self.unit == "Yes/No" {
            if v >= 0.5 { "Yes".to_string() } else { "No".to_string() }
        } else if self.unit.is_empty() {
            format!("{:.2}", v)
        } else {
            format!("{:.1} {}", v, self.unit)
        }
    }

    pub fn display_value(&self, v: f64, temp_unit: TemperatureUnit) -> f64 {
        if self.kind == SensorKind::Temperature && (self.unit == "°C" || self.unit == "C") {
            temp_unit.convert(v)
        } else {
            v
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: u32,
    /// Exact Windows FILETIME creation timestamp (100ns) so actions can NEVER hit a recycled PID!
    pub creation_time: u64,
    pub name: String,
    pub cpu_pct: f64,
    pub memory_mb: f64,
    pub io_read_kbps: f64,
    pub io_write_kbps: f64,
    pub energy_impact: f64,
    pub threads: u32,
    pub priority: String,
    pub exe_path: String,
    pub is_self: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlightFrame {
    pub timestamp: DateTime<Local>,
    pub elapsed_secs: f64,
    pub paused_gap: bool,
    pub cpu_util_pct: f64,
    pub cpu_clock_mhz: f64,
    pub per_core_util: Vec<f64>,
    pub gpu_temp_c: Option<f64>,
    pub gpu_util_pct: Option<f64>,
    pub gpu_power_w: Option<f64>,
    pub gpu_vram_mb: Option<f64>,
    pub mem_load_pct: f64,
    pub disk_read_mbs: f64,
    pub disk_write_mbs: f64,
    pub net_rx_kbps: f64,
    pub net_tx_kbps: f64,
    pub top_processes: Vec<ProcessEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlightTraceFile {
    pub format: String,
    pub hostname: String,
    pub cpu_brand: String,
    pub exported_at: DateTime<Local>,
    pub frames: Vec<FlightFrame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetConnectionEntry {
    pub protocol: String,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: String,
    pub pid: u32,
    pub process_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub location: String,
    pub scope: String, // "HKCU" | "HKLM" | "Folder"
    pub enabled: bool,
    pub can_toggle: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceItem {
    pub name: String,
    pub display_name: String,
    pub status: String,
    pub pid: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAppItem {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub install_date: String,
    pub size_mb: f64,
    pub install_location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserSessionItem {
    pub session_id: u32,
    pub username: String,
    pub domain: String,
    pub station: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskFolderEntry {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GroupTiming {
    pub group: String,
    pub poll_ms: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RtssStatus {
    pub enabled: bool,
    pub rtss_detected: bool,
    pub active: bool,
    pub items_pushed: usize,
    pub slot_index: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineSnapshot {
    pub label: String,
    pub captured_at: DateTime<Local>,
    pub values: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomSensorDef {
    pub id: String,
    pub name: String,
    pub group_name: String,
    pub unit: String,
    pub kind: SensorKind,
    pub expression: String,
    pub enabled: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertCondition {
    GreaterThan,
    LessThan,
}

impl AlertCondition {
    pub fn symbol(self) -> &'static str {
        match self {
            AlertCondition::GreaterThan => ">",
            AlertCondition::LessThan => "<",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertRule {
    pub id: String,
    pub name: String,
    pub sensor_id: String,
    pub condition: AlertCondition,
    pub threshold: f64,
    pub cooldown_secs: u64,
    pub play_sound: bool,
    pub run_command: String,
    pub enabled: bool,
    #[serde(skip)]
    pub last_triggered_epoch: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertEvent {
    pub timestamp: DateTime<Local>,
    pub rule_name: String,
    pub sensor_label: String,
    pub value: f64,
    pub unit: String,
    pub threshold: f64,
    pub condition: AlertCondition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePeer {
    pub id: String,
    pub name: String,
    pub endpoint: String,
    pub enabled: bool,
    #[serde(skip)]
    pub connected: bool,
    #[serde(skip)]
    pub last_error: Option<String>,
    #[serde(skip)]
    pub last_latency_ms: Option<f64>,
    #[serde(skip)]
    pub remote_hostname: Option<String>,
    #[serde(skip)]
    pub sensor_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SharedMemStatus {
    pub enabled: bool,
    pub active: bool,
    pub mapping_name: String,
    pub mirror_hwinfo_name: Option<String>,
    pub bytes_written: usize,
    pub sensor_groups_exported: u32,
    pub readings_exported: u32,
    pub uptime_secs: u64,
    pub unlimited: bool,
    pub last_error: Option<String>,
    pub header_hex_preview: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp: DateTime<Local>,
    pub elapsed_secs: f64,
    pub poll_duration_ms: f64,
    pub poll_count: u64,
    pub readings_order: Vec<String>,
    pub readings: HashMap<String, SensorReading>,
    pub group_timings: Vec<GroupTiming>,
    pub top_processes: Vec<ProcessEntry>,
    pub shared_mem: SharedMemStatus,
    pub rtss: RtssStatus,
    pub alert_events: Vec<AlertEvent>,
    pub logging_active: bool,
    pub logging_path: Option<String>,
    pub logging_rows_written: u64,
}

impl Default for TelemetrySnapshot {
    fn default() -> Self {
        Self {
            timestamp: Local::now(),
            elapsed_secs: 0.0,
            poll_duration_ms: 0.0,
            poll_count: 0,
            readings_order: Vec::new(),
            readings: HashMap::new(),
            group_timings: Vec::new(),
            top_processes: Vec::new(),
            shared_mem: SharedMemStatus {
                enabled: true,
                unlimited: true,
                ..Default::default()
            },
            rtss: RtssStatus::default(),
            alert_events: Vec::new(),
            logging_active: false,
            logging_path: None,
            logging_rows_written: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UiTheme {
    CyberObsidian,
    LightStudio,
    GreenPhosphor,
    AmberPhosphor,
    BluePhosphor,
    Mono,
}

impl UiTheme {
    pub fn label(self) -> &'static str {
        match self {
            UiTheme::CyberObsidian => "shadcn Dark (Zinc)",
            UiTheme::LightStudio => "shadcn Light",
            UiTheme::GreenPhosphor => "shadcn Green",
            UiTheme::AmberPhosphor => "shadcn Amber",
            UiTheme::BluePhosphor => "shadcn Blue",
            UiTheme::Mono => "shadcn Slate",
        }
    }

    #[allow(dead_code)]
    pub fn accent(self) -> [u8; 3] {
        match self {
            UiTheme::CyberObsidian => [56, 189, 248],
            UiTheme::LightStudio => [2, 132, 199],
            UiTheme::GreenPhosphor => [57, 255, 116],
            UiTheme::AmberPhosphor => [255, 179, 44],
            UiTheme::BluePhosphor => [96, 195, 255],
            UiTheme::Mono => [226, 232, 240],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub poll_interval_ms: u64,
    pub shared_memory_enabled: bool,
    pub rtss_osd_enabled: bool,
    pub remote_server_enabled: bool,
    pub remote_server_bind: String,
    pub osd_visible: bool,
    pub osd_opacity: f32,
    pub osd_font_size: f32,
    pub osd_show_minmax: bool,
    pub osd_pins: HashSet<String>,
    pub temp_unit: TemperatureUnit,
    pub show_hidden_sensors: bool,
    pub self_monitoring: bool,
    pub flight_recorder_enabled: bool,
    pub sidebar_collapsed: bool,
    pub close_to_tray: bool,
    pub theme: UiTheme,
    pub sensor_overrides: HashMap<String, SensorOverride>,
    pub custom_sensors: Vec<CustomSensorDef>,
    pub alert_rules: Vec<AlertRule>,
    pub remote_peers: Vec<RemotePeer>,
    pub ip_comments: HashMap<String, String>,
    pub ip_favorites: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut osd_pins = HashSet::new();
        for id in [
            "cpu_total_util",
            "cpu_eff_clock",
            "gpu0_temp",
            "gpu0_util",
            "gpu0_power",
            "gpu0_core_clock",
            "gpu0_vram_used",
            "mem_load",
        ] {
            osd_pins.insert(id.to_string());
        }
        Self {
            poll_interval_ms: 1000,
            shared_memory_enabled: true,
            rtss_osd_enabled: true,
            remote_server_enabled: true,
            remote_server_bind: "127.0.0.1:19850".to_string(),
            osd_visible: false,
            osd_opacity: 0.88,
            osd_font_size: 12.0,
            osd_show_minmax: false,
            osd_pins,
            temp_unit: TemperatureUnit::Celsius,
            show_hidden_sensors: false,
            self_monitoring: true,
            flight_recorder_enabled: true,
            sidebar_collapsed: false,
            close_to_tray: true,
            theme: UiTheme::CyberObsidian,
            sensor_overrides: HashMap::new(),
            custom_sensors: vec![
                CustomSensorDef {
                    id: "custom_thermal_headroom".to_string(),
                    name: "GPU Thermal Headroom (to 85C)".to_string(),
                    group_name: "Custom User Sensors".to_string(),
                    unit: "°C".to_string(),
                    kind: SensorKind::Temperature,
                    expression: "85.0 - gpu0_temp".to_string(),
                    enabled: true,
                    last_error: None,
                },
                CustomSensorDef {
                    id: "custom_peak_compute_load".to_string(),
                    name: "Peak Compute Utilization (CPU vs GPU)".to_string(),
                    group_name: "Custom User Sensors".to_string(),
                    unit: "%".to_string(),
                    kind: SensorKind::Usage,
                    expression: "max(cpu_total_util, gpu0_util)".to_string(),
                    enabled: true,
                    last_error: None,
                },
            ],
            alert_rules: vec![
                AlertRule {
                    id: "alert_gpu_hot".to_string(),
                    name: "GPU High Temperature".to_string(),
                    sensor_id: "gpu0_temp".to_string(),
                    condition: AlertCondition::GreaterThan,
                    threshold: 85.0,
                    cooldown_secs: 30,
                    play_sound: true,
                    run_command: String::new(),
                    enabled: true,
                    last_triggered_epoch: None,
                },
                AlertRule {
                    id: "alert_ram_high".to_string(),
                    name: "System Memory Pressure".to_string(),
                    sensor_id: "mem_load".to_string(),
                    condition: AlertCondition::GreaterThan,
                    threshold: 92.0,
                    cooldown_secs: 60,
                    play_sound: false,
                    run_command: String::new(),
                    enabled: true,
                    last_triggered_epoch: None,
                },
            ],
            remote_peers: Vec::new(),
            ip_comments: HashMap::new(),
            ip_favorites: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        let base = std::env::var("APPDATA")
            .or_else(|_| std::env::var("LOCALAPPDATA"))
            .unwrap_or_else(|_| ".".to_string());
        PathBuf::from(base).join("HWForge").join("config.json")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&text) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| e.to_string())
    }
}
