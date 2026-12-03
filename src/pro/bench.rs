use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct CpuBenchResult {
    pub single_core_score: f64,
    pub multi_core_score: f64,
    pub scaling_ratio: f64,
    pub threads_used: usize,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MemBenchResult {
    pub read_gbps: f64,
    pub write_gbps: f64,
    pub copy_gbps: f64,
    pub buffer_mb: usize,
}

pub struct BenchStressState {
    pub cpu_running: Arc<AtomicBool>,
    pub cpu_result: Arc<Mutex<Option<CpuBenchResult>>>,
    pub mem_running: Arc<AtomicBool>,
    pub mem_result: Arc<Mutex<Option<MemBenchResult>>>,
    pub stress_active: Arc<AtomicBool>,
    pub stress_threads: usize,
    pub stress_started_at: Option<Instant>,
    pub stress_ops_counter: Arc<AtomicU64>,
}

impl BenchStressState {
    pub fn new(logical_cores: usize) -> Self {
        Self {
            cpu_running: Arc::new(AtomicBool::new(false)),
            cpu_result: Arc::new(Mutex::new(None)),
            mem_running: Arc::new(AtomicBool::new(false)),
            mem_result: Arc::new(Mutex::new(None)),
            stress_active: Arc::new(AtomicBool::new(false)),
            stress_threads: logical_cores.max(1),
            stress_started_at: None,
            stress_ops_counter: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn start_cpu_benchmark(&self, logical_cores: usize) {
        if self.cpu_running.swap(true, Ordering::SeqCst) {
            return;
        }
        let running = Arc::clone(&self.cpu_running);
        let result_arc = Arc::clone(&self.cpu_result);
        let threads = logical_cores.max(1);

        std::thread::spawn(move || {
            let t_all = Instant::now();

            // 1. Single-thread timed compute pass (~1.0s)
            let sc_iters = run_compute_for(Duration::from_millis(900));
            let sc_score = sc_iters as f64 / 50_000.0;

            // 2. Multi-thread timed compute pass (~1.2s across all logical threads)
            let mut handles = Vec::with_capacity(threads);
            for _ in 0..threads {
                handles.push(std::thread::spawn(|| {
                    run_compute_for(Duration::from_millis(1100))
                }));
            }
            let mc_iters: u64 = handles.into_iter().filter_map(|h| h.join().ok()).sum();
            // Normalize to the same 900ms window as single-core
            let mc_norm = (mc_iters as f64) * (900.0 / 1100.0);
            let mc_score = mc_norm / 50_000.0;

            let res = CpuBenchResult {
                single_core_score: sc_score,
                multi_core_score: mc_score,
                scaling_ratio: if sc_score > 0.0 { mc_score / sc_score } else { 1.0 },
                threads_used: threads,
                elapsed_secs: t_all.elapsed().as_secs_f64(),
            };
            *result_arc.lock().unwrap() = Some(res);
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
            const BUF_MB: usize = 64;
            const ELEMS: usize = (BUF_MB * 1024 * 1024) / std::mem::size_of::<u64>();
            let mut src = vec![0xA5A5_5A5A_1234_5678u64; ELEMS];
            let mut dst = vec![0u64; ELEMS];
            let bytes = (ELEMS * 8) as f64;
            let passes = 6;

            // Write pass
            let tw = Instant::now();
            for p in 0..passes {
                let fill = (p as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
                for x in dst.iter_mut() {
                    *x = fill;
                }
                black_box(&dst);
            }
            let write_gbps = (bytes * passes as f64) / tw.elapsed().as_secs_f64() / 1e9;

            // Read pass
            let tr = Instant::now();
            let mut acc: u64 = 0;
            for _ in 0..passes {
                for &x in src.iter() {
                    acc = acc.wrapping_add(x);
                }
                black_box(acc);
            }
            let read_gbps = (bytes * passes as f64) / tr.elapsed().as_secs_f64() / 1e9;

            // Copy pass (2x memory traffic: read + write)
            let tc = Instant::now();
            for _ in 0..passes {
                dst.copy_from_slice(&src);
                black_box(&dst);
                src[0] = dst[ELEMS - 1].wrapping_add(1);
            }
            let copy_gbps = (2.0 * bytes * passes as f64) / tc.elapsed().as_secs_f64() / 1e9;

            *result_arc.lock().unwrap() = Some(MemBenchResult {
                read_gbps,
                write_gbps,
                copy_gbps,
                buffer_mb: BUF_MB,
            });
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
