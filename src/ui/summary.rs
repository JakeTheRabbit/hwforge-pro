use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::ui::help_kb::eli5_badge;
use crate::ui::m3::{m3_card, m3_chip, m3_linear_progress, M3Palette};
use egui::{CornerRadius, Margin, RichText, Stroke, Ui, Vec2};

pub fn render_summary(
    ui: &mut Ui,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    temp_unit: TemperatureUnit,
    p: M3Palette,
) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        // M3 Tonal Diagnostic Banner (XMP/EXPO RAM Speed Check)
        if let Some(ref warn) = inv.memory.xmp_warning {
            egui::Frame::new()
                .fill(p.warning_container)
                .stroke(Stroke::new(1.0_f32, p.warning.gamma_multiply(0.5)))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("⚠ MEMORY DIAGNOSTIC").strong().color(p.warning));
                        eli5_badge(ui, "hw_xmp_expo");
                        ui.label(RichText::new(warn).color(p.on_warning_container));
                    });
                });
            ui.add_space(10.0);
        }

        // Row 1: CPU & GPU M3 Cards
        ui.columns(2, |cols| {
            m3_card(&mut cols[0], p, "CENTRAL PROCESSOR", |ui| {
                ui.label(RichText::new(&inv.cpu.brand).size(18.0).strong().color(p.on_surface));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    m3_chip(ui, &format!("{}C / {}T", inv.cpu.physical_cores, inv.cpu.logical_processors), p.primary_container, p.on_primary_container);
                    if inv.cpu.is_hybrid {
                        m3_chip(ui, &format!("{} P-Cores + {} E-Cores", inv.cpu.performance_cores, inv.cpu.efficiency_cores), p.secondary_container, p.on_secondary_container);
                    }
                    m3_chip(ui, &format!("Socket {}", inv.cpu.socket), p.surface_container_high, p.on_surface_variant);
                    eli5_badge(ui, "hw_cpu_topology");
                });
                ui.add_space(10.0);

                let cpu_util = snap.readings.get("cpu_total_util").map(|r| r.current).unwrap_or(0.0);
                let eff_clk = snap.readings.get("cpu_eff_clock").map(|r| r.current).unwrap_or(inv.cpu.base_clock_mhz as f64);

                m3_linear_progress(ui, p, "Total CPU Utilization", cpu_util, 100.0, &format!("{cpu_util:.1} %"), p.primary);
                m3_linear_progress(
                    ui,
                    p,
                    "Effective Boost Clock",
                    eff_clk,
                    (inv.cpu.max_clock_mhz.max(5000)) as f64,
                    &format!("{eff_clk:.0} MHz (Base {} / Max {})", inv.cpu.base_clock_mhz, inv.cpu.max_clock_mhz),
                    p.tertiary,
                );

                kv_line(ui, p, "Caches", &format!("L1D {} KB • L1I {} KB • L2 {} MB • L3 {} MB",
                    inv.cpu.l1_data_kb, inv.cpu.l1_inst_kb, inv.cpu.l2_total_kb / 1024, inv.cpu.l3_total_kb / 1024));
                kv_line(ui, p, "Signature", &format!("{} • Family {} • Model {} • Stepping {}",
                    inv.cpu.vendor, inv.cpu.family, inv.cpu.model, inv.cpu.stepping));

                // Live Per-Thread Activity Heatmap (M3 Surface Container Highest)
                ui.add_space(8.0);
                ui.label(RichText::new("Live Per-Thread Activity").size(11.0).color(p.on_surface_variant));
                let n = inv.cpu.logical_processors.min(32);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 36.0), egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(rect, 10.0, p.surface_container_low);
                if n > 0 {
                    let gap = 3.0;
                    let w = ((rect.width() - gap * (n as f32 + 1.0)) / n as f32).max(3.0);
                    for i in 0..n {
                        let u = snap.readings.get(&format!("cpu_t{i}_util")).map(|r| r.current).unwrap_or(0.0) as f32;
                        let h = ((u / 100.0) * (rect.height() - 6.0)).max(3.0);
                        let x = rect.left() + gap + i as f32 * (w + gap);
                        let bar = egui::Rect::from_min_max(
                            egui::pos2(x, rect.bottom() - 3.0 - h),
                            egui::pos2(x + w, rect.bottom() - 3.0),
                        );
                        let color = if u > 80.0 {
                            p.error
                        } else if u > 45.0 {
                            p.warning
                        } else {
                            p.primary
                        };
                        painter.rect_filled(bar, 2.5, color);
                    }
                }
            });

            m3_card(&mut cols[1], p, "GRAPHICS PROCESSOR", |ui| {
                if let Some(gpu) = inv.gpus.iter().find(|g| g.nvml_available).or_else(|| inv.gpus.first()) {
                    ui.label(RichText::new(&gpu.name).size(18.0).strong().color(p.on_surface));
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        m3_chip(ui, &gpu.vendor, p.primary_container, p.on_primary_container);
                        m3_chip(ui, &format!("{} MB VRAM", gpu.dedicated_vram_mb), p.secondary_container, p.on_secondary_container);
                        if let (Some(pcie_gen), Some(w)) = (gpu.pcie_gen_current, gpu.pcie_width_current) {
                            m3_chip(ui, &format!("PCIe Gen{pcie_gen} x{w}"), p.surface_container_high, p.on_surface_variant);
                        }
                        if let Some(ref sm) = gpu.cuda_compute {
                            m3_chip(ui, sm, p.surface_container_high, p.tertiary);
                        }
                    });
                    ui.add_space(10.0);

                    let temp = snap.readings.get("gpu0_temp").map(|r| r.current);
                    let util = snap.readings.get("gpu0_util").map(|r| r.current);
                    let power = snap.readings.get("gpu0_power").map(|r| r.current);
                    let vram_used = snap.readings.get("gpu0_vram_used").map(|r| r.current);
                    let core_clk = snap.readings.get("gpu0_core_clock").map(|r| r.current);
                    let mem_clk = snap.readings.get("gpu0_mem_clock").map(|r| r.current);

                    if let Some(t) = temp {
                        let col = if t > 82.0 { p.error } else if t > 68.0 { p.warning } else { p.success };
                        let disp = temp_unit.convert(t);
                        m3_linear_progress(ui, p, "GPU Temperature", t, 100.0, &format!("{disp:.1} {}", temp_unit.symbol()), col);
                    }
                    if let Some(u) = util {
                        m3_linear_progress(ui, p, "GPU Core Load", u, 100.0, &format!("{u:.0} %"), p.primary);
                    }
                    if let Some(pw) = power {
                        let lim = gpu.power_limit_default_w.unwrap_or(200.0);
                        m3_linear_progress(ui, p, "Board Power Draw", pw, lim.max(1.0), &format!("{pw:.1} W / {lim:.0} W"), p.warning);
                    }
                    if let Some(vu) = vram_used {
                        let tot = gpu.dedicated_vram_mb.max(1) as f64;
                        m3_linear_progress(ui, p, "Dedicated VRAM", vu, tot, &format!("{vu:.0} / {tot:.0} MB"), p.tertiary);
                    }
                    if let (Some(cc), Some(mc)) = (core_clk, mem_clk) {
                        kv_line(ui, p, "Clocks", &format!("Core {cc:.0} MHz • Memory {mc:.0} MHz"));
                    }
                    if !gpu.driver_version.is_empty() {
                        kv_line(ui, p, "Driver / VBIOS", &format!("{} • {}", gpu.driver_version, gpu.vbios_version));
                    }
                } else {
                    ui.label("No GPU detected.");
                }
            });
        });

        ui.add_space(12.0);

        // Row 2: Memory & Motherboard
        ui.columns(2, |cols| {
            m3_card(&mut cols[0], p, "SYSTEM MEMORY & DIMM TOPOLOGY", |ui| {
                let total_gb = inv.memory.total_physical_bytes as f64 / 1073741824.0;
                let mem_load = snap.readings.get("mem_load").map(|r| r.current).unwrap_or(0.0);
                let mem_used = snap.readings.get("mem_used").map(|r| r.current).unwrap_or(0.0) / 1024.0;
                ui.label(RichText::new(format!("{total_gb:.1} GB {} @ {} MT/s", inv.memory.memory_type, inv.memory.configured_speed_mts)).size(16.0).strong());
                ui.add_space(6.0);
                m3_linear_progress(ui, p, "Physical RAM Usage", mem_load, 100.0, &format!("{mem_used:.2} / {total_gb:.1} GB ({mem_load:.1}%)"), p.success);
                ui.label(RichText::new(format!("DIMM Slots ({} / {} populated)", inv.memory.slots_used, inv.memory.slots_total)).size(11.0).color(p.on_surface_variant));
                ui.add_space(4.0);
                for dimm in &inv.memory.dimms {
                    let occupied = dimm.size_mb > 0;
                    egui::Frame::new()
                        .fill(if occupied { p.surface_container_high } else { p.surface_container_low })
                        .stroke(egui::Stroke::new(1.0_f32, p.outline_variant))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&dimm.locator).monospace().size(11.0).strong().color(p.primary));
                                if occupied {
                                    ui.label(RichText::new(format!(
                                        "{} GB {} • {} {} • {} MT/s (rated {})",
                                        dimm.size_mb / 1024,
                                        dimm.memory_type,
                                        dimm.manufacturer,
                                        dimm.part_number,
                                        dimm.configured_speed_mts,
                                        dimm.rated_speed_mts
                                    )).size(11.5).color(p.on_surface));
                                } else {
                                    ui.label(RichText::new("Empty Slot").size(11.5).color(p.on_surface_variant));
                                }
                            });
                        });
                    ui.add_space(4.0);
                }
            });

            m3_card(&mut cols[1], p, "MOTHERBOARD, BIOS & OPERATING SYSTEM", |ui| {
                ui.label(RichText::new(format!("{} {}", inv.motherboard.manufacturer, inv.motherboard.product)).size(16.0).strong());
                ui.add_space(6.0);
                kv_line(ui, p, "Board Revision", &inv.motherboard.version);
                kv_line(ui, p, "BIOS / UEFI", &format!("{} {} ({})", inv.bios.vendor, inv.bios.version, inv.bios.release_date));
                kv_line(ui, p, "SMBIOS / Mode", &format!("SMBIOS {} • {}", inv.bios.smbios_version, if inv.bios.uefi_supported { "UEFI" } else { "Legacy" }));
                ui.separator();
                kv_line(ui, p, "OS", &format!("{} (Build {})", inv.os.os_name, inv.os.build_number));
                kv_line(ui, p, "Secure Boot", &opt_bool(inv.os.secure_boot));
                kv_line(ui, p, "VBS / HVCI", &opt_bool(inv.os.vbs_enabled));
                kv_line(ui, p, "Privileges", if inv.is_elevated { "Administrator (Full Direct Access)" } else { "Standard User (Direct SMBIOS/NVML/PDH Active)" });
                let hrs = snap.readings.get("sys_uptime_hrs").map(|r| r.current).unwrap_or(inv.os.uptime_seconds as f64 / 3600.0);
                kv_line(ui, p, "Uptime", &format!("{hrs:.1} hours"));
            });
        });

        ui.add_space(12.0);

        // Row 3: Storage & Displays/Network
        ui.columns(2, |cols| {
            m3_card(&mut cols[0], p, "STORAGE DRIVES & VOLUMES", |ui| {
                for d in &inv.drives {
                    ui.horizontal_wrapped(|ui| {
                        m3_chip(ui, &d.bus_type, if d.bus_type == "NVMe" { p.primary_container } else { p.surface_container_high }, if d.bus_type == "NVMe" { p.on_primary_container } else { p.on_surface_variant });
                        ui.label(RichText::new(&d.model).strong());
                        ui.label(RichText::new(format!("{:.0} GB • {}", d.size_bytes as f64 / 1e9, d.health_status)).size(11.5).color(p.on_surface_variant));
                        if let Some(t) = d.temperature_c {
                            let disp = temp_unit.convert(t);
                            ui.label(RichText::new(format!("{disp:.0}{}", temp_unit.symbol())).size(11.5).strong().color(p.primary));
                        }
                    });
                }
                ui.add_space(8.0);
                for v in &inv.volumes {
                    let tot_gb = v.total_bytes as f64 / 1073741824.0;
                    let used_gb = (v.total_bytes.saturating_sub(v.free_bytes)) as f64 / 1073741824.0;
                    let pct = if tot_gb > 0.0 { used_gb / tot_gb * 100.0 } else { 0.0 };
                    m3_linear_progress(
                        ui,
                        p,
                        &format!("{} {} ({})", v.mount_point, v.label, v.filesystem),
                        pct,
                        100.0,
                        &format!("{used_gb:.0} / {tot_gb:.0} GB ({pct:.0}%)"),
                        if pct > 90.0 { p.error } else { p.primary },
                    );
                }
            });

            m3_card(&mut cols[1], p, "DISPLAYS & NETWORK INTERFACES", |ui| {
                ui.label(RichText::new("Monitors (EDID + GDI)").size(11.0).color(p.on_surface_variant));
                for m in &inv.monitors {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&m.name).strong());
                        ui.label(RichText::new(format!("{}x{} @ {} Hz", m.width_px, m.height_px, m.refresh_hz)).size(11.5).color(p.on_surface_variant));
                        if m.is_primary {
                            m3_chip(ui, "Primary", p.primary_container, p.on_primary_container);
                        }
                    });
                }
                ui.separator();
                ui.label(RichText::new("Active Network Adapters").size(11.0).color(p.on_surface_variant));
                for nic in inv.network_adapters.iter().filter(|n| n.is_up).take(4) {
                    ui.horizontal_wrapped(|ui| {
                        m3_chip(ui, &nic.adapter_type, p.secondary_container, p.on_secondary_container);
                        ui.label(RichText::new(&nic.name).strong());
                        ui.label(RichText::new(format!("{} Mbps • {}", nic.link_speed_mbps, nic.ipv4_addresses.first().map(|s| s.as_str()).unwrap_or("-"))).size(11.5).color(p.on_surface_variant));
                    });
                }
            });
        });
    });
}

fn kv_line(ui: &mut Ui, p: M3Palette, k: &str, v: &str) {
    crate::ui::table_kit::copyable_kv_row(ui, p, k, v);
}

fn opt_bool(v: Option<bool>) -> String {
    match v {
        Some(true) => "Enabled".to_string(),
        Some(false) => "Disabled".to_string(),
        None => "Unknown".to_string(),
    }
}
