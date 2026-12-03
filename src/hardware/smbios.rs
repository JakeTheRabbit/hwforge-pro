use crate::model::{BiosInfo, MemoryDimm, MemoryInfo, MotherboardInfo};
use windows::Win32::System::SystemInformation::{
    GetSystemFirmwareTable, GlobalMemoryStatusEx, FIRMWARE_TABLE_PROVIDER, MEMORYSTATUSEX,
};

#[derive(Debug, Default)]
pub struct SmbiosData {
    pub bios: BiosInfo,
    pub motherboard: MotherboardInfo,
    pub memory: MemoryInfo,
    pub cpu_socket: Option<String>,
    pub cpu_max_mhz: u32,
    pub cpu_ext_mhz: u32,
}

/// Reads and parses raw SMBIOS tables directly from Windows firmware table API
/// (`GetSystemFirmwareTable('RSMB', 0)`). Works without Administrator privileges!
pub fn parse_smbios() -> SmbiosData {
    let mut result = SmbiosData::default();

    // Always grab OS total physical RAM via GlobalMemoryStatusEx
    unsafe {
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut ms).is_ok() {
            result.memory.total_physical_bytes = ms.ullTotalPhys;
        }
    }

    let raw = match read_rsmb_table() {
        Some(b) if b.len() >= 8 => b,
        _ => return result,
    };

    let major = raw[1];
    let minor = raw[2];
    result.bios.smbios_version = format!("{major}.{minor}");

    let table_len = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]) as usize;
    let table_end = (8 + table_len).min(raw.len());
    let data = &raw[8..table_end];

    let mut pos = 0usize;
    while pos + 4 <= data.len() {
        let stype = data[pos];
        let slen = data[pos + 1] as usize;
        if slen < 4 || pos + slen > data.len() {
            break;
        }
        let formatted = &data[pos..pos + slen];

        // Extract null-terminated strings following the formatted section
        let mut str_pos = pos + slen;
        let mut strings: Vec<String> = Vec::new();
        while str_pos < data.len() {
            if data[str_pos] == 0 {
                str_pos += 1;
                if strings.is_empty() && str_pos < data.len() && data[str_pos] == 0 {
                    str_pos += 1;
                }
                break;
            }
            let start = str_pos;
            while str_pos < data.len() && data[str_pos] != 0 {
                str_pos += 1;
            }
            let s = String::from_utf8_lossy(&data[start..str_pos])
                .trim()
                .to_string();
            strings.push(s);
            if str_pos < data.len() {
                str_pos += 1; // skip NUL
            }
        }

        let get_str = |idx: u8| -> String {
            if idx == 0 {
                return String::new();
            }
            strings
                .get((idx - 1) as usize)
                .cloned()
                .unwrap_or_default()
        };

        match stype {
            0 => {
                // BIOS Information
                if slen >= 0x12 {
                    result.bios.vendor = get_str(formatted[4]);
                    result.bios.version = get_str(formatted[5]);
                    result.bios.release_date = get_str(formatted[8]);
                    let rom_size_byte = formatted[9] as u32;
                    result.bios.rom_size_kb = (rom_size_byte + 1) * 64;
                    if slen >= 0x14 {
                        // Characteristics Extension Byte 2 bit 3 = UEFI supported
                        result.bios.uefi_supported = (formatted[0x13] & (1 << 3)) != 0;
                    }
                }
            }
            1 => {
                // System Information
                if slen >= 0x08 {
                    result.motherboard.system_manufacturer = get_str(formatted[4]);
                    result.motherboard.system_product = get_str(formatted[5]);
                }
                if slen >= 0x1A {
                    result.motherboard.system_sku = get_str(formatted[0x19]);
                }
            }
            2 => {
                // Baseboard Information
                if slen >= 0x08 {
                    result.motherboard.manufacturer = get_str(formatted[4]);
                    result.motherboard.product = get_str(formatted[5]);
                    result.motherboard.version = get_str(formatted[6]);
                    result.motherboard.serial_number = get_str(formatted[7]);
                }
            }
            3 => {
                // System Enclosure / Chassis
                if slen >= 0x06 {
                    let chassis_code = formatted[5] & 0x7F;
                    result.motherboard.chassis_type = decode_chassis_type(chassis_code).to_string();
                }
            }
            4 => {
                // Processor Information
                if slen >= 0x1A {
                    let sock = get_str(formatted[4]);
                    if !sock.is_empty() && result.cpu_socket.is_none() {
                        result.cpu_socket = Some(sock);
                    }
                    let ext_clk = u16::from_le_bytes([formatted[0x12], formatted[0x13]]) as u32;
                    let max_spd = u16::from_le_bytes([formatted[0x14], formatted[0x15]]) as u32;
                    if ext_clk > 0 {
                        result.cpu_ext_mhz = ext_clk;
                    }
                    if max_spd > 0 {
                        result.cpu_max_mhz = max_spd;
                    }
                }
            }
            16 => {
                // Physical Memory Array
                if slen >= 0x0F {
                    let max_kb = u32::from_le_bytes([
                        formatted[7],
                        formatted[8],
                        formatted[9],
                        formatted[10],
                    ]);
                    if max_kb != 0x8000_0000 {
                        result.memory.max_capacity_gb = (max_kb as u64) / (1024 * 1024);
                    } else if slen >= 0x17 {
                        let ext_bytes = u64::from_le_bytes([
                            formatted[0x0F],
                            formatted[0x10],
                            formatted[0x11],
                            formatted[0x12],
                            formatted[0x13],
                            formatted[0x14],
                            formatted[0x15],
                            formatted[0x16],
                        ]);
                        result.memory.max_capacity_gb = ext_bytes / (1024 * 1024 * 1024);
                    }
                    let slots = u16::from_le_bytes([formatted[0x0D], formatted[0x0E]]) as usize;
                    result.memory.slots_total += slots;
                }
            }
            17 => {
                // Memory Device (DIMM)
                if slen >= 0x15 {
                    let total_width = u16::from_le_bytes([formatted[8], formatted[9]]);
                    let data_width = u16::from_le_bytes([formatted[10], formatted[11]]);
                    let raw_size = u16::from_le_bytes([formatted[12], formatted[13]]);
                    let size_mb: u64 = if raw_size == 0 || raw_size == 0xFFFF {
                        0
                    } else if raw_size == 0x7FFF && slen >= 0x20 {
                        u32::from_le_bytes([
                            formatted[0x1C],
                            formatted[0x1D],
                            formatted[0x1E],
                            formatted[0x1F],
                        ]) as u64
                    } else if (raw_size & 0x8000) != 0 {
                        // In KB
                        ((raw_size & 0x7FFF) as u64) / 1024
                    } else {
                        raw_size as u64
                    };

                    let form_factor = decode_form_factor(formatted[0x0E]).to_string();
                    let locator = get_str(formatted[0x10]);
                    let bank_locator = get_str(formatted[0x11]);
                    let memory_type = decode_memory_type(formatted[0x12]).to_string();

                    let mut rated_speed = if slen >= 0x17 {
                        u16::from_le_bytes([formatted[0x15], formatted[0x16]]) as u32
                    } else {
                        0
                    };
                    let manufacturer = if slen >= 0x18 { get_str(formatted[0x17]) } else { String::new() };
                    let serial_number = if slen >= 0x19 { get_str(formatted[0x18]) } else { String::new() };
                    let part_number = if slen >= 0x1B { get_str(formatted[0x1A]) } else { String::new() };

                    let mut configured_speed = if slen >= 0x22 {
                        u16::from_le_bytes([formatted[0x20], formatted[0x21]]) as u32
                    } else {
                        0
                    };
                    let voltage_mv = if slen >= 0x28 {
                        u16::from_le_bytes([formatted[0x26], formatted[0x27]]) as u32
                    } else {
                        0
                    };

                    // SMBIOS 3.3+ extended speed fields if 0xFFFF
                    if rated_speed == 0xFFFF && slen >= 0x58 {
                        rated_speed = u32::from_le_bytes([
                            formatted[0x54],
                            formatted[0x55],
                            formatted[0x56],
                            formatted[0x57],
                        ]);
                    }
                    if configured_speed == 0xFFFF && slen >= 0x5C {
                        configured_speed = u32::from_le_bytes([
                            formatted[0x58],
                            formatted[0x59],
                            formatted[0x5A],
                            formatted[0x5B],
                        ]);
                    }
                    if configured_speed == 0 {
                        configured_speed = rated_speed;
                    }

                    result.memory.dimms.push(MemoryDimm {
                        locator,
                        bank_locator,
                        size_mb,
                        memory_type,
                        form_factor,
                        rated_speed_mts: rated_speed,
                        configured_speed_mts: configured_speed,
                        voltage_mv,
                        manufacturer,
                        part_number,
                        serial_number,
                        data_width_bits: if data_width == 0xFFFF { 0 } else { data_width },
                        total_width_bits: if total_width == 0xFFFF { 0 } else { total_width },
                    });
                }
            }
            127 => break, // End-of-table
            _ => {}
        }

        pos = str_pos;
    }

    // Summarize memory info + XMP/EXPO diagnostic
    let populated: Vec<&MemoryDimm> = result.memory.dimms.iter().filter(|d| d.size_mb > 0).collect();
    result.memory.slots_used = populated.len();
    if result.memory.slots_total < result.memory.dimms.len() {
        result.memory.slots_total = result.memory.dimms.len();
    }
    result.memory.total_smbios_bytes = populated.iter().map(|d| d.size_mb * 1024 * 1024).sum();
    if let Some(first) = populated.first() {
        result.memory.memory_type = first.memory_type.clone();
    }
    result.memory.configured_speed_mts = populated
        .iter()
        .map(|d| d.configured_speed_mts)
        .filter(|&s| s > 0)
        .min()
        .unwrap_or(0);
    result.memory.max_rated_speed_mts = populated
        .iter()
        .map(|d| d.rated_speed_mts)
        .max()
        .unwrap_or(0);

    if result.memory.configured_speed_mts > 0
        && result.memory.max_rated_speed_mts > result.memory.configured_speed_mts + 200
    {
        result.memory.xmp_warning = Some(format!(
            "RAM running at {} MT/s while DIMMs support up to {} MT/s — check BIOS XMP/EXPO or mismatched DIMM kit!",
            result.memory.configured_speed_mts, result.memory.max_rated_speed_mts
        ));
    }

    result
}

fn read_rsmb_table() -> Option<Vec<u8>> {
    // 'RSMB' signature in little-endian u32
    let provider = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));
    unsafe {
        let needed = GetSystemFirmwareTable(provider, 0, None);
        if needed == 0 {
            return None;
        }
        let mut buf = vec![0u8; needed as usize];
        let written = GetSystemFirmwareTable(provider, 0, Some(&mut buf));
        if written == 0 {
            return None;
        }
        buf.truncate(written as usize);
        Some(buf)
    }
}

fn decode_memory_type(code: u8) -> &'static str {
    match code {
        0x12 => "DDR",
        0x13 => "DDR2",
        0x14 => "DDR2 FB-DIMM",
        0x18 => "DDR3",
        0x1A => "DDR4",
        0x1B => "LPDDR",
        0x1C => "LPDDR2",
        0x1D => "LPDDR3",
        0x1E => "LPDDR4",
        0x22 => "DDR5",
        0x23 => "LPDDR5",
        _ => "RAM",
    }
}

fn decode_form_factor(code: u8) -> &'static str {
    match code {
        0x09 => "DIMM",
        0x0C => "RIMM",
        0x0D => "SO-DIMM",
        0x0E => "SRIMM",
        0x0F => "FB-DIMM",
        0x10 => "Die",
        _ => "Other",
    }
}

fn decode_chassis_type(code: u8) -> &'static str {
    match code {
        3 => "Desktop",
        4 => "Low Profile Desktop",
        6 => "Mini Tower",
        7 => "Tower",
        8 => "Portable",
        9 => "Laptop",
        10 => "Notebook",
        13 => "All in One",
        14 => "Sub Notebook",
        17 => "Main Server Chassis",
        23 => "Rack Mount Chassis",
        30 => "Tablet",
        31 => "Convertible",
        35 => "Mini PC",
        _ => "Desktop / System",
    }
}
