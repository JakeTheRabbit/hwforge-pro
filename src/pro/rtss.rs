use crate::model::{RtssStatus, SensorReading, TemperatureUnit};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Memory::{
    MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_ALL_ACCESS,
    MEMORY_MAPPED_VIEW_ADDRESS,
};
use windows::core::PCWSTR;

const RTSS_SIGNATURE: u32 = 0x52545353; // "RTSS"
const RTSS_OWNER_NAME: &[u8] = b"HWForgePro";

#[repr(C)]
struct RtssHeader {
    dw_signature: u32,
    dw_version: u32,
    dw_app_entry_size: u32,
    dw_app_arr_offset: u32,
    dw_app_arr_size: u32,
    dw_osd_entry_size: u32,
    dw_osd_arr_offset: u32,
    dw_osd_arr_size: u32,
    dw_osd_frame: u32,
}

/// Direct RivaTuner Statistics Server (`RTSSSharedMemoryV2`) In-Game OSD Writer.
/// Automatically detects running RTSS and pushes UNLIMITED pinned sensors into
/// fullscreen DirectX/Vulkan games (removing HWiNFO Free's 5-item OSD cap!).
pub struct RtssOsdWriter {
    handle: Option<HANDLE>,
    view: Option<MEMORY_MAPPED_VIEW_ADDRESS>,
    claimed_slot: Option<u32>,
}

unsafe impl Send for RtssOsdWriter {}

impl Drop for RtssOsdWriter {
    fn drop(&mut self) {
        self.clear_and_disconnect();
    }
}

impl RtssOsdWriter {
    pub fn new() -> Self {
        Self {
            handle: None,
            view: None,
            claimed_slot: None,
        }
    }

    fn try_connect(&mut self) -> bool {
        if self.view.is_some() {
            return true;
        }
        let name: Vec<u16> = OsStr::new("RTSSSharedMemoryV2")
            .encode_wide()
            .chain(Some(0))
            .collect();
        unsafe {
            let Ok(h) = OpenFileMappingW(FILE_MAP_ALL_ACCESS.0, false, PCWSTR(name.as_ptr())) else {
                return false;
            };
            let v = MapViewOfFile(h, FILE_MAP_ALL_ACCESS, 0, 0, 0);
            if v.Value.is_null() {
                let _ = CloseHandle(h);
                return false;
            }
            let hdr = &*(v.Value as *const RtssHeader);
            if hdr.dw_signature != RTSS_SIGNATURE || hdr.dw_version < 0x0002_0000 {
                let _ = UnmapViewOfFile(v);
                let _ = CloseHandle(h);
                return false;
            }
            self.handle = Some(h);
            self.view = Some(v);
            true
        }
    }

    fn clear_and_disconnect(&mut self) {
        if let (Some(v), Some(slot)) = (self.view, self.claimed_slot) {
            unsafe {
                let base = v.Value as *mut u8;
                let hdr = &mut *(base as *mut RtssHeader);
                if slot < hdr.dw_osd_arr_size {
                    let entry = base.add(
                        hdr.dw_osd_arr_offset as usize
                            + (slot as usize) * (hdr.dw_osd_entry_size as usize),
                    );
                    // Clear OSD text & owner
                    std::ptr::write_bytes(entry, 0, 256 + 256);
                    hdr.dw_osd_frame = hdr.dw_osd_frame.wrapping_add(1);
                }
            }
        }
        if let Some(v) = self.view.take() {
            unsafe { let _ = UnmapViewOfFile(v); }
        }
        if let Some(h) = self.handle.take() {
            unsafe { let _ = CloseHandle(h); }
        }
        self.claimed_slot = None;
    }

    pub fn update(
        &mut self,
        pinned: &[&SensorReading],
        enabled: bool,
        temp_unit: TemperatureUnit,
    ) -> RtssStatus {
        if !enabled {
            self.clear_and_disconnect();
            return RtssStatus {
                enabled: false,
                rtss_detected: false,
                active: false,
                items_pushed: 0,
                slot_index: None,
            };
        }

        if !self.try_connect() {
            return RtssStatus {
                enabled: true,
                rtss_detected: false,
                active: false,
                items_pushed: 0,
                slot_index: None,
            };
        }

        let Some(v) = self.view else {
            return RtssStatus::default();
        };

        // Format unlimited pinned sensors with RTSS color tags
        let mut text = String::from("<C0=38BDF8><C0>HWForge Pro<C>\n");
        for r in pinned {
            text.push_str(&format!(
                "{}: <C0>{}<C>\n",
                r.label,
                r.format_val_with_unit(r.current, temp_unit)
            ));
        }

        unsafe {
            let base = v.Value as *mut u8;
            let hdr = &mut *(base as *mut RtssHeader);
            if hdr.dw_signature != RTSS_SIGNATURE {
                self.clear_and_disconnect();
                return RtssStatus {
                    enabled: true,
                    rtss_detected: false,
                    active: false,
                    items_pushed: 0,
                    slot_index: None,
                };
            }

            // Find our existing slot or first free slot (slot 0 is reserved by RTSS itself)
            let mut chosen = None;
            for pass in 0..2 {
                for slot in 1..hdr.dw_osd_arr_size {
                    let entry = base.add(
                        hdr.dw_osd_arr_offset as usize
                            + (slot as usize) * (hdr.dw_osd_entry_size as usize),
                    );
                    let owner_slice = std::slice::from_raw_parts(entry.add(256), 256);
                    let owner_end = owner_slice.iter().position(|&b| b == 0).unwrap_or(256);
                    let owner = &owner_slice[..owner_end];

                    if (pass == 0 && owner == RTSS_OWNER_NAME) || (pass == 1 && owner.is_empty()) {
                        // Write szOSDOwner at offset 256
                        let owner_dst = std::slice::from_raw_parts_mut(entry.add(256), 256);
                        owner_dst.fill(0);
                        owner_dst[..RTSS_OWNER_NAME.len()].copy_from_slice(RTSS_OWNER_NAME);

                        // Write szOSD (256B) + szOSDEx (4096B at offset 512 if entry supports it)
                        let bytes = text.as_bytes();
                        if hdr.dw_osd_entry_size >= 512 + 4096 {
                            let ex_dst = std::slice::from_raw_parts_mut(entry.add(512), 4096);
                            let n = bytes.len().min(4095);
                            ex_dst[..n].copy_from_slice(&bytes[..n]);
                            ex_dst[n] = 0;
                        }
                        let short_dst = std::slice::from_raw_parts_mut(entry, 256);
                        let ns = bytes.len().min(255);
                        short_dst[..ns].copy_from_slice(&bytes[..ns]);
                        short_dst[ns] = 0;

                        hdr.dw_osd_frame = hdr.dw_osd_frame.wrapping_add(1);
                        chosen = Some(slot);
                        break;
                    }
                }
                if chosen.is_some() {
                    break;
                }
            }
            self.claimed_slot = chosen;

            RtssStatus {
                enabled: true,
                rtss_detected: true,
                active: chosen.is_some(),
                items_pushed: if chosen.is_some() { pinned.len() } else { 0 },
                slot_index: chosen,
            }
        }
    }
}
