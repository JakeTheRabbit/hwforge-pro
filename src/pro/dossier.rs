use crate::model::{SystemInventory, TelemetrySnapshot, TemperatureUnit};
use crate::pro::bench::SavedBenchmarkRun;
use crate::pro::event_crash::EventCrashState;
use crate::pro::forensics::ForensicsEngine;
use crate::pro::wifi::WifiScanState;
use chrono::Local;
use std::path::PathBuf;

/// Generates a clean, paste-ready Markdown Diagnostic Dossier (ideal for Reddit, Discord, GitHub Issues, or IT support).
pub fn generate_diagnostic_markdown(
    inv: &SystemInventory,
    snap: &TelemetrySnapshot,
    forensics: &ForensicsEngine,
    ev_crash: &EventCrashState,
    wifi: &WifiScanState,
    latest_bench: Option<&SavedBenchmarkRun>,
    temp_unit: TemperatureUnit,
) -> String {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S");
    let ram_gb = inv.memory.total_physical_bytes as f64 / 1073741824.0;
    let gpu_line = inv
        .gpus
        .first()
        .map(|g| {
            format!(
                "{} ({} MB VRAM • Driver {} • VBIOS {})",
                g.name, g.dedicated_vram_mb, g.driver_version, g.vbios_version
            )
        })
        .unwrap_or_else(|| "None".into());

    let mut md = format!(
        "# HWForge Pro Diagnostic Dossier — {}\nGenerated: `{}` | HWForge Pro v{}\n\n",
        inv.computer_name,
        now,
        env!("CARGO_PKG_VERSION")
    );

    md.push_str("## 1. System Specifications\n");
    md.push_str(&format!("- **CPU**: {} ({}C / {}T — {}P + {}E)\n", inv.cpu.brand, inv.cpu.physical_cores, inv.cpu.logical_processors, inv.cpu.performance_cores, inv.cpu.efficiency_cores));
    md.push_str(&format!("- **Motherboard & BIOS**: {} {} — BIOS {} ({})\n", inv.motherboard.manufacturer, inv.motherboard.product, inv.bios.version, inv.bios.release_date));
    md.push_str(&format!("- **Memory**: {:.1} GB {} @ {} MT/s ({}/{} DIMMs)\n", ram_gb, inv.memory.memory_type, inv.memory.configured_speed_mts, inv.memory.slots_used, inv.memory.slots_total));
    if let Some(ref xmp) = inv.memory.xmp_warning {
        md.push_str(&format!("  - **WARNING**: {xmp}\n"));
    }
    md.push_str(&format!("- **GPU**: {gpu_line}\n"));
    md.push_str(&format!("- **OS**: {} (Build {}) | Secure Boot: {:?} | VBS/HVCI: {:?}\n", inv.os.os_name, inv.os.build_number, inv.os.secure_boot, inv.os.vbs_enabled));

    md.push_str("\n## 2. Storage & NVMe S.M.A.R.T.\n");
    for d in &inv.drives {
        md.push_str(&format!(
            "- **{}** ({} • {} GB): Health `{}`{}{}\n",
            d.model,
            d.bus_type,
            d.size_bytes / 1_000_000_000,
            d.health_status,
            d.temperature_c.map(|t| format!(" • {:.0} {}", temp_unit.convert(t), temp_unit.symbol())).unwrap_or_default(),
            d.wear_percent.map(|w| format!(" • Wear {w}%")).unwrap_or_default(),
        ));
    }

    md.push_str("\n## 3. Live Telemetry & Bottleneck Forensics\n");
    let cpu_u = snap.readings.get("cpu_total_util").map(|r| r.current).unwrap_or(0.0);
    let gpu_t = snap.readings.get("gpu0_temp").map(|r| temp_unit.convert(r.current));
    let gpu_p = snap.readings.get("gpu0_power").map(|r| r.current);
    let mem_l = snap.readings.get("mem_load").map(|r| r.current).unwrap_or(0.0);
    md.push_str(&format!(
        "- **Bottleneck Verdict**: `{}` ({})\n",
        forensics.summary.status, forensics.summary.top_culprit
    ));
    md.push_str(&format!(
        "- **Live Load**: CPU `{cpu_u:.1}%` | RAM `{mem_l:.1}%` | GPU Temp `{}` | GPU Power `{}`\n",
        gpu_t.map(|t| format!("{t:.1} {}", temp_unit.symbol())).unwrap_or_else(|| "—".into()),
        gpu_p.map(|w| format!("{w:.1} W")).unwrap_or_else(|| "—".into()),
    ));
    if !forensics.events.is_empty() {
        md.push_str("- **Recent Detected Anomalies**:\n");
        for ev in forensics.events.iter().take(6) {
            md.push_str(&format!("  - `[{}]` **{}** — {} ({})\n", ev.timestamp, ev.title, ev.explanation, ev.culprit));
        }
    }

    md.push_str("\n## 4. Stability, WHEA & Crash Dumps\n");
    md.push_str(&format!(
        "- **Stability Score**: `{:.1} / 10.0` | BSOD Dumps: `{}` | WHEA Hardware Errors: `{}` | GPU TDRs: `{}` | Kernel-Power 41: `{}`\n",
        ev_crash.reliability_score, ev_crash.dumps.len(), ev_crash.whea_count, ev_crash.gpu_tdr_count, ev_crash.kernel_power_count
    ));
    for d in ev_crash.dumps.iter().take(5) {
        md.push_str(&format!("  - Crash Dump `{}` ({}): **{}** `{}`\n", d.file_name, d.timestamp, d.bugcheck_name, d.bugcheck_code));
    }

    if !wifi.networks.is_empty() {
        md.push_str("\n## 5. Wi-Fi RF Snapshot\n");
        md.push_str(&format!("- **Visible Access Points**: {}\n", wifi.networks.len()));
        if let Some(best24) = wifi.recommendations_24.iter().max_by_key(|r| r.quality_score) {
            md.push_str(&format!("- **Cleanest 2.4 GHz Channel**: Ch {} (Score {}/100)\n", best24.channel, best24.quality_score));
        }
        if let Some(best5) = wifi.recommendations_5.iter().max_by_key(|r| r.quality_score) {
            md.push_str(&format!("- **Cleanest 5 GHz Channel**: Ch {} (Score {}/100)\n", best5.channel, best5.quality_score));
        }
    }

    if let Some(b) = latest_bench {
        md.push_str(&format!("\n## 6. Latest Benchmark Run — `{}` ({})\n", b.label, b.timestamp));
        md.push_str(&format!("- **Overall ForgeScore**: `{} / 10000`\n", b.overall_score));
        if let Some(ref c) = b.cpu {
            md.push_str(&format!("- **CPU**: Single `{:.0}` pts | Multi `{:.0}` pts ({:.2}x scaling) | Crypto `{:.0}` MB/s\n", c.single_core_score, c.multi_core_score, c.scaling_ratio, c.crypto_hash_mbps));
        }
        if let Some(ref m) = b.mem {
            md.push_str(&format!("- **Memory**: Read `{:.1}` GB/s | Write `{:.1}` GB/s | Random Latency `{:.1}` ns\n", m.read_gbps, m.write_gbps, m.random_latency_ns));
        }
        if let Some(ref d) = b.disk {
            md.push_str(&format!("- **Storage ({})**: Seq `{:.0}/{:.0}` MB/s | 4K `{:.0}/{:.0}` IOPS\n", d.target_drive, d.seq_read_mbps, d.seq_write_mbps, d.rand_4k_read_iops, d.rand_4k_write_iops));
        }
        if let Some(ref w) = b.wan {
            md.push_str(&format!("- **WAN**: Download `{:.1}` Mbps | Ping `{:.1}` ms | DNS `{:.1}` ms\n", w.download_mbps, w.wan_ping_ms, w.dns_ms));
        }
    }

    md
}

/// Saves a self-contained shadcn/ui Dark interactive HTML Diagnostic Dossier to Desktop and returns its path.
pub fn export_diagnostic_html(markdown_body: &str, computer_name: &str) -> Result<PathBuf, String> {
    let base = std::env::var("USERPROFILE")
        .map(|u| PathBuf::from(u).join("Desktop"))
        .unwrap_or_else(|_| std::env::temp_dir());
    let filename = format!(
        "HWForge_Dossier_{}_{}.html",
        computer_name,
        Local::now().format("%Y%m%d_%H%M%S")
    );
    let path = base.join(filename);

    let escaped = markdown_body
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    let html = format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<title>HWForge Pro Diagnostic Dossier — {computer_name}</title>
<style>
  :root {{ --bg: #09090b; --card: #0f0f12; --border: #27272a; --fg: #fafafa; --muted: #a1a1aa; --accent: #38bdf8; }}
  body {{ background: var(--bg); color: var(--fg); font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; margin: 0; padding: 32px; line-height: 1.6; }}
  .wrap {{ max-width: 960px; margin: 0 auto; }}
  .header {{ display: flex; justify-content: space-between; align-items: center; border-bottom: 1px solid var(--border); padding-bottom: 16px; margin-bottom: 24px; }}
  .badge {{ background: #18181b; border: 1px solid var(--border); color: var(--muted); padding: 4px 10px; border-radius: 6px; font-size: 12px; }}
  .card {{ background: var(--card); border: 1px solid var(--border); border-radius: 8px; padding: 20px; }}
  pre {{ white-space: pre-wrap; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size: 13px; color: #e4e4e7; margin: 0; }}
  button {{ background: #fafafa; color: #18181b; border: none; padding: 8px 14px; border-radius: 6px; font-weight: 600; cursor: pointer; }}
</style>
</head>
<body>
<div class="wrap">
  <div class="header">
    <div>
      <h1 style="margin:0;font-size:20px;">⚡ HWForge Pro — Diagnostic Dossier</h1>
      <span class="badge">{computer_name} • shadcn/ui Report</span>
    </div>
    <button onclick="navigator.clipboard.writeText(document.getElementById('raw').innerText);this.innerText='Copied!'">Copy Markdown</button>
  </div>
  <div class="card"><pre id="raw">{escaped}</pre></div>
</div>
</body>
</html>"#
    );

    std::fs::write(&path, html).map_err(|e| e.to_string())?;
    Ok(path)
}
