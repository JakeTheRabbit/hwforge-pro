use crate::model::OsSystemInfo;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::WindowsProgramming::GetComputerNameW;
use windows::core::{PCWSTR, PWSTR};

pub fn get_computer_name() -> String {
    let mut buf = [0u16; 256];
    let mut len = buf.len() as u32;
    unsafe {
        if GetComputerNameW(PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
            return String::from_utf16_lossy(&buf[..len as usize]);
        }
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "LOCALHOST".to_string())
}

pub fn is_process_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut _ as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

pub fn collect_os_info() -> OsSystemInfo {
    let product = read_reg_string(
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "ProductName",
    )
    .unwrap_or_else(|| "Windows".to_string());
    let display_ver = read_reg_string(
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "DisplayVersion",
    )
    .unwrap_or_default();
    let build = read_reg_string(
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "CurrentBuildNumber",
    )
    .unwrap_or_default();
    let ubr = read_reg_dword(
        "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
        "UBR",
    )
    .unwrap_or(0);

    let build_num: u32 = build.parse().unwrap_or(0);
    let os_name = if build_num >= 22000 && product.contains("Windows 10") {
        product.replace("Windows 10", "Windows 11")
    } else {
        product
    };
    let os_name = if !display_ver.is_empty() {
        format!("{os_name} {display_ver}")
    } else {
        os_name
    };
    let build_number = if ubr > 0 {
        format!("{build}.{ubr}")
    } else {
        build
    };

    let secure_boot = read_reg_dword(
        "SYSTEM\\CurrentControlSet\\Control\\SecureBoot\\State",
        "UEFISecureBootEnabled",
    )
    .map(|v| v != 0);

    let vbs_enabled = read_reg_dword(
        "SYSTEM\\CurrentControlSet\\Control\\DeviceGuard",
        "EnableVirtualizationBasedSecurity",
    )
    .map(|v| v != 0);

    let uptime_seconds = unsafe { GetTickCount64() / 1000 };

    let mut sps = SYSTEM_POWER_STATUS::default();
    let (battery_present, ac_online, battery_percent) = unsafe {
        if GetSystemPowerStatus(&mut sps).is_ok() {
            let has_batt = (sps.BatteryFlag & 128) == 0 && sps.BatteryFlag != 255;
            let ac = sps.ACLineStatus == 1;
            let pct = if has_batt && sps.BatteryLifePercent <= 100 {
                Some(sps.BatteryLifePercent)
            } else {
                None
            };
            (has_batt, ac, pct)
        } else {
            (false, true, None)
        }
    };

    OsSystemInfo {
        os_name,
        build_number: build_number.clone(),
        architecture: std::env::consts::ARCH.to_string(),
        kernel_version: format!("NT 10.0.{build_number}"),
        uptime_seconds,
        secure_boot,
        vbs_enabled,
        battery_present,
        ac_online,
        battery_percent,
        power_plan: if ac_online { "AC Power".to_string() } else { "Battery".to_string() },
    }
}

fn read_reg_string(subkey: &str, value: &str) -> Option<String> {
    let path: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(path.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut size = 0u32;
        let ok = RegQueryValueExW(hkey, PCWSTR(val_w.as_ptr()), None, None, None, Some(&mut size)).is_ok();
        if !ok || size < 2 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (size as usize + 1) / 2];
        let ok2 = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok2 {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Some(String::from_utf16_lossy(&buf[..end]).trim().to_string())
        } else {
            None
        }
    }
}

fn read_reg_dword(subkey: &str, value: &str) -> Option<u32> {
    let path: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(path.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut out: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            Some(&mut out as *mut u32 as *mut u8),
            Some(&mut size),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok { Some(out) } else { None }
    }
}
