use crate::model::{AudioDeviceInfo, PciDeviceInfo, UsbDeviceInfo};
use std::collections::HashSet;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_READ,
};
use windows::core::{PCWSTR, PWSTR};

/// Enumerates PCI/PCIe Bus devices directly from Windows Registry (zero Admin, <2ms).
pub fn collect_pci_devices() -> Vec<PciDeviceInfo> {
    let mut out = Vec::new();
    let root_path = "SYSTEM\\CurrentControlSet\\Enum\\PCI";
    let Some(root) = open_hklm(root_path) else {
        return out;
    };

    for hw_id in enum_subkeys(root) {
        let ven = extract_hex_tag(&hw_id, "VEN_");
        let dev = extract_hex_tag(&hw_id, "DEV_");
        let dev_path = format!("{root_path}\\{hw_id}");
        let Some(dev_key) = open_hklm(&dev_path) else { continue };

        for inst in enum_subkeys(dev_key) {
            let inst_path = format!("{dev_path}\\{inst}");
            let Some(ik) = open_hklm(&inst_path) else { continue };

            let friendly = read_reg_sz(ik, "FriendlyName");
            let desc = read_reg_sz(ik, "DeviceDesc").map(|s| clean_inf_string(&s));
            let name = friendly.or(desc).unwrap_or_else(|| hw_id.clone());
            let class = read_reg_sz(ik, "Class").unwrap_or_else(|| "System".to_string());
            let location = read_reg_sz(ik, "LocationInformation")
                .map(|s| clean_inf_string(&s))
                .unwrap_or_default();
            let service = read_reg_sz(ik, "Service").unwrap_or_default();

            out.push(PciDeviceInfo {
                name,
                vendor_name: lookup_pci_vendor(&ven).to_string(),
                vendor_id: format!("0x{ven}"),
                device_id: format!("0x{dev}"),
                class,
                location,
                driver_service: service,
                hardware_id: hw_id.clone(),
            });
            unsafe { let _ = RegCloseKey(ik); }
        }
        unsafe { let _ = RegCloseKey(dev_key); }
    }
    unsafe { let _ = RegCloseKey(root); }

    out.sort_by(|a, b| a.class.cmp(&b.class).then(a.name.cmp(&b.name)));
    out
}

/// Enumerates USB controllers, hubs, and connected peripherals from Registry.
pub fn collect_usb_devices() -> Vec<UsbDeviceInfo> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let root_path = "SYSTEM\\CurrentControlSet\\Enum\\USB";
    let Some(root) = open_hklm(root_path) else {
        return out;
    };

    for hw_id in enum_subkeys(root) {
        let vid = extract_hex_tag(&hw_id, "VID_");
        let pid = extract_hex_tag(&hw_id, "PID_");
        let dev_path = format!("{root_path}\\{hw_id}");
        let Some(dev_key) = open_hklm(&dev_path) else { continue };

        for inst in enum_subkeys(dev_key) {
            let inst_path = format!("{dev_path}\\{inst}");
            let Some(ik) = open_hklm(&inst_path) else { continue };

            let friendly = read_reg_sz(ik, "FriendlyName");
            let desc = read_reg_sz(ik, "DeviceDesc").map(|s| clean_inf_string(&s));
            let name = friendly.or(desc).unwrap_or_else(|| hw_id.clone());
            let mfg = read_reg_sz(ik, "Mfg")
                .map(|s| clean_inf_string(&s))
                .unwrap_or_default();
            let class = read_reg_sz(ik, "Class").unwrap_or_else(|| "USB".to_string());
            let service = read_reg_sz(ik, "Service").unwrap_or_default();

            let dedup_key = format!("{vid}:{pid}:{name}");
            if seen.insert(dedup_key) {
                out.push(UsbDeviceInfo {
                    name,
                    vendor_name: lookup_usb_vendor(&vid, &mfg),
                    vendor_id: if vid.is_empty() { "-".into() } else { format!("0x{vid}") },
                    product_id: if pid.is_empty() { "-".into() } else { format!("0x{pid}") },
                    manufacturer: mfg,
                    class,
                    service,
                });
            }
            unsafe { let _ = RegCloseKey(ik); }
        }
        unsafe { let _ = RegCloseKey(dev_key); }
    }
    unsafe { let _ = RegCloseKey(root); }

    out.sort_by(|a, b| a.class.cmp(&b.class).then(a.name.cmp(&b.name)));
    out
}

/// Enumerates Audio controllers & endpoints from the Windows MEDIA device class.
pub fn collect_audio_devices() -> Vec<AudioDeviceInfo> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let root_path = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e96c-e325-11ce-bfc1-08002be10318}";
    let Some(root) = open_hklm(root_path) else {
        return out;
    };

    for sub in enum_subkeys(root) {
        if !sub.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let sub_path = format!("{root_path}\\{sub}");
        let Some(sk) = open_hklm(&sub_path) else { continue };

        if let Some(name) = read_reg_sz(sk, "DriverDesc") {
            if !name.is_empty() && seen.insert(name.clone()) {
                out.push(AudioDeviceInfo {
                    name,
                    provider: read_reg_sz(sk, "ProviderName").unwrap_or_default(),
                    driver_version: read_reg_sz(sk, "DriverVersion").unwrap_or_default(),
                    driver_date: read_reg_sz(sk, "DriverDate").unwrap_or_default(),
                });
            }
        }
        unsafe { let _ = RegCloseKey(sk); }
    }
    unsafe { let _ = RegCloseKey(root); }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn clean_inf_string(s: &str) -> String {
    let trimmed = s.trim();
    // Handle parameterized Windows resource strings like:
    // "@System32\drivers\usbxhci.sys,#1073807361;%1 USB %2 eXtensible Host Controller - %3 (Microsoft);(Intel(R),3.20,1.20)"
    if trimmed.starts_with('@') {
        let parts: Vec<&str> = trimmed.split(';').collect();
        if parts.len() >= 3 {
            let mut template = parts[1].trim().to_string();
            let raw_args = parts[2].trim().trim_start_matches('(').trim_end_matches(')');
            for (idx, arg) in raw_args.split(',').enumerate() {
                template = template.replace(&format!("%{}", idx + 1), arg.trim());
            }
            return template;
        } else if parts.len() == 2 {
            return parts[1].trim().to_string();
        }
    }
    if let Some((_, rhs)) = trimmed.rsplit_once(';') {
        rhs.trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn extract_hex_tag(s: &str, prefix: &str) -> String {
    let upper = s.to_uppercase();
    if let Some(idx) = upper.find(prefix) {
        let start = idx + prefix.len();
        upper[start..]
            .chars()
            .take(4)
            .take_while(|c| c.is_ascii_hexdigit())
            .collect()
    } else {
        String::new()
    }
}

fn lookup_pci_vendor(ven: &str) -> &'static str {
    match ven {
        "8086" => "Intel Corporation",
        "10DE" => "NVIDIA Corporation",
        "1002" | "1022" => "AMD",
        "10EC" => "Realtek Semiconductor",
        "2646" => "Kingston Technology",
        "144D" => "Samsung Electronics",
        "15B7" | "1B96" => "Western Digital / SanDisk",
        "1987" => "Phison Electronics",
        "1CC1" => "ADATA Technology",
        "C0A9" => "Micron / Crucial",
        "1B21" => "ASMedia Technology",
        "14E4" => "Broadcom",
        "17CB" | "168C" => "Qualcomm",
        "14C3" => "MediaTek",
        "1D6A" => "Aquantia / Marvell",
        "1414" => "Microsoft",
        _ => "PCI Vendor",
    }
}

fn lookup_usb_vendor(vid: &str, fallback_mfg: &str) -> String {
    let known = match vid {
        "1532" => Some("Razer Inc."),
        "046D" => Some("Logitech"),
        "1B1C" => Some("Corsair"),
        "8087" | "8086" => Some("Intel"),
        "045E" => Some("Microsoft"),
        "1038" => Some("SteelSeries"),
        "0B05" => Some("ASUS"),
        "1462" => Some("MSI"),
        "26CE" => Some("ASRock"),
        "05AC" => Some("Apple"),
        "054C" => Some("Sony"),
        "04E8" => Some("Samsung"),
        "0951" => Some("Kingston / HyperX"),
        "28DE" => Some("Valve"),
        "0FD9" => Some("Elgato"),
        "0BDA" => Some("Realtek"),
        "2109" => Some("VIA Labs"),
        "05E3" => Some("Genesys Logic"),
        _ => None,
    };
    known
        .map(String::from)
        .unwrap_or_else(|| {
            if !fallback_mfg.is_empty() {
                fallback_mfg.to_string()
            } else {
                "USB Device".to_string()
            }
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
                PWSTR(buf.as_mut_ptr()),
                &mut len,
                None,
                PWSTR::null(),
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

fn read_reg_sz(hkey: HKEY, name: &str) -> Option<String> {
    let wide: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
    let mut size = 0u32;
    unsafe {
        if RegQueryValueExW(hkey, PCWSTR(wide.as_ptr()), None, None, None, Some(&mut size)).is_err()
            || size < 2
        {
            return None;
        }
        let mut buf = vec![0u16; (size as usize + 1) / 2];
        if RegQueryValueExW(
            hkey,
            PCWSTR(wide.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
        .is_ok()
        {
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..end]).trim().to_string();
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        }
    }
}
