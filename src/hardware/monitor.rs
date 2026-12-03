use crate::model::MonitorInfo;
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplaySettingsExW, DEVMODEW, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_PRIMARY_DEVICE, ENUM_CURRENT_SETTINGS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_READ,
};
use windows::core::PCWSTR;

#[derive(Debug, Default)]
struct EdidMeta {
    pnp_id: String,
    model_name: String,
    serial: String,
    year: Option<u16>,
    width_mm: Option<u32>,
    height_mm: Option<u32>,
}

pub fn collect_monitors() -> Vec<MonitorInfo> {
    let edids = read_registry_edids();
    let mut monitors = Vec::new();
    let mut edid_idx = 0usize;

    unsafe {
        let mut dev_num = 0u32;
        loop {
            let mut dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            if !EnumDisplayDevicesW(PCWSTR::null(), dev_num, &mut dd, 0).as_bool() {
                break;
            }
            dev_num += 1;

            if (dd.StateFlags & DISPLAY_DEVICE_ACTIVE) == 0 {
                continue;
            }

            let dev_name = utf16_z(&dd.DeviceName);
            let is_primary = (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0;

            let mut mon_dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let mon_string = if EnumDisplayDevicesW(
                PCWSTR(dd.DeviceName.as_ptr()),
                0,
                &mut mon_dd,
                0,
            )
            .as_bool()
            {
                utf16_z(&mon_dd.DeviceString)
            } else {
                utf16_z(&dd.DeviceString)
            };

            let mut dm = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            let (width_px, height_px, refresh_hz, bpp) = if EnumDisplaySettingsExW(
                PCWSTR(dd.DeviceName.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
                Default::default(),
            )
            .as_bool()
            {
                (
                    dm.dmPelsWidth,
                    dm.dmPelsHeight,
                    dm.dmDisplayFrequency,
                    dm.dmBitsPerPel,
                )
            } else {
                (0, 0, 0, 0)
            };

            let edid = edids.get(edid_idx);
            edid_idx += 1;

            let name = edid
                .filter(|e| !e.model_name.is_empty())
                .map(|e| e.model_name.clone())
                .unwrap_or_else(|| mon_string.clone());

            let (w_mm, h_mm) = edid
                .map(|e| (e.width_mm, e.height_mm))
                .unwrap_or((None, None));
            let (diag, ppi) = match (w_mm, h_mm) {
                (Some(w), Some(h)) if w > 50 && h > 50 => {
                    let diag_mm = ((w as f64).powi(2) + (h as f64).powi(2)).sqrt();
                    let diag_in = diag_mm / 25.4;
                    let diag_px = ((width_px as f64).powi(2) + (height_px as f64).powi(2)).sqrt();
                    (Some(diag_in), if diag_in > 0.0 { Some(diag_px / diag_in) } else { None })
                }
                _ => (None, None),
            };

            monitors.push(MonitorInfo {
                name,
                device_name: dev_name,
                manufacturer_id: edid.map(|e| e.pnp_id.clone()).unwrap_or_default(),
                serial: edid.map(|e| e.serial.clone()).unwrap_or_default(),
                manufacture_year: edid.and_then(|e| e.year),
                width_px,
                height_px,
                refresh_hz,
                bits_per_pixel: bpp,
                physical_width_mm: w_mm,
                physical_height_mm: h_mm,
                diagonal_inches: diag,
                ppi,
                is_primary,
            });
        }
    }

    monitors
}

fn read_registry_edids() -> Vec<EdidMeta> {
    let mut results = Vec::new();
    let root_path = "SYSTEM\\CurrentControlSet\\Enum\\DISPLAY";
    let Some(root) = open_hklm(root_path) else {
        return results;
    };

    for model_key_name in enum_subkeys(root) {
        let model_path = format!("{root_path}\\{model_key_name}");
        let Some(model_key) = open_hklm(&model_path) else { continue };
        for inst_name in enum_subkeys(model_key) {
            let dp_path = format!("{model_path}\\{inst_name}\\Device Parameters");
            if let Some(dp_key) = open_hklm(&dp_path) {
                if let Some(bytes) = read_reg_binary(dp_key, "EDID") {
                    if let Some(meta) = parse_edid_bytes(&bytes) {
                        results.push(meta);
                    }
                }
                unsafe { let _ = RegCloseKey(dp_key); }
            }
        }
        unsafe { let _ = RegCloseKey(model_key); }
    }
    unsafe { let _ = RegCloseKey(root); }
    results
}

fn parse_edid_bytes(edid: &[u8]) -> Option<EdidMeta> {
    if edid.len() < 128 || edid[0..8] != [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00] {
        return None;
    }
    let mfg_word = u16::from_be_bytes([edid[8], edid[9]]);
    let c1 = (((mfg_word >> 10) & 0x1F) as u8 + b'@') as char;
    let c2 = (((mfg_word >> 5) & 0x1F) as u8 + b'@') as char;
    let c3 = ((mfg_word & 0x1F) as u8 + b'@') as char;
    let pnp_id = format!("{c1}{c2}{c3}");

    let year = Some(1990u16 + edid[17] as u16);
    let w_cm = edid[21] as u32;
    let h_cm = edid[22] as u32;
    let width_mm = if w_cm > 0 { Some(w_cm * 10) } else { None };
    let height_mm = if h_cm > 0 { Some(h_cm * 10) } else { None };

    let mut model_name = String::new();
    let mut serial = String::new();
    // 4 descriptor blocks of 18 bytes starting at offset 54
    for block in 0..4 {
        let off = 54 + block * 18;
        if edid[off] == 0 && edid[off + 1] == 0 && edid[off + 2] == 0 {
            let tag = edid[off + 3];
            let text = String::from_utf8_lossy(&edid[off + 5..off + 18])
                .trim_matches(|c: char| c == '\n' || c == '\r' || c == '\0' || c.is_whitespace())
                .to_string();
            if tag == 0xFC && !text.is_empty() {
                model_name = text;
            } else if tag == 0xFF && !text.is_empty() {
                serial = text;
            }
        }
    }

    Some(EdidMeta {
        pnp_id,
        model_name,
        serial,
        year,
        width_mm,
        height_mm,
    })
}

fn open_hklm(subkey: &str) -> Option<HKEY> {
    let wide: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(wide.as_ptr()), 0, KEY_READ, &mut hkey).is_ok() {
            Some(hkey)
        } else {
            None
        }
    }
}

fn enum_subkeys(hkey: HKEY) -> Vec<String> {
    let mut names = Vec::new();
    let mut idx = 0u32;
    unsafe {
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(
                hkey,
                idx,
                windows::core::PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                windows::core::PWSTR::null(),
                None,
                None,
            )
            .is_err()
            {
                break;
            }
            names.push(String::from_utf16_lossy(&buf[..len as usize]));
            idx += 1;
        }
    }
    names
}

fn read_reg_binary(hkey: HKEY, name: &str) -> Option<Vec<u8>> {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut size = 0u32;
    unsafe {
        if RegQueryValueExW(hkey, PCWSTR(wide.as_ptr()), None, None, None, Some(&mut size)).is_err()
            || size == 0
        {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        )
        .is_ok()
        {
            buf.truncate(size as usize);
            Some(buf)
        } else {
            None
        }
    }
}

fn utf16_z(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}
