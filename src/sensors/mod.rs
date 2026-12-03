pub mod cpu_poll;
pub mod formula;
pub mod perf_poll;
pub mod proc_poll;

use crate::hardware::gpu::NvmlBackend;
use crate::hardware::storage::query_nvme_health;
use crate::model::{
    AppConfig, FlightFrame, GroupTiming, SensorKind, SensorOverride, SensorReading, StorageDrive,
    SystemInventory, TelemetrySnapshot,
};
use crate::pro::alerts::evaluate_alerts;
use crate::pro::flight_recorder::FlightRecorder;
use crate::pro::logger::SensorLogger;
use crate::pro::remote::poll_remote_peer;
use crate::pro::rtss::RtssOsdWriter;
use crate::pro::shared_mem::SharedMemoryExporter;
use chrono::Local;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

pub struct TelemetryController {
    pub paused: AtomicBool,
    pub reset_requested: AtomicBool,
    pub stop_flag: AtomicBool,
    pub logger: Mutex<Option<SensorLogger>>,
    config: Arc<RwLock<AppConfig>>,
}

impl TelemetryController {
    pub fn new(config: Arc<RwLock<AppConfig>>) -> Self {
        Self {
            paused: AtomicBool::new(false),
            reset_requested: AtomicBool::new(false),
            stop_flag: AtomicBool::new(false),
            logger: Mutex::new(None),
            config,
        }
    }

    pub fn start_logging(&self, path: &str, log_format: u8) -> Result<(), String> {
        let logger = SensorLogger::start(path, log_format)?;
        *self.logger.lock().unwrap() = Some(logger);
        Ok(())
    }

    pub fn stop_logging(&self) {
        *self.logger.lock().unwrap() = None;
    }

    pub fn toggle_pin(&self, sensor_id: &str) {
        let mut cfg = self.config.write().unwrap();
        if !cfg.osd_pins.remove(sensor_id) {
            cfg.osd_pins.insert(sensor_id.to_string());
        }
        let _ = cfg.save();
    }
}

pub struct TelemetryRuntime {
    inventory: Arc<SystemInventory>,
    nvml: Option<Arc<NvmlBackend>>,
    config: Arc<RwLock<AppConfig>>,
    snapshot: Arc<RwLock<TelemetrySnapshot>>,
    flight_recorder: Arc<RwLock<FlightRecorder>>,
    controller: Arc<TelemetryController>,
    cpu_poller: cpu_poll::CpuPoller,
    perf_poller: perf_poll::PerfPoller,
    proc_poller: proc_poll::ProcessPoller,
    shm: SharedMemoryExporter,
    rtss: RtssOsdWriter,
    drives_cache: Vec<StorageDrive>,
    started_at: Instant,
    cycle: u64,
}

impl TelemetryRuntime {
    pub fn new(
        inventory: Arc<SystemInventory>,
        nvml: Option<Arc<NvmlBackend>>,
        config: Arc<RwLock<AppConfig>>,
        snapshot: Arc<RwLock<TelemetrySnapshot>>,
        flight_recorder: Arc<RwLock<FlightRecorder>>,
        controller: Arc<TelemetryController>,
    ) -> Self {
        // Import any existing HWiNFO64 registry custom sensors automatically
        let reg_customs = formula::import_hwinfo_registry_custom_sensors();
        if !reg_customs.is_empty() {
            let mut cfg = config.write().unwrap();
            for rc in reg_customs {
                if !cfg.custom_sensors.iter().any(|c| c.id == rc.id) {
                    cfg.custom_sensors.push(rc);
                }
            }
        }

        let cpu_poller = cpu_poll::CpuPoller::new(
            inventory.cpu.logical_processors,
            inventory.cpu.base_clock_mhz,
        );
        let perf_poller = perf_poll::PerfPoller::new();
        let proc_poller = proc_poll::ProcessPoller::new(inventory.cpu.logical_processors);
        let drives_cache = inventory.drives.clone();

        Self {
            inventory,
            nvml,
            config,
            snapshot,
            flight_recorder,
            controller,
            cpu_poller,
            perf_poller,
            proc_poller,
            shm: SharedMemoryExporter::new(),
            rtss: RtssOsdWriter::new(),
            drives_cache,
            started_at: Instant::now(),
            cycle: 0,
        }
    }

    pub fn poll_once(&mut self) {
        if self.controller.paused.load(Ordering::Relaxed) {
            self.flight_recorder.write().unwrap().mark_paused();
            return;
        }
        let t0 = Instant::now();
        let elapsed = self.started_at.elapsed().as_secs_f64();
        self.cycle += 1;

        let mut timings = Vec::with_capacity(8);

        let t_cpu = Instant::now();
        let cpu_sample = self.cpu_poller.poll();
        timings.push(GroupTiming {
            group: "CPU (NT/Power/PDH)".to_string(),
            poll_ms: t_cpu.elapsed().as_secs_f64() * 1000.0,
        });

        let t_perf = Instant::now();
        let perf_sample = self.perf_poller.poll();
        timings.push(GroupTiming {
            group: "Memory / Disk / Network".to_string(),
            poll_ms: t_perf.elapsed().as_secs_f64() * 1000.0,
        });

        let t_gpu = Instant::now();
        let nvml_samples = self
            .nvml
            .as_ref()
            .map(|n| n.poll_all())
            .unwrap_or_default();
        timings.push(GroupTiming {
            group: "GPU (NVML Direct)".to_string(),
            poll_ms: t_gpu.elapsed().as_secs_f64() * 1000.0,
        });

        // Poll NVMe health every 15 cycles
        let t_nvme = Instant::now();
        if self.cycle == 1 || self.cycle % 15 == 0 {
            for d in &mut self.drives_cache {
                if d.bus_type == "NVMe" {
                    query_nvme_health(d.index, d);
                }
            }
            timings.push(GroupTiming {
                group: "NVMe SMART IOCTL".to_string(),
                poll_ms: t_nvme.elapsed().as_secs_f64() * 1000.0,
            });
        }

        // Poll full identity-safe Process list every 2 cycles
        let include_self = self.config.read().unwrap().self_monitoring;
        let new_procs = if self.cycle <= 2 || self.cycle % 2 == 0 {
            let t_pr = Instant::now();
            let list = self.proc_poller.poll_all(include_self);
            timings.push(GroupTiming {
                group: "Process Profiler".to_string(),
                poll_ms: t_pr.elapsed().as_secs_f64() * 1000.0,
            });
            Some(list)
        } else {
            None
        };

        // Poll remote peers every 2 cycles
        let mut remote_payloads = Vec::new();
        if self.cycle % 2 == 1 {
            let t_rem = Instant::now();
            let mut polled_any = false;
            let mut cfg = self.config.write().unwrap();
            for peer in &mut cfg.remote_peers {
                if peer.enabled {
                    polled_any = true;
                    if let Some(payload) = poll_remote_peer(peer) {
                        remote_payloads.push((peer.id.clone(), peer.name.clone(), payload));
                    }
                }
            }
            if polled_any {
                timings.push(GroupTiming {
                    group: "Remote Peers (HTTP)".to_string(),
                    poll_ms: t_rem.elapsed().as_secs_f64() * 1000.0,
                });
            }
        }

        let do_reset = self.controller.reset_requested.swap(false, Ordering::AcqRel);
        let (pins, overrides, shm_enabled, rtss_enabled, temp_unit) = {
            let c = self.config.read().unwrap();
            (
                c.osd_pins.clone(),
                c.sensor_overrides.clone(),
                c.shared_memory_enabled,
                c.rtss_osd_enabled,
                c.temp_unit,
            )
        };

        let mut snap = self.snapshot.write().unwrap();
        if do_reset {
            for r in snap.readings.values_mut() {
                r.reset_stats();
            }
        }
        if let Some(procs) = new_procs {
            snap.top_processes = procs;
        }

        let mut pending: Vec<(String, String, String, String, String, SensorKind, f64, String)> = Vec::new();
        let mut upsert = |id: &str,
                          group_id: &str,
                          group_name: &str,
                          label: &str,
                          unit: &str,
                          kind: SensorKind,
                          val: f64,
                          source: &str| {
            pending.push((
                id.to_string(),
                group_id.to_string(),
                group_name.to_string(),
                label.to_string(),
                unit.to_string(),
                kind,
                val,
                source.to_string(),
            ));
        };

        // --- 1. CPU Sensors ---
        let cpu_grp = format!("CPU: {}", self.inventory.cpu.brand);
        upsert("cpu_total_util", "cpu", &cpu_grp, "Total CPU Usage", "%", SensorKind::Usage, cpu_sample.total_util_pct, "Local");
        upsert("cpu_eff_clock", "cpu", &cpu_grp, "CPU Effective Boost Clock", "MHz", SensorKind::Clock, cpu_sample.effective_clock_mhz, "Local");
        if let Some(t) = cpu_sample.acpi_temp_c {
            upsert("cpu_acpi_temp", "cpu", &cpu_grp, "ACPI Thermal Zone", "°C", SensorKind::Temperature, t, "Local");
        }
        let max_core_util = cpu_sample.per_core_util_pct.iter().copied().fold(0.0_f64, f64::max);
        upsert("cpu_max_core_util", "cpu", &cpu_grp, "Max Thread Usage", "%", SensorKind::Usage, max_core_util, "Local");

        for (i, &u) in cpu_sample.per_core_util_pct.iter().enumerate() {
            let lbl = self
                .inventory
                .cpu
                .core_topology
                .get(i)
                .map(|c| format!("{} Usage", c.label))
                .unwrap_or_else(|| format!("Thread #{i} Usage"));
            upsert(&format!("cpu_t{i}_util"), "cpu_cores", "CPU Per-Thread Utilization", &lbl, "%", SensorKind::Usage, u, "Local");
        }
        for (i, &clk) in cpu_sample.per_core_clock_mhz.iter().enumerate() {
            let lbl = self
                .inventory
                .cpu
                .core_topology
                .get(i)
                .map(|c| format!("{} Clock", c.label))
                .unwrap_or_else(|| format!("Thread #{i} Clock"));
            upsert(&format!("cpu_t{i}_clk"), "cpu_clocks", "CPU Per-Thread Clocks", &lbl, "MHz", SensorKind::Clock, clk, "Local");
        }

        // --- 2. GPU Sensors (NVML) ---
        for g in &nvml_samples {
            let gid = format!("gpu{}", g.gpu_index);
            let gname = format!("GPU #{}: {}", g.gpu_index, g.name);
            let pfx = format!("gpu{}", g.gpu_index);

            if let Some(v) = g.temp_c {
                upsert(&format!("{pfx}_temp"), &gid, &gname, "GPU Temperature", "°C", SensorKind::Temperature, v, "Local");
            }
            if let Some(v) = g.power_w {
                upsert(&format!("{pfx}_power"), &gid, &gname, "GPU Power Draw", "W", SensorKind::Power, v, "Local");
                if let Some(lim) = g.power_limit_w {
                    if lim > 0.0 {
                        upsert(&format!("{pfx}_power_pct"), &gid, &gname, "GPU Power Limit %", "%", SensorKind::Usage, (v / lim * 100.0).clamp(0.0, 200.0), "Local");
                    }
                }
            }
            if let Some(v) = g.core_clock_mhz {
                upsert(&format!("{pfx}_core_clock"), &gid, &gname, "GPU Core Clock", "MHz", SensorKind::Clock, v, "Local");
            }
            if let Some(v) = g.mem_clock_mhz {
                upsert(&format!("{pfx}_mem_clock"), &gid, &gname, "GPU Memory Clock", "MHz", SensorKind::Clock, v, "Local");
            }
            if let Some(v) = g.fan_speed_pct {
                upsert(&format!("{pfx}_fan"), &gid, &gname, "GPU Fan Speed", "%", SensorKind::Fan, v, "Local");
            }
            if let Some(v) = g.gpu_util_pct {
                upsert(&format!("{pfx}_util"), &gid, &gname, "GPU Core Load", "%", SensorKind::Usage, v, "Local");
            }
            if let Some(v) = g.mem_ctrl_util_pct {
                upsert(&format!("{pfx}_mem_ctrl"), &gid, &gname, "GPU Memory Controller Load", "%", SensorKind::Usage, v, "Local");
            }
            if let Some(v) = g.encoder_util_pct {
                upsert(&format!("{pfx}_enc_util"), &gid, &gname, "GPU Video Encoder Load", "%", SensorKind::Usage, v, "Local");
            }
            if let Some(v) = g.decoder_util_pct {
                upsert(&format!("{pfx}_dec_util"), &gid, &gname, "GPU Video Decoder Load", "%", SensorKind::Usage, v, "Local");
            }
            if let (Some(used), Some(total)) = (g.vram_used_mb, g.vram_total_mb) {
                upsert(&format!("{pfx}_vram_used"), &gid, &gname, "GPU VRAM Used", "MB", SensorKind::Other, used, "Local");
                upsert(&format!("{pfx}_vram_free"), &gid, &gname, "GPU VRAM Free", "MB", SensorKind::Other, (total - used).max(0.0), "Local");
                if total > 0.0 {
                    upsert(&format!("{pfx}_vram_pct"), &gid, &gname, "GPU VRAM Load", "%", SensorKind::Usage, (used / total * 100.0).clamp(0.0, 100.0), "Local");
                }
            }
            if let Some(v) = g.pcie_tx_kbps {
                upsert(&format!("{pfx}_pcie_tx"), &gid, &gname, "GPU PCIe TX Throughput", "MB/s", SensorKind::Other, v / 1024.0, "Local");
            }
            if let Some(v) = g.pcie_rx_kbps {
                upsert(&format!("{pfx}_pcie_rx"), &gid, &gname, "GPU PCIe RX Throughput", "MB/s", SensorKind::Other, v / 1024.0, "Local");
            }
            if let Some(ps) = g.pstate {
                upsert(&format!("{pfx}_pstate"), &gid, &gname, "GPU Performance State", "P-State", SensorKind::Other, ps as f64, "Local");
            }
            if let Some(reasons) = g.throttle_reasons {
                let pwr_cap = if (reasons & 0x04) != 0 { 1.0 } else { 0.0 };
                let therm_cap = if (reasons & 0x60) != 0 { 1.0 } else { 0.0 };
                upsert(&format!("{pfx}_perf_pwr_cap"), &gid, &gname, "Perf Limit — Power Cap", "Yes/No", SensorKind::Other, pwr_cap, "Local");
                upsert(&format!("{pfx}_perf_therm_cap"), &gid, &gname, "Perf Limit — Thermal", "Yes/No", SensorKind::Other, therm_cap, "Local");
            }
        }

        // --- 3. Memory Sensors ---
        upsert("mem_load", "memory", "System Memory", "Physical Memory Load", "%", SensorKind::Usage, perf_sample.mem_load_pct, "Local");
        upsert("mem_used", "memory", "System Memory", "Physical Memory Used", "MB", SensorKind::Other, perf_sample.mem_used_mb, "Local");
        upsert("mem_avail", "memory", "System Memory", "Physical Memory Available", "MB", SensorKind::Other, perf_sample.mem_avail_mb, "Local");
        upsert("mem_commit_pct", "memory", "System Memory", "Virtual Commit Load", "%", SensorKind::Usage, perf_sample.commit_load_pct, "Local");
        upsert("mem_commit_used", "memory", "System Memory", "Virtual Commit Charge", "MB", SensorKind::Other, perf_sample.commit_used_mb, "Local");

        // --- 4. Storage I/O & Drive Health ---
        upsert("disk_read_mbs", "storage", "Storage I/O & Health", "Total Disk Read Rate", "MB/s", SensorKind::Other, perf_sample.disk_read_mbs, "Local");
        upsert("disk_write_mbs", "storage", "Storage I/O & Health", "Total Disk Write Rate", "MB/s", SensorKind::Other, perf_sample.disk_write_mbs, "Local");
        upsert("disk_active_pct", "storage", "Storage I/O & Health", "Total Disk Activity", "%", SensorKind::Usage, perf_sample.disk_active_pct, "Local");
        for d in &self.drives_cache {
            if let Some(t) = d.temperature_c {
                upsert(&format!("drive{}_temp", d.index), "storage", "Storage I/O & Health", &format!("{} Temperature", d.model), "°C", SensorKind::Temperature, t, "Local");
            }
            if let Some(w) = d.wear_percent {
                upsert(&format!("drive{}_wear", d.index), "storage", "Storage I/O & Health", &format!("{} Life Remaining", d.model), "%", SensorKind::Usage, (100u8.saturating_sub(w)) as f64, "Local");
            }
        }

        // --- 5. Network Traffic ---
        for (i, nic) in perf_sample.nic_traffic.iter().enumerate() {
            let gid = format!("net{i}");
            let gname = format!("Network: {}", nic.alias);
            upsert(&format!("net{i}_rx"), &gid, &gname, "Download Rate (DL)", "KB/s", SensorKind::Other, nic.rx_kbps, "Local");
            upsert(&format!("net{i}_tx"), &gid, &gname, "Upload Rate (UL)", "KB/s", SensorKind::Other, nic.tx_kbps, "Local");
            upsert(&format!("net{i}_tot_rx"), &gid, &gname, "Total Downloaded", "MB", SensorKind::Other, nic.total_rx_mb, "Local");
            upsert(&format!("net{i}_tot_tx"), &gid, &gname, "Total Uploaded", "MB", SensorKind::Other, nic.total_tx_mb, "Local");
        }

        // --- 6. System & Engine Diagnostics ---
        upsert("sys_procs", "system", "System & Engine", "Running Processes", "Count", SensorKind::Other, perf_sample.process_count, "Local");
        upsert("sys_threads", "system", "System & Engine", "Active OS Threads", "Count", SensorKind::Other, perf_sample.thread_count, "Local");
        upsert("sys_handles", "system", "System & Engine", "Open Kernel Handles", "Count", SensorKind::Other, perf_sample.handle_count, "Local");
        upsert("sys_uptime_hrs", "system", "System & Engine", "System Uptime", "h", SensorKind::Other, perf_sample.uptime_hours, "Local");
        if let Some(batt) = perf_sample.battery_pct {
            upsert("sys_battery_pct", "system", "System & Engine", "Battery Charge Level", "%", SensorKind::Usage, batt, "Local");
        }

        for (id, gid, gname, lbl, unit, kind, val, src) in pending.drain(..) {
            apply_reading(&mut snap, &pins, &overrides, elapsed, id, gid, gname, lbl, unit, kind, val, src);
        }

        // --- 7. Custom User Formula Sensors ---
        let vars: HashMap<String, f64> = snap
            .readings
            .iter()
            .map(|(k, r)| (k.clone(), r.current))
            .collect();
        {
            let mut cfg = self.config.write().unwrap();
            for custom in &mut cfg.custom_sensors {
                if !custom.enabled {
                    continue;
                }
                match formula::evaluate_formula(&custom.expression, &vars) {
                    Ok(val) => {
                        custom.last_error = None;
                        apply_reading(
                            &mut snap,
                            &pins,
                            &overrides,
                            elapsed,
                            custom.id.clone(),
                            "custom_user".to_string(),
                            custom.group_name.clone(),
                            custom.name.clone(),
                            custom.unit.clone(),
                            custom.kind,
                            val,
                            "Local".to_string(),
                        );
                    }
                    Err(e) => {
                        custom.last_error = Some(e);
                    }
                }
            }
        }

        // --- 8. Remote Peer Sensors ---
        for (peer_id, peer_name, payload) in remote_payloads {
            let host = if payload.hostname.is_empty() {
                peer_name
            } else {
                payload.hostname
            };
            for rs in payload.sensors {
                let rid = format!("remote_{peer_id}_{}", rs.id);
                let gid = format!("remote_{peer_id}_{}", rs.group_id);
                let gname = format!("[{host}] {}", rs.group_name);
                apply_reading(&mut snap, &pins, &overrides, elapsed, rid, gid, gname, rs.label, rs.unit, rs.kind, rs.current, host.clone());
            }
        }

        // --- 9. Polling Latency ---
        let poll_ms = t0.elapsed().as_secs_f64() * 1000.0;
        apply_reading(
            &mut snap,
            &pins,
            &overrides,
            elapsed,
            "sys_poll_ms".to_string(),
            "system".to_string(),
            "System & Engine".to_string(),
            "Sensor Poll Latency".to_string(),
            "ms".to_string(),
            SensorKind::Other,
            poll_ms,
            "Local".to_string(),
        );

        // --- 10. Alert Evaluation ---
        {
            let mut cfg = self.config.write().unwrap();
            let mut events = std::mem::take(&mut snap.alert_events);
            evaluate_alerts(&mut cfg.alert_rules, &mut snap.readings, elapsed, &mut events);
            snap.alert_events = events;
        }

        // --- 11. Shared Memory v2 + RTSS Direct In-Game OSD ---
        let t_out = Instant::now();
        let ordered_refs: Vec<&SensorReading> = snap
            .readings_order
            .iter()
            .filter_map(|id| snap.readings.get(id))
            .collect();
        let shm_status = self.shm.publish(&ordered_refs, shm_enabled);

        let pinned_refs: Vec<&SensorReading> = ordered_refs
            .iter()
            .copied()
            .filter(|r| r.pinned_osd)
            .collect();
        let rtss_status = self.rtss.update(&pinned_refs, rtss_enabled, temp_unit);
        timings.push(GroupTiming {
            group: "SHM v2 & RTSS OSD".to_string(),
            poll_ms: t_out.elapsed().as_secs_f64() * 1000.0,
        });

        // --- 12. Sensor Logger ---
        let (log_active, log_path, log_rows) = {
            let mut guard = self.controller.logger.lock().unwrap();
            if let Some(ref mut logger) = *guard {
                let _ = logger.write_row(&ordered_refs);
                (true, Some(logger.path().to_string()), logger.rows_written)
            } else {
                (false, None, 0)
            }
        };

        snap.group_timings = timings;
        snap.shared_mem = shm_status;
        snap.rtss = rtss_status;
        snap.logging_active = log_active;
        snap.logging_path = log_path;
        snap.logging_rows_written = log_rows;
        snap.timestamp = Local::now();
        snap.elapsed_secs = elapsed;
        snap.poll_duration_ms = poll_ms;
        snap.poll_count += 1;

        // --- 13. TMOG Pro Flight Recorder frame capture ---
        if self.config.read().unwrap().flight_recorder_enabled {
            let net_rx: f64 = perf_sample.nic_traffic.iter().map(|n| n.rx_kbps).sum();
            let net_tx: f64 = perf_sample.nic_traffic.iter().map(|n| n.tx_kbps).sum();
            let g0 = nvml_samples.first();
            let frame = FlightFrame {
                timestamp: snap.timestamp,
                elapsed_secs: elapsed,
                paused_gap: false,
                cpu_util_pct: cpu_sample.total_util_pct,
                cpu_clock_mhz: cpu_sample.effective_clock_mhz,
                per_core_util: cpu_sample.per_core_util_pct,
                gpu_temp_c: g0.and_then(|g| g.temp_c),
                gpu_util_pct: g0.and_then(|g| g.gpu_util_pct),
                gpu_power_w: g0.and_then(|g| g.power_w),
                gpu_vram_mb: g0.and_then(|g| g.vram_used_mb),
                mem_load_pct: perf_sample.mem_load_pct,
                disk_read_mbs: perf_sample.disk_read_mbs,
                disk_write_mbs: perf_sample.disk_write_mbs,
                net_rx_kbps: net_rx,
                net_tx_kbps: net_tx,
                top_processes: snap.top_processes.iter().take(12).cloned().collect(),
            };
            self.flight_recorder.write().unwrap().push_frame(frame);
        }
    }

    pub fn spawn_background(mut self) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            self.poll_once();
            std::thread::sleep(Duration::from_millis(250));
            self.poll_once();

            while !self.controller.stop_flag.load(Ordering::Relaxed) {
                let interval_ms = self
                    .config
                    .read()
                    .unwrap()
                    .poll_interval_ms
                    .clamp(100, 10_000);
                let wake_at = Instant::now() + Duration::from_millis(interval_ms);
                while Instant::now() < wake_at {
                    if self.controller.stop_flag.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                self.poll_once();
            }
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_reading(
    snap: &mut TelemetrySnapshot,
    pins: &HashSet<String>,
    overrides: &HashMap<String, SensorOverride>,
    elapsed: f64,
    id: String,
    group_id: String,
    group_name: String,
    default_label: String,
    unit: String,
    kind: SensorKind,
    raw_val: f64,
    source: String,
) {
    let (label, val) = if let Some(ov) = overrides.get(&id) {
        let lbl = ov
            .custom_label
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(String::from)
            .unwrap_or(default_label);
        let calibrated = raw_val * ov.scale + ov.offset;
        (lbl, calibrated)
    } else {
        (default_label, raw_val)
    };

    let pinned = pins.contains(&id);
    if let Some(existing) = snap.readings.get_mut(&id) {
        existing.label = label;
        existing.update(val, elapsed);
        existing.pinned_osd = pinned;
    } else {
        snap.readings_order.push(id.clone());
        let mut r = SensorReading::new(
            id.clone(), group_id, group_name, label, unit, kind, val, elapsed, source,
        );
        r.pinned_osd = pinned;
        snap.readings.insert(id, r);
    }
}
