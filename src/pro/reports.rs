use crate::cli::ReportFormat;
use crate::model::{SystemInventory, TelemetrySnapshot};
use std::fs;

pub fn export_report(
    format: &ReportFormat,
    path: &str,
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
) -> Result<(), String> {
    let content = match format {
        ReportFormat::Json => build_json(inv, snap)?,
        ReportFormat::Text => build_text(inv, snap),
        ReportFormat::Csv => build_csv(inv, snap),
        ReportFormat::Xml => build_xml(inv, snap),
        ReportFormat::Html | ReportFormat::Mhtml => build_html(inv, snap),
        ReportFormat::Markdown => build_markdown(inv, snap),
    };
    fs::write(path, content).map_err(|e| format!("Failed writing report '{path}': {e}"))
}

fn build_json(inv: &SystemInventory, snap: &TelemetrySnapshot) -> Result<String, String> {
    let payload = serde_json::json!({
        "generator": "HWForge Pro 1.0.0 (Rust)",
        "inventory": inv,
        "telemetry": snap,
    });
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

fn build_text(inv: &SystemInventory, snap: &TelemetrySnapshot) -> String {
    let mut s = String::with_capacity(8192);
    s.push_str("========================================================================\n");
    s.push_str("  HWForge Pro 1.0.0 — Hardware & Telemetry Report (Rust)\n");
    s.push_str("========================================================================\n");
    s.push_str(&format!("Computer Name:   {}\n", inv.computer_name));
    s.push_str(&format!("Generated At:    {}\n", inv.captured_at.format("%Y-%m-%d %H:%M:%S")));
    s.push_str(&format!("OS:              {} (Build {})\n", inv.os.os_name, inv.os.build_number));
    s.push_str(&format!("Elevated Admin:  {}\n\n", if inv.is_elevated { "Yes" } else { "No" }));

    s.push_str("[CENTRAL PROCESSOR]\n");
    s.push_str(&format!("  Brand:         {}\n", inv.cpu.brand));
    s.push_str(&format!("  Vendor:        {} (Family {}, Model {}, Stepping {})\n", inv.cpu.vendor, inv.cpu.family, inv.cpu.model, inv.cpu.stepping));
    s.push_str(&format!("  Socket:        {}\n", inv.cpu.socket));
    s.push_str(&format!("  Topology:      {} Physical Cores / {} Logical Processors", inv.cpu.physical_cores, inv.cpu.logical_processors));
    if inv.cpu.is_hybrid {
        s.push_str(&format!(" ({} P-Cores + {} E-Cores)", inv.cpu.performance_cores, inv.cpu.efficiency_cores));
    }
    s.push('\n');
    s.push_str(&format!("  Clocks:        Base {} MHz / Max {} MHz / BCLK {} MHz\n", inv.cpu.base_clock_mhz, inv.cpu.max_clock_mhz, inv.cpu.external_clock_mhz));
    s.push_str(&format!("  Caches:        L1D {} KB | L1I {} KB | L2 {} KB | L3 {} KB\n", inv.cpu.l1_data_kb, inv.cpu.l1_inst_kb, inv.cpu.l2_total_kb, inv.cpu.l3_total_kb));
    s.push_str(&format!("  ISA Flags:     {}\n\n", inv.cpu.instruction_sets.join(", ")));

    s.push_str("[MOTHERBOARD & BIOS]\n");
    s.push_str(&format!("  Board:         {} {} (Rev {})\n", inv.motherboard.manufacturer, inv.motherboard.product, inv.motherboard.version));
    s.push_str(&format!("  BIOS:          {} {} ({}, UEFI={}, SMBIOS {})\n\n", inv.bios.vendor, inv.bios.version, inv.bios.release_date, inv.bios.uefi_supported, inv.bios.smbios_version));

    s.push_str("[MEMORY]\n");
    s.push_str(&format!(
        "  Total RAM:     {:.2} GB ({} of {} slots populated, {} @ {} MT/s)\n",
        inv.memory.total_physical_bytes as f64 / 1073741824.0,
        inv.memory.slots_used,
        inv.memory.slots_total,
        inv.memory.memory_type,
        inv.memory.configured_speed_mts
    ));
    if let Some(ref w) = inv.memory.xmp_warning {
        s.push_str(&format!("  WARNING:       {w}\n"));
    }
    for d in &inv.memory.dimms {
        if d.size_mb > 0 {
            s.push_str(&format!(
                "  - {}: {} MB {} ({} {}) Rated {} MT/s / Running {} MT/s @ {} mV\n",
                d.locator, d.size_mb, d.memory_type, d.manufacturer, d.part_number,
                d.rated_speed_mts, d.configured_speed_mts, d.voltage_mv
            ));
        }
    }
    s.push('\n');

    s.push_str("[VIDEO ADAPTERS]\n");
    for g in &inv.gpus {
        s.push_str(&format!(
            "  - {} [{}] | VRAM: {} MB | Driver: {} | VBIOS: {} | PCIe: Gen{} x{}\n",
            g.name,
            g.vendor,
            g.dedicated_vram_mb,
            if g.driver_version.is_empty() { "-" } else { &g.driver_version },
            if g.vbios_version.is_empty() { "-" } else { &g.vbios_version },
            g.pcie_gen_current.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
            g.pcie_width_current.map(|v| v.to_string()).unwrap_or_else(|| "?".into()),
        ));
    }
    s.push('\n');

    s.push_str("[STORAGE DRIVES]\n");
    for d in &inv.drives {
        s.push_str(&format!(
            "  - [{}] {} | {} {} | {:.1} GB | Health: {} | Temp: {}\n",
            d.index,
            d.model,
            d.bus_type,
            d.media_type,
            d.size_bytes as f64 / 1_000_000_000.0,
            d.health_status,
            d.temperature_c.map(|t| format!("{t:.1} C")).unwrap_or_else(|| "N/A".into())
        ));
    }
    s.push('\n');

    s.push_str("[MONITORS]\n");
    for m in &inv.monitors {
        s.push_str(&format!(
            "  - {} ({}) | {}x{} @ {} Hz ({}-bit){}\n",
            m.name,
            m.manufacturer_id,
            m.width_px,
            m.height_px,
            m.refresh_hz,
            m.bits_per_pixel,
            if m.is_primary { " [Primary]" } else { "" }
        ));
    }
    s.push('\n');

    s.push_str("[LIVE SENSORS SNAPSHOT]\n");
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            s.push_str(&format!(
                "  [{:28}] {:34} Cur: {:>12} | Min: {:>12} | Max: {:>12}\n",
                r.group_name,
                r.label,
                r.format_val(r.current),
                r.format_val(r.min),
                r.format_val(r.max),
            ));
        }
    }
    s
}

fn build_csv(inv: &SystemInventory, snap: &TelemetrySnapshot) -> String {
    let mut rows = vec!["Category,Component,Property,Value".to_string()];
    let mut push = |c: &str, comp: &str, p: &str, v: String| {
        rows.push(format!("{},{},{},{}", esc(c), esc(comp), esc(p), esc(&v)));
    };
    push("System", &inv.computer_name, "OS", format!("{} ({})", inv.os.os_name, inv.os.build_number));
    push("CPU", &inv.cpu.brand, "Cores/Threads", format!("{}/{}", inv.cpu.physical_cores, inv.cpu.logical_processors));
    push("CPU", &inv.cpu.brand, "Socket", inv.cpu.socket.clone());
    push("CPU", &inv.cpu.brand, "Base/Max MHz", format!("{}/{}", inv.cpu.base_clock_mhz, inv.cpu.max_clock_mhz));
    push("Motherboard", &inv.motherboard.product, "Manufacturer", inv.motherboard.manufacturer.clone());
    push("BIOS", &inv.bios.version, "Vendor / Date", format!("{} ({})", inv.bios.vendor, inv.bios.release_date));
    push("Memory", "Total RAM", "Capacity GB", format!("{:.2}", inv.memory.total_physical_bytes as f64 / 1073741824.0));
    for d in &inv.memory.dimms {
        if d.size_mb > 0 {
            push("Memory DIMM", &d.locator, "Spec", format!("{} MB {} {} ({} MT/s)", d.size_mb, d.memory_type, d.part_number, d.configured_speed_mts));
        }
    }
    for g in &inv.gpus {
        push("GPU", &g.name, "VRAM MB", g.dedicated_vram_mb.to_string());
        push("GPU", &g.name, "Driver", g.driver_version.clone());
    }
    for d in &inv.drives {
        push("Storage", &d.model, "Size GB / Bus / Health", format!("{:.1} GB / {} / {}", d.size_bytes as f64 / 1e9, d.bus_type, d.health_status));
    }
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            push("Sensor", &r.group_name, &r.label, r.format_val(r.current));
        }
    }
    rows.join("\n")
}

fn build_xml(inv: &SystemInventory, snap: &TelemetrySnapshot) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<HWForgeReport version=\"1.0.0\">\n");
    xml.push_str(&format!("  <Computer Name=\"{}\" OS=\"{}\" Build=\"{}\">\n", xml_esc(&inv.computer_name), xml_esc(&inv.os.os_name), xml_esc(&inv.os.build_number)));
    xml.push_str(&format!("    <CPU Brand=\"{}\" Cores=\"{}\" Threads=\"{}\" BaseMHz=\"{}\" MaxMHz=\"{}\" />\n",
        xml_esc(&inv.cpu.brand), inv.cpu.physical_cores, inv.cpu.logical_processors, inv.cpu.base_clock_mhz, inv.cpu.max_clock_mhz));
    xml.push_str(&format!("    <Motherboard Manufacturer=\"{}\" Product=\"{}\" BiosVersion=\"{}\" />\n",
        xml_esc(&inv.motherboard.manufacturer), xml_esc(&inv.motherboard.product), xml_esc(&inv.bios.version)));
    xml.push_str("    <GPUs>\n");
    for g in &inv.gpus {
        xml.push_str(&format!("      <GPU Name=\"{}\" Vendor=\"{}\" VramMB=\"{}\" Driver=\"{}\" />\n",
            xml_esc(&g.name), xml_esc(&g.vendor), g.dedicated_vram_mb, xml_esc(&g.driver_version)));
    }
    xml.push_str("    </GPUs>\n    <Drives>\n");
    for d in &inv.drives {
        xml.push_str(&format!("      <Drive Model=\"{}\" Bus=\"{}\" Media=\"{}\" SizeGB=\"{:.1}\" Health=\"{}\" />\n",
            xml_esc(&d.model), xml_esc(&d.bus_type), xml_esc(&d.media_type), d.size_bytes as f64 / 1e9, xml_esc(&d.health_status)));
    }
    xml.push_str("    </Drives>\n    <Sensors>\n");
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            xml.push_str(&format!("      <Sensor Group=\"{}\" Label=\"{}\" Unit=\"{}\" Current=\"{:.3}\" Min=\"{:.3}\" Max=\"{:.3}\" Avg=\"{:.3}\" />\n",
                xml_esc(&r.group_name), xml_esc(&r.label), xml_esc(&r.unit), r.current, r.min, r.max, r.avg));
        }
    }
    xml.push_str("    </Sensors>\n  </Computer>\n</HWForgeReport>\n");
    xml
}

fn build_html(inv: &SystemInventory, snap: &TelemetrySnapshot) -> String {
    let mut dimm_rows = String::new();
    for d in &inv.memory.dimms {
        if d.size_mb > 0 {
            dimm_rows.push_str(&format!(
                "<tr><td>{}</td><td>{} MB</td><td>{}</td><td>{}</td><td>{}</td><td>{} / {} MT/s</td><td>{} mV</td></tr>",
                xml_esc(&d.locator), d.size_mb, xml_esc(&d.memory_type), xml_esc(&d.manufacturer),
                xml_esc(&d.part_number), d.configured_speed_mts, d.rated_speed_mts, d.voltage_mv
            ));
        }
    }
    let mut drive_rows = String::new();
    for d in &inv.drives {
        drive_rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:.1} GB</td><td>{}</td><td>{}</td></tr>",
            xml_esc(&d.model), xml_esc(&d.bus_type), xml_esc(&d.media_type),
            d.size_bytes as f64 / 1e9, xml_esc(&d.health_status),
            d.temperature_c.map(|t| format!("{t:.1} °C")).unwrap_or_else(|| "—".into())
        ));
    }
    let mut sensor_rows = String::new();
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            sensor_rows.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td class='n'>{}</td><td class='n'>{}</td><td class='n'>{}</td><td class='n'>{}</td></tr>",
                xml_esc(&r.group_name), xml_esc(&r.label),
                xml_esc(&r.format_val(r.current)), xml_esc(&r.format_val(r.min)),
                xml_esc(&r.format_val(r.max)), xml_esc(&r.format_val(r.avg))
            ));
        }
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><title>HWForge Pro Report — {host}</title>
<style>
body{{background:#0b0f17;color:#e6edf7;font-family:system-ui,-apple-system,Segoe UI,sans-serif;margin:0;padding:28px;}}
h1{{margin:0 0 4px;font-size:24px;color:#38bdf8;}}
h2{{margin:24px 0 10px;font-size:15px;text-transform:uppercase;letter-spacing:.7px;color:#94a3b8;border-bottom:1px solid #1e293b;padding-bottom:6px;}}
.cards{{display:grid;grid-template-columns:repeat(auto-fit,minmax(240px,1fr));gap:12px;margin-top:16px;}}
.card{{background:#131a26;border:1px solid #223047;border-radius:10px;padding:14px;}}
.k{{font-size:11px;color:#94a3b8;text-transform:uppercase;}}
.v{{font-size:16px;font-weight:600;margin-top:4px;}}
table{{width:100%;border-collapse:collapse;background:#131a26;border:1px solid #223047;font-size:13px;}}
th,td{{padding:8px 10px;border-bottom:1px solid #1e293b;text-align:left;}}
th{{background:#0f172a;color:#94a3b8;font-size:11px;text-transform:uppercase;}}
.n{{font-family:ui-monospace,Consolas,monospace;text-align:right;}}
.warn{{background:#3b2608;border:1px solid #f59e0b;color:#fde68a;padding:10px 14px;border-radius:8px;margin-top:12px;}}
</style></head><body>
<h1>HWForge Pro — Hardware &amp; Telemetry Report</h1>
<div style="color:#94a3b8;font-size:13px;">Host: {host} &bull; Generated: {ts} &bull; OS: {os} (Build {build})</div>
<div class="cards">
  <div class="card"><div class="k">CPU</div><div class="v">{cpu}</div><div style="color:#94a3b8;font-size:12px;">{cores}C / {threads}T &bull; L3 {l3} MB</div></div>
  <div class="card"><div class="k">Motherboard / BIOS</div><div class="v">{mb}</div><div style="color:#94a3b8;font-size:12px;">BIOS {bios} ({bios_date})</div></div>
  <div class="card"><div class="k">Memory</div><div class="v">{ram:.1} GB {ram_type}</div><div style="color:#94a3b8;font-size:12px;">{slots_used}/{slots_tot} DIMMs @ {ram_spd} MT/s</div></div>
  <div class="card"><div class="k">Primary GPU</div><div class="v">{gpu}</div><div style="color:#94a3b8;font-size:12px;">VRAM {vram} MB &bull; Driver {drv}</div></div>
</div>
{xmp_banner}
<h2>Memory Modules (SMBIOS Type 17)</h2>
<table><thead><tr><th>Slot</th><th>Size</th><th>Type</th><th>Manufacturer</th><th>Part Number</th><th>Speed (Run/Rated)</th><th>Voltage</th></tr></thead><tbody>{dimm_rows}</tbody></table>
<h2>Storage Drives</h2>
<table><thead><tr><th>Model</th><th>Bus</th><th>Media</th><th>Capacity</th><th>Health</th><th>Temp</th></tr></thead><tbody>{drive_rows}</tbody></table>
<h2>Live Sensor Snapshot</h2>
<table><thead><tr><th>Group</th><th>Sensor</th><th class="n">Current</th><th class="n">Min</th><th class="n">Max</th><th class="n">Avg</th></tr></thead><tbody>{sensor_rows}</tbody></table>
</body></html>"#,
        host = xml_esc(&inv.computer_name),
        ts = inv.captured_at.format("%Y-%m-%d %H:%M:%S"),
        os = xml_esc(&inv.os.os_name),
        build = xml_esc(&inv.os.build_number),
        cpu = xml_esc(&inv.cpu.brand),
        cores = inv.cpu.physical_cores,
        threads = inv.cpu.logical_processors,
        l3 = inv.cpu.l3_total_kb / 1024,
        mb = xml_esc(&format!("{} {}", inv.motherboard.manufacturer, inv.motherboard.product)),
        bios = xml_esc(&inv.bios.version),
        bios_date = xml_esc(&inv.bios.release_date),
        ram = inv.memory.total_physical_bytes as f64 / 1073741824.0,
        ram_type = xml_esc(&inv.memory.memory_type),
        slots_used = inv.memory.slots_used,
        slots_tot = inv.memory.slots_total,
        ram_spd = inv.memory.configured_speed_mts,
        gpu = xml_esc(inv.gpus.first().map(|g| g.name.as_str()).unwrap_or("None")),
        vram = inv.gpus.first().map(|g| g.dedicated_vram_mb).unwrap_or(0),
        drv = xml_esc(inv.gpus.first().map(|g| g.driver_version.as_str()).unwrap_or("-")),
        xmp_banner = inv.memory.xmp_warning.as_ref().map(|w| format!("<div class='warn'>{}</div>", xml_esc(w))).unwrap_or_default(),
        dimm_rows = dimm_rows,
        drive_rows = drive_rows,
        sensor_rows = sensor_rows,
    )
}

fn build_markdown(inv: &SystemInventory, snap: &TelemetrySnapshot) -> String {
    let mut md = format!(
        "# HWForge Pro Hardware Report — `{}`\n\n- **OS**: {} (Build {})\n- **CPU**: {} ({}C/{}T)\n- **Board**: {} {} (BIOS {})\n- **RAM**: {:.1} GB {} ({} MT/s)\n\n## Live Sensors\n\n| Group | Sensor | Current | Min | Max | Avg |\n|---|---|---:|---:|---:|---:|\n",
        inv.computer_name,
        inv.os.os_name,
        inv.os.build_number,
        inv.cpu.brand,
        inv.cpu.physical_cores,
        inv.cpu.logical_processors,
        inv.motherboard.manufacturer,
        inv.motherboard.product,
        inv.bios.version,
        inv.memory.total_physical_bytes as f64 / 1073741824.0,
        inv.memory.memory_type,
        inv.memory.configured_speed_mts,
    );
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            md.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                r.group_name, r.label, r.format_val(r.current), r.format_val(r.min), r.format_val(r.max), r.format_val(r.avg)
            ));
        }
    }
    md
}

fn esc(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn xml_esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
