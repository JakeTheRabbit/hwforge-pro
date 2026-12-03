use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const VALUE_NAME: &str = "HWForgePro";

pub fn is_launch_on_startup_enabled() -> bool {
    let key_w: Vec<u16> = RUN_KEY.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = VALUE_NAME.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return false;
        }
        let exists = RegQueryValueExW(hkey, PCWSTR(val_w.as_ptr()), None, None, None, None).is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_launch_on_startup(enable: bool) -> Result<(), String> {
    let key_w: Vec<u16> = RUN_KEY.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = VALUE_NAME.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let mut hkey = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()), 0, KEY_WRITE, &mut hkey)
            .ok()
            .map_err(|e| format!("Failed to open HKCU Run key: {e}"))?;

        let res = if enable {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd = format!("\"{}\"", exe.display());
            let data: Vec<u16> = OsStr::new(&cmd).encode_wide().chain(Some(0)).collect();
            let byte_slice =
                std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), 0, REG_SZ, Some(byte_slice))
                .ok()
                .map_err(|e| format!("RegSetValueExW failed: {e}"))
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        res
    }
}

/// Launches a new elevated (Administrator) instance via Windows UAC (`runas`).
pub fn restart_as_administrator() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let path: Vec<u16> = exe.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let res = ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if (res.0 as isize) > 32 {
            Ok(())
        } else {
            Err("Elevation cancelled or failed".to_string())
        }
    }
}

/// Formats a crisp Markdown/Discord/Reddit-ready PC Spec Sheet for one-click clipboard copy.
pub fn format_spec_sheet(
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
) -> String {
    let mut s = format!("**{} — Hardware Specs (via HWForge Pro)**\n", inv.computer_name);
    s.push_str(&format!(
        "- **CPU:** {} ({}C/{}T{})",
        inv.cpu.brand,
        inv.cpu.physical_cores,
        inv.cpu.logical_processors,
        if inv.cpu.is_hybrid {
            format!(", {}P+{}E", inv.cpu.performance_cores, inv.cpu.efficiency_cores)
        } else {
            String::new()
        }
    ));
    if let Some(clk) = snap.readings.get("cpu_eff_clock") {
        s.push_str(&format!(" @ {:.0} MHz", clk.current));
    }
    s.push('\n');

    s.push_str(&format!(
        "- **Motherboard:** {} {} (BIOS {})\n",
        inv.motherboard.manufacturer, inv.motherboard.product, inv.bios.version
    ));
    s.push_str(&format!(
        "- **Memory:** {:.0} GB {} ({}/{} DIMMs @ {} MT/s)\n",
        inv.memory.total_physical_bytes as f64 / 1073741824.0,
        inv.memory.memory_type,
        inv.memory.slots_used,
        inv.memory.slots_total,
        inv.memory.configured_speed_mts
    ));
    for g in &inv.gpus {
        let temp_str = snap
            .readings
            .get(&format!("gpu{}_temp", g.index))
            .map(|r| format!(" • {}", r.format_val_with_unit(r.current, temp_unit)))
            .unwrap_or_default();
        s.push_str(&format!(
            "- **GPU:** {} ({} MB VRAM, Driver {}{})\n",
            g.name,
            g.dedicated_vram_mb,
            if g.driver_version.is_empty() { "N/A" } else { &g.driver_version },
            temp_str
        ));
    }
    let drives_str: Vec<String> = inv
        .drives
        .iter()
        .map(|d| format!("{} ({:.0} GB {})", d.model, d.size_bytes as f64 / 1e9, d.bus_type))
        .collect();
    if !drives_str.is_empty() {
        s.push_str(&format!("- **Storage:** {}\n", drives_str.join(" | ")));
    }
    let mons_str: Vec<String> = inv
        .monitors
        .iter()
        .map(|m| format!("{} ({}x{}@{}Hz)", m.name, m.width_px, m.height_px, m.refresh_hz))
        .collect();
    if !mons_str.is_empty() {
        s.push_str(&format!("- **Displays:** {}\n", mons_str.join(" | ")));
    }
    s.push_str(&format!(
        "- **OS:** {} (Build {})\n",
        inv.os.os_name, inv.os.build_number
    ));
    s
}
