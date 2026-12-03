use crate::model::SystemInventory;
use egui::{Color32, RichText, Ui};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TreeNode {
    Computer,
    Cpu,
    Motherboard,
    Memory,
    Dimm(usize),
    Gpu(usize),
    Monitor(usize),
    Drive(usize),
    Volume(usize),
    Network(usize),
    PciBus,
    PciDevice(usize),
    UsbBus,
    UsbDevice(usize),
    Audio,
    Os,
}

pub struct TreeState {
    pub selected: TreeNode,
    pub filter: String,
}

impl Default for TreeState {
    fn default() -> Self {
        Self {
            selected: TreeNode::Cpu,
            filter: String::new(),
        }
    }
}

pub fn render_tree(ui: &mut Ui, inv: &SystemInventory, state: &mut TreeState) {
    egui::SidePanel::left("hw_tree_panel")
        .resizable(true)
        .default_width(270.0)
        .min_width(200.0)
        .show_inside(ui, |ui| {
            ui.heading(RichText::new("Hardware Tree").size(14.0));
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.selectable_value(&mut state.selected, TreeNode::Computer, format!("🖥 {}", inv.computer_name));

                egui::CollapsingHeader::new("⚙ Central Processor(s)").default_open(true).show(ui, |ui| {
                    ui.selectable_value(&mut state.selected, TreeNode::Cpu, &inv.cpu.brand);
                });

                ui.selectable_value(&mut state.selected, TreeNode::Motherboard, format!("🔌 Motherboard: {}", inv.motherboard.product));

                egui::CollapsingHeader::new("🧠 Memory").default_open(true).show(ui, |ui| {
                    ui.selectable_value(&mut state.selected, TreeNode::Memory, format!("Summary ({:.1} GB)", inv.memory.total_physical_bytes as f64 / 1073741824.0));
                    for (i, d) in inv.memory.dimms.iter().enumerate() {
                        let lbl = if d.size_mb > 0 {
                            format!("{} ({} GB {})", d.locator, d.size_mb / 1024, d.memory_type)
                        } else {
                            format!("{} (Empty)", d.locator)
                        };
                        ui.selectable_value(&mut state.selected, TreeNode::Dimm(i), lbl);
                    }
                });

                egui::CollapsingHeader::new("🎮 Video Adapters").default_open(true).show(ui, |ui| {
                    for (i, g) in inv.gpus.iter().enumerate() {
                        ui.selectable_value(&mut state.selected, TreeNode::Gpu(i), &g.name);
                    }
                });

                egui::CollapsingHeader::new("🖵 Monitors (EDID)").default_open(true).show(ui, |ui| {
                    for (i, m) in inv.monitors.iter().enumerate() {
                        ui.selectable_value(&mut state.selected, TreeNode::Monitor(i), &m.name);
                    }
                });

                egui::CollapsingHeader::new("💾 Storage Drives").default_open(true).show(ui, |ui| {
                    for (i, d) in inv.drives.iter().enumerate() {
                        ui.selectable_value(&mut state.selected, TreeNode::Drive(i), &d.model);
                    }
                    for (i, v) in inv.volumes.iter().enumerate() {
                        ui.selectable_value(&mut state.selected, TreeNode::Volume(i), format!("Volume {} {}", v.mount_point, v.label));
                    }
                });

                egui::CollapsingHeader::new("🌐 Network Adapters").default_open(false).show(ui, |ui| {
                    for (i, n) in inv.network_adapters.iter().enumerate() {
                        let dot = if n.is_up { "● " } else { "○ " };
                        ui.selectable_value(&mut state.selected, TreeNode::Network(i), format!("{dot}{}", n.name));
                    }
                });

                egui::CollapsingHeader::new(format!("🚌 PCI / PCIe Bus ({})", inv.pci_devices.len())).default_open(false).show(ui, |ui| {
                    ui.selectable_value(&mut state.selected, TreeNode::PciBus, "All PCI/PCIe Devices");
                    for (i, d) in inv.pci_devices.iter().enumerate() {
                        ui.selectable_value(&mut state.selected, TreeNode::PciDevice(i), &d.name);
                    }
                });

                egui::CollapsingHeader::new(format!("🔌 USB Devices ({})", inv.usb_devices.len())).default_open(false).show(ui, |ui| {
                    ui.selectable_value(&mut state.selected, TreeNode::UsbBus, "All USB Devices");
                    for (i, d) in inv.usb_devices.iter().enumerate() {
                        ui.selectable_value(&mut state.selected, TreeNode::UsbDevice(i), &d.name);
                    }
                });

                ui.selectable_value(&mut state.selected, TreeNode::Audio, format!("🔊 Audio Devices ({})", inv.audio_devices.len()));

                ui.selectable_value(&mut state.selected, TreeNode::Os, "🪟 OS, Security & Power");
            });
        });

    egui::CentralPanel::default().show_inside(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Filter properties:");
            ui.text_edit_singleline(&mut state.filter);
        });
        ui.separator();

        let rows = properties_for_node(inv, &state.selected);
        let q = state.filter.trim().to_lowercase();

        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("hw_props_grid")
                .num_columns(2)
                .striped(true)
                .min_col_width(200.0)
                .spacing([16.0, 6.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Property").strong().color(Color32::from_rgb(56, 189, 248)));
                    ui.label(RichText::new("Value").strong().color(Color32::from_rgb(56, 189, 248)));
                    ui.end_row();

                    for (k, v) in rows {
                        if !q.is_empty() && !k.to_lowercase().contains(&q) && !v.to_lowercase().contains(&q) {
                            continue;
                        }
                        ui.label(RichText::new(k).strong());
                        ui.label(RichText::new(v).monospace());
                        ui.end_row();
                    }
                });
        });
    });
}

fn properties_for_node(inv: &SystemInventory, node: &TreeNode) -> Vec<(String, String)> {
    let mut r = Vec::new();
    let mut p = |k: &str, v: String| r.push((k.to_string(), v));

    match *node {
        TreeNode::Computer => {
            p("Computer Name", inv.computer_name.clone());
            p("System Manufacturer", inv.motherboard.system_manufacturer.clone());
            p("System Product", inv.motherboard.system_product.clone());
            p("Chassis Type", inv.motherboard.chassis_type.clone());
            p("Operating System", format!("{} (Build {})", inv.os.os_name, inv.os.build_number));
            p("CPU", inv.cpu.brand.clone());
            p("Memory Total", format!("{:.2} GB ({} DIMMs)", inv.memory.total_physical_bytes as f64 / 1073741824.0, inv.memory.slots_used));
            p("GPUs Detected", inv.gpus.len().to_string());
            p("Storage Drives", inv.drives.len().to_string());
            p("Elevated Privileges", if inv.is_elevated { "Administrator".into() } else { "Standard User".into() });
        }
        TreeNode::Cpu => {
            p("Processor Brand", inv.cpu.brand.clone());
            p("Vendor ID", inv.cpu.vendor.clone());
            p("Socket Designation", inv.cpu.socket.clone());
            p("Family / Model / Stepping", format!("{} / {} (0x{:X}) / {}", inv.cpu.family, inv.cpu.model, inv.cpu.model, inv.cpu.stepping));
            p("Physical Cores", inv.cpu.physical_cores.to_string());
            p("Logical Processors", inv.cpu.logical_processors.to_string());
            p("Hybrid Architecture", if inv.cpu.is_hybrid { format!("Yes ({} P-Cores + {} E-Cores)", inv.cpu.performance_cores, inv.cpu.efficiency_cores) } else { "No (Homogeneous)".into() });
            p("Base Clock", format!("{} MHz", inv.cpu.base_clock_mhz));
            p("Max Boost Clock", format!("{} MHz", inv.cpu.max_clock_mhz));
            p("Bus / Reference Clock", format!("{} MHz", inv.cpu.external_clock_mhz));
            p("L1 Data Cache (Total)", format!("{} KB", inv.cpu.l1_data_kb));
            p("L1 Instruction Cache (Total)", format!("{} KB", inv.cpu.l1_inst_kb));
            p("L2 Cache (Total)", format!("{} KB ({:.1} MB)", inv.cpu.l2_total_kb, inv.cpu.l2_total_kb as f64 / 1024.0));
            p("L3 Cache (Total)", format!("{} KB ({:.1} MB)", inv.cpu.l3_total_kb, inv.cpu.l3_total_kb as f64 / 1024.0));
            p("Hardware Virtualization", if inv.cpu.virtualization_supported { "Supported (VMX/SVM)".into() } else { "Not Detected".into() });
            p("Instruction Sets (CPUID)", inv.cpu.instruction_sets.join(", "));
        }
        TreeNode::Motherboard => {
            p("Manufacturer", inv.motherboard.manufacturer.clone());
            p("Product / Model", inv.motherboard.product.clone());
            p("Version / Revision", inv.motherboard.version.clone());
            p("Serial Number", inv.motherboard.serial_number.clone());
            p("BIOS Vendor", inv.bios.vendor.clone());
            p("BIOS Version", inv.bios.version.clone());
            p("BIOS Release Date", inv.bios.release_date.clone());
            p("BIOS ROM Size", format!("{} KB", inv.bios.rom_size_kb));
            p("UEFI Boot Capable", if inv.bios.uefi_supported { "Yes".into() } else { "No".into() });
            p("SMBIOS Table Version", inv.bios.smbios_version.clone());
        }
        TreeNode::Memory => {
            p("OS Usable Physical RAM", format!("{:.2} GB ({} MB)", inv.memory.total_physical_bytes as f64 / 1073741824.0, inv.memory.total_physical_bytes / (1024 * 1024)));
            p("SMBIOS Installed Total", format!("{:.2} GB", inv.memory.total_smbios_bytes as f64 / 1073741824.0));
            p("Board Max Capacity", format!("{} GB", inv.memory.max_capacity_gb));
            p("Memory Type", inv.memory.memory_type.clone());
            p("Populated Slots", format!("{} / {}", inv.memory.slots_used, inv.memory.slots_total));
            p("Configured Speed", format!("{} MT/s", inv.memory.configured_speed_mts));
            p("Max Rated DIMM Speed", format!("{} MT/s", inv.memory.max_rated_speed_mts));
            if let Some(ref w) = inv.memory.xmp_warning {
                p("XMP/EXPO Diagnostic", w.clone());
            }
        }
        TreeNode::Dimm(i) => {
            if let Some(d) = inv.memory.dimms.get(i) {
                p("Device Locator", d.locator.clone());
                p("Bank Locator", d.bank_locator.clone());
                p("Size", if d.size_mb > 0 { format!("{} MB ({} GB)", d.size_mb, d.size_mb / 1024) } else { "Empty".into() });
                p("Memory Type", d.memory_type.clone());
                p("Form Factor", d.form_factor.clone());
                p("Manufacturer", d.manufacturer.clone());
                p("Part Number", d.part_number.clone());
                p("Serial Number", d.serial_number.clone());
                p("Rated Speed", format!("{} MT/s", d.rated_speed_mts));
                p("Configured Speed", format!("{} MT/s", d.configured_speed_mts));
                p("Configured Voltage", format!("{} mV ({:.2} V)", d.voltage_mv, d.voltage_mv as f64 / 1000.0));
                p("Bus Width (Data / Total)", format!("{} / {} bits", d.data_width_bits, d.total_width_bits));
            }
        }
        TreeNode::Gpu(i) => {
            if let Some(g) = inv.gpus.get(i) {
                p("Adapter Name", g.name.clone());
                p("Vendor", format!("{} (0x{:04X})", g.vendor, g.vendor_id));
                p("PCI Device ID", format!("0x{:04X}", g.device_id));
                p("Dedicated VRAM", format!("{} MB ({:.1} GB)", g.dedicated_vram_mb, g.dedicated_vram_mb as f64 / 1024.0));
                p("Shared System Memory", format!("{} MB", g.shared_memory_mb));
                p("NVML Telemetry Backend", if g.nvml_available { "Active (Direct nvml.dll)".into() } else { "Not Available (DXGI only)".into() });
                p("Driver Version", g.driver_version.clone());
                p("VBIOS Version", g.vbios_version.clone());
                if let (Some(cg), Some(mg)) = (g.pcie_gen_current, g.pcie_gen_max) {
                    p("PCIe Link Generation", format!("Gen{cg} (Max Gen{mg})"));
                }
                if let (Some(cw), Some(mw)) = (g.pcie_width_current, g.pcie_width_max) {
                    p("PCIe Link Width", format!("x{cw} (Max x{mw})"));
                }
                if let Some(pl) = g.power_limit_default_w {
                    p("Power Limit (Enforced)", format!("{pl:.1} W"));
                }
                if let Some(pm) = g.power_limit_max_w {
                    p("Power Limit (Hardware Max)", format!("{pm:.1} W"));
                }
                if let Some(ref sm) = g.cuda_compute {
                    p("CUDA Compute Capability", sm.clone());
                }
            }
        }
        TreeNode::Monitor(i) => {
            if let Some(m) = inv.monitors.get(i) {
                p("Monitor Name (EDID)", m.name.clone());
                p("Display Device", m.device_name.clone());
                p("Manufacturer PNP ID", m.manufacturer_id.clone());
                p("Serial Number", m.serial.clone());
                if let Some(y) = m.manufacture_year {
                    p("Manufacture Year", y.to_string());
                }
                p("Active Mode", format!("{} x {} @ {} Hz ({}-bit)", m.width_px, m.height_px, m.refresh_hz, m.bits_per_pixel));
                if let (Some(w), Some(h)) = (m.physical_width_mm, m.physical_height_mm) {
                    p("Physical Panel Size", format!("{w} mm x {h} mm"));
                }
                if let Some(d) = m.diagonal_inches {
                    p("Diagonal Size", format!("{d:.1} inches"));
                }
                if let Some(ppi) = m.ppi {
                    p("Pixel Density", format!("{ppi:.1} PPI"));
                }
                p("Primary Display", if m.is_primary { "Yes".into() } else { "No".into() });
            }
        }
        TreeNode::Drive(i) => {
            if let Some(d) = inv.drives.get(i) {
                p("Drive Index", format!("PhysicalDrive{}", d.index));
                p("Model", d.model.clone());
                p("Bus / Protocol", d.bus_type.clone());
                p("Media Type", d.media_type.clone());
                p("Capacity", format!("{:.2} GB ({:.2} GiB)", d.size_bytes as f64 / 1e9, d.size_bytes as f64 / 1073741824.0));
                p("Serial Number", d.serial.clone());
                p("Firmware Revision", d.firmware.clone());
                p("Health Status", d.health_status.clone());
                if let Some(t) = d.temperature_c { p("NVMe Composite Temp", format!("{t:.1} °C")); }
                if let Some(w) = d.wear_percent { p("NVMe Percentage Used", format!("{w}% (Life Remaining: {}%)", 100u8.saturating_sub(w))); }
                if let Some(sp) = d.available_spare_percent { p("Available Spare", format!("{sp}%")); }
                if let Some(poh) = d.power_on_hours { p("Power-On Hours", format!("{poh} h")); }
                if let Some(rd) = d.data_read_gb { p("Total Host Data Read", format!("{rd:.1} GB")); }
                if let Some(wr) = d.data_written_gb { p("Total Host Data Written", format!("{wr:.1} GB")); }
                if let Some(er) = d.read_errors { p("Media & Integrity Errors", er.to_string()); }
            }
        }
        TreeNode::Volume(i) => {
            if let Some(v) = inv.volumes.get(i) {
                p("Mount Point", v.mount_point.clone());
                p("Volume Label", v.label.clone());
                p("Filesystem", v.filesystem.clone());
                p("Total Size", format!("{:.2} GB", v.total_bytes as f64 / 1073741824.0));
                p("Free Space", format!("{:.2} GB", v.free_bytes as f64 / 1073741824.0));
            }
        }
        TreeNode::Network(i) => {
            if let Some(n) = inv.network_adapters.get(i) {
                p("Adapter Alias", n.name.clone());
                p("Hardware Description", n.description.clone());
                p("Type", n.adapter_type.clone());
                p("Status", if n.is_up { "Connected (Up)".into() } else { "Disconnected".into() });
                p("Link Speed", format!("{} Mbps", n.link_speed_mbps));
                p("MAC Address", n.mac_address.clone());
                p("IPv4 Addresses", n.ipv4_addresses.join(", "));
                p("IPv6 Addresses", n.ipv6_addresses.join(", "));
            }
        }
        TreeNode::PciBus => {
            for d in &inv.pci_devices {
                p(&format!("[{}] {}", d.class, d.name), format!("{} ({}:{}) • {}", d.vendor_name, d.vendor_id, d.device_id, d.location));
            }
        }
        TreeNode::PciDevice(i) => {
            if let Some(d) = inv.pci_devices.get(i) {
                p("Device Name", d.name.clone());
                p("Vendor", format!("{} ({})", d.vendor_name, d.vendor_id));
                p("Device ID", d.device_id.clone());
                p("Device Class", d.class.clone());
                p("PCI Bus Location", d.location.clone());
                p("Kernel Driver Service", d.driver_service.clone());
                p("Hardware ID", d.hardware_id.clone());
            }
        }
        TreeNode::UsbBus => {
            for d in &inv.usb_devices {
                p(&format!("[{}] {}", d.class, d.name), format!("{} ({}:{})", d.vendor_name, d.vendor_id, d.product_id));
            }
        }
        TreeNode::UsbDevice(i) => {
            if let Some(d) = inv.usb_devices.get(i) {
                p("Device Name", d.name.clone());
                p("Vendor", format!("{} ({})", d.vendor_name, d.vendor_id));
                p("Product ID", d.product_id.clone());
                p("Manufacturer", d.manufacturer.clone());
                p("Class", d.class.clone());
                p("Driver Service", d.service.clone());
            }
        }
        TreeNode::Audio => {
            for a in &inv.audio_devices {
                p(&a.name, format!("{} • Driver {} ({})", a.provider, a.driver_version, a.driver_date));
            }
        }
        TreeNode::Os => {
            p("Operating System", inv.os.os_name.clone());
            p("Build Number", inv.os.build_number.clone());
            p("Kernel", inv.os.kernel_version.clone());
            p("Architecture", inv.os.architecture.clone());
            p("UEFI Secure Boot", match inv.os.secure_boot { Some(true) => "Enabled", Some(false) => "Disabled", None => "Unknown" }.into());
            p("VBS / Core Isolation", match inv.os.vbs_enabled { Some(true) => "Enabled", Some(false) => "Disabled", None => "Unknown" }.into());
            p("Power Source", inv.os.power_plan.clone());
            p("Battery Present", if inv.os.battery_present { format!("Yes ({}%)", inv.os.battery_percent.unwrap_or(0)) } else { "No (Desktop)".into() });
        }
    }
    r
}
