use crate::model::{CoreTopologyEntry, CpuInfo};
use std::arch::x86_64::{__cpuid, __cpuid_count};
use std::collections::HashSet;
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, RelationCache, RelationProcessorCore,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows::core::PCWSTR;

pub fn collect_cpu_info(smbios_socket: Option<&str>, smbios_max_mhz: u32, smbios_ext_mhz: u32) -> CpuInfo {
    let mut info = CpuInfo::default();

    // 1. CPUID Vendor & Brand & Family/Model/Stepping & ISA Flags
    {
        let leaf0 = __cpuid(0);
        let max_leaf = leaf0.eax;
        let mut vendor_bytes = [0u8; 12];
        vendor_bytes[0..4].copy_from_slice(&leaf0.ebx.to_le_bytes());
        vendor_bytes[4..8].copy_from_slice(&leaf0.edx.to_le_bytes());
        vendor_bytes[8..12].copy_from_slice(&leaf0.ecx.to_le_bytes());
        info.vendor = String::from_utf8_lossy(&vendor_bytes).trim().to_string();

        if max_leaf >= 1 {
            let leaf1 = __cpuid(1);
            let stepping = leaf1.eax & 0xF;
            let base_model = (leaf1.eax >> 4) & 0xF;
            let base_family = (leaf1.eax >> 8) & 0xF;
            let ext_model = (leaf1.eax >> 16) & 0xF;
            let ext_family = (leaf1.eax >> 20) & 0xFF;

            info.stepping = stepping;
            info.family = if base_family == 0xF {
                base_family + ext_family
            } else {
                base_family
            };
            info.model = if base_family == 0x6 || base_family == 0xF {
                (ext_model << 4) | base_model
            } else {
                base_model
            };

            let mut isa = Vec::new();
            let edx = leaf1.edx;
            let ecx = leaf1.ecx;
            if edx & (1 << 23) != 0 { isa.push("MMX"); }
            if edx & (1 << 25) != 0 { isa.push("SSE"); }
            if edx & (1 << 26) != 0 { isa.push("SSE2"); }
            if ecx & (1 << 0) != 0 { isa.push("SSE3"); }
            if ecx & (1 << 1) != 0 { isa.push("PCLMULQDQ"); }
            if ecx & (1 << 5) != 0 { isa.push("VMX"); info.virtualization_supported = true; }
            if ecx & (1 << 9) != 0 { isa.push("SSSE3"); }
            if ecx & (1 << 12) != 0 { isa.push("FMA3"); }
            if ecx & (1 << 19) != 0 { isa.push("SSE4.1"); }
            if ecx & (1 << 20) != 0 { isa.push("SSE4.2"); }
            if ecx & (1 << 23) != 0 { isa.push("POPCNT"); }
            if ecx & (1 << 25) != 0 { isa.push("AES-NI"); }
            if ecx & (1 << 28) != 0 { isa.push("AVX"); }
            if ecx & (1 << 29) != 0 { isa.push("F16C"); }
            if ecx & (1 << 30) != 0 { isa.push("RDRAND"); }

            if max_leaf >= 7 {
                let leaf7 = __cpuid_count(7, 0);
                let ebx7 = leaf7.ebx;
                let ecx7 = leaf7.ecx;
                let edx7 = leaf7.edx;
                if ebx7 & (1 << 3) != 0 { isa.push("BMI1"); }
                if ebx7 & (1 << 5) != 0 { isa.push("AVX2"); }
                if ebx7 & (1 << 8) != 0 { isa.push("BMI2"); }
                if ebx7 & (1 << 16) != 0 { isa.push("AVX-512F"); }
                if ebx7 & (1 << 18) != 0 { isa.push("RDSEED"); }
                if ebx7 & (1 << 19) != 0 { isa.push("ADX"); }
                if ebx7 & (1 << 29) != 0 { isa.push("SHA"); }
                if ecx7 & (1 << 11) != 0 { isa.push("AVX-512 VNNI"); }
                if edx7 & (1 << 15) != 0 {
                    // Intel Hybrid flag
                    info.is_hybrid = true;
                }
            }

            let ext0 = __cpuid(0x8000_0000);
            if ext0.eax >= 0x8000_0001 {
                let ext1 = __cpuid(0x8000_0001);
                if ext1.ecx & (1 << 2) != 0 {
                    isa.push("SVM");
                    info.virtualization_supported = true;
                }
                if ext1.edx & (1 << 29) != 0 {
                    isa.push("x86-64");
                }
            }
            if ext0.eax >= 0x8000_0004 {
                let mut brand_bytes = [0u8; 48];
                for (idx, leaf_id) in [0x8000_0002u32, 0x8000_0003, 0x8000_0004].iter().enumerate() {
                    let r = __cpuid(*leaf_id);
                    let base = idx * 16;
                    brand_bytes[base..base + 4].copy_from_slice(&r.eax.to_le_bytes());
                    brand_bytes[base + 4..base + 8].copy_from_slice(&r.ebx.to_le_bytes());
                    brand_bytes[base + 8..base + 12].copy_from_slice(&r.ecx.to_le_bytes());
                    brand_bytes[base + 12..base + 16].copy_from_slice(&r.edx.to_le_bytes());
                }
                let raw = String::from_utf8_lossy(&brand_bytes);
                info.brand = raw.trim_matches('\0').split_whitespace().collect::<Vec<_>>().join(" ");
            }

            if max_leaf >= 0x16 {
                let leaf16 = __cpuid(0x16);
                let base_mhz = leaf16.eax & 0xFFFF;
                let max_mhz = leaf16.ebx & 0xFFFF;
                let bus_mhz = leaf16.ecx & 0xFFFF;
                if base_mhz > 0 { info.base_clock_mhz = base_mhz; }
                if max_mhz > 0 { info.max_clock_mhz = max_mhz; }
                if bus_mhz > 0 { info.external_clock_mhz = bus_mhz; }
            }

            info.instruction_sets = isa.into_iter().map(String::from).collect();
        }
    }

    // Fallback registry clock / brand if needed
    if info.base_clock_mhz == 0 {
        if let Some(mhz) = read_registry_cpu_mhz() {
            info.base_clock_mhz = mhz;
        }
    }
    if info.max_clock_mhz == 0 {
        info.max_clock_mhz = smbios_max_mhz.max(info.base_clock_mhz);
    }
    if info.external_clock_mhz == 0 {
        info.external_clock_mhz = if smbios_ext_mhz > 0 { smbios_ext_mhz } else { 100 };
    }
    info.socket = smbios_socket
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown")
        .to_string();

    // 2. Win32 Topology: physical cores, logical cores, hybrid P/E efficiency classes, caches
    query_topology_and_caches(&mut info);

    if info.logical_processors == 0 {
        info.logical_processors = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1);
    }
    if info.physical_cores == 0 {
        info.physical_cores = info.logical_processors;
    }

    info
}

fn read_registry_cpu_mhz() -> Option<u32> {
    unsafe {
        let path: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0"
            .encode_utf16()
            .collect();
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(path.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let val_name: Vec<u16> = "~MHz\0".encode_utf16().collect();
        let mut val: u32 = 0;
        let mut sz = std::mem::size_of::<u32>() as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            Some(&mut val as *mut u32 as *mut u8),
            Some(&mut sz),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok && val > 0 { Some(val) } else { None }
    }
}

fn query_topology_and_caches(info: &mut CpuInfo) {
    unsafe {
        // Core topology
        let mut len: u32 = 0;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, None, &mut len);
        if len > 0 {
            let mut buf = vec![0u8; len as usize];
            if GetLogicalProcessorInformationEx(
                RelationProcessorCore,
                Some(buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX),
                &mut len,
            )
            .is_ok()
            {
                let mut offset = 0usize;
                let mut core_idx = 0usize;
                let mut eff_classes = HashSet::new();
                let mut raw_entries: Vec<(usize, usize, u8)> = Vec::new();

                while offset < len as usize {
                    let item = &*(buf.as_ptr().add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
                    if item.Size == 0 {
                        break;
                    }
                    let proc_rel = &item.Anonymous.Processor;
                    let eff = proc_rel.EfficiencyClass;
                    eff_classes.insert(eff);

                    let group_count = proc_rel.GroupCount as usize;
                    let group_ptr = proc_rel.GroupMask.as_ptr();
                    for g in 0..group_count {
                        let gm = *group_ptr.add(g);
                        let mut mask = gm.Mask;
                        let mut bit = 0usize;
                        while mask != 0 {
                            if mask & 1 != 0 {
                                let logical = (gm.Group as usize) * 64 + bit;
                                raw_entries.push((logical, core_idx, eff));
                            }
                            mask >>= 1;
                            bit += 1;
                        }
                    }
                    core_idx += 1;
                    offset += item.Size as usize;
                }

                info.physical_cores = core_idx;
                info.logical_processors = raw_entries.len();

                let max_eff = eff_classes.iter().copied().max().unwrap_or(0);
                let min_eff = eff_classes.iter().copied().min().unwrap_or(0);
                if max_eff > min_eff {
                    info.is_hybrid = true;
                }

                raw_entries.sort_by_key(|e| e.0);
                let mut p_cores_set = HashSet::new();
                let mut e_cores_set = HashSet::new();
                let mut p_num = 0usize;
                let mut e_num = 0usize;
                let mut core_label_map = std::collections::HashMap::<usize, String>::new();

                for (logical, core, eff) in raw_entries {
                    let label = if info.is_hybrid {
                        let is_p = eff == max_eff;
                        if is_p {
                            p_cores_set.insert(core);
                            let base = core_label_map.entry(core).or_insert_with(|| {
                                let s = format!("P-Core #{p_num}");
                                p_num += 1;
                                s
                            });
                            format!("{base} (T{logical})")
                        } else {
                            e_cores_set.insert(core);
                            let base = core_label_map.entry(core).or_insert_with(|| {
                                let s = format!("E-Core #{e_num}");
                                e_num += 1;
                                s
                            });
                            format!("{base} (T{logical})")
                        }
                    } else {
                        format!("Core #{core} (T{logical})")
                    };

                    info.core_topology.push(CoreTopologyEntry {
                        logical_index: logical,
                        core_index: core,
                        efficiency_class: eff,
                        label,
                    });
                }

                if info.is_hybrid {
                    info.performance_cores = p_cores_set.len();
                    info.efficiency_cores = e_cores_set.len();
                } else {
                    info.performance_cores = info.physical_cores;
                    info.efficiency_cores = 0;
                }
            }
        }

        // Cache sizes
        let mut cache_len: u32 = 0;
        let _ = GetLogicalProcessorInformationEx(RelationCache, None, &mut cache_len);
        if cache_len > 0 {
            let mut buf = vec![0u8; cache_len as usize];
            if GetLogicalProcessorInformationEx(
                RelationCache,
                Some(buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX),
                &mut cache_len,
            )
            .is_ok()
            {
                let mut offset = 0usize;
                while offset < cache_len as usize {
                    let item = &*(buf.as_ptr().add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
                    if item.Size == 0 {
                        break;
                    }
                    let cache = &item.Anonymous.Cache;
                    let kb = (cache.CacheSize as usize) / 1024;
                    match (cache.Level, cache.Type.0) {
                        (1, 2) => info.l1_data_kb += kb, // CacheData = 2
                        (1, 1) => info.l1_inst_kb += kb, // CacheInstruction = 1
                        (1, 0) => info.l1_data_kb += kb, // CacheUnified = 0
                        (2, _) => info.l2_total_kb += kb,
                        (3, _) => info.l3_total_kb += kb,
                        _ => {}
                    }
                    offset += item.Size as usize;
                }
            }
        }
    }
}
