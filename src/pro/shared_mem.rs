use crate::model::{SensorReading, SharedMemStatus};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::time::Instant;
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
    MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};
use windows::core::PCWSTR;

const HWINFO_SM2_SIGNATURE: u32 = 0x53695748; // "HWiS" in little-endian
const MAX_BUFFER_BYTES: usize = 512 * 1024; // 512 KB — holds >1400 readings

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct HwinfoSm2Header {
    dw_signature: u32,
    dw_version: u32,
    dw_revision: u32,
    poll_time: i64,
    dw_offset_of_sensor_section: u32,
    dw_size_of_sensor_element: u32,
    dw_num_sensor_elements: u32,
    dw_offset_of_reading_section: u32,
    dw_size_of_reading_element: u32,
    dw_num_reading_elements: u32,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct HwinfoSm2Sensor {
    dw_sensor_id: u32,
    dw_sensor_inst: u32,
    sz_sensor_name_orig: [u8; 128],
    sz_sensor_name_user: [u8; 128],
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct HwinfoSm2Reading {
    t_reading: u32,
    dw_sensor_index: u32,
    dw_reading_id: u32,
    sz_label_orig: [u8; 128],
    sz_label_user: [u8; 128],
    sz_unit: [u8; 16],
    value: f64,
    value_min: f64,
    value_max: f64,
    value_avg: f64,
}

struct MappedRegion {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    name: String,
}

unsafe impl Send for MappedRegion {}

impl Drop for MappedRegion {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                let _ = UnmapViewOfFile(self.view);
            }
            if !self.handle.is_invalid() {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

impl MappedRegion {
    fn create(name: &str, size: usize) -> Result<Self, String> {
        let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(Some(0)).collect();
        unsafe {
            let handle = CreateFileMappingW(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                size as u32,
                PCWSTR(wide.as_ptr()),
            )
            .map_err(|e| format!("CreateFileMappingW({name}) failed: {e}"))?;

            let view = MapViewOfFile(handle, FILE_MAP_ALL_ACCESS, 0, 0, size);
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                return Err(format!("MapViewOfFile({name}) returned null"));
            }
            Ok(Self {
                handle,
                view,
                name: name.to_string(),
            })
        }
    }

    fn write_bytes(&self, data: &[u8]) {
        let len = data.len().min(MAX_BUFFER_BYTES);
        unsafe {
            std::ptr::copy_nonoverlapping(data.as_ptr(), self.view.Value as *mut u8, len);
        }
    }
}

pub struct SharedMemoryExporter {
    primary: Option<MappedRegion>,
    hwinfo_mirror: Option<MappedRegion>,
    started_at: Instant,
    last_error: Option<String>,
}

impl SharedMemoryExporter {
    pub fn new() -> Self {
        let mut last_error = None;
        let primary = match MappedRegion::create("Local\\HWForge_SENS_SM2", MAX_BUFFER_BYTES) {
            Ok(r) => Some(r),
            Err(e) => {
                last_error = Some(e);
                None
            }
        };

        // Try Global\HWiNFO_SENS_SM2 first (for elevated compatibility with RTSS/Rainmeter/FanControl),
        // fall back to Local\HWiNFO_SENS_SM2 when non-elevated.
        let hwinfo_mirror = MappedRegion::create("Global\\HWiNFO_SENS_SM2", MAX_BUFFER_BYTES)
            .or_else(|_| MappedRegion::create("Local\\HWiNFO_SENS_SM2", MAX_BUFFER_BYTES))
            .ok();

        Self {
            primary,
            hwinfo_mirror,
            started_at: Instant::now(),
            last_error,
        }
    }

    pub fn publish(&mut self, readings: &[&SensorReading], enabled: bool) -> SharedMemStatus {
        if !enabled {
            return SharedMemStatus {
                enabled: false,
                active: false,
                mapping_name: self.primary.as_ref().map(|r| r.name.clone()).unwrap_or_default(),
                mirror_hwinfo_name: self.hwinfo_mirror.as_ref().map(|r| r.name.clone()),
                unlimited: true,
                uptime_secs: self.started_at.elapsed().as_secs(),
                ..Default::default()
            };
        }

        // Group readings by group_id to build HWiNFO sensor elements
        let mut groups: BTreeMap<String, (u32, String)> = BTreeMap::new();
        for r in readings {
            if !groups.contains_key(&r.group_id) {
                let idx = groups.len() as u32;
                groups.insert(r.group_id.clone(), (idx, r.group_name.clone()));
            }
        }

        let header_size = std::mem::size_of::<HwinfoSm2Header>();
        let sensor_size = std::mem::size_of::<HwinfoSm2Sensor>();
        let reading_size = std::mem::size_of::<HwinfoSm2Reading>();

        let max_readings = ((MAX_BUFFER_BYTES - header_size - groups.len() * sensor_size) / reading_size)
            .min(readings.len());

        let header = HwinfoSm2Header {
            dw_signature: HWINFO_SM2_SIGNATURE,
            dw_version: 1,
            dw_revision: 1,
            poll_time: chrono::Utc::now().timestamp(),
            dw_offset_of_sensor_section: header_size as u32,
            dw_size_of_sensor_element: sensor_size as u32,
            dw_num_sensor_elements: groups.len() as u32,
            dw_offset_of_reading_section: (header_size + groups.len() * sensor_size) as u32,
            dw_size_of_reading_element: reading_size as u32,
            dw_num_reading_elements: max_readings as u32,
        };

        let total_bytes = header_size + groups.len() * sensor_size + max_readings * reading_size;
        let mut buf = Vec::with_capacity(total_bytes);

        unsafe {
            buf.extend_from_slice(as_bytes(&header));
            for (g_idx, (_, g_name)) in groups.values().enumerate() {
                let mut s = HwinfoSm2Sensor {
                    dw_sensor_id: 0xF000_0000 + g_idx as u32,
                    dw_sensor_inst: 0,
                    sz_sensor_name_orig: [0u8; 128],
                    sz_sensor_name_user: [0u8; 128],
                };
                copy_cstr(&mut s.sz_sensor_name_orig, g_name);
                copy_cstr(&mut s.sz_sensor_name_user, g_name);
                buf.extend_from_slice(as_bytes(&s));
            }
            for (r_idx, r) in readings.iter().take(max_readings).enumerate() {
                let sensor_index = groups.get(&r.group_id).map(|(i, _)| *i).unwrap_or(0);
                let mut elem = HwinfoSm2Reading {
                    t_reading: r.kind as u32,
                    dw_sensor_index: sensor_index,
                    dw_reading_id: 0x0100_0000 + r_idx as u32,
                    sz_label_orig: [0u8; 128],
                    sz_label_user: [0u8; 128],
                    sz_unit: [0u8; 16],
                    value: r.current,
                    value_min: r.min,
                    value_max: r.max,
                    value_avg: r.avg,
                };
                copy_cstr(&mut elem.sz_label_orig, &r.label);
                copy_cstr(&mut elem.sz_label_user, &r.label);
                copy_cstr(&mut elem.sz_unit, &r.unit);
                buf.extend_from_slice(as_bytes(&elem));
            }
        }

        if let Some(ref p) = self.primary {
            p.write_bytes(&buf);
        }
        if let Some(ref m) = self.hwinfo_mirror {
            m.write_bytes(&buf);
        }

        let header_hex = buf
            .iter()
            .take(header_size)
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(" ");

        SharedMemStatus {
            enabled: true,
            active: self.primary.is_some() || self.hwinfo_mirror.is_some(),
            mapping_name: self.primary.as_ref().map(|r| r.name.clone()).unwrap_or_default(),
            mirror_hwinfo_name: self.hwinfo_mirror.as_ref().map(|r| r.name.clone()),
            bytes_written: buf.len(),
            sensor_groups_exported: groups.len() as u32,
            readings_exported: max_readings as u32,
            uptime_secs: self.started_at.elapsed().as_secs(),
            unlimited: true,
            last_error: self.last_error.clone(),
            header_hex_preview: header_hex,
        }
    }
}

unsafe fn as_bytes<T: Sized>(val: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((val as *const T) as *const u8, std::mem::size_of::<T>()) }
}

fn copy_cstr(dst: &mut [u8], src: &str) {
    let bytes = src.as_bytes();
    let n = bytes.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&bytes[..n]);
    dst[n] = 0;
}
