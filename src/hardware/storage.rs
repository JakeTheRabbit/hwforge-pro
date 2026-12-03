use crate::model::{LogicalVolume, StorageDrive};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW,
    FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Ioctl::{
    IOCTL_DISK_GET_LENGTH_INFO, IOCTL_STORAGE_QUERY_PROPERTY,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::PCWSTR;

#[repr(C)]
struct StoragePropertyQuery {
    property_id: u32,
    query_type: u32,
    additional_parameters: [u8; 4],
}

#[repr(C)]
struct StorageDeviceDescriptor {
    version: u32,
    size: u32,
    device_type: u8,
    device_type_modifier: u8,
    removable_media: u8,
    command_queueing: u8,
    vendor_id_offset: u32,
    product_id_offset: u32,
    product_revision_offset: u32,
    serial_number_offset: u32,
    bus_type: u32,
    raw_properties_length: u32,
    raw_device_properties: [u8; 1],
}

#[repr(C)]
struct StorageProtocolSpecificData {
    protocol_type: u32,
    data_type: u32,
    protocol_data_request_value: u32,
    protocol_data_request_sub_value: u32,
    protocol_data_offset: u32,
    protocol_data_length: u32,
    fixed_protocol_return_data: u32,
    protocol_data_request_sub_value2: u32,
    protocol_data_request_sub_value3: u32,
    protocol_data_request_sub_value4: u32,
}

#[repr(C)]
struct StoragePropertyQueryWithProtocol {
    property_id: u32,
    query_type: u32,
    protocol_specific: StorageProtocolSpecificData,
}

#[repr(C)]
struct StorageProtocolDataDescriptor {
    version: u32,
    size: u32,
    protocol_specific_data: StorageProtocolSpecificData,
}

pub fn collect_logical_volumes() -> Vec<LogicalVolume> {
    let mut volumes = Vec::new();
    unsafe {
        let mask = GetLogicalDrives();
        for bit in 0..26u32 {
            if (mask & (1 << bit)) == 0 {
                continue;
            }
            let letter = (b'A' + bit as u8) as char;
            let root = format!("{letter}:\\");
            let wide: Vec<u16> = OsStr::new(&root).encode_wide().chain(Some(0)).collect();
            let dtype = GetDriveTypeW(PCWSTR(wide.as_ptr()));
            // 2 = Removable, 3 = Fixed, 4 = Remote, 6 = RAMDisk
            if dtype != 2 && dtype != 3 && dtype != 6 {
                continue;
            }

            let mut vol_name = [0u16; 256];
            let mut fs_name = [0u16; 64];
            let ok_info = GetVolumeInformationW(
                PCWSTR(wide.as_ptr()),
                Some(&mut vol_name),
                None,
                None,
                None,
                Some(&mut fs_name),
            )
            .is_ok();

            let mut free_avail: u64 = 0;
            let mut total_bytes: u64 = 0;
            let mut total_free: u64 = 0;
            let ok_space = GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
            .is_ok();

            if ok_space && total_bytes > 0 {
                let label = if ok_info {
                    utf16_z(&vol_name)
                } else {
                    String::new()
                };
                let filesystem = if ok_info {
                    utf16_z(&fs_name)
                } else {
                    "Unknown".to_string()
                };
                volumes.push(LogicalVolume {
                    mount_point: root,
                    label,
                    filesystem,
                    total_bytes,
                    free_bytes: total_free,
                });
            }
        }
    }
    volumes
}

pub fn collect_physical_drives() -> Vec<StorageDrive> {
    let mut drives = Vec::new();

    // First try direct Win32 IOCTL probing on PhysicalDrive0..15 (works best with Admin,
    // and StorageDeviceProperty with 0 access actually works on Windows even WITHOUT Admin!)
    for idx in 0..16usize {
        if let Some(mut drive) = probe_physical_drive_ioctl(idx) {
            // Try NVMe Health Info Log Page 02h (temp, wear, spare, power-on hours, bytes R/W)
            query_nvme_health(idx, &mut drive);
            drives.push(drive);
        }
    }

    // Also enrich or fallback via registry SCSI/NVMe/Disk enum if needed (especially size when non-admin)
    if drives.is_empty() || drives.iter().any(|d| d.size_bytes == 0) {
        enrich_drives_via_powershell_cim(&mut drives);
    }

    drives
}

fn probe_physical_drive_ioctl(index: usize) -> Option<StorageDrive> {
    let path = format!(r"\\.\PhysicalDrive{index}");
    let wide: Vec<u16> = OsStr::new(&path).encode_wide().chain(Some(0)).collect();

    unsafe {
        // Access = 0 (metadata query only) works even WITHOUT admin for IOCTL_STORAGE_QUERY_PROPERTY!
        let handle: HANDLE = CreateFileW(
            PCWSTR(wide.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            HANDLE::default(),
        )
        .ok()?;
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }

        let query = StoragePropertyQuery {
            property_id: 0, // StorageDeviceProperty
            query_type: 0,  // PropertyStandardQuery
            additional_parameters: [0; 4],
        };
        let mut out_buf = vec![0u8; 4096];
        let mut bytes_ret: u32 = 0;

        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const _),
            std::mem::size_of::<StoragePropertyQuery>() as u32,
            Some(out_buf.as_mut_ptr() as *mut _),
            out_buf.len() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .is_ok();

        let mut size_bytes: u64 = 0;
        let mut len_ret: u32 = 0;
        let _ = DeviceIoControl(
            handle,
            IOCTL_DISK_GET_LENGTH_INFO,
            None,
            0,
            Some(&mut size_bytes as *mut u64 as *mut _),
            std::mem::size_of::<u64>() as u32,
            Some(&mut len_ret),
            None,
        );

        let _ = CloseHandle(handle);

        if !ok || (bytes_ret as usize) < std::mem::size_of::<StorageDeviceDescriptor>() {
            return None;
        }

        let desc = &*(out_buf.as_ptr() as *const StorageDeviceDescriptor);
        let vendor = read_cstr_at(&out_buf, desc.vendor_id_offset as usize);
        let product = read_cstr_at(&out_buf, desc.product_id_offset as usize);
        let rev = read_cstr_at(&out_buf, desc.product_revision_offset as usize);
        let serial = read_cstr_at(&out_buf, desc.serial_number_offset as usize);

        let model = if !vendor.is_empty() && !product.to_lowercase().starts_with(&vendor.to_lowercase()) {
            format!("{vendor} {product}").trim().to_string()
        } else {
            product
        };

        let bus_type = decode_bus_type(desc.bus_type).to_string();
        let media_type = if desc.bus_type == 17 {
            "NVMe SSD".to_string()
        } else if model.to_uppercase().contains("SSD") || model.to_uppercase().contains("NVME") {
            "SSD".to_string()
        } else {
            "Disk".to_string()
        };

        Some(StorageDrive {
            index,
            model: if model.is_empty() { format!("PhysicalDrive{index}") } else { model },
            serial,
            firmware: rev,
            bus_type,
            media_type,
            size_bytes,
            health_status: "Healthy".to_string(),
            ..Default::default()
        })
    }
}

/// Queries NVMe SMART / Health Information Log (Log Page 0x02) directly via
/// IOCTL_STORAGE_QUERY_PROPERTY (StorageDeviceProtocolSpecificProperty = 49).
pub fn query_nvme_health(index: usize, drive: &mut StorageDrive) {
    if drive.bus_type != "NVMe" {
        return;
    }
    let path = format!(r"\\.\PhysicalDrive{index}");
    let wide: Vec<u16> = OsStr::new(&path).encode_wide().chain(Some(0)).collect();

    unsafe {
        // Requires GENERIC_READ|GENERIC_WRITE or 0 depending on Windows version; try 0 first then READ
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            HANDLE::default(),
        );
        let Ok(handle) = handle else { return };
        if handle == INVALID_HANDLE_VALUE {
            return;
        }

        let mut buf = vec![0u8; 4096];
        let query = StoragePropertyQueryWithProtocol {
            property_id: 49, // StorageDeviceProtocolSpecificProperty
            query_type: 0,   // PropertyStandardQuery
            protocol_specific: StorageProtocolSpecificData {
                protocol_type: 3, // ProtocolTypeNvme
                data_type: 2,     // NVMeDataTypeLogPage
                protocol_data_request_value: 2, // NVME_LOG_PAGE_HEALTH_INFO = 0x02
                protocol_data_request_sub_value: 0,
                protocol_data_offset: std::mem::size_of::<StorageProtocolSpecificData>() as u32,
                protocol_data_length: 512,
                fixed_protocol_return_data: 0,
                protocol_data_request_sub_value2: 0,
                protocol_data_request_sub_value3: 0,
                protocol_data_request_sub_value4: 0,
            },
        };

        let mut bytes_ret: u32 = 0;
        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some(&query as *const _ as *const _),
            std::mem::size_of::<StoragePropertyQueryWithProtocol>() as u32,
            Some(buf.as_mut_ptr() as *mut _),
            buf.len() as u32,
            Some(&mut bytes_ret),
            None,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || (bytes_ret as usize) < std::mem::size_of::<StorageProtocolDataDescriptor>() + 192 {
            return;
        }

        let desc = &*(buf.as_ptr() as *const StorageProtocolDataDescriptor);
        let data_start = 8 + desc.protocol_specific_data.protocol_data_offset as usize;
        if data_start + 192 > buf.len() {
            return;
        }
        let log = &buf[data_start..data_start + 512.min(buf.len() - data_start)];

        // NVMe Health Info Log Page 02h layout (NVMe 1.4 spec):
        // Byte 0: Critical Warning
        // Bytes 1..3: Composite Temperature in Kelvin (u16 LE)
        // Byte 3: Available Spare (%)
        // Byte 5: Percentage Used (wear %)
        // Bytes 32..48: Data Units Read (128-bit, each unit = 512,000 bytes)
        // Bytes 48..64: Data Units Written (128-bit, each unit = 512,000 bytes)
        // Bytes 128..144: Power On Hours (128-bit)
        // Bytes 160..176: Media and Data Integrity Errors (128-bit)
        let crit = log[0];
        if crit != 0 {
            drive.health_status = format!("Warning (0x{crit:02X})");
        }
        let temp_k = u16::from_le_bytes([log[1], log[2]]);
        if temp_k > 200 && temp_k < 450 {
            drive.temperature_c = Some(temp_k as f64 - 273.15);
        }
        drive.available_spare_percent = Some(log[3]);
        drive.wear_percent = Some(log[5]);

        let units_read = u64::from_le_bytes(log[32..40].try_into().unwrap_or([0; 8]));
        let units_written = u64::from_le_bytes(log[48..56].try_into().unwrap_or([0; 8]));
        let poh = u64::from_le_bytes(log[128..136].try_into().unwrap_or([0; 8]));
        let media_errs = u64::from_le_bytes(log[160..168].try_into().unwrap_or([0; 8]));

        drive.data_read_gb = Some((units_read as f64) * 512_000.0 / 1_000_000_000.0);
        drive.data_written_gb = Some((units_written as f64) * 512_000.0 / 1_000_000_000.0);
        drive.power_on_hours = Some(poh);
        drive.read_errors = Some(media_errs);
    }
}

fn enrich_drives_via_powershell_cim(drives: &mut Vec<StorageDrive>) {
    // Fast one-shot query only at startup if IOCTL couldn't get capacity/media type (non-admin)
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let out = std::process::Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance -Namespace root/Microsoft/Windows/Storage -ClassName MSFT_PhysicalDisk | Select-Object DeviceId,FriendlyName,SerialNumber,FirmwareVersion,BusType,MediaType,HealthStatus,Size | ConvertTo-Json -Compress",
        ])
        .output();

    let Ok(out) = out else { return };
    if !out.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let val: serde_json::Value = match serde_json::from_str(text.trim()) {
        Ok(v) => v,
        Err(_) => return,
    };
    let arr: Vec<&serde_json::Value> = match &val {
        serde_json::Value::Array(a) => a.iter().collect(),
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => return,
    };

    for item in arr {
        let dev_id = item["DeviceId"]
            .as_str()
            .and_then(|s| s.parse::<usize>().ok())
            .or_else(|| item["DeviceId"].as_u64().map(|n| n as usize))
            .unwrap_or(0);
        let size = item["Size"].as_u64().unwrap_or(0);
        let friendly = item["FriendlyName"].as_str().unwrap_or("").trim().to_string();
        let serial = item["SerialNumber"].as_str().unwrap_or("").trim().to_string();
        let fw = item["FirmwareVersion"].as_str().unwrap_or("").trim().to_string();
        let bus = decode_bus_type(item["BusType"].as_u64().unwrap_or(0) as u32).to_string();
        let media = match item["MediaType"].as_u64().unwrap_or(0) {
            3 => "HDD",
            4 => if bus == "NVMe" { "NVMe SSD" } else { "SSD" },
            5 => "SCM",
            _ => "Disk",
        }
        .to_string();
        let health = match item["HealthStatus"].as_u64().unwrap_or(0) {
            0 => "Healthy",
            1 => "Warning",
            2 => "Unhealthy",
            _ => "Unknown",
        }
        .to_string();

        if let Some(existing) = drives.iter_mut().find(|d| d.index == dev_id) {
            if existing.size_bytes == 0 { existing.size_bytes = size; }
            if !media.is_empty() { existing.media_type = media; }
            if !health.is_empty() && existing.health_status == "Healthy" {
                existing.health_status = health;
            }
            if existing.serial.is_empty() { existing.serial = serial; }
            if existing.firmware.is_empty() { existing.firmware = fw; }
        } else {
            drives.push(StorageDrive {
                index: dev_id,
                model: if friendly.is_empty() { format!("PhysicalDrive{dev_id}") } else { friendly },
                serial,
                firmware: fw,
                bus_type: bus,
                media_type: media,
                size_bytes: size,
                health_status: health,
                ..Default::default()
            });
        }
    }
    drives.sort_by_key(|d| d.index);
}

fn read_cstr_at(buf: &[u8], offset: usize) -> String {
    if offset == 0 || offset >= buf.len() {
        return String::new();
    }
    let slice = &buf[offset..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn decode_bus_type(code: u32) -> &'static str {
    match code {
        1 => "SCSI",
        2 => "ATAPI",
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 => "Virtual",
        15 => "FileBackedVirtual",
        17 => "NVMe",
        _ => "Other",
    }
}

fn utf16_z(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}
