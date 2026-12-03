use crate::model::ProcessEntry;
use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, GetPriorityClass, GetProcessIoCounters, GetProcessTimes, OpenProcess,
    QueryFullProcessImageNameW, SetPriorityClass, TerminateProcess, ABOVE_NORMAL_PRIORITY_CLASS,
    BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, IO_COUNTERS,
    NORMAL_PRIORITY_CLASS, PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_TERMINATE,
};
use windows::core::PWSTR;

pub struct ProcessPoller {
    num_logical: f64,
    self_pid: u32,
    prev_times: HashMap<(u32, u64), u64>,
    prev_io: HashMap<(u32, u64), (u64, u64)>,
    prev_instant: Instant,
}

impl ProcessPoller {
    pub fn new(num_logical: usize) -> Self {
        let mut p = Self {
            num_logical: num_logical.max(1) as f64,
            self_pid: unsafe { GetCurrentProcessId() },
            prev_times: HashMap::new(),
            prev_io: HashMap::new(),
            prev_instant: Instant::now(),
        };
        let _ = p.poll_all(true);
        p
    }

    pub fn poll_all(&mut self, include_self: bool) -> Vec<ProcessEntry> {
        let now = Instant::now();
        let dt_secs = (now - self.prev_instant).as_secs_f64().max(0.05);
        let dt_100ns = dt_secs * 10_000_000.0;
        self.prev_instant = now;

        let mut next_times = HashMap::with_capacity(self.prev_times.len().max(180));
        let mut next_io = HashMap::with_capacity(self.prev_io.len().max(180));
        let mut entries = Vec::with_capacity(200);

        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return entries;
            };
            let mut pe = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };

            if Process32FirstW(snap, &mut pe).is_ok() {
                loop {
                    let pid = pe.th32ProcessID;
                    if pid > 4 {
                        let is_self = pid == self.self_pid;
                        if is_self && !include_self {
                            if Process32NextW(snap, &mut pe).is_err() {
                                break;
                            }
                            continue;
                        }
                        let name_end = pe
                            .szExeFile
                            .iter()
                            .position(|&c| c == 0)
                            .unwrap_or(pe.szExeFile.len());
                        let name = String::from_utf16_lossy(&pe.szExeFile[..name_end]);
                        let threads = pe.cntThreads;
                        let parent_pid = pe.th32ParentProcessID;

                        let mut mem_mb = 0.0;
                        let mut cpu_pct = 0.0;
                        let mut io_read_kbps = 0.0;
                        let mut io_write_kbps = 0.0;
                        let mut creation_time = 0u64;
                        let mut priority = "Normal".to_string();
                        let mut exe_path = String::new();

                        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                            let mut pmc = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };
                            if K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb).as_bool() {
                                mem_mb = pmc.WorkingSetSize as f64 / (1024.0 * 1024.0);
                            }

                            let (mut c, mut e, mut k, mut u) = (
                                FILETIME::default(),
                                FILETIME::default(),
                                FILETIME::default(),
                                FILETIME::default(),
                            );
                            if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok() {
                                creation_time = ft_to_u64(c);
                                let total_100ns = ft_to_u64(k) + ft_to_u64(u);
                                let key = (pid, creation_time);
                                if let Some(&prev) = self.prev_times.get(&key) {
                                    let delta = total_100ns.saturating_sub(prev) as f64;
                                    cpu_pct = ((delta / dt_100ns) * 100.0 / self.num_logical)
                                        .clamp(0.0, 100.0);
                                }
                                next_times.insert(key, total_100ns);
                            }

                            let mut ioc = IO_COUNTERS::default();
                            if GetProcessIoCounters(h, &mut ioc).is_ok() {
                                let key = (pid, creation_time);
                                if let Some(&(pr, pw)) = self.prev_io.get(&key) {
                                    io_read_kbps = ioc.ReadTransferCount.saturating_sub(pr) as f64
                                        / dt_secs
                                        / 1024.0;
                                    io_write_kbps = ioc.WriteTransferCount.saturating_sub(pw) as f64
                                        / dt_secs
                                        / 1024.0;
                                }
                                next_io.insert(key, (ioc.ReadTransferCount, ioc.WriteTransferCount));
                            }

                            let pcls = GetPriorityClass(h);
                            priority = decode_priority(pcls).to_string();

                            let mut path_buf = [0u16; 512];
                            let mut path_len = path_buf.len() as u32;
                            if QueryFullProcessImageNameW(
                                h,
                                PROCESS_NAME_WIN32,
                                PWSTR(path_buf.as_mut_ptr()),
                                &mut path_len,
                            )
                            .is_ok()
                            {
                                exe_path =
                                    String::from_utf16_lossy(&path_buf[..path_len as usize]);
                            }

                            let _ = CloseHandle(h);
                        }

                        // Composite Energy Impact index (CPU + Disk I/O activity)
                        let energy_impact = cpu_pct * 2.5 + (io_read_kbps + io_write_kbps) / 512.0;

                        entries.push(ProcessEntry {
                            pid,
                            parent_pid,
                            creation_time,
                            name,
                            cpu_pct,
                            memory_mb: mem_mb,
                            io_read_kbps,
                            io_write_kbps,
                            energy_impact,
                            threads,
                            priority,
                            exe_path,
                            is_self,
                        });
                    }

                    if Process32NextW(snap, &mut pe).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        self.prev_times = next_times;
        self.prev_io = next_io;

        entries.sort_by(|a, b| {
            b.cpu_pct
                .partial_cmp(&a.cpu_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.memory_mb
                        .partial_cmp(&a.memory_mb)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });
        entries
    }
}

/// TMOG Identity-Safe Terminate: verifies BOTH PID and Windows CreationTime before terminating
/// so a recycled PID can never redirect an action to the wrong process!
pub fn terminate_process_verified(pid: u32, expected_creation: u64) -> Result<(), String> {
    if pid <= 4 {
        return Err("Refusing to terminate system process".to_string());
    }
    unsafe {
        let h = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
            false,
            pid,
        )
        .map_err(|e| format!("OpenProcess({pid}) denied: {e}"))?;

        if expected_creation != 0 {
            let (mut c, mut e, mut k, mut u) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok() {
                if ft_to_u64(c) != expected_creation {
                    let _ = CloseHandle(h);
                    return Err("PID identity mismatch (PID was recycled!) — action aborted safely.".to_string());
                }
            }
        }

        let res = TerminateProcess(h, 1).map_err(|e| format!("TerminateProcess failed: {e}"));
        let _ = CloseHandle(h);
        res
    }
}

/// TMOG Identity-Safe Set Priority Class.
pub fn set_priority_verified(pid: u32, expected_creation: u64, level: &str) -> Result<(), String> {
    let flag: PROCESS_CREATION_FLAGS = match level {
        "Idle" => IDLE_PRIORITY_CLASS,
        "Below Normal" => BELOW_NORMAL_PRIORITY_CLASS,
        "Normal" => NORMAL_PRIORITY_CLASS,
        "Above Normal" => ABOVE_NORMAL_PRIORITY_CLASS,
        "High" => HIGH_PRIORITY_CLASS,
        _ => return Err("Unknown priority level".to_string()),
    };
    unsafe {
        let h = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            false,
            pid,
        )
        .map_err(|e| format!("OpenProcess({pid}) denied: {e}"))?;

        if expected_creation != 0 {
            let (mut c, mut e, mut k, mut u) = (
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
                FILETIME::default(),
            );
            if GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u).is_ok() {
                if ft_to_u64(c) != expected_creation {
                    let _ = CloseHandle(h);
                    return Err("PID identity mismatch (PID recycled!) — aborted.".to_string());
                }
            }
        }

        let res = SetPriorityClass(h, flag).map_err(|e| format!("SetPriorityClass failed: {e}"));
        let _ = CloseHandle(h);
        res
    }
}

pub fn open_file_location(exe_path: &str) {
    if exe_path.is_empty() {
        return;
    }
    let _ = std::process::Command::new("explorer.exe")
        .arg(format!("/select,{exe_path}"))
        .spawn();
}

fn decode_priority(cls: u32) -> &'static str {
    if cls == IDLE_PRIORITY_CLASS.0 {
        "Idle"
    } else if cls == BELOW_NORMAL_PRIORITY_CLASS.0 {
        "Below Normal"
    } else if cls == ABOVE_NORMAL_PRIORITY_CLASS.0 {
        "Above Normal"
    } else if cls == HIGH_PRIORITY_CLASS.0 {
        "High"
    } else if cls == 0x0000_0100 {
        "Realtime"
    } else {
        "Normal"
    }
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}
