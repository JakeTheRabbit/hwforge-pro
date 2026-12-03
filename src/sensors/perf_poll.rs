use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterValue, PdhOpenQueryW,
    PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::SystemInformation::{
    GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows::core::PCWSTR;

#[derive(Debug, Clone)]
pub struct NicTrafficSample {
    pub alias: String,
    pub rx_kbps: f64,
    pub tx_kbps: f64,
    pub total_rx_mb: f64,
    pub total_tx_mb: f64,
}

#[derive(Debug, Clone, Default)]
pub struct SystemPerfSample {
    pub mem_load_pct: f64,
    pub mem_used_mb: f64,
    pub mem_avail_mb: f64,
    pub mem_total_mb: f64,
    pub commit_used_mb: f64,
    pub commit_limit_mb: f64,
    pub commit_load_pct: f64,
    pub disk_read_mbs: f64,
    pub disk_write_mbs: f64,
    pub disk_active_pct: f64,
    pub process_count: f64,
    pub thread_count: f64,
    pub handle_count: f64,
    pub uptime_hours: f64,
    pub battery_pct: Option<f64>,
    pub nic_traffic: Vec<NicTrafficSample>,
}

pub struct PerfPoller {
    pdh_query: isize,
    pdh_disk_read: isize,
    pdh_disk_write: isize,
    pdh_disk_time: isize,
    pdh_primed: bool,
    prev_nic_bytes: HashMap<u64, (u64, u64)>,
    prev_nic_time: Instant,
}

unsafe impl Send for PerfPoller {}

impl PerfPoller {
    pub fn new() -> Self {
        let mut pdh_query: isize = 0;
        let mut pdh_disk_read: isize = 0;
        let mut pdh_disk_write: isize = 0;
        let mut pdh_disk_time: isize = 0;
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut pdh_query) == 0 {
                let c1: Vec<u16> = "\\PhysicalDisk(_Total)\\Disk Read Bytes/sec\0"
                    .encode_utf16()
                    .collect();
                let c2: Vec<u16> = "\\PhysicalDisk(_Total)\\Disk Write Bytes/sec\0"
                    .encode_utf16()
                    .collect();
                let c3: Vec<u16> = "\\PhysicalDisk(_Total)\\% Disk Time\0"
                    .encode_utf16()
                    .collect();
                let _ = PdhAddEnglishCounterW(pdh_query, PCWSTR(c1.as_ptr()), 0, &mut pdh_disk_read);
                let _ = PdhAddEnglishCounterW(pdh_query, PCWSTR(c2.as_ptr()), 0, &mut pdh_disk_write);
                let _ = PdhAddEnglishCounterW(pdh_query, PCWSTR(c3.as_ptr()), 0, &mut pdh_disk_time);
                let _ = PdhCollectQueryData(pdh_query);
            }
        }
        let mut poller = Self {
            pdh_query,
            pdh_disk_read,
            pdh_disk_write,
            pdh_disk_time,
            pdh_primed: false,
            prev_nic_bytes: HashMap::new(),
            prev_nic_time: Instant::now(),
        };
        let _ = poller.poll_nic_traffic();
        poller
    }

    pub fn poll(&mut self) -> SystemPerfSample {
        let mut s = SystemPerfSample::default();

        // 1. Memory via GlobalMemoryStatusEx
        unsafe {
            let mut ms = MEMORYSTATUSEX {
                dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
                ..Default::default()
            };
            if GlobalMemoryStatusEx(&mut ms).is_ok() {
                let mb = 1024.0 * 1024.0;
                s.mem_total_mb = ms.ullTotalPhys as f64 / mb;
                s.mem_avail_mb = ms.ullAvailPhys as f64 / mb;
                s.mem_used_mb = (ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys)) as f64 / mb;
                s.mem_load_pct = if ms.ullTotalPhys > 0 {
                    (s.mem_used_mb / s.mem_total_mb * 100.0).clamp(0.0, 100.0)
                } else {
                    ms.dwMemoryLoad as f64
                };
            }
        }

        // 2. Process / Thread / Handle / Commit via GetPerformanceInfo
        unsafe {
            let mut pi = PERFORMANCE_INFORMATION {
                cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32,
                ..Default::default()
            };
            if GetPerformanceInfo(&mut pi, pi.cb).is_ok() {
                let page_mb = pi.PageSize as f64 / (1024.0 * 1024.0);
                s.commit_used_mb = pi.CommitTotal as f64 * page_mb;
                s.commit_limit_mb = pi.CommitLimit as f64 * page_mb;
                s.commit_load_pct = if pi.CommitLimit > 0 {
                    (pi.CommitTotal as f64 / pi.CommitLimit as f64 * 100.0).clamp(0.0, 100.0)
                } else {
                    0.0
                };
                s.process_count = pi.ProcessCount as f64;
                s.thread_count = pi.ThreadCount as f64;
                s.handle_count = pi.HandleCount as f64;
            }
        }

        // 3. PDH PhysicalDisk throughput & busy %
        if self.pdh_query != 0 {
            unsafe {
                if PdhCollectQueryData(self.pdh_query) == 0 {
                    if self.pdh_primed {
                        if let Some(v) = read_pdh_double(self.pdh_disk_read) {
                            s.disk_read_mbs = (v / (1024.0 * 1024.0)).max(0.0);
                        }
                        if let Some(v) = read_pdh_double(self.pdh_disk_write) {
                            s.disk_write_mbs = (v / (1024.0 * 1024.0)).max(0.0);
                        }
                        if let Some(v) = read_pdh_double(self.pdh_disk_time) {
                            s.disk_active_pct = v.clamp(0.0, 100.0);
                        }
                    }
                    self.pdh_primed = true;
                }
            }
        }

        // 4. Uptime & Battery
        unsafe {
            s.uptime_hours = GetTickCount64() as f64 / 3_600_000.0;
            let mut sps = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut sps).is_ok() {
                let has_batt = (sps.BatteryFlag & 128) == 0 && sps.BatteryFlag != 255;
                if has_batt && sps.BatteryLifePercent <= 100 {
                    s.battery_pct = Some(sps.BatteryLifePercent as f64);
                }
            }
        }

        // 5. Network Interface Traffic via GetIfTable2
        s.nic_traffic = self.poll_nic_traffic();

        s
    }

    fn poll_nic_traffic(&mut self) -> Vec<NicTrafficSample> {
        let now = Instant::now();
        let dt = (now - self.prev_nic_time).as_secs_f64().max(0.05);
        self.prev_nic_time = now;

        let mut samples = Vec::new();
        unsafe {
            let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table_ptr).is_err() || table_ptr.is_null() {
                return samples;
            }
            let num = (*table_ptr).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), num);

            for row in rows {
                // Only active physical/useful adapters (Ethernet=6, WiFi=71), skip loopback/filters
                if row.OperStatus != IfOperStatusUp {
                    continue;
                }
                if row.Type != 6 && row.Type != 71 {
                    continue;
                }
                if row.TransmitLinkSpeed == 0 && row.InOctets == 0 && row.OutOctets == 0 {
                    continue;
                }
                let alias_end = row.Alias.iter().position(|&c| c == 0).unwrap_or(row.Alias.len());
                let alias = String::from_utf16_lossy(&row.Alias[..alias_end]).trim().to_string();
                if alias.contains("Loopback") || alias.contains("Filter") || alias.contains("QoS") || alias.contains("WFP") {
                    continue;
                }

                let luid = row.InterfaceLuid.Value;
                let in_b = row.InOctets;
                let out_b = row.OutOctets;

                let (rx_kbps, tx_kbps) = if let Some(&(prev_in, prev_out)) = self.prev_nic_bytes.get(&luid) {
                    let din = in_b.saturating_sub(prev_in) as f64;
                    let dout = out_b.saturating_sub(prev_out) as f64;
                    (din / dt / 1024.0, dout / dt / 1024.0)
                } else {
                    (0.0, 0.0)
                };
                self.prev_nic_bytes.insert(luid, (in_b, out_b));

                samples.push(NicTrafficSample {
                    alias,
                    rx_kbps,
                    tx_kbps,
                    total_rx_mb: in_b as f64 / (1024.0 * 1024.0),
                    total_tx_mb: out_b as f64 / (1024.0 * 1024.0),
                });
            }
            FreeMibTable(table_ptr as *const _);
        }
        // Deduplicate by alias (keep highest total traffic)
        samples.sort_by(|a, b| (b.total_rx_mb + b.total_tx_mb).partial_cmp(&(a.total_rx_mb + a.total_tx_mb)).unwrap_or(std::cmp::Ordering::Equal));
        let mut seen = std::collections::HashSet::new();
        samples.retain(|s| seen.insert(s.alias.clone()));
        samples.truncate(4);
        samples
    }
}

unsafe fn read_pdh_double(counter: isize) -> Option<f64> {
    if counter == 0 {
        return None;
    }
    let mut val = PDH_FMT_COUNTERVALUE::default();
    if unsafe { PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, None, &mut val) } == 0 {
        let v = unsafe { val.Anonymous.doubleValue };
        if v.is_finite() {
            return Some(v);
        }
    }
    None
}
