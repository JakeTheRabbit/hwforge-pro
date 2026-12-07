use crate::model::SystemInventory;
use crate::pro::bench::SavedBenchmarkRun;
use crate::pro::tmog_sys::{collect_installed_apps, collect_services, collect_startup_items};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemDriftSnapshot {
    pub id: String,
    pub label: String,
    pub timestamp: String,
    pub hostname: String,
    pub os_build: String,
    pub bios_version: String,
    pub bios_date: String,
    pub cpu_brand: String,
    pub ram_speed_mts: u32,
    pub ram_total_gb: f64,
    pub gpu_summary: String,
    pub nvme_health: BTreeMap<String, String>,
    pub startup_apps: BTreeMap<String, String>,  // name -> command
    pub installed_apps: BTreeMap<String, String>, // name -> version
    pub service_states: BTreeMap<String, String>, // name -> status
    pub latest_forge_score: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffKind {
    Added,
    Removed,
    Changed,
}

impl DiffKind {
    pub fn symbol(self) -> &'static str {
        match self {
            DiffKind::Added => "+ ADDED",
            DiffKind::Removed => "- REMOVED",
            DiffKind::Changed => "~ CHANGED",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DriftChange {
    pub category: String,
    pub kind: DiffKind,
    pub item: String,
    pub before: String,
    pub after: String,
}

pub fn drift_store_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .or_else(|_| std::env::var("LOCALAPPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("HWForge").join("snapshots.json")
}

pub fn load_drift_snapshots() -> Vec<SystemDriftSnapshot> {
    if let Ok(txt) = std::fs::read_to_string(drift_store_path()) {
        if let Ok(list) = serde_json::from_str::<Vec<SystemDriftSnapshot>>(&txt) {
            return list;
        }
    }
    Vec::new()
}

pub fn save_drift_snapshots(list: &[SystemDriftSnapshot]) -> Result<(), String> {
    let path = drift_store_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn capture_live_snapshot(
    label: String,
    inv: &SystemInventory,
    latest_bench: Option<&SavedBenchmarkRun>,
) -> SystemDriftSnapshot {
    let gpu_summary = inv
        .gpus
        .first()
        .map(|g| format!("{} (Driver {} • VBIOS {})", g.name, g.driver_version, g.vbios_version))
        .unwrap_or_else(|| "None".to_string());

    let mut nvme_health = BTreeMap::new();
    for d in &inv.drives {
        let info = format!(
            "{} GB • {}{}",
            d.size_bytes / 1_000_000_000,
            d.health_status,
            d.wear_percent.map(|w| format!(" • Wear {w}%")).unwrap_or_default()
        );
        nvme_health.insert(d.model.clone(), info);
    }

    let mut startup_apps = BTreeMap::new();
    for s in collect_startup_items() {
        startup_apps.insert(format!("{} ({})", s.name, s.location), s.command);
    }

    let mut installed_apps = BTreeMap::new();
    for a in collect_installed_apps() {
        installed_apps.insert(
            a.name,
            if a.version.is_empty() { "installed".into() } else { a.version },
        );
    }

    let mut service_states = BTreeMap::new();
    for svc in collect_services() {
        service_states.insert(svc.name, svc.status);
    }

    SystemDriftSnapshot {
        id: format!("snap_{}", Local::now().format("%Y%m%d_%H%M%S")),
        label,
        timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        hostname: inv.computer_name.clone(),
        os_build: format!("{} ({})", inv.os.os_name, inv.os.build_number),
        bios_version: inv.bios.version.clone(),
        bios_date: inv.bios.release_date.clone(),
        cpu_brand: inv.cpu.brand.clone(),
        ram_speed_mts: inv.memory.configured_speed_mts,
        ram_total_gb: (inv.memory.total_physical_bytes as f64 / 1073741824.0 * 10.0).round() / 10.0,
        gpu_summary,
        nvme_health,
        startup_apps,
        installed_apps,
        service_states,
        latest_forge_score: latest_bench.map(|b| b.overall_score),
    }
}

pub fn compute_drift_diff(
    before: &SystemDriftSnapshot,
    after: &SystemDriftSnapshot,
) -> Vec<DriftChange> {
    let mut changes = Vec::new();

    let mut cmp_field = |cat: &str, item: &str, a: &str, b: &str| {
        if a != b {
            changes.push(DriftChange {
                category: cat.to_string(),
                kind: DiffKind::Changed,
                item: item.to_string(),
                before: a.to_string(),
                after: b.to_string(),
            });
        }
    };

    cmp_field("Hardware & OS", "OS Build", &before.os_build, &after.os_build);
    cmp_field("Hardware & OS", "BIOS Version", &before.bios_version, &after.bios_version);
    cmp_field("Hardware & OS", "BIOS Date", &before.bios_date, &after.bios_date);
    cmp_field("Hardware & OS", "CPU", &before.cpu_brand, &after.cpu_brand);
    cmp_field(
        "Hardware & OS",
        "RAM Speed",
        &format!("{} MT/s", before.ram_speed_mts),
        &format!("{} MT/s", after.ram_speed_mts),
    );
    cmp_field(
        "Hardware & OS",
        "Total RAM",
        &format!("{:.1} GB", before.ram_total_gb),
        &format!("{:.1} GB", after.ram_total_gb),
    );
    cmp_field("Hardware & OS", "GPU & Driver", &before.gpu_summary, &after.gpu_summary);
    if before.latest_forge_score != after.latest_forge_score {
        cmp_field(
            "Benchmarks",
            "ForgeScore",
            &before.latest_forge_score.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
            &after.latest_forge_score.map(|v| v.to_string()).unwrap_or_else(|| "—".into()),
        );
    }

    diff_map(&mut changes, "Storage Health", &before.nvme_health, &after.nvme_health);
    diff_map(&mut changes, "Startup Apps", &before.startup_apps, &after.startup_apps);
    diff_map(&mut changes, "Installed Apps", &before.installed_apps, &after.installed_apps);
    diff_map(&mut changes, "Windows Services", &before.service_states, &after.service_states);

    changes
}

fn diff_map(
    out: &mut Vec<DriftChange>,
    cat: &str,
    a: &BTreeMap<String, String>,
    b: &BTreeMap<String, String>,
) {
    for (k, vb) in b {
        match a.get(k) {
            None => out.push(DriftChange {
                category: cat.to_string(),
                kind: DiffKind::Added,
                item: k.clone(),
                before: "—".to_string(),
                after: vb.clone(),
            }),
            Some(va) if va != vb => out.push(DriftChange {
                category: cat.to_string(),
                kind: DiffKind::Changed,
                item: k.clone(),
                before: va.clone(),
                after: vb.clone(),
            }),
            _ => {}
        }
    }
    for (k, va) in a {
        if !b.contains_key(k) {
            out.push(DriftChange {
                category: cat.to_string(),
                kind: DiffKind::Removed,
                item: k.clone(),
                before: va.clone(),
                after: "—".to_string(),
            });
        }
    }
}

pub fn format_drift_markdown(
    before: &SystemDriftSnapshot,
    after: &SystemDriftSnapshot,
    changes: &[DriftChange],
) -> String {
    let mut out = format!(
        "## HWForge System Drift Changelog\n**Baseline:** {} ({})\n**Compare:** {} ({})\n**Total Changes:** {}\n\n",
        before.label, before.timestamp, after.label, after.timestamp, changes.len()
    );
    if changes.is_empty() {
        out.push_str("_No hardware, driver, app, startup, or service changes detected._\n");
        return out;
    }
    out.push_str("| Change | Category | Item | Before | After |\n| :--- | :--- | :--- | :--- | :--- |\n");
    for c in changes {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            c.kind.symbol(),
            c.category,
            c.item.replace('|', "\\|"),
            c.before.replace('|', "\\|"),
            c.after.replace('|', "\\|"),
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_drift_diff_detects_hardware_and_app_changes() {
        let mut a = SystemDriftSnapshot {
            id: "snap_1".into(),
            label: "Baseline".into(),
            timestamp: "2026-12-01 10:00:00".into(),
            hostname: "TESTPC".into(),
            os_build: "Windows 11 (26100)".into(),
            bios_version: "1.00".into(),
            bios_date: "2025-01-01".into(),
            cpu_brand: "Test CPU".into(),
            ram_speed_mts: 4800,
            ram_total_gb: 32.0,
            gpu_summary: "RTX 4090 (555.0)".into(),
            nvme_health: BTreeMap::new(),
            startup_apps: BTreeMap::from([("OneDrive".into(), "onedrive.exe".into())]),
            installed_apps: BTreeMap::from([("HWForge Pro".into(), "1.4.0".into())]),
            service_states: BTreeMap::new(),
            latest_forge_score: Some(7100),
        };
        let mut b = a.clone();
        b.bios_version = "1.20".into();
        b.ram_speed_mts = 6000;
        b.installed_apps.insert("HWForge Pro".into(), "2.0.0".into());
        b.startup_apps.insert("Discord".into(), "discord.exe".into());
        a.startup_apps.insert("OldUpdater".into(), "old.exe".into());

        let changes = compute_drift_diff(&a, &b);
        assert!(changes.iter().any(|c| c.item == "BIOS Version" && c.kind == DiffKind::Changed));
        assert!(changes.iter().any(|c| c.item == "RAM Speed" && c.kind == DiffKind::Changed));
        assert!(changes.iter().any(|c| c.item == "HWForge Pro" && c.kind == DiffKind::Changed));
        assert!(changes.iter().any(|c| c.item == "Discord" && c.kind == DiffKind::Added));
        assert!(changes.iter().any(|c| c.item == "OldUpdater" && c.kind == DiffKind::Removed));

        let md = format_drift_markdown(&a, &b, &changes);
        assert!(md.contains("HWForge System Drift Changelog"));
        assert!(md.contains("BIOS Version"));
    }
}
