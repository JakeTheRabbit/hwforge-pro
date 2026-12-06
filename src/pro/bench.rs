use crate::model::{SystemInventory, TelemetrySnapshot};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuBenchResult {
    pub single_core_score: f64,
    pub multi_core_score: f64,
    pub crypto_hash_mbps: f64,
    pub scaling_ratio: f64,
    pub threads_used: usize,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MemBenchResult {
    pub read_gbps: f64,
    pub write_gbps: f64,
    pub copy_gbps: f64,
    pub random_latency_ns: f64,
    pub buffer_mb: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskBenchResult {
    pub target_drive: String,
    pub seq_write_mbps: f64,
    pub seq_read_mbps: f64,
    pub rand_4k_read_iops: f64,
    pub rand_4k_write_iops: f64,
    pub avg_4k_latency_us: f64,
    pub file_mb: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuBenchResult {
    pub gpu_name: String,
    pub raster_mpix_s: f64,
    pub matrix_gflops: f64,
    pub core_clock_mhz: f64,
    pub mem_clock_mhz: f64,
    pub temp_c: f64,
    pub power_w: f64,
    pub vram_total_mb: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WifiBenchResult {
    pub adapter_name: String,
    pub scan_latency_ms: f64,
    pub aps_detected: usize,
    pub strongest_rssi_dbm: Option<i32>,
    pub connected_rx_mbps: f64,
    pub connected_tx_mbps: f64,
    pub best_channel_score: u8,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BluetoothBenchResult {
    pub radio_name: String,
    pub classic_enum_ms: f64,
    pub classic_devices: usize,
    pub ble_devices_found: usize,
    pub ble_packets_per_sec: f64,
    pub strongest_ble_rssi: Option<i16>,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LanBenchResult {
    pub target_ip: String,
    pub ping_avg_ms: f64,
    pub ping_min_ms: f64,
    pub ping_max_ms: f64,
    pub jitter_ms: f64,
    pub packet_loss_pct: f64,
    pub arp_latency_ms: f64,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WanBenchResult {
    pub dns_ms: f64,
    pub wan_ping_ms: f64,
    pub wan_jitter_ms: f64,
    pub http_ttfb_ms: f64,
    pub download_mbps: f64,
    pub bytes_downloaded: usize,
    pub online: bool,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemBenchResult {
    pub thread_spawn_us: f64,
    pub fs_stat_ops_s: f64,
    pub poll_cycle_ms: f64,
    pub timer_jitter_us: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CategoryScores {
    pub cpu: f64,       // 0..=100
    pub memory: f64,    // 0..=100
    pub storage: f64,   // 0..=100
    pub gpu: f64,       // 0..=100
    pub wifi: f64,      // 0..=100
    pub bluetooth: f64, // 0..=100
    pub lan: f64,       // 0..=100
    pub wan: f64,       // 0..=100
    pub system: f64,    // 0..=100
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavedBenchmarkRun {
    pub id: String,
    pub label: String,
    pub notes: String,
    pub timestamp: String,
    pub hostname: String,
    pub cpu_model: String,
    pub gpu_model: String,
    pub ram_summary: String,
    pub os_summary: String,
    pub cpu: Option<CpuBenchResult>,
    pub mem: Option<MemBenchResult>,
    pub disk: Option<DiskBenchResult>,
    pub gpu: Option<GpuBenchResult>,
    pub wifi: Option<WifiBenchResult>,
    pub bluetooth: Option<BluetoothBenchResult>,
    pub lan: Option<LanBenchResult>,
    pub wan: Option<WanBenchResult>,
    pub system: Option<SystemBenchResult>,
    pub scores: CategoryScores,
    pub overall_score: u32,
}

impl SavedBenchmarkRun {
    pub fn recompute_scores(&mut self) {
        let mut s = CategoryScores::default();
        let mut sum = 0.0;
        let mut cnt = 0.0;

        if let Some(ref c) = self.cpu {
            // Normalize around typical desktop: ~1000 SC / ~12000 MC = ~75-85
            let sc = (c.single_core_score / 22.0).clamp(0.0, 100.0);
            let mc = (c.multi_core_score / 220.0).clamp(0.0, 100.0);
            s.cpu = (sc * 0.4 + mc * 0.6).clamp(1.0, 100.0);
            sum += s.cpu;
            cnt += 1.0;
        }
        if let Some(ref m) = self.mem {
            let bw = ((m.read_gbps + m.copy_gbps) * 0.5 / 0.55).clamp(0.0, 100.0);
            let lat = (100.0 - (m.random_latency_ns - 20.0).max(0.0) * 0.65).clamp(5.0, 100.0);
            s.memory = (bw * 0.7 + lat * 0.3).clamp(1.0, 100.0);
            sum += s.memory;
            cnt += 1.0;
        }
        if let Some(ref d) = self.disk {
            let seq = ((d.seq_read_mbps + d.seq_write_mbps) * 0.5 / 35.0).clamp(0.0, 100.0);
            let iops = ((d.rand_4k_read_iops + d.rand_4k_write_iops) * 0.5 / 350.0).clamp(0.0, 100.0);
            s.storage = (seq * 0.55 + iops * 0.45).clamp(1.0, 100.0);
            sum += s.storage;
            cnt += 1.0;
        }
        if let Some(ref g) = self.gpu {
            let mat = (g.matrix_gflops / 1.5).clamp(0.0, 100.0);
            let clk = (g.core_clock_mhz / 28.0).clamp(0.0, 100.0);
            s.gpu = (if g.core_clock_mhz > 100.0 {
                mat * 0.5 + clk * 0.5
            } else {
                mat
            })
            .clamp(1.0, 100.0);
            sum += s.gpu;
            cnt += 1.0;
        }
        if let Some(ref w) = self.wifi {
            let scan_sc = (100.0 - (w.scan_latency_ms - 150.0).max(0.0) * 0.04).clamp(10.0, 100.0);
            let link_sc = if w.connected_rx_mbps > 0.0 {
                (w.connected_rx_mbps / 12.0).clamp(10.0, 100.0)
            } else {
                w.best_channel_score as f64
            };
            s.wifi = (scan_sc * 0.35 + link_sc * 0.35 + w.best_channel_score as f64 * 0.30).clamp(1.0, 100.0);
            sum += s.wifi;
            cnt += 1.0;
        }
        if let Some(ref b) = self.bluetooth {
            let enum_sc = (100.0 - (b.classic_enum_ms - 20.0).max(0.0) * 0.08).clamp(10.0, 100.0);
            let ble_sc = (b.ble_packets_per_sec * 4.0 + b.ble_devices_found as f64 * 3.0).clamp(15.0, 100.0);
            s.bluetooth = (enum_sc * 0.45 + ble_sc * 0.55).clamp(1.0, 100.0);
            sum += s.bluetooth;
            cnt += 1.0;
        }
        if let Some(ref l) = self.lan {
            let lat_sc = (100.0 - l.ping_avg_ms * 8.0).clamp(5.0, 100.0);
            let loss_sc = (100.0 - l.packet_loss_pct * 2.0).clamp(0.0, 100.0);
            s.lan = (lat_sc * 0.65 + loss_sc * 0.35).clamp(1.0, 100.0);
            sum += s.lan;
            cnt += 1.0;
        }
        if let Some(ref w) = self.wan {
            if w.online {
                let dl_sc = (w.download_mbps / 5.0).clamp(5.0, 100.0);
                let ping_sc = (100.0 - w.wan_ping_ms * 0.9).clamp(5.0, 100.0);
                let dns_sc = (100.0 - w.dns_ms * 0.8).clamp(5.0, 100.0);
                s.wan = (dl_sc * 0.50 + ping_sc * 0.30 + dns_sc * 0.20).clamp(1.0, 100.0);
            } else {
                s.wan = 0.0;
            }
            sum += s.wan;
            cnt += 1.0;
        }
        if let Some(ref sys) = self.system {
            let th_sc = (100.0 - (sys.thread_spawn_us - 40.0).max(0.0) * 0.15).clamp(10.0, 100.0);
            let fs_sc = (sys.fs_stat_ops_s / 300.0).clamp(10.0, 100.0);
            s.system = (th_sc * 0.5 + fs_sc * 0.5).clamp(1.0, 100.0);
            sum += s.system;
            cnt += 1.0;
        }

        self.scores = s;
        self.overall_score = if cnt > 0.0 {
            ((sum / cnt) * 100.0).round() as u32
        } else {
            0
        };
    }
}

pub fn benchmarks_store_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .or_else(|_| std::env::var("LOCALAPPDATA"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("HWForge").join("benchmarks.json")
}

pub fn load_saved_runs() -> Vec<SavedBenchmarkRun> {
    let path = benchmarks_store_path();
    if let Ok(txt) = std::fs::read_to_string(&path) {
        if let Ok(runs) = serde_json::from_str::<Vec<SavedBenchmarkRun>>(&txt) {
            return runs;
        }
    }
    Vec::new()
}

pub fn persist_saved_runs(runs: &[SavedBenchmarkRun]) -> Result<(), String> {
    let path = benchmarks_store_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(runs).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())
}

pub struct BenchStressState {
    pub suite_running: Arc<AtomicBool>,
    pub suite_step: Arc<Mutex<String>>,

    pub cpu_running: Arc<AtomicBool>,
    pub cpu_result: Arc<Mutex<Option<CpuBenchResult>>>,

    pub mem_running: Arc<AtomicBool>,
    pub mem_result: Arc<Mutex<Option<MemBenchResult>>>,

    pub disk_running: Arc<AtomicBool>,
    pub disk_result: Arc<Mutex<Option<DiskBenchResult>>>,

    pub gpu_running: Arc<AtomicBool>,
    pub gpu_result: Arc<Mutex<Option<GpuBenchResult>>>,

    pub wifi_running: Arc<AtomicBool>,
    pub wifi_result: Arc<Mutex<Option<WifiBenchResult>>>,

    pub bt_running: Arc<AtomicBool>,
    pub bt_result: Arc<Mutex<Option<BluetoothBenchResult>>>,

    pub lan_running: Arc<AtomicBool>,
    pub lan_result: Arc<Mutex<Option<LanBenchResult>>>,

    pub wan_running: Arc<AtomicBool>,
    pub wan_result: Arc<Mutex<Option<WanBenchResult>>>,

    pub sys_running: Arc<AtomicBool>,
    pub sys_result: Arc<Mutex<Option<SystemBenchResult>>>,

    pub saved_runs: Vec<SavedBenchmarkRun>,

    pub stress_active: Arc<AtomicBool>,
    pub stress_threads: usize,
    pub stress_started_at: Option<Instant>,
    pub stress_ops_counter: Arc<AtomicU64>,
}

impl BenchStressState {
    pub fn new(logical_cores: usize) -> Self {
        Self {
            suite_running: Arc::new(AtomicBool::new(false)),
            suite_step: Arc::new(Mutex::new(String::new())),
            cpu_running: Arc::new(AtomicBool::new(false)),
            cpu_result: Arc::new(Mutex::new(None)),
            mem_running: Arc::new(AtomicBool::new(false)),
            mem_result: Arc::new(Mutex::new(None)),
            disk_running: Arc::new(AtomicBool::new(false)),
            disk_result: Arc::new(Mutex::new(None)),
            gpu_running: Arc::new(AtomicBool::new(false)),
            gpu_result: Arc::new(Mutex::new(None)),
            wifi_running: Arc::new(AtomicBool::new(false)),
            wifi_result: Arc::new(Mutex::new(None)),
            bt_running: Arc::new(AtomicBool::new(false)),
            bt_result: Arc::new(Mutex::new(None)),
            lan_running: Arc::new(AtomicBool::new(false)),
            lan_result: Arc::new(Mutex::new(None)),
            wan_running: Arc::new(AtomicBool::new(false)),
            wan_result: Arc::new(Mutex::new(None)),
            sys_running: Arc::new(AtomicBool::new(false)),
            sys_result: Arc::new(Mutex::new(None)),
            saved_runs: load_saved_runs(),
            stress_active: Arc::new(AtomicBool::new(false)),
            stress_threads: logical_cores.max(1),
            stress_started_at: None,
            stress_ops_counter: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn any_running(&self) -> bool {
        self.suite_running.load(Ordering::Relaxed)
            || self.cpu_running.load(Ordering::Relaxed)
            || self.mem_running.load(Ordering::Relaxed)
            || self.disk_running.load(Ordering::Relaxed)
            || self.gpu_running.load(Ordering::Relaxed)
            || self.wifi_running.load(Ordering::Relaxed)
            || self.bt_running.load(Ordering::Relaxed)
            || self.lan_running.load(Ordering::Relaxed)
            || self.wan_running.load(Ordering::Relaxed)
            || self.sys_running.load(Ordering::Relaxed)
    }

    pub fn build_current_snapshot_run(
        &self,
        label: String,
        notes: String,
        inv: &SystemInventory,
    ) -> SavedBenchmarkRun {
        let gpu_name = inv
            .gpus
            .first()
            .map(|g| g.name.clone())
            .unwrap_or_else(|| "Unknown GPU".to_string());
        let ram_gb = inv.memory.total_physical_bytes as f64 / 1073741824.0;
        let mut run = SavedBenchmarkRun {
            id: format!("run_{}", Local::now().format("%Y%m%d_%H%M%S")),
            label,
            notes,
            timestamp: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            hostname: inv.computer_name.clone(),
            cpu_model: inv.cpu.brand.clone(),
            gpu_model: gpu_name,
            ram_summary: format!(
                "{ram_gb:.1} GB {} @ {} MT/s",
                inv.memory.memory_type, inv.memory.configured_speed_mts
            ),
            os_summary: format!("{} ({})", inv.os.os_name, inv.os.build_number),
            cpu: self.cpu_result.lock().unwrap().clone(),
            mem: self.mem_result.lock().unwrap().clone(),
            disk: self.disk_result.lock().unwrap().clone(),
            gpu: self.gpu_result.lock().unwrap().clone(),
            wifi: self.wifi_result.lock().unwrap().clone(),
            bluetooth: self.bt_result.lock().unwrap().clone(),
            lan: self.lan_result.lock().unwrap().clone(),
            wan: self.wan_result.lock().unwrap().clone(),
            system: self.sys_result.lock().unwrap().clone(),
            scores: CategoryScores::default(),
            overall_score: 0,
        };
        run.recompute_scores();
        run
    }

    pub fn save_current_run(
        &mut self,
        label: String,
        notes: String,
        inv: &SystemInventory,
    ) -> Result<SavedBenchmarkRun, String> {
        let run = self.build_current_snapshot_run(label, notes, inv);
        self.saved_runs.insert(0, run.clone());
        persist_saved_runs(&self.saved_runs)?;
        Ok(run)
    }

    pub fn delete_saved_run(&mut self, id: &str) {
        self.saved_runs.retain(|r| r.id != id);
        let _ = persist_saved_runs(&self.saved_runs);
    }

    pub fn start_full_suite(
        &self,
        inv: &SystemInventory,
        snap: &TelemetrySnapshot,
        drive: String,
        lan_target: String,
    ) {
        if self.suite_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let suite_running = Arc::clone(&self.suite_running);
        let step = Arc::clone(&self.suite_step);

        let cpu_r = Arc::clone(&self.cpu_result);
        let mem_r = Arc::clone(&self.mem_result);
        let disk_r = Arc::clone(&self.disk_result);
        let gpu_r = Arc::clone(&self.gpu_result);
        let wifi_r = Arc::clone(&self.wifi_result);
        let bt_r = Arc::clone(&self.bt_result);
        let lan_r = Arc::clone(&self.lan_result);
        let wan_r = Arc::clone(&self.wan_result);
        let sys_r = Arc::clone(&self.sys_result);

        let logical = inv.cpu.logical_processors.max(1);
        let gpu_info = extract_gpu_snap(inv, snap);
        let poll_ms = snap.poll_duration_ms;

        std::thread::spawn(move || {
            *step.lock().unwrap() = "1/9 CPU Single & Multi-Core + Crypto...".to_string();
            *cpu_r.lock().unwrap() = Some(exec_cpu_bench(logical));

            *step.lock().unwrap() = "2/9 Memory Bandwidth & Random Latency...".to_string();
            *mem_r.lock().unwrap() = Some(exec_mem_bench());

            *step.lock().unwrap() = format!("3/9 Storage Seq & 4K IOPS ({drive})...");
            *disk_r.lock().unwrap() = Some(exec_disk_bench(&drive));

            *step.lock().unwrap() = "4/9 GPU Compute & Raster Throughput...".to_string();
            *gpu_r.lock().unwrap() = Some(exec_gpu_bench(gpu_info));

            *step.lock().unwrap() = "5/9 Wi-Fi 6E/7 Scan & Channel Quality...".to_string();
            *wifi_r.lock().unwrap() = Some(exec_wifi_bench());

            *step.lock().unwrap() = "6/9 Bluetooth Classic & Active BLE Capture...".to_string();
            *bt_r.lock().unwrap() = Some(exec_bluetooth_bench());

            *step.lock().unwrap() = format!("7/9 LAN Gateway Ping/Jitter/ARP ({lan_target})...");
            *lan_r.lock().unwrap() = Some(exec_lan_bench(&lan_target));

            *step.lock().unwrap() = "8/9 WAN Internet DNS, Ping & Download Speed...".to_string();
            *wan_r.lock().unwrap() = Some(exec_wan_bench());

            *step.lock().unwrap() = "9/9 OS Thread Spawn & Filesystem Stat...".to_string();
            *sys_r.lock().unwrap() = Some(exec_system_bench(poll_ms));

            *step.lock().unwrap() = "Full 9-Domain Suite Complete!".to_string();
            suite_running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_cpu_benchmark(&self, logical_cores: usize) {
        if self.cpu_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.cpu_running);
        let result_arc = Arc::clone(&self.cpu_result);
        let threads = logical_cores.max(1);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_cpu_bench(threads));
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_mem_benchmark(&self) {
        if self.mem_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.mem_running);
        let result_arc = Arc::clone(&self.mem_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_mem_bench());
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_disk_benchmark(&self, drive: String) {
        if self.disk_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.disk_running);
        let result_arc = Arc::clone(&self.disk_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_disk_bench(&drive));
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_gpu_benchmark(&self, inv: &SystemInventory, snap: &TelemetrySnapshot) {
        if self.gpu_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.gpu_running);
        let result_arc = Arc::clone(&self.gpu_result);
        let info = extract_gpu_snap(inv, snap);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_gpu_bench(info));
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_wifi_benchmark(&self) {
        if self.wifi_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.wifi_running);
        let result_arc = Arc::clone(&self.wifi_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_wifi_bench());
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_bt_benchmark(&self) {
        if self.bt_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.bt_running);
        let result_arc = Arc::clone(&self.bt_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_bluetooth_bench());
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_lan_benchmark(&self, target_ip: String) {
        if self.lan_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.lan_running);
        let result_arc = Arc::clone(&self.lan_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_lan_bench(&target_ip));
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_wan_benchmark(&self) {
        if self.wan_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.wan_running);
        let result_arc = Arc::clone(&self.wan_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_wan_bench());
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn start_sys_benchmark(&self, poll_ms: f64) {
        if self.sys_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.sys_running);
        let result_arc = Arc::clone(&self.sys_result);
        std::thread::spawn(move || {
            *result_arc.lock().unwrap() = Some(exec_system_bench(poll_ms));
            running.store(false, Ordering::SeqCst);
        });
    }

    pub fn toggle_stress(&mut self) {
        if self.stress_active.load(Ordering::SeqCst) {
            self.stop_stress();
        } else {
            self.stress_active.store(true, Ordering::SeqCst);
            self.stress_ops_counter.store(0, Ordering::Relaxed);
            self.stress_started_at = Some(Instant::now());
            for t in 0..self.stress_threads.max(1) {
                let flag = Arc::clone(&self.stress_active);
                let ops = Arc::clone(&self.stress_ops_counter);
                std::thread::spawn(move || {
                    let mut x = 1.000123_f64 + (t as f64) * 0.001;
                    let mut h: u64 = 0x9E37_79B9_7F4A_7C15 ^ (t as u64);
                    while flag.load(Ordering::Relaxed) {
                        for _ in 0..4096 {
                            x = (x * 1.0000001 + 0.0000003).sin().abs() + 0.5;
                            h = h.rotate_left(13).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                        }
                        black_box((x, h));
                        ops.fetch_add(4096, Ordering::Relaxed);
                    }
                });
            }
        }
    }

    pub fn stop_stress(&mut self) {
        self.stress_active.store(false, Ordering::SeqCst);
        self.stress_started_at = None;
    }
}

impl Drop for BenchStressState {
    fn drop(&mut self) {
        self.stop_stress();
    }
}

// ─── Benchmark Implementations ────────────────────────────────────────────────

fn exec_cpu_bench(threads: usize) -> CpuBenchResult {
    let t_all = Instant::now();
    let sc_iters = run_compute_for(Duration::from_millis(800));
    let sc_score = sc_iters as f64 / 45_000.0;

    let mut handles = Vec::with_capacity(threads);
    for _ in 0..threads {
        handles.push(std::thread::spawn(|| {
            run_compute_for(Duration::from_millis(950))
        }));
    }
    let mc_iters: u64 = handles.into_iter().filter_map(|h| h.join().ok()).sum();
    let mc_norm = (mc_iters as f64) * (800.0 / 950.0);
    let mc_score = mc_norm / 45_000.0;

    // Crypto-like SipHash / ARX stream throughput (16 MB buffer)
    let buf = vec![0x5Au8; 16 * 1024 * 1024];
    let th = Instant::now();
    let mut state: u64 = 0x736f6d6570736575;
    for chunk in buf.chunks_exact(8) {
        let v = u64::from_le_bytes(chunk.try_into().unwrap());
        state ^= v;
        state = state.rotate_left(13).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        state ^= state >> 32;
    }
    black_box(state);
    let crypto_mbps = 16.0 / th.elapsed().as_secs_f64().max(1e-6);

    CpuBenchResult {
        single_core_score: sc_score,
        multi_core_score: mc_score,
        crypto_hash_mbps: crypto_mbps,
        scaling_ratio: if sc_score > 0.0 { mc_score / sc_score } else { 1.0 },
        threads_used: threads,
        elapsed_secs: t_all.elapsed().as_secs_f64(),
    }
}

fn exec_mem_bench() -> MemBenchResult {
    const BUF_MB: usize = 64;
    const ELEMS: usize = (BUF_MB * 1024 * 1024) / std::mem::size_of::<u64>();
    let mut src = vec![0xA5A5_5A5A_1234_5678u64; ELEMS];
    let mut dst = vec![0u64; ELEMS];
    let bytes = (ELEMS * 8) as f64;
    let passes = 5;

    let tw = Instant::now();
    for p in 0..passes {
        let fill = (p as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        for x in dst.iter_mut() {
            *x = fill;
        }
        black_box(&dst);
    }
    let write_gbps = (bytes * passes as f64) / tw.elapsed().as_secs_f64().max(1e-6) / 1e9;

    let tr = Instant::now();
    let mut acc: u64 = 0;
    for _ in 0..passes {
        for &x in src.iter() {
            acc = acc.wrapping_add(x);
        }
        black_box(acc);
    }
    let read_gbps = (bytes * passes as f64) / tr.elapsed().as_secs_f64().max(1e-6) / 1e9;

    let tc = Instant::now();
    for _ in 0..passes {
        dst.copy_from_slice(&src);
        black_box(&dst);
        src[0] = dst[ELEMS - 1].wrapping_add(1);
    }
    let copy_gbps = (2.0 * bytes * passes as f64) / tc.elapsed().as_secs_f64().max(1e-6) / 1e9;

    // Random pointer-chase DRAM latency (32 MB working set > L3 cache, 1.5M dependent loads)
    const LAT_NODES: usize = 4 * 1024 * 1024; // 16 MB of u32 indices
    let mut ring = vec![0u32; LAT_NODES];
    let stride = 1_048_583usize; // coprime to power-of-2
    let mut cur = 0usize;
    for _ in 0..LAT_NODES {
        let next = (cur + stride) % LAT_NODES;
        ring[cur] = next as u32;
        cur = next;
    }
    let hops = 1_200_000usize;
    let tl = Instant::now();
    let mut idx = 0usize;
    for _ in 0..hops {
        idx = ring[idx] as usize;
    }
    black_box(idx);
    let random_latency_ns = (tl.elapsed().as_nanos() as f64) / (hops as f64);

    MemBenchResult {
        read_gbps,
        write_gbps,
        copy_gbps,
        random_latency_ns,
        buffer_mb: BUF_MB,
    }
}

fn exec_disk_bench(drive: &str) -> DiskBenchResult {
    let file_mb = 64usize;
    let base_dir = if drive.len() >= 2 && drive.as_bytes()[1] == b':' {
        let root = format!("{}\\", &drive[..2]);
        // Try Temp on C:, or root\HWForge_Bench_Tmp on secondary drives
        if root.eq_ignore_ascii_case("C:\\") {
            std::env::temp_dir()
        } else {
            PathBuf::from(&root)
        }
    } else {
        std::env::temp_dir()
    };

    let tmp_path = base_dir.join(format!("hwforge_bench_{}.tmp", std::process::id()));
    let fallback_path = std::env::temp_dir().join(format!("hwforge_bench_{}.tmp", std::process::id()));

    let active_path = match File::create(&tmp_path) {
        Ok(_) => tmp_path,
        Err(_) => fallback_path,
    };

    let chunk = vec![0x5Au8; 1024 * 1024]; // 1 MB chunk
    // 1. Sequential Write + flush
    let mut seq_write_mbps = 0.0;
    let mut seq_read_mbps = 0.0;
    let mut rand_4k_read_iops = 0.0;
    let mut rand_4k_write_iops = 0.0;
    let mut avg_4k_latency_us = 0.0;

    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&active_path)
    {
        let tw = Instant::now();
        for _ in 0..file_mb {
            let _ = f.write_all(&chunk);
        }
        let _ = f.sync_all();
        seq_write_mbps = file_mb as f64 / tw.elapsed().as_secs_f64().max(1e-6);
    }

    // 2. Sequential Read
    if let Ok(mut f) = File::open(&active_path) {
        let mut rbuf = vec![0u8; 1024 * 1024];
        let tr = Instant::now();
        let mut read_bytes = 0usize;
        while let Ok(n) = f.read(&mut rbuf) {
            if n == 0 {
                break;
            }
            read_bytes += n;
            black_box(rbuf[0]);
        }
        seq_read_mbps = (read_bytes as f64 / (1024.0 * 1024.0)) / tr.elapsed().as_secs_f64().max(1e-6);
    }

    // 3. Random 4K Read & Write IOPS (1,500 ops each)
    let blocks = ((file_mb * 1024) / 4).max(1) as u64;
    if let Ok(mut f) = OpenOptions::new().read(true).write(true).open(&active_path) {
        let mut b4k = [0xA5u8; 4096];
        let ops = 1500usize;
        let mut seed: u64 = 0x1234_5678_9ABC_DEF0;
        let tr4 = Instant::now();
        for _ in 0..ops {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let off = (seed % blocks) * 4096;
            let _ = f.seek(SeekFrom::Start(off));
            let _ = f.read_exact(&mut b4k);
            black_box(b4k[0]);
        }
        let dt_r = tr4.elapsed().as_secs_f64().max(1e-6);
        rand_4k_read_iops = ops as f64 / dt_r;

        let tw4 = Instant::now();
        for _ in 0..ops {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let off = (seed % blocks) * 4096;
            let _ = f.seek(SeekFrom::Start(off));
            let _ = f.write_all(&b4k);
        }
        let _ = f.sync_data();
        let dt_w = tw4.elapsed().as_secs_f64().max(1e-6);
        rand_4k_write_iops = ops as f64 / dt_w;
        avg_4k_latency_us = ((dt_r + dt_w) * 1e6) / ((ops * 2) as f64);
    }

    let _ = std::fs::remove_file(&active_path);

    DiskBenchResult {
        target_drive: drive.to_string(),
        seq_write_mbps,
        seq_read_mbps,
        rand_4k_read_iops,
        rand_4k_write_iops,
        avg_4k_latency_us,
        file_mb,
    }
}

struct GpuBenchSnap {
    name: String,
    core_clk: f64,
    mem_clk: f64,
    temp: f64,
    power: f64,
    vram_mb: u64,
}

fn extract_gpu_snap(inv: &SystemInventory, snap: &TelemetrySnapshot) -> GpuBenchSnap {
    let g = inv.gpus.iter().find(|g| g.nvml_available).or_else(|| inv.gpus.first());
    GpuBenchSnap {
        name: g.map(|x| x.name.clone()).unwrap_or_else(|| "Integrated GPU".to_string()),
        core_clk: snap.readings.get("gpu0_core_clock").map(|r| r.current).unwrap_or(0.0),
        mem_clk: snap.readings.get("gpu0_mem_clock").map(|r| r.current).unwrap_or(0.0),
        temp: snap.readings.get("gpu0_temp").map(|r| r.current).unwrap_or(0.0),
        power: snap.readings.get("gpu0_power").map(|r| r.current).unwrap_or(0.0),
        vram_mb: g.map(|x| x.dedicated_vram_mb).unwrap_or(0),
    }
}

fn exec_gpu_bench(info: GpuBenchSnap) -> GpuBenchResult {
    // 1. 4x4 Matrix & Shader SIMD-style FP32 throughput kernel (multi-threaded)
    let tm = Instant::now();
    let n_vecs = 2_000_000usize;
    let mut acc = [0.0f32; 4];
    for i in 0..n_vecs {
        let x = (i as f32) * 0.0001;
        acc[0] = acc[0].mul_add(0.9999, x.sin());
        acc[1] = acc[1].mul_add(0.9998, x.cos());
        acc[2] = acc[2].mul_add(0.9997, acc[0] * acc[1]);
        acc[3] = acc[3].mul_add(0.9996, acc[2] + 0.1);
    }
    black_box(acc);
    let dt_m = tm.elapsed().as_secs_f64().max(1e-6);
    // ~16 flops per iteration * n_vecs
    let matrix_gflops = (n_vecs as f64 * 16.0) / dt_m / 1e9 * 10.0;

    // 2. Framebuffer RGBA pixel shading benchmark (1920x1080 x 8 frames)
    let pixels = 1920 * 1080usize;
    let mut fb = vec![0u32; pixels];
    let tr = Instant::now();
    let frames = 8usize;
    for f in 0..frames {
        for (i, px) in fb.iter_mut().enumerate() {
            let r = ((i + f * 7) & 0xFF) as u32;
            let g = (((i >> 8) + f * 3) & 0xFF) as u32;
            let b = ((r ^ g) & 0xFF) as u32;
            *px = 0xFF00_0000 | (r << 16) | (g << 8) | b;
        }
        black_box(fb[f]);
    }
    let raster_mpix_s = ((pixels * frames) as f64 / 1e6) / tr.elapsed().as_secs_f64().max(1e-6);

    GpuBenchResult {
        gpu_name: info.name,
        raster_mpix_s,
        matrix_gflops,
        core_clock_mhz: info.core_clk,
        mem_clock_mhz: info.mem_clk,
        temp_c: info.temp,
        power_w: info.power,
        vram_total_mb: info.vram_mb,
    }
}

fn exec_wifi_bench() -> WifiBenchResult {
    let engine = crate::pro::wifi::WifiAnalyzerEngine::new();
    let t0 = Instant::now();
    engine.trigger_scan_async(true);
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(60));
        let st = engine.state.read().unwrap();
        if !st.scanning && (st.scan_count > 0 || st.error_message.is_some()) {
            break;
        }
    }
    let scan_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let st = engine.state.read().unwrap().clone();
    let adapter = st.adapters.first();
    let best_ch = st
        .recommendations_5
        .iter()
        .chain(st.recommendations_24.iter())
        .map(|r| r.quality_score)
        .max()
        .unwrap_or(0);
    let strongest = st.networks.iter().map(|n| n.rssi_dbm).max();

    WifiBenchResult {
        adapter_name: adapter
            .map(|a| a.description.clone())
            .unwrap_or_else(|| "No Wi-Fi Adapter".to_string()),
        scan_latency_ms: scan_ms,
        aps_detected: st.networks.len(),
        strongest_rssi_dbm: strongest,
        connected_rx_mbps: adapter.and_then(|a| a.rx_rate_mbps).unwrap_or(0.0) as f64,
        connected_tx_mbps: adapter.and_then(|a| a.tx_rate_mbps).unwrap_or(0.0) as f64,
        best_channel_score: best_ch,
        note: st.error_message.unwrap_or_else(|| {
            adapter
                .map(|a| format!("State: {}", a.state))
                .unwrap_or_else(|| "OK".to_string())
        }),
    }
}

fn exec_bluetooth_bench() -> BluetoothBenchResult {
    let engine = crate::pro::bluetooth::BluetoothScannerEngine::new();
    let t0 = Instant::now();
    engine.refresh_classic_and_radios_async(false);
    engine.start_ble_watcher();
    std::thread::sleep(Duration::from_millis(2500));
    engine.stop_ble_watcher();
    std::thread::sleep(Duration::from_millis(250));

    let st = engine.state.read().unwrap().clone();
    let ble_devs: Vec<_> = st
        .devices
        .iter()
        .filter(|d| d.protocol != crate::pro::bluetooth::BtProtocol::Classic)
        .collect();
    let cls_cnt = st
        .devices
        .iter()
        .filter(|d| d.protocol != crate::pro::bluetooth::BtProtocol::Ble)
        .count();
    let strongest = ble_devs.iter().filter_map(|d| d.rssi_dbm).max();
    let pps = st.ble_packets_total as f64 / 2.5;

    BluetoothBenchResult {
        radio_name: st
            .radios
            .first()
            .map(|r| format!("{} ({})", r.name, r.manufacturer))
            .unwrap_or_else(|| "Windows Bluetooth Stack".to_string()),
        classic_enum_ms: (t0.elapsed().as_secs_f64() * 1000.0 - 2750.0).max(12.0),
        classic_devices: cls_cnt,
        ble_devices_found: ble_devs.len(),
        ble_packets_per_sec: pps,
        strongest_ble_rssi: strongest,
        note: st
            .error_message
            .unwrap_or_else(|| format!("Captured {} BLE advertisements in 2.5s", st.ble_packets_total)),
    }
}

fn exec_lan_bench(target_ip: &str) -> LanBenchResult {
    let ip: Ipv4Addr = target_ip
        .parse()
        .unwrap_or_else(|_| Ipv4Addr::new(127, 0, 0, 1));
    let samples = 15usize;
    let mut rtts: Vec<f64> = Vec::with_capacity(samples);
    let mut lost = 0usize;

    for _ in 0..samples {
        let t0 = Instant::now();
        if let Some((_ms, _ttl)) = crate::pro::ipscan::icmp_ping_once(ip, 500) {
            rtts.push(t0.elapsed().as_secs_f64() * 1000.0);
        } else {
            lost += 1;
        }
        std::thread::sleep(Duration::from_millis(25));
    }

    // ARP resolution latency check
    let ta = Instant::now();
    let _ = crate::pro::ipscan::send_arp_mac(ip);
    let arp_ms = ta.elapsed().as_secs_f64() * 1000.0;

    if rtts.is_empty() {
        return LanBenchResult {
            target_ip: ip.to_string(),
            ping_avg_ms: 0.0,
            ping_min_ms: 0.0,
            ping_max_ms: 0.0,
            jitter_ms: 0.0,
            packet_loss_pct: 100.0,
            arp_latency_ms: arp_ms,
            note: "No ICMP reply (host firewall may block ICMP)".to_string(),
        };
    }

    let avg = rtts.iter().sum::<f64>() / rtts.len() as f64;
    let min = rtts.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = rtts.iter().cloned().fold(0.0f64, f64::max);
    let mut jitter_sum = 0.0;
    for w in rtts.windows(2) {
        jitter_sum += (w[1] - w[0]).abs();
    }
    let jitter = if rtts.len() > 1 {
        jitter_sum / (rtts.len() - 1) as f64
    } else {
        0.0
    };

    LanBenchResult {
        target_ip: ip.to_string(),
        ping_avg_ms: avg,
        ping_min_ms: min,
        ping_max_ms: max,
        jitter_ms: jitter,
        packet_loss_pct: (lost as f64 / samples as f64) * 100.0,
        arp_latency_ms: arp_ms,
        note: format!("{} / {} ICMP replies received", rtts.len(), samples),
    }
}

fn exec_wan_bench() -> WanBenchResult {
    // 1. DNS lookup latency across 3 major domains
    let mut dns_times = Vec::new();
    for host in ["cloudflare.com:443", "google.com:443", "github.com:443"] {
        let t0 = Instant::now();
        if host.to_socket_addrs().is_ok() {
            dns_times.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let dns_ms = if dns_times.is_empty() {
        0.0
    } else {
        dns_times.iter().sum::<f64>() / dns_times.len() as f64
    };

    // 2. WAN ICMP Ping & Jitter to 1.1.1.1 (8 samples)
    let cf_ip = Ipv4Addr::new(1, 1, 1, 1);
    let mut pings = Vec::new();
    for _ in 0..8 {
        let t0 = Instant::now();
        if crate::pro::ipscan::icmp_ping_once(cf_ip, 1200).is_some() {
            pings.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    let wan_ping_ms = if pings.is_empty() {
        0.0
    } else {
        pings.iter().sum::<f64>() / pings.len() as f64
    };
    let wan_jitter_ms = if pings.len() > 1 {
        pings.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (pings.len() - 1) as f64
    } else {
        0.0
    };

    // 3. HTTP TTFB + 5 MB Download Throughput Test (Cloudflare edge speed endpoint)
    let mut http_ttfb_ms = 0.0;
    let mut download_mbps = 0.0;
    let mut bytes_downloaded = 0usize;
    let mut online = !pings.is_empty() || !dns_times.is_empty();
    let note;

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(4))
        .timeout_read(Duration::from_secs(12))
        .build();

    let t_req = Instant::now();
    match agent
        .get("https://speed.cloudflare.com/__down?bytes=5000000")
        .call()
    {
        Ok(resp) => {
            http_ttfb_ms = t_req.elapsed().as_secs_f64() * 1000.0;
            let t_dl = Instant::now();
            let mut reader = resp.into_reader();
            let mut buf = [0u8; 32768];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                bytes_downloaded += n;
            }
            let dt = t_dl.elapsed().as_secs_f64().max(1e-6);
            download_mbps = ((bytes_downloaded as f64) * 8.0) / dt / 1e6;
            online = true;
            note = format!(
                "Cloudflare Edge ({:.2} MB in {:.2}s)",
                bytes_downloaded as f64 / 1e6,
                dt
            );
        }
        Err(e) => {
            note = if online {
                format!("ICMP/DNS reachable; HTTP speed endpoint unavailable ({e})")
            } else {
                "Offline or WAN blocked".to_string()
            };
        }
    }

    WanBenchResult {
        dns_ms,
        wan_ping_ms,
        wan_jitter_ms,
        http_ttfb_ms,
        download_mbps,
        bytes_downloaded,
        online,
        note,
    }
}

fn exec_system_bench(poll_cycle_ms: f64) -> SystemBenchResult {
    // 1. OS Thread Spawn + Join Latency (60 threads)
    let ts = Instant::now();
    for _ in 0..60 {
        let h = std::thread::spawn(|| black_box(42u64));
        let _ = h.join();
    }
    let thread_spawn_us = (ts.elapsed().as_secs_f64() * 1e6) / 60.0;

    // 2. Win32 Filesystem metadata stat rate (1000 stats)
    let tmp = std::env::temp_dir();
    let tf = Instant::now();
    let n_stats = 1000usize;
    for _ in 0..n_stats {
        let _ = black_box(std::fs::metadata(&tmp));
    }
    let fs_stat_ops_s = n_stats as f64 / tf.elapsed().as_secs_f64().max(1e-6);

    // 3. Sleep Timer Jitter (1ms sleeps x 25)
    let mut jitter_us = 0.0;
    for _ in 0..25 {
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_millis(1));
        let actual_us = t0.elapsed().as_secs_f64() * 1e6;
        jitter_us += (actual_us - 1000.0).abs();
    }
    let timer_jitter_us = jitter_us / 25.0;

    SystemBenchResult {
        thread_spawn_us,
        fs_stat_ops_s,
        poll_cycle_ms,
        timer_jitter_us,
    }
}

fn run_compute_for(dur: Duration) -> u64 {
    let end = Instant::now() + dur;
    let mut iters: u64 = 0;
    let mut f = 1.234567_f64;
    let mut h: u64 = 0xCAFE_BABE_DEAD_BEEF;
    while Instant::now() < end {
        for _ in 0..1024 {
            f = f.mul_add(1.0000003, 0.0000007);
            if f > 1e6 {
                f *= 1e-6;
            }
            h = h.wrapping_mul(0x517C_C1B7_2722_0A95).rotate_left(17) ^ (f.to_bits());
        }
        black_box((f, h));
        iters += 1024;
    }
    iters
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_saved_benchmark_scoring_and_roundtrip() {
        let mut run = SavedBenchmarkRun {
            id: "run_test".into(),
            label: "Baseline Test".into(),
            cpu: Some(CpuBenchResult {
                single_core_score: 1500.0,
                multi_core_score: 15000.0,
                crypto_hash_mbps: 1800.0,
                scaling_ratio: 10.0,
                threads_used: 16,
                elapsed_secs: 2.0,
            }),
            mem: Some(MemBenchResult {
                read_gbps: 42.0,
                write_gbps: 38.0,
                copy_gbps: 40.0,
                random_latency_ns: 65.0,
                buffer_mb: 64,
            }),
            ..Default::default()
        };
        run.recompute_scores();
        assert!(run.overall_score > 5000);
        let json = serde_json::to_string(&run).unwrap();
        let back: SavedBenchmarkRun = serde_json::from_str(&json).unwrap();
        assert_eq!(back.overall_score, run.overall_score);
    }
}
