use crate::model::{
    DiskFolderEntry, InstalledAppItem, NetConnectionEntry, ServiceItem, StartupItem,
    UserSessionItem,
};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::net::Ipv4Addr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCPTABLE_OWNER_PID, MIB_UDPTABLE_OWNER_PID,
    TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows::Win32::Networking::WinSock::AF_INET;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegOpenKeyExW,
    RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ,
    KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::RemoteDesktop::{
    WTSEnumerateSessionsW, WTSFreeMemory, WTSQuerySessionInformationW, WTSDomainName, WTSUserName,
    WTS_CURRENT_SERVER_HANDLE, WTS_SESSION_INFOW,
};
use windows::Win32::System::Services::{
    CloseServiceHandle, ControlService, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
    StartServiceW, ENUM_SERVICE_STATUS_PROCESSW, SC_ENUM_PROCESS_INFO, SC_MANAGER_ENUMERATE_SERVICE,
    SERVICE_CONTROL_STOP, SERVICE_START, SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STOP,
    SERVICE_WIN32,
};
use windows::core::{PCWSTR, PWSTR};

const DISABLED_RUN_KEY: &str = "Software\\HWForge\\DisabledStartup";
const HKCU_RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// 1. Live TCP & UDP Network Connections with owning Process attribution (IP Helper API).
pub fn collect_net_connections(pid_names: &HashMap<u32, String>) -> Vec<NetConnectionEntry> {
    let mut out = Vec::new();

    // TCP IPv4 with owner PID
    unsafe {
        let mut size = 0u32;
        let _ = GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if size > 0 {
            let mut buf = vec![0u8; size as usize];
            if GetExtendedTcpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut size,
                true,
                AF_INET.0 as u32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            ) == 0
            {
                let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                let count = table.dwNumEntries as usize;
                let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
                for r in rows {
                    let local_ip = Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes()).to_string();
                    let remote_ip = Ipv4Addr::from(r.dwRemoteAddr.to_ne_bytes()).to_string();
                    let local_port = u16::from_be((r.dwLocalPort & 0xFFFF) as u16);
                    let remote_port = u16::from_be((r.dwRemotePort & 0xFFFF) as u16);
                    let state = decode_tcp_state(r.dwState).to_string();
                    let pid = r.dwOwningPid;
                    let process_name = pid_names
                        .get(&pid)
                        .cloned()
                        .unwrap_or_else(|| if pid == 0 { "System Idle".into() } else if pid == 4 { "System".into() } else { format!("PID {pid}") });
                    out.push(NetConnectionEntry {
                        protocol: "TCP".to_string(),
                        local_addr: local_ip,
                        local_port,
                        remote_addr: remote_ip,
                        remote_port,
                        state,
                        pid,
                        process_name,
                    });
                }
            }
        }

        // UDP IPv4 with owner PID
        let mut usize_b = 0u32;
        let _ = GetExtendedUdpTable(
            None,
            &mut usize_b,
            false,
            AF_INET.0 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        );
        if usize_b > 0 {
            let mut buf = vec![0u8; usize_b as usize];
            if GetExtendedUdpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut usize_b,
                true,
                AF_INET.0 as u32,
                UDP_TABLE_OWNER_PID,
                0,
            ) == 0
            {
                let table = &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
                let count = table.dwNumEntries as usize;
                let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
                for r in rows {
                    let local_ip = Ipv4Addr::from(r.dwLocalAddr.to_ne_bytes()).to_string();
                    let local_port = u16::from_be((r.dwLocalPort & 0xFFFF) as u16);
                    let pid = r.dwOwningPid;
                    let process_name = pid_names
                        .get(&pid)
                        .cloned()
                        .unwrap_or_else(|| if pid == 4 { "System".into() } else { format!("PID {pid}") });
                    out.push(NetConnectionEntry {
                        protocol: "UDP".to_string(),
                        local_addr: local_ip,
                        local_port,
                        remote_addr: "*".to_string(),
                        remote_port: 0,
                        state: "BOUND".to_string(),
                        pid,
                        process_name,
                    });
                }
            }
        }
    }
    out
}

fn decode_tcp_state(s: u32) -> &'static str {
    match s {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "UNKNOWN",
    }
}

/// 2. Windows Startup Apps Manager (HKCU Run, Disabled HKCU, HKLM Run, Startup folders).
pub fn collect_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();
    for (name, cmd) in enum_reg_sz_values(HKEY_CURRENT_USER, HKCU_RUN_KEY) {
        items.push(StartupItem {
            name,
            command: cmd,
            location: "HKCU\\...\\Run".to_string(),
            scope: "HKCU".to_string(),
            enabled: true,
            can_toggle: true,
        });
    }
    for (name, cmd) in enum_reg_sz_values(HKEY_CURRENT_USER, DISABLED_RUN_KEY) {
        items.push(StartupItem {
            name,
            command: cmd,
            location: "HKCU (Disabled by HWForge)".to_string(),
            scope: "HKCU".to_string(),
            enabled: false,
            can_toggle: true,
        });
    }
    for (name, cmd) in enum_reg_sz_values(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
    ) {
        items.push(StartupItem {
            name,
            command: cmd,
            location: "HKLM\\...\\Run".to_string(),
            scope: "HKLM".to_string(),
            enabled: true,
            can_toggle: false,
        });
    }
    for (name, cmd) in enum_reg_sz_values(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run",
    ) {
        items.push(StartupItem {
            name,
            command: cmd,
            location: "HKLM\\WOW6432Node\\...\\Run".to_string(),
            scope: "HKLM".to_string(),
            enabled: true,
            can_toggle: false,
        });
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = Path::new(&appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let fname = ent.file_name().to_string_lossy().to_string();
                if fname.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                items.push(StartupItem {
                    name: fname,
                    command: ent.path().display().to_string(),
                    location: "User Startup Folder".to_string(),
                    scope: "Folder".to_string(),
                    enabled: true,
                    can_toggle: false,
                });
            }
        }
    }
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

pub fn toggle_hkcu_startup(name: &str, command: &str, enable: bool) -> Result<(), String> {
    if enable {
        write_reg_sz(HKEY_CURRENT_USER, HKCU_RUN_KEY, name, command)?;
        delete_reg_val(HKEY_CURRENT_USER, DISABLED_RUN_KEY, name);
    } else {
        write_reg_sz(HKEY_CURRENT_USER, DISABLED_RUN_KEY, name, command)?;
        delete_reg_val(HKEY_CURRENT_USER, HKCU_RUN_KEY, name);
    }
    Ok(())
}

/// 3. Windows Services Manager (Service Control Manager API).
pub fn collect_services() -> Vec<ServiceItem> {
    let mut out = Vec::new();
    unsafe {
        let Ok(scm) = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE)
        else {
            return out;
        };

        let mut bytes_needed = 0u32;
        let mut count = 0u32;
        let mut resume = 0u32;
        let _ = EnumServicesStatusExW(
            scm,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            None,
            &mut bytes_needed,
            &mut count,
            Some(&mut resume),
            PCWSTR::null(),
        );

        if bytes_needed > 0 {
            let mut buf = vec![0u8; bytes_needed as usize];
            resume = 0;
            let res = EnumServicesStatusExW(
                scm,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(&mut buf),
                &mut bytes_needed,
                &mut count,
                Some(&mut resume),
                PCWSTR::null(),
            );
            if res.is_ok() || res.err().map(|e| e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult()).unwrap_or(false) {
                let slice = std::slice::from_raw_parts(
                    buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
                    count as usize,
                );
                for s in slice {
                    let name = pwstr_to_string(s.lpServiceName.0);
                    let display_name = pwstr_to_string(s.lpDisplayName.0);
                    let status = match s.ServiceStatusProcess.dwCurrentState.0 {
                        1 => "Stopped",
                        2 => "Starting",
                        3 => "Stopping",
                        4 => "Running",
                        5 => "Resuming",
                        6 => "Pausing",
                        7 => "Paused",
                        _ => "Unknown",
                    }
                    .to_string();
                    out.push(ServiceItem {
                        name,
                        display_name,
                        status,
                        pid: s.ServiceStatusProcess.dwProcessId,
                    });
                }
            }
        }
        let _ = CloseServiceHandle(scm);
    }
    out.sort_by(|a, b| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()));
    out
}

pub fn control_windows_service(service_name: &str, start: bool) -> Result<(), String> {
    let wname: Vec<u16> = OsStr::new(service_name).encode_wide().chain(Some(0)).collect();
    unsafe {
        let access = if start { SERVICE_START } else { SERVICE_STOP };
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_ENUMERATE_SERVICE)
            .map_err(|e| format!("OpenSCManagerW failed (Administrator required): {e}"))?;
        let svc = OpenServiceW(scm, PCWSTR(wname.as_ptr()), access)
            .map_err(|e| {
                let _ = CloseServiceHandle(scm);
                format!("OpenServiceW({service_name}) denied (Administrator required): {e}")
            })?;

        let res = if start {
            StartServiceW(svc, None).map_err(|e| format!("StartServiceW failed: {e}"))
        } else {
            let mut st = SERVICE_STATUS::default();
            ControlService(svc, SERVICE_CONTROL_STOP, &mut st)
                .map_err(|e| format!("Stop service failed: {e}"))
        };
        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);
        res
    }
}

/// 4. Installed Applications Inventory (64-bit HKLM, 32-bit WOW6432Node, HKCU Uninstall).
pub fn collect_installed_apps() -> Vec<InstalledAppItem> {
    let mut apps = Vec::new();
    let mut seen = HashSet::new();
    let roots = [
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_LOCAL_MACHINE, "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
        (HKEY_CURRENT_USER, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"),
    ];

    for (hive, path) in roots {
        let Some(root) = open_reg(hive, path) else { continue };
        for sub in enum_subkeys(root) {
            let full = format!("{path}\\{sub}");
            let Some(sk) = open_reg(hive, &full) else { continue };
            if let Some(name) = read_reg_sz(sk, "DisplayName") {
                if !name.is_empty() && seen.insert(name.clone()) {
                    let publisher = read_reg_sz(sk, "Publisher").unwrap_or_default();
                    let version = read_reg_sz(sk, "DisplayVersion").unwrap_or_default();
                    let install_date = read_reg_sz(sk, "InstallDate").unwrap_or_default();
                    let install_location = read_reg_sz(sk, "InstallLocation").unwrap_or_default();
                    let size_kb = read_reg_dword(sk, "EstimatedSize").unwrap_or(0);
                    apps.push(InstalledAppItem {
                        name,
                        publisher,
                        version,
                        install_date,
                        size_mb: size_kb as f64 / 1024.0,
                        install_location,
                    });
                }
            }
            unsafe { let _ = RegCloseKey(sk); }
        }
        unsafe { let _ = RegCloseKey(root); }
    }
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

/// 5. Active Windows User Sessions (WTSAPI32).
pub fn collect_user_sessions() -> Vec<UserSessionItem> {
    let mut out = Vec::new();
    unsafe {
        let mut ptr: *mut WTS_SESSION_INFOW = std::ptr::null_mut();
        let mut count = 0u32;
        if WTSEnumerateSessionsW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &mut ptr, &mut count).is_ok()
            && !ptr.is_null()
        {
            let slice = std::slice::from_raw_parts(ptr, count as usize);
            for s in slice {
                let station = pwstr_to_string(s.pWinStationName.0);
                let username = query_wts_str(s.SessionId, WTSUserName);
                let domain = query_wts_str(s.SessionId, WTSDomainName);
                let state = match s.State.0 {
                    0 => "Active",
                    1 => "Connected",
                    2 => "ConnectQuery",
                    3 => "Shadow",
                    4 => "Disconnected",
                    5 => "Idle",
                    6 => "Listen",
                    _ => "Other",
                }
                .to_string();
                if !username.is_empty() || s.State.0 == 0 {
                    out.push(UserSessionItem {
                        session_id: s.SessionId,
                        username: if username.is_empty() { "(System)".into() } else { username },
                        domain,
                        station,
                        state,
                    });
                }
            }
            WTSFreeMemory(ptr as *mut _);
        }
    }
    out
}

/// 6. Fast Disk Space Folder Analyzer (scans immediate subdirectories up to bounded depth).
pub fn scan_disk_folders(root: &str, cancel: &Arc<AtomicBool>) -> Vec<DiskFolderEntry> {
    let root_path = Path::new(root);
    let Ok(rd) = std::fs::read_dir(root_path) else {
        return Vec::new();
    };
    let mut results = Vec::new();
    let mut root_files_bytes = 0u64;
    let mut root_files_count = 0u64;

    for entry in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() {
            root_files_bytes += meta.len();
            root_files_count += 1;
        } else if meta.is_dir() {
            let name = entry.file_name().to_string_lossy().to_string();
            let (sz, cnt) = dir_size_bounded(&path, 0, 8, cancel);
            results.push(DiskFolderEntry {
                path: path.display().to_string(),
                name,
                size_bytes: sz,
                file_count: cnt,
            });
        }
    }
    if root_files_bytes > 0 {
        results.push(DiskFolderEntry {
            path: root.to_string(),
            name: "(Root Files)".to_string(),
            size_bytes: root_files_bytes,
            file_count: root_files_count,
        });
    }
    results.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    results
}

fn dir_size_bounded(path: &Path, depth: usize, max_depth: usize, cancel: &AtomicBool) -> (u64, u64) {
    if depth > max_depth || cancel.load(Ordering::Relaxed) {
        return (0, 0);
    }
    let Ok(rd) = std::fs::read_dir(path) else {
        return (0, 0);
    };
    let mut bytes = 0u64;
    let mut files = 0u64;
    for ent in rd.flatten() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(ft) = ent.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_file() {
            if let Ok(m) = ent.metadata() {
                bytes += m.len();
                files += 1;
            }
        } else if ft.is_dir() {
            let (b, f) = dir_size_bounded(&ent.path(), depth + 1, max_depth, cancel);
            bytes += b;
            files += f;
        }
    }
    (bytes, files)
}

unsafe fn query_wts_str(session_id: u32, info: windows::Win32::System::RemoteDesktop::WTS_INFO_CLASS) -> String {
    let mut buf = PWSTR::null();
    let mut bytes = 0u32;
    if unsafe { WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session_id, info, &mut buf, &mut bytes) }.is_ok()
        && !buf.0.is_null()
    {
        let s = unsafe { pwstr_to_string(buf.0) };
        unsafe { WTSFreeMemory(buf.0 as *mut _) };
        s
    } else {
        String::new()
    }
}

fn open_reg(hive: HKEY, subkey: &str) -> Option<HKEY> {
    let w: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let mut h = HKEY::default();
    unsafe {
        if RegOpenKeyExW(hive, PCWSTR(w.as_ptr()), 0, KEY_READ, &mut h).is_ok() {
            Some(h)
        } else {
            None
        }
    }
}

fn enum_subkeys(hkey: HKEY) -> Vec<String> {
    let mut out = Vec::new();
    let mut idx = 0u32;
    unsafe {
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(hkey, idx, PWSTR(buf.as_mut_ptr()), &mut len, None, PWSTR::null(), None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
            idx += 1;
        }
    }
    out
}

fn enum_reg_sz_values(hive: HKEY, subkey: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let Some(hkey) = open_reg(hive, subkey) else { return out };
    let mut idx = 0u32;
    unsafe {
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let mut data_buf = [0u8; 2048];
            let mut data_len = data_buf.len() as u32;
            let mut vtype = 0u32;
            if RegEnumValueW(
                hkey,
                idx,
                PWSTR(name_buf.as_mut_ptr()),
                &mut name_len,
                None,
                Some(&mut vtype),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            )
            .is_err()
            {
                break;
            }
            idx += 1;
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if vtype == 1 || vtype == 2 {
                // REG_SZ or REG_EXPAND_SZ
                let u16s = std::slice::from_raw_parts(data_buf.as_ptr() as *const u16, (data_len as usize) / 2);
                let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
                let val = String::from_utf16_lossy(&u16s[..end]).trim().to_string();
                out.push((name, val));
            }
        }
        let _ = RegCloseKey(hkey);
    }
    out
}

fn read_reg_sz(hkey: HKEY, val: &str) -> Option<String> {
    let w: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
    let mut size = 0u32;
    unsafe {
        if RegQueryValueExW(hkey, PCWSTR(w.as_ptr()), None, None, None, Some(&mut size)).is_err() || size < 2 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize + 1) / 2];
        if RegQueryValueExW(hkey, PCWSTR(w.as_ptr()), None, None, Some(buf.as_mut_ptr() as *mut u8), Some(&mut size)).is_ok() {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        }
    }
}

fn read_reg_dword(hkey: HKEY, val: &str) -> Option<u32> {
    let w: Vec<u16> = val.encode_utf16().chain(Some(0)).collect();
    let mut out = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    unsafe {
        if RegQueryValueExW(hkey, PCWSTR(w.as_ptr()), None, None, Some(&mut out as *mut u32 as *mut u8), Some(&mut size)).is_ok() {
            Some(out)
        } else {
            None
        }
    }
}

fn write_reg_sz(hive: HKEY, subkey: &str, name: &str, value: &str) -> Result<(), String> {
    let kw: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let nw: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let vw: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut h = HKEY::default();
        RegCreateKeyExW(
            hive,
            PCWSTR(kw.as_ptr()),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut h,
            None,
        )
        .ok()
        .map_err(|e| format!("RegCreateKeyExW failed: {e}"))?;
        let bytes = std::slice::from_raw_parts(vw.as_ptr() as *const u8, vw.len() * 2);
        let res = RegSetValueExW(h, PCWSTR(nw.as_ptr()), 0, REG_SZ, Some(bytes))
            .ok()
            .map_err(|e| format!("RegSetValueExW failed: {e}"));
        let _ = RegCloseKey(h);
        res
    }
}

fn delete_reg_val(hive: HKEY, subkey: &str, name: &str) {
    let kw: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let nw: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(hive, PCWSTR(kw.as_ptr()), 0, KEY_WRITE, &mut h).is_ok() {
            let _ = RegDeleteValueW(h, PCWSTR(nw.as_ptr()));
            let _ = RegCloseKey(h);
        }
    }
}

unsafe fn pwstr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    unsafe {
        while *ptr.add(len) != 0 && len < 512 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
            .trim()
            .to_string()
    }
}
