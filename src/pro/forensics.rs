use crate::model::{SystemInventory, TelemetrySnapshot};
use chrono::Local;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AnomalySeverity {
    Critical,
    Warning,
    Info,
}

impl AnomalySeverity {
    pub fn label(self) -> &'static str {
        match self {
            AnomalySeverity::Critical => "CRITICAL",
            AnomalySeverity::Warning => "WARNING",
            AnomalySeverity::Info => "INFO",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ForensicEvent {
    pub timestamp: String,
    pub severity: AnomalySeverity,
    pub category: String,
    pub title: String,
    pub culprit: String,
    pub explanation: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Default)]
pub struct BottleneckSummary {
    pub status: String,        // "Healthy" | "CPU-Bound" | "GPU-Bound" | "RAM Pressure" | "Disk I/O Storm" | "Thermal / Power Cap"
    pub cpu_pressure: f64,     // 0..100
    pub gpu_pressure: f64,     // 0..100
    pub ram_pressure: f64,     // 0..100
    pub disk_pressure: f64,    // 0..100
    pub thermal_pressure: f64, // 0..100
    pub top_culprit: String,
}

pub struct ForensicsEngine {
    pub events: VecDeque<ForensicEvent>,
    pub summary: BottleneckSummary,
    last_fired: HashMap<String, Instant>,
    pub ticks_analyzed: u64,
}

impl Default for ForensicsEngine {
    fn default() -> Self {
        Self {
            events: VecDeque::with_capacity(300),
            summary: BottleneckSummary {
                status: "Analyzing...".to_string(),
                ..Default::default()
            },
            last_fired: HashMap::new(),
            ticks_analyzed: 0,
        }
    }
}

impl ForensicsEngine {
    pub fn analyze_tick(&mut self, inv: &SystemInventory, snap: &TelemetrySnapshot) {
        self.ticks_analyzed += 1;

        let cpu_util = snap.readings.get("cpu_total_util").map(|r| r.current).unwrap_or(0.0);
        let gpu_util = snap.readings.get("gpu0_util").map(|r| r.current).unwrap_or(0.0);
        let gpu_temp = snap.readings.get("gpu0_temp").map(|r| r.current).unwrap_or(0.0);
        let gpu_power = snap.readings.get("gpu0_power").map(|r| r.current).unwrap_or(0.0);
        let gpu_limit = inv
            .gpus
            .iter()
            .find(|g| g.nvml_available)
            .and_then(|g| g.power_limit_default_w)
            .unwrap_or(200.0);
        let ram_load = snap.readings.get("mem_load").map(|r| r.current).unwrap_or(0.0);

        let top_cpu_proc = snap
            .top_processes
            .iter()
            .max_by(|a, b| a.cpu_pct.partial_cmp(&b.cpu_pct).unwrap_or(std::cmp::Ordering::Equal));
        let top_disk_proc = snap.top_processes.iter().max_by(|a, b| {
            (a.io_read_kbps + a.io_write_kbps)
                .partial_cmp(&(b.io_read_kbps + b.io_write_kbps))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let top_ram_proc = snap
            .top_processes
            .iter()
            .max_by(|a, b| a.memory_mb.partial_cmp(&b.memory_mb).unwrap_or(std::cmp::Ordering::Equal));

        let total_disk_mbs: f64 = snap
            .top_processes
            .iter()
            .map(|p| (p.io_read_kbps + p.io_write_kbps) / 1024.0)
            .sum();

        let disk_pressure = (total_disk_mbs / 2.5).clamp(0.0, 100.0);
        let thermal_pressure = ((gpu_temp - 40.0) * 2.0).clamp(0.0, 100.0);
        let power_pct = if gpu_limit > 1.0 {
            (gpu_power / gpu_limit) * 100.0
        } else {
            0.0
        };

        // Determine live bottleneck verdict
        let (status, culprit) = if gpu_temp >= 84.0 {
            (
                "Thermal Throttling Risk".to_string(),
                format!("GPU at {gpu_temp:.1} °C ({gpu_power:.0}W)"),
            )
        } else if ram_load >= 90.0 {
            (
                "Memory / Pagefile Pressure".to_string(),
                top_ram_proc
                    .map(|p| format!("{} ({:.0} MB)", p.name, p.memory_mb))
                    .unwrap_or_else(|| format!("{ram_load:.1}% RAM used")),
            )
        } else if total_disk_mbs >= 180.0 {
            (
                "Disk I/O Storm".to_string(),
                top_disk_proc
                    .map(|p| {
                        format!(
                            "{} ({:.0} MB/s R/W)",
                            p.name,
                            (p.io_read_kbps + p.io_write_kbps) / 1024.0
                        )
                    })
                    .unwrap_or_else(|| format!("{total_disk_mbs:.0} MB/s")),
            )
        } else if cpu_util >= 88.0 && gpu_util < 75.0 {
            (
                "CPU-Bound".to_string(),
                top_cpu_proc
                    .map(|p| format!("{} (PID {} • {:.1}% CPU)", p.name, p.pid, p.cpu_pct))
                    .unwrap_or_else(|| format!("{cpu_util:.1}% CPU")),
            )
        } else if gpu_util >= 92.0 {
            (
                "GPU-Bound".to_string(),
                format!("GPU {gpu_util:.0}% load @ {gpu_power:.0}W"),
            )
        } else {
            (
                "Healthy / Balanced".to_string(),
                top_cpu_proc
                    .map(|p| format!("Top active: {} ({:.1}% CPU)", p.name, p.cpu_pct))
                    .unwrap_or_else(|| "Idle".to_string()),
            )
        };

        self.summary = BottleneckSummary {
            status,
            cpu_pressure: cpu_util.clamp(0.0, 100.0),
            gpu_pressure: gpu_util.clamp(0.0, 100.0),
            ram_pressure: ram_load.clamp(0.0, 100.0),
            disk_pressure,
            thermal_pressure,
            top_culprit: culprit,
        };

        // Trigger forensic anomaly events with 15s cooldown per rule
        if cpu_util >= 90.0 {
            let culp = top_cpu_proc
                .map(|p| format!("{} (PID {}, {:.1}% CPU)", p.name, p.pid, p.cpu_pct))
                .unwrap_or_else(|| "System".to_string());
            self.push_throttled(
                "cpu_spike",
                15,
                AnomalySeverity::Warning,
                "CPU Saturation",
                format!("CPU pegged at {cpu_util:.1}%"),
                culp.clone(),
                format!("All-core utilization surged to {cpu_util:.1}%, led by {culp}."),
                "Pin background apps to E-Cores in Automator or check runaway threads.",
            );
        }

        if gpu_temp >= 83.0 {
            self.push_throttled(
                "gpu_thermal",
                20,
                AnomalySeverity::Critical,
                "Thermal",
                format!("GPU Thermal Warning ({gpu_temp:.1} °C)"),
                format!("GPU @ {gpu_power:.0}W / {gpu_limit:.0}W"),
                format!("GPU temperature reached {gpu_temp:.1} °C — approaching boost thermal throttle limit."),
                "Increase case/GPU fan curve, check airflow, or cap frame rate.",
            );
        }

        if power_pct >= 96.0 && gpu_util >= 80.0 {
            self.push_throttled(
                "gpu_power_cap",
                25,
                AnomalySeverity::Info,
                "Power Limit",
                format!("GPU Power-Cap Active ({gpu_power:.0}W)"),
                format!("{power_pct:.0}% of {gpu_limit:.0}W TDP"),
                "GPU clocks are being bounded by its board power limit rather than thermals.".to_string(),
                "Normal under heavy 3D load; undervolting can raise sustained boost clocks.",
            );
        }

        if ram_load >= 88.0 {
            let culp = top_ram_proc
                .map(|p| format!("{} (PID {}, {:.0} MB)", p.name, p.pid, p.memory_mb))
                .unwrap_or_else(|| "System".to_string());
            self.push_throttled(
                "ram_pressure",
                25,
                if ram_load >= 94.0 { AnomalySeverity::Critical } else { AnomalySeverity::Warning },
                "Memory",
                format!("High RAM Pressure ({ram_load:.1}%)"),
                culp.clone(),
                format!("Physical memory is {ram_load:.1}% full — Windows may page to disk causing micro-stutters. Top consumer: {culp}."),
                "Close idle browser tabs/Electron apps or inspect Memory tab.",
            );
        }

        if total_disk_mbs >= 150.0 {
            let culp = top_disk_proc
                .map(|p| {
                    format!(
                        "{} (PID {}, {:.0} MB/s)",
                        p.name,
                        p.pid,
                        (p.io_read_kbps + p.io_write_kbps) / 1024.0
                    )
                })
                .unwrap_or_else(|| "Storage".to_string());
            self.push_throttled(
                "disk_storm",
                15,
                AnomalySeverity::Warning,
                "Disk I/O",
                format!("Disk I/O Burst ({total_disk_mbs:.0} MB/s)"),
                culp.clone(),
                format!("Heavy storage activity ({total_disk_mbs:.0} MB/s) driven by {culp}."),
                "May increase load times or stutter texture streaming if on the OS drive.",
            );
        }

        if snap.poll_duration_ms >= 220.0 && self.ticks_analyzed > 3 {
            self.push_throttled(
                "poll_stall",
                20,
                AnomalySeverity::Warning,
                "Scheduler / DPC",
                format!("OS Telemetry Stall ({:.0} ms)", snap.poll_duration_ms),
                "Windows kernel / driver probe delay".to_string(),
                format!("A single telemetry cycle took {:.0} ms (normal <80 ms), indicating system/driver contention.", snap.poll_duration_ms),
                "Check Benchmarks -> Poll Timing Diagnostics & Event Log for driver resets.",
            );
        }

        // One-time hardware config check (XMP mismatch / NVMe hot)
        if self.ticks_analyzed == 2 {
            if let Some(ref xmp) = inv.memory.xmp_warning {
                self.push_throttled(
                    "xmp_warn",
                    3600,
                    AnomalySeverity::Warning,
                    "Hardware Config",
                    "RAM Speed Below Rated XMP/EXPO".to_string(),
                    "SMBIOS Type 17 DIMM".to_string(),
                    xmp.clone(),
                    "Enable XMP/EXPO profile in UEFI BIOS for free memory bandwidth.",
                );
            }
            for (id, r) in &snap.readings {
                if id.contains("nvme") && id.contains("temp") && r.current >= 68.0 {
                    self.push_throttled(
                        &format!("nvme_hot_{id}"),
                        120,
                        AnomalySeverity::Warning,
                        "NVMe Thermal",
                        format!("{} Hot ({:.0} °C)", r.label, r.current),
                        r.label.clone(),
                        format!("NVMe controller temperature is {:.0} °C (throttling typically begins ~70-75 °C).", r.current),
                        "Verify M.2 heatsink thermal pad contact and case airflow.",
                    );
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_throttled(
        &mut self,
        key: &str,
        cooldown_secs: u64,
        severity: AnomalySeverity,
        category: &str,
        title: String,
        culprit: String,
        explanation: String,
        recommendation: &str,
    ) {
        let now = Instant::now();
        if let Some(&prev) = self.last_fired.get(key) {
            if now.duration_since(prev).as_secs() < cooldown_secs {
                return;
            }
        }
        self.last_fired.insert(key.to_string(), now);
        self.events.push_front(ForensicEvent {
            timestamp: Local::now().format("%H:%M:%S").to_string(),
            severity,
            category: category.to_string(),
            title,
            culprit,
            explanation,
            recommendation: recommendation.to_string(),
        });
        while self.events.len() > 250 {
            self.events.pop_back();
        }
    }

    pub fn clear(&mut self) {
        self.events.clear();
        self.last_fired.clear();
    }
}
