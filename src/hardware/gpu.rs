use crate::model::GpuInfo;
use libloading::{Library, Symbol};
use std::ffi::{CStr, c_char, c_int, c_uint, c_ulonglong, c_void};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

type NvmlReturn = c_int;
type NvmlDevice = *mut c_void;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct NvmlMemory {
    pub total: c_ulonglong,
    pub free: c_ulonglong,
    pub used: c_ulonglong,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct NvmlUtilization {
    pub gpu: c_uint,
    pub memory: c_uint,
}

#[derive(Debug, Clone, Default)]
pub struct NvmlLiveSample {
    pub gpu_index: usize,
    pub name: String,
    pub temp_c: Option<f64>,
    pub power_w: Option<f64>,
    pub power_limit_w: Option<f64>,
    pub core_clock_mhz: Option<f64>,
    pub mem_clock_mhz: Option<f64>,
    pub sm_clock_mhz: Option<f64>,
    pub fan_speed_pct: Option<f64>,
    pub gpu_util_pct: Option<f64>,
    pub mem_ctrl_util_pct: Option<f64>,
    pub encoder_util_pct: Option<f64>,
    pub decoder_util_pct: Option<f64>,
    pub vram_used_mb: Option<f64>,
    pub vram_total_mb: Option<f64>,
    pub pcie_tx_kbps: Option<f64>,
    pub pcie_rx_kbps: Option<f64>,
    pub pstate: Option<u32>,
    pub throttle_reasons: Option<u64>,
}

pub struct NvmlBackend {
    _lib: Library,
    device_count: u32,
    devices: Vec<(NvmlDevice, String)>,
    fn_shutdown: unsafe extern "C" fn() -> NvmlReturn,
    fn_get_temp: Option<unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> NvmlReturn>,
    fn_get_power: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_power_limit: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_clock: Option<unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> NvmlReturn>,
    fn_get_fan: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_util: Option<unsafe extern "C" fn(NvmlDevice, *mut NvmlUtilization) -> NvmlReturn>,
    fn_get_enc_util: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint, *mut c_uint) -> NvmlReturn>,
    fn_get_dec_util: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint, *mut c_uint) -> NvmlReturn>,
    fn_get_mem: Option<unsafe extern "C" fn(NvmlDevice, *mut NvmlMemory) -> NvmlReturn>,
    fn_get_pcie_tput: Option<unsafe extern "C" fn(NvmlDevice, c_uint, *mut c_uint) -> NvmlReturn>,
    fn_get_pstate: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_throttle: Option<unsafe extern "C" fn(NvmlDevice, *mut c_ulonglong) -> NvmlReturn>,
    fn_get_driver: Option<unsafe extern "C" fn(*mut c_char, c_uint) -> NvmlReturn>,
    fn_get_vbios: Option<unsafe extern "C" fn(NvmlDevice, *mut c_char, c_uint) -> NvmlReturn>,
    fn_get_pcie_gen: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_pcie_max_gen: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_pcie_width: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_pcie_max_width: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint) -> NvmlReturn>,
    fn_get_power_constraints: Option<unsafe extern "C" fn(NvmlDevice, *mut c_uint, *mut c_uint) -> NvmlReturn>,
    fn_get_cuda_cap: Option<unsafe extern "C" fn(NvmlDevice, *mut c_int, *mut c_int) -> NvmlReturn>,
}

// NVML device handles are opaque thread-safe handles once initialized.
unsafe impl Send for NvmlBackend {}
unsafe impl Sync for NvmlBackend {}

impl Drop for NvmlBackend {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.fn_shutdown)();
        }
    }
}

impl NvmlBackend {
    pub fn try_load() -> Option<Self> {
        let candidates = [
            "nvml.dll",
            r"C:\Windows\System32\nvml.dll",
            r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
        ];
        let mut loaded = None;
        for path in candidates {
            if let Ok(lib) = unsafe { Library::new(path) } {
                loaded = Some(lib);
                break;
            }
        }
        let lib = loaded?;

        unsafe {
            let init: Symbol<unsafe extern "C" fn() -> NvmlReturn> = lib
                .get(b"nvmlInit_v2\0")
                .or_else(|_| lib.get(b"nvmlInit\0"))
                .ok()?;
            if init() != 0 {
                return None;
            }

            let fn_shutdown: unsafe extern "C" fn() -> NvmlReturn =
                *lib.get(b"nvmlShutdown\0").ok()?;
            let get_count: Symbol<unsafe extern "C" fn(*mut c_uint) -> NvmlReturn> = lib
                .get(b"nvmlDeviceGetCount_v2\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetCount\0"))
                .ok()?;
            let get_handle: Symbol<unsafe extern "C" fn(c_uint, *mut NvmlDevice) -> NvmlReturn> = lib
                .get(b"nvmlDeviceGetHandleByIndex_v2\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetHandleByIndex\0"))
                .ok()?;
            let get_name: Symbol<unsafe extern "C" fn(NvmlDevice, *mut c_char, c_uint) -> NvmlReturn> =
                lib.get(b"nvmlDeviceGetName\0").ok()?;

            let mut count: c_uint = 0;
            if get_count(&mut count) != 0 || count == 0 {
                let _ = fn_shutdown();
                return None;
            }

            let mut devices = Vec::new();
            for idx in 0..count {
                let mut dev: NvmlDevice = std::ptr::null_mut();
                if get_handle(idx, &mut dev) == 0 && !dev.is_null() {
                    let mut name_buf = [0i8; 128];
                    let name = if get_name(dev, name_buf.as_mut_ptr(), 128) == 0 {
                        CStr::from_ptr(name_buf.as_ptr())
                            .to_string_lossy()
                            .trim()
                            .to_string()
                    } else {
                        format!("NVIDIA GPU #{idx}")
                    };
                    devices.push((dev, name));
                }
            }

            let fn_get_temp = lib.get(b"nvmlDeviceGetTemperature\0").ok().map(|s| *s);
            let fn_get_power = lib.get(b"nvmlDeviceGetPowerUsage\0").ok().map(|s| *s);
            let fn_get_power_limit = lib.get(b"nvmlDeviceGetEnforcedPowerLimit\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetPowerManagementLimit\0"))
                .ok()
                .map(|s| *s);
            let fn_get_clock = lib.get(b"nvmlDeviceGetClockInfo\0").ok().map(|s| *s);
            let fn_get_fan = lib.get(b"nvmlDeviceGetFanSpeed\0").ok().map(|s| *s);
            let fn_get_util = lib.get(b"nvmlDeviceGetUtilizationRates\0").ok().map(|s| *s);
            let fn_get_enc_util = lib.get(b"nvmlDeviceGetEncoderUtilization\0").ok().map(|s| *s);
            let fn_get_dec_util = lib.get(b"nvmlDeviceGetDecoderUtilization\0").ok().map(|s| *s);
            let fn_get_mem = lib.get(b"nvmlDeviceGetMemoryInfo\0").ok().map(|s| *s);
            let fn_get_pcie_tput = lib.get(b"nvmlDeviceGetPcieThroughput\0").ok().map(|s| *s);
            let fn_get_pstate = lib.get(b"nvmlDeviceGetPerformanceState\0").ok().map(|s| *s);
            let fn_get_throttle = lib.get(b"nvmlDeviceGetCurrentClocksEventReasons\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetCurrentClocksThrottleReasons\0"))
                .ok()
                .map(|s| *s);
            let fn_get_driver = lib.get(b"nvmlSystemGetDriverVersion\0").ok().map(|s| *s);
            let fn_get_vbios = lib.get(b"nvmlDeviceGetVbiosVersion\0").ok().map(|s| *s);
            let fn_get_pcie_gen = lib.get(b"nvmlDeviceGetCurrPcieLinkGeneration\0").ok().map(|s| *s);
            let fn_get_pcie_max_gen = lib.get(b"nvmlDeviceGetMaxPcieLinkGeneration\0").ok().map(|s| *s);
            let fn_get_pcie_width = lib.get(b"nvmlDeviceGetCurrPcieLinkWidth\0").ok().map(|s| *s);
            let fn_get_pcie_max_width = lib.get(b"nvmlDeviceGetMaxPcieLinkWidth\0").ok().map(|s| *s);
            let fn_get_power_constraints = lib
                .get(b"nvmlDeviceGetPowerManagementLimitConstraints\0")
                .ok()
                .map(|s| *s);
            let fn_get_cuda_cap = lib.get(b"nvmlDeviceGetCudaComputeCapability\0").ok().map(|s| *s);

            Some(Self {
                _lib: lib,
                device_count: count,
                devices,
                fn_shutdown,
                fn_get_temp,
                fn_get_power,
                fn_get_power_limit,
                fn_get_clock,
                fn_get_fan,
                fn_get_util,
                fn_get_enc_util,
                fn_get_dec_util,
                fn_get_mem,
                fn_get_pcie_tput,
                fn_get_pstate,
                fn_get_throttle,
                fn_get_driver,
                fn_get_vbios,
                fn_get_pcie_gen,
                fn_get_pcie_max_gen,
                fn_get_pcie_width,
                fn_get_pcie_max_width,
                fn_get_power_constraints,
                fn_get_cuda_cap,
            })
        }
    }

    pub fn driver_version(&self) -> Option<String> {
        let f = self.fn_get_driver?;
        let mut buf = [0i8; 80];
        unsafe {
            if f(buf.as_mut_ptr(), 80) == 0 {
                return Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().trim().to_string());
            }
        }
        None
    }

    pub fn enrich_gpu_info(&self, gpu: &mut GpuInfo) {
        let matched = self.devices.iter().find(|(_, name)| {
            gpu.name.to_lowercase().contains(&name.to_lowercase())
                || name.to_lowercase().contains(&gpu.name.to_lowercase())
        }).or_else(|| {
            if gpu.vendor_id == 0x10DE {
                self.devices.first()
            } else {
                None
            }
        });

        let Some((dev, _)) = matched else {
            return;
        };
        gpu.nvml_available = true;
        if let Some(drv) = self.driver_version() {
            gpu.driver_version = drv;
        }
        unsafe {
            if let Some(f) = self.fn_get_vbios {
                let mut buf = [0i8; 64];
                if f(*dev, buf.as_mut_ptr(), 64) == 0 {
                    gpu.vbios_version = CStr::from_ptr(buf.as_ptr()).to_string_lossy().trim().to_string();
                }
            }
            if let Some(f) = self.fn_get_pcie_gen {
                let mut v = 0;
                if f(*dev, &mut v) == 0 { gpu.pcie_gen_current = Some(v); }
            }
            if let Some(f) = self.fn_get_pcie_max_gen {
                let mut v = 0;
                if f(*dev, &mut v) == 0 { gpu.pcie_gen_max = Some(v); }
            }
            if let Some(f) = self.fn_get_pcie_width {
                let mut v = 0;
                if f(*dev, &mut v) == 0 { gpu.pcie_width_current = Some(v); }
            }
            if let Some(f) = self.fn_get_pcie_max_width {
                let mut v = 0;
                if f(*dev, &mut v) == 0 { gpu.pcie_width_max = Some(v); }
            }
            if let Some(f) = self.fn_get_power_limit {
                let mut mw = 0;
                if f(*dev, &mut mw) == 0 { gpu.power_limit_default_w = Some(mw as f64 / 1000.0); }
            }
            if let Some(f) = self.fn_get_power_constraints {
                let (mut min_mw, mut max_mw) = (0, 0);
                if f(*dev, &mut min_mw, &mut max_mw) == 0 {
                    gpu.power_limit_max_w = Some(max_mw as f64 / 1000.0);
                }
            }
            if let Some(f) = self.fn_get_cuda_cap {
                let (mut maj, mut min) = (0, 0);
                if f(*dev, &mut maj, &mut min) == 0 {
                    gpu.cuda_compute = Some(format!("SM {maj}.{min}"));
                }
            }
        }
    }

    pub fn poll_all(&self) -> Vec<NvmlLiveSample> {
        let mut out = Vec::with_capacity(self.device_count as usize);
        for (idx, (dev, name)) in self.devices.iter().enumerate() {
            let mut s = NvmlLiveSample {
                gpu_index: idx,
                name: name.clone(),
                ..Default::default()
            };
            unsafe {
                if let Some(f) = self.fn_get_temp {
                    let mut v = 0;
                    if f(*dev, 0, &mut v) == 0 { s.temp_c = Some(v as f64); }
                }
                if let Some(f) = self.fn_get_power {
                    let mut mw = 0;
                    if f(*dev, &mut mw) == 0 { s.power_w = Some(mw as f64 / 1000.0); }
                }
                if let Some(f) = self.fn_get_power_limit {
                    let mut mw = 0;
                    if f(*dev, &mut mw) == 0 { s.power_limit_w = Some(mw as f64 / 1000.0); }
                }
                if let Some(f) = self.fn_get_clock {
                    let mut mhz = 0;
                    if f(*dev, 0, &mut mhz) == 0 { s.core_clock_mhz = Some(mhz as f64); } // GRAPHICS = 0
                    if f(*dev, 1, &mut mhz) == 0 { s.sm_clock_mhz = Some(mhz as f64); } // SM = 1
                    if f(*dev, 2, &mut mhz) == 0 { s.mem_clock_mhz = Some(mhz as f64); } // MEM = 2
                }
                if let Some(f) = self.fn_get_fan {
                    let mut pct = 0;
                    if f(*dev, &mut pct) == 0 { s.fan_speed_pct = Some(pct as f64); }
                }
                if let Some(f) = self.fn_get_util {
                    let mut u = NvmlUtilization::default();
                    if f(*dev, &mut u) == 0 {
                        s.gpu_util_pct = Some(u.gpu as f64);
                        s.mem_ctrl_util_pct = Some(u.memory as f64);
                    }
                }
                if let Some(f) = self.fn_get_enc_util {
                    let (mut u, mut period) = (0, 0);
                    if f(*dev, &mut u, &mut period) == 0 { s.encoder_util_pct = Some(u as f64); }
                }
                if let Some(f) = self.fn_get_dec_util {
                    let (mut u, mut period) = (0, 0);
                    if f(*dev, &mut u, &mut period) == 0 { s.decoder_util_pct = Some(u as f64); }
                }
                if let Some(f) = self.fn_get_mem {
                    let mut m = NvmlMemory::default();
                    if f(*dev, &mut m) == 0 {
                        s.vram_used_mb = Some(m.used as f64 / (1024.0 * 1024.0));
                        s.vram_total_mb = Some(m.total as f64 / (1024.0 * 1024.0));
                    }
                }
                if let Some(f) = self.fn_get_pcie_tput {
                    let mut v = 0;
                    if f(*dev, 0, &mut v) == 0 { s.pcie_tx_kbps = Some(v as f64); } // TX = 0
                    if f(*dev, 1, &mut v) == 0 { s.pcie_rx_kbps = Some(v as f64); } // RX = 1
                }
                if let Some(f) = self.fn_get_pstate {
                    let mut ps = 0;
                    if f(*dev, &mut ps) == 0 && ps <= 15 { s.pstate = Some(ps); }
                }
                if let Some(f) = self.fn_get_throttle {
                    let mut reasons = 0u64;
                    if f(*dev, &mut reasons) == 0 { s.throttle_reasons = Some(reasons); }
                }
            }
            out.push(s);
        }
        out
    }
}

pub fn enumerate_gpus(nvml: Option<&NvmlBackend>) -> Vec<GpuInfo> {
    let mut gpus = Vec::new();
    let mut seen_keys = std::collections::HashSet::<(u32, u32, usize, String)>::new();
    unsafe {
        if let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut idx = 0u32;
            while let Ok(adapter) = factory.EnumAdapters1(idx) {
                if let Ok(desc) = adapter.GetDesc1() {
                    // Skip software Basic Render Driver (flags bit 1 = DXGI_ADAPTER_FLAG_SOFTWARE)
                    if (desc.Flags & 2) == 0 {
                        let name_len = desc
                            .Description
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(desc.Description.len());
                        let name = String::from_utf16_lossy(&desc.Description[..name_len])
                            .trim()
                            .to_string();
                        if !seen_keys.insert((desc.VendorId, desc.DeviceId, desc.DedicatedVideoMemory, name.clone())) {
                            idx += 1;
                            continue;
                        }
                        let vendor = match desc.VendorId {
                            0x10DE => "NVIDIA",
                            0x1002 => "AMD",
                            0x8086 => "Intel",
                            0x1414 => "Microsoft",
                            _ => "Virtual / Other",
                        }
                        .to_string();

                        let mut info = GpuInfo {
                            index: gpus.len(),
                            name,
                            vendor,
                            vendor_id: desc.VendorId,
                            device_id: desc.DeviceId,
                            dedicated_vram_mb: (desc.DedicatedVideoMemory as u64) / (1024 * 1024),
                            shared_memory_mb: (desc.SharedSystemMemory as u64) / (1024 * 1024),
                            driver_version: String::new(),
                            vbios_version: String::new(),
                            ..Default::default()
                        };
                        if let Some(nv) = nvml {
                            nv.enrich_gpu_info(&mut info);
                        }
                        gpus.push(info);
                    }
                }
                idx += 1;
            }
        }
    }
    gpus
}
