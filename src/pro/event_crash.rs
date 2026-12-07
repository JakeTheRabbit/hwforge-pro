use chrono::{DateTime, Local};
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, RwLock};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone, Serialize)]
pub struct WinEventEntry {
    pub time: String,
    pub log_name: String,
    pub level: String, // Critical | Error | Warning
    pub provider: String,
    pub event_id: u32,
    pub tag: String, // WHEA Hardware | GPU Driver TDR | Kernel-Power | Storage | App Crash | System
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CrashDumpEntry {
    pub file_name: String,
    pub full_path: String,
    pub timestamp: String,
    pub size_kb: u64,
    pub bugcheck_code: String,
    pub bugcheck_name: String,
    pub params: String,
}

#[derive(Debug, Clone, Default)]
pub struct EventCrashState {
    pub events: Vec<WinEventEntry>,
    pub dumps: Vec<CrashDumpEntry>,
    pub reliability_score: f32, // 0.0 .. 10.0
    pub whea_count: usize,
    pub gpu_tdr_count: usize,
    pub kernel_power_count: usize,
    pub scanning: bool,
    pub last_refreshed: Option<String>,
    pub error: Option<String>,
}

pub struct EventCrashEngine {
    pub state: Arc<RwLock<EventCrashState>>,
}

impl EventCrashEngine {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(EventCrashState {
                reliability_score: 10.0,
                ..Default::default()
            })),
        }
    }

    pub fn refresh_async(&self) {
        {
            let mut st = self.state.write().unwrap();
            if st.scanning {
                return;
            }
            st.scanning = true;
            st.error = None;
        }
        let state = Arc::clone(&self.state);
        std::thread::spawn(move || {
            let dumps = scan_bsod_minidumps();
            let (events, err) = query_windows_critical_events();

            let whea_count = events.iter().filter(|e| e.tag == "WHEA Hardware").count();
            let gpu_tdr_count = events.iter().filter(|e| e.tag == "GPU Driver TDR").count();
            let kp_count = events.iter().filter(|e| e.tag == "Kernel-Power").count();
            let crit_count = events.iter().filter(|e| e.level == "Critical").count();
            let err_count = events.iter().filter(|e| e.level == "Error").count();

            // Reliability stability score (10.0 = rock solid)
            let penalty = (dumps.len() as f32 * 1.8)
                + (whea_count as f32 * 1.4)
                + (kp_count as f32 * 1.2)
                + (gpu_tdr_count as f32 * 0.9)
                + (crit_count as f32 * 0.6)
                + ((err_count.min(25)) as f32 * 0.08);
            let score = (10.0 - penalty).clamp(1.0, 10.0);

            let mut st = state.write().unwrap();
            st.events = events;
            st.dumps = dumps;
            st.reliability_score = score;
            st.whea_count = whea_count;
            st.gpu_tdr_count = gpu_tdr_count;
            st.kernel_power_count = kp_count;
            st.scanning = false;
            st.last_refreshed = Some(Local::now().format("%H:%M:%S").to_string());
            st.error = err;
        });
    }
}

fn query_windows_critical_events() -> (Vec<WinEventEntry>, Option<String>) {
    // Query last 80 Critical/Error events from System & Application logs via PowerShell Get-WinEvent
    let ps = r#"
$ErrorActionPreference = 'SilentlyContinue'
$evs = @()
$evs += Get-WinEvent -FilterHashtable @{LogName='System'; Level=1,2} -MaxEvents 55
$evs += Get-WinEvent -FilterHashtable @{LogName='Application'; Level=1,2} -MaxEvents 35
$evs | Sort-Object TimeCreated -Descending | Select-Object -First 80 | ForEach-Object {
    $msg = ($_.Message -replace "[\r\n\t]+", " ").Trim()
    if ($msg.Length -gt 240) { $msg = $msg.Substring(0, 240) + "..." }
    $lvl = switch ($_.Level) { 1 { 'Critical' } 2 { 'Error' } 3 { 'Warning' } default { 'Info' } }
    "$($_.TimeCreated.ToString('yyyy-MM-dd HH:mm:ss'))`t$($_.LogName)`t$lvl`t$($_.ProviderName)`t$($_.Id)`t$msg"
}
"#;

    let out = match Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        Ok(o) => o,
        Err(e) => return (Vec::new(), Some(format!("Event log query failed: {e}"))),
    };

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut list = Vec::new();
    for line in stdout.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 6 {
            continue;
        }
        let provider = parts[3].trim().to_string();
        let event_id: u32 = parts[4].trim().parse().unwrap_or(0);
        let msg = parts[5].trim().to_string();
        let tag = classify_event_tag(&provider, event_id, &msg);
        list.push(WinEventEntry {
            time: parts[0].trim().to_string(),
            log_name: parts[1].trim().to_string(),
            level: parts[2].trim().to_string(),
            provider,
            event_id,
            tag: tag.to_string(),
            message: msg,
        });
    }
    (list, None)
}

fn classify_event_tag(provider: &str, event_id: u32, msg: &str) -> &'static str {
    let p = provider.to_lowercase();
    let m = msg.to_lowercase();
    if p.contains("whea") {
        "WHEA Hardware"
    } else if p.contains("nvlddmkm") || p.contains("amdkmdag") || p.contains("display") || m.contains("tdr") {
        "GPU Driver TDR"
    } else if p.contains("kernel-power") && event_id == 41 {
        "Kernel-Power"
    } else if p.contains("bugcheck") {
        "BSOD BugCheck"
    } else if p.contains("disk") || p.contains("ntfs") || p.contains("stornvme") || p.contains("storahci") {
        "Storage I/O"
    } else if p.contains("application error") || p.contains("windows error reporting") || event_id == 1000 {
        "App Crash"
    } else if p.contains("net") || p.contains("ndis") || p.contains("wlan") || p.contains("bth") {
        "Network / RF"
    } else {
        "System"
    }
}

/// Scans `C:\Windows\Minidump\*.dmp` and `C:\Windows\MEMORY.DMP` and parses native x64/x86 dump headers!
pub fn scan_bsod_minidumps() -> Vec<CrashDumpEntry> {
    let mut found = Vec::new();
    let minidump_dir = Path::new(r"C:\Windows\Minidump");
    if let Ok(entries) = std::fs::read_dir(minidump_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("dmp"))
                .unwrap_or(false)
            {
                if let Some(parsed) = parse_crash_dump_file(&path) {
                    found.push(parsed);
                }
            }
        }
    }
    let full_dump = Path::new(r"C:\Windows\MEMORY.DMP");
    if full_dump.exists() {
        if let Some(parsed) = parse_crash_dump_file(full_dump) {
            found.push(parsed);
        }
    }
    found.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    found
}

fn parse_crash_dump_file(path: &Path) -> Option<CrashDumpEntry> {
    let meta = std::fs::metadata(path).ok()?;
    let size_kb = meta.len() / 1024;
    let ts = meta
        .modified()
        .ok()
        .map(|st| {
            let dt: DateTime<Local> = st.into();
            dt.format("%Y-%m-%d %H:%M:%S").to_string()
        })
        .unwrap_or_else(|| "Unknown".to_string());

    let mut hdr = [0u8; 256];
    let mut code = 0u32;
    let mut p1 = 0u64;
    let mut p2 = 0u64;
    let mut parsed_hdr = false;

    if let Ok(mut f) = File::open(path) {
        if let Ok(n) = f.read(&mut hdr) {
            // Standard x64 Windows Kernel Dump signature: "PAGEDU64" (8 bytes)
            // BugCheckCode is at offset 0x38 (u32), Params 1..4 at 0x40..0x60 (u64)
            if n >= 0x60 && &hdr[0..8] == b"PAGEDU64" {
                code = u32::from_le_bytes([hdr[0x38], hdr[0x39], hdr[0x3A], hdr[0x3B]]);
                p1 = u64::from_le_bytes(hdr[0x40..0x48].try_into().unwrap());
                p2 = u64::from_le_bytes(hdr[0x48..0x50].try_into().unwrap());
                parsed_hdr = true;
            } else if n >= 0x40 && &hdr[0..4] == b"MDMP" {
                // Minidump format ("MDMP")
                parsed_hdr = true;
            }
        }
    }

    let (code_str, name_str, params) = if parsed_hdr && code != 0 {
        (
            format!("0x{code:08X}"),
            bugcheck_name(code).to_string(),
            format!("P1=0x{p1:X}, P2=0x{p2:X}"),
        )
    } else if parsed_hdr {
        (
            "Minidump (MDMP)".to_string(),
            "Windows Minidump".to_string(),
            "Open in WinDbg for full stack".to_string(),
        )
    } else {
        (
            "Protected".to_string(),
            "Run as Admin to inspect header".to_string(),
            "—".to_string(),
        )
    };

    Some(CrashDumpEntry {
        file_name: path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("dump.dmp")
            .to_string(),
        full_path: path.display().to_string(),
        timestamp: ts,
        size_kb,
        bugcheck_code: code_str,
        bugcheck_name: name_str,
        params,
    })
}

pub fn bugcheck_name(code: u32) -> &'static str {
    match code {
        0x0000000A => "IRQL_NOT_LESS_OR_EQUAL",
        0x0000001A => "MEMORY_MANAGEMENT",
        0x0000001E => "KMODE_EXCEPTION_NOT_HANDLED",
        0x0000003B => "SYSTEM_SERVICE_EXCEPTION",
        0x00000050 => "PAGE_FAULT_IN_NONPAGED_AREA",
        0x0000007E => "SYSTEM_THREAD_EXCEPTION_NOT_HANDLED",
        0x0000009F => "DRIVER_POWER_STATE_FAILURE",
        0x000000D1 => "DRIVER_IRQL_NOT_LESS_OR_EQUAL",
        0x000000EF => "CRITICAL_PROCESS_DIED",
        0x00000101 => "CLOCK_WATCHDOG_TIMEOUT (CPU Overclock/Hang)",
        0x00000116 => "VIDEO_TDR_FAILURE (GPU Driver Timeout)",
        0x00000119 => "VIDEO_SCHEDULER_INTERNAL_ERROR",
        0x00000124 => "WHEA_UNCORRECTABLE_ERROR (CPU/RAM/PCIe Hardware)",
        0x00000133 => "DPC_WATCHDOG_VIOLATION",
        0x00000139 => "KERNEL_SECURITY_CHECK_FAILURE",
        0x00000154 => "UNEXPECTED_STORE_EXCEPTION (NVMe/Disk)",
        _ => "WINDOWS_STOP_CODE",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bugcheck_stop_code_decoder() {
        assert_eq!(bugcheck_name(0x00000116), "VIDEO_TDR_FAILURE (GPU Driver Timeout)");
        assert_eq!(
            bugcheck_name(0x00000124),
            "WHEA_UNCORRECTABLE_ERROR (CPU/RAM/PCIe Hardware)"
        );
        assert_eq!(bugcheck_name(0x00000133), "DPC_WATCHDOG_VIOLATION");
        assert_eq!(bugcheck_name(0xDEADBEEF), "WINDOWS_STOP_CODE");
    }
}
