use libloading::Library;
use std::ffi::c_void;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW,
    PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
};
use windows::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
use windows::core::PCWSTR;

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
struct SystemProcessorPerformanceInformation {
    idle_time: i64,
    kernel_time: i64,
    user_time: i64,
    dpc_time: i64,
    interrupt_time: i64,
    interrupt_count: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
struct ProcessorPowerInformation {
    number: u32,
    max_mhz: u32,
    current_mhz: u32,
    mhz_limit: u32,
    max_idle_state: u32,
    current_idle_state: u32,
}

type NtQuerySysInfoFn =
    unsafe extern "system" fn(u32, *mut c_void, u32, *mut u32) -> i32;

pub struct CpuPollSample {
    pub total_util_pct: f64,
    pub per_core_util_pct: Vec<f64>,
    pub per_core_clock_mhz: Vec<f64>,
    pub effective_clock_mhz: f64,
    pub acpi_temp_c: Option<f64>,
}

pub struct CpuPoller {
    num_logical: usize,
    base_mhz: f64,
    _ntdll: Option<Library>,
    nt_query: Option<NtQuerySysInfoFn>,
    prev_perf: Vec<SystemProcessorPerformanceInformation>,
    pdh_query: isize,
    pdh_perf_counter: isize,
    pdh_thermal_counter: isize,
    pdh_primed: bool,
}

unsafe impl Send for CpuPoller {}

impl CpuPoller {
    pub fn new(num_logical: usize, base_mhz: u32) -> Self {
        let ntdll = unsafe { Library::new("ntdll.dll").ok() };
        let nt_query = ntdll.as_ref().and_then(|lib| unsafe {
            lib.get::<NtQuerySysInfoFn>(b"NtQuerySystemInformation\0")
                .ok()
                .map(|s| *s)
        });

        let mut pdh_query: isize = 0;
        let mut pdh_perf_counter: isize = 0;
        let mut pdh_thermal_counter: isize = 0;
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut pdh_query) == 0 {
                let perf_path: Vec<u16> = "\\Processor Information(_Total)\\% Processor Performance\0"
                    .encode_utf16()
                    .collect();
                let _ = PdhAddEnglishCounterW(
                    pdh_query,
                    PCWSTR(perf_path.as_ptr()),
                    0,
                    &mut pdh_perf_counter,
                );
                let therm_path: Vec<u16> = "\\Thermal Zone Information(*)\\Temperature\0"
                    .encode_utf16()
                    .collect();
                let _ = PdhAddEnglishCounterW(
                    pdh_query,
                    PCWSTR(therm_path.as_ptr()),
                    0,
                    &mut pdh_thermal_counter,
                );
                let _ = PdhCollectQueryData(pdh_query);
            }
        }

        let mut poller = Self {
            num_logical: num_logical.max(1),
            base_mhz: (base_mhz.max(1000)) as f64,
            _ntdll: ntdll,
            nt_query,
            prev_perf: Vec::new(),
            pdh_query,
            pdh_perf_counter,
            pdh_thermal_counter,
            pdh_primed: false,
        };
        // Prime initial snapshot
        poller.prev_perf = poller.query_raw_perf();
        poller
    }

    fn query_raw_perf(&self) -> Vec<SystemProcessorPerformanceInformation> {
        let Some(f) = self.nt_query else {
            return Vec::new();
        };
        let mut buf = vec![SystemProcessorPerformanceInformation::default(); self.num_logical];
        let mut ret_len: u32 = 0;
        let status = unsafe {
            f(
                8, // SystemProcessorPerformanceInformation
                buf.as_mut_ptr() as *mut c_void,
                (buf.len() * std::mem::size_of::<SystemProcessorPerformanceInformation>()) as u32,
                &mut ret_len,
            )
        };
        if status == 0 {
            let count = (ret_len as usize)
                / std::mem::size_of::<SystemProcessorPerformanceInformation>();
            buf.truncate(count);
            buf
        } else {
            Vec::new()
        }
    }

    pub fn poll(&mut self) -> CpuPollSample {
        let curr = self.query_raw_perf();
        let mut per_core_util = vec![0.0; self.num_logical];
        let mut total_util = 0.0;

        if !curr.is_empty() && curr.len() == self.prev_perf.len() {
            let mut sum_total: i64 = 0;
            let mut sum_busy: i64 = 0;
            for i in 0..curr.len() {
                let d_idle = (curr[i].idle_time - self.prev_perf[i].idle_time).max(0);
                // Note: On Windows, kernel_time INCLUDES idle_time!
                let d_kernel = (curr[i].kernel_time - self.prev_perf[i].kernel_time).max(0);
                let d_user = (curr[i].user_time - self.prev_perf[i].user_time).max(0);
                let total = d_kernel + d_user;
                let busy = (total - d_idle).max(0);
                let pct = if total > 0 {
                    (busy as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                if i < per_core_util.len() {
                    per_core_util[i] = pct;
                }
                sum_total += total;
                sum_busy += busy;
            }
            if sum_total > 0 {
                total_util = (sum_busy as f64 / sum_total as f64 * 100.0).clamp(0.0, 100.0);
            }
        }
        if !curr.is_empty() {
            self.prev_perf = curr;
        }

        // Query per-core power clock via CallNtPowerInformation
        let mut ppi = vec![ProcessorPowerInformation::default(); self.num_logical];
        let ok_ppi = unsafe {
            CallNtPowerInformation(
                ProcessorInformation,
                None,
                0,
                Some(ppi.as_mut_ptr() as *mut c_void),
                (ppi.len() * std::mem::size_of::<ProcessorPowerInformation>()) as u32,
            )
            .is_ok()
        };

        // PDH Turbo / Effective Performance % + ACPI Thermal Zone
        let mut perf_pct: Option<f64> = None;
        let mut acpi_temp_c: Option<f64> = None;
        if self.pdh_query != 0 {
            unsafe {
                if PdhCollectQueryData(self.pdh_query) == 0 {
                    if self.pdh_primed && self.pdh_perf_counter != 0 {
                        let mut val = PDH_FMT_COUNTERVALUE::default();
                        if PdhGetFormattedCounterValue(
                            self.pdh_perf_counter,
                            PDH_FMT_DOUBLE,
                            None,
                            &mut val,
                        ) == 0
                        {
                            let v = val.Anonymous.doubleValue;
                            if v > 5.0 && v < 400.0 {
                                perf_pct = Some(v);
                            }
                        }
                    }
                    if self.pdh_thermal_counter != 0 {
                        let mut val = PDH_FMT_COUNTERVALUE::default();
                        if PdhGetFormattedCounterValue(
                            self.pdh_thermal_counter,
                            PDH_FMT_DOUBLE,
                            None,
                            &mut val,
                        ) == 0
                        {
                            let kelvin = val.Anonymous.doubleValue;
                            if kelvin > 250.0 && kelvin < 400.0 {
                                acpi_temp_c = Some(kelvin - 273.15);
                            }
                        }
                    }
                    self.pdh_primed = true;
                }
            }
        }

        let turbo_scale = perf_pct.map(|p| p / 100.0).unwrap_or(1.0);
        let effective_clock_mhz = (self.base_mhz * turbo_scale).max(400.0);

        let per_core_clock_mhz: Vec<f64> = if ok_ppi {
            ppi.iter()
                .enumerate()
                .map(|(idx, p)| {
                    let nominal = if p.current_mhz > 0 {
                        p.current_mhz as f64
                    } else {
                        self.base_mhz
                    };
                    // Weight with actual boost factor & core activity so clocks reflect real turbo behavior
                    if let Some(pct) = perf_pct {
                        let boost = self.base_mhz * (pct / 100.0);
                        let util = per_core_util.get(idx).copied().unwrap_or(0.0) / 100.0;
                        let floor = nominal.min(boost);
                        floor + (boost - floor) * (0.35 + 0.65 * util)
                    } else {
                        nominal
                    }
                })
                .collect()
        } else {
            vec![effective_clock_mhz; self.num_logical]
        };

        CpuPollSample {
            total_util_pct: total_util,
            per_core_util_pct: per_core_util,
            per_core_clock_mhz,
            effective_clock_mhz,
            acpi_temp_c,
        }
    }
}
