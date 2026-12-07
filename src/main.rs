#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod hardware;
mod model;
mod pro;
mod sensors;
mod ui;

use cli::CliOptions;
use hardware::gpu::NvmlBackend;
use model::{AppConfig, TelemetrySnapshot};
use pro::flight_recorder::FlightRecorder;
use pro::remote::RemoteHttpServer;
use pro::reports::export_report;
use sensors::{TelemetryController, TelemetryRuntime};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

fn attach_parent_console_if_cli(args: &[String]) {
    if args.len() > 1 {
        unsafe {
            let _ = windows::Win32::System::Console::AttachConsole(
                windows::Win32::System::Console::ATTACH_PARENT_PROCESS,
            );
        }
    }
}

fn build_app_icon() -> egui::IconData {
    let size = 64usize;
    let mut rgba = Vec::with_capacity(size * size * 4);
    let c = (size as f32 - 1.0) / 2.0;
    let r_outer = size as f32 * 0.45;
    let corner = size as f32 * 0.18;
    let inner = r_outer - corner;
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 - c).abs();
            let dy = (y as f32 - c).abs();
            let dist = (dx - inner).max(0.0).hypot((dy - inner).max(0.0)) - corner;
            if dist > 1.0 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            } else {
                let alpha = ((1.0 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                let t = y as f32 / size as f32;
                let (mut r, mut g, mut b) = (
                    (11.0 + 10.0 * t) as u8,
                    (18.0 + 18.0 * t) as u8,
                    (32.0 + 26.0 * t) as u8,
                );
                if dist > -(size as f32) * 0.055 {
                    (r, g, b) = (56, 189, 248);
                }
                let nx = (x as f32 - c) / (size as f32 * 0.35);
                let ny = (y as f32 - c) / (size as f32 * 0.35);
                let in_bolt = ((-0.55..=0.05).contains(&ny) && (nx - (-0.12 - ny * 0.45)).abs() < 0.22)
                    || ((-0.05..=0.58).contains(&ny) && (nx - (0.14 - ny * 0.45)).abs() < 0.22)
                    || ((-0.10..=0.12).contains(&ny) && (-0.35..=0.35).contains(&nx));
                let in_pins = ((nx.abs() - 0.85).abs() < 0.09
                    && (ny.abs() < 0.12 || (ny.abs() - 0.42).abs() < 0.10))
                    || ((ny.abs() - 0.85).abs() < 0.09
                        && (nx.abs() < 0.12 || (nx.abs() - 0.42).abs() < 0.10));
                if in_bolt {
                    (r, g, b) = (56, 215, 255);
                } else if in_pins {
                    (r, g, b) = (34, 197, 94);
                }
                rgba.extend_from_slice(&[r, g, b, alpha]);
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    attach_parent_console_if_cli(&args);
    let computer_name = hardware::system::get_computer_name();
    let opts = CliOptions::parse_args(&args, &computer_name);

    if opts.show_help {
        println!("{}", CliOptions::help_text());
        return;
    }
    if opts.show_version {
        println!(
            "HWForge Pro {} (Rust {}, x86_64 Windows) — Clean-Room HWiNFO64 Pro Recreation",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::ARCH
        );
        return;
    }

    let nvml = NvmlBackend::try_load().map(Arc::new);
    let inventory = Arc::new(hardware::discover_system_inventory(nvml.as_deref()));

    let mut cfg = AppConfig::load();
    if let Some(rate) = opts.poll_rate_ms {
        cfg.poll_interval_ms = rate.clamp(100, 10_000);
    }
    if let Some(ref bind) = opts.server_bind {
        cfg.remote_server_bind = bind.clone();
        cfg.remote_server_enabled = true;
    }
    if let Some(ref th) = opts.initial_theme {
        cfg.theme = match th.as_str() {
            "light" => model::UiTheme::LightStudio,
            "green" => model::UiTheme::GreenPhosphor,
            "amber" => model::UiTheme::AmberPhosphor,
            "blue" => model::UiTheme::BluePhosphor,
            "mono" => model::UiTheme::Mono,
            _ => model::UiTheme::CyberObsidian,
        };
    }

    let config = Arc::new(RwLock::new(cfg));
    let snapshot = Arc::new(RwLock::new(TelemetrySnapshot::default()));
    let flight_recorder = Arc::new(RwLock::new(FlightRecorder::default()));
    let controller = Arc::new(TelemetryController::new(Arc::clone(&config)));

    let mut runtime = TelemetryRuntime::new(
        Arc::clone(&inventory),
        nvml,
        Arc::clone(&config),
        Arc::clone(&snapshot),
        Arc::clone(&flight_recorder),
        Arc::clone(&controller),
    );

    // Perform two fast warmup polls so all delta counters (CPU/Disk/Net) are live immediately
    runtime.poll_once();
    std::thread::sleep(Duration::from_millis(250));
    runtime.poll_once();

    // Handle --snapshot (prints live JSON to stdout and exits)
    if opts.json_snapshot {
        let snap = snapshot.read().unwrap().clone();
        let out = serde_json::json!({
            "inventory": &*inventory,
            "telemetry": snap,
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
        return;
    }

    // Handle automated report exports (-r, -c, -x, -h, -m, -j, --md-report)
    if !opts.reports.is_empty() {
        let snap = snapshot.read().unwrap().clone();
        for job in &opts.reports {
            match export_report(&job.format, &job.output_path, &inventory, &snap) {
                Ok(()) => println!("[HWForge Pro] Report exported: {}", job.output_path),
                Err(e) => eprintln!("[HWForge Pro] Report error: {e}"),
            }
        }
        // If only reports were requested (no logging, no explicit server), exit cleanly like HWiNFO Pro CLI!
        if opts.log_file.is_none() && opts.server_bind.is_none() && !opts.sensors_only && !opts.summary_only {
            return;
        }
    }

    // Handle Headless Mode (CLI sensor logging and/or headless Remote/Prometheus telemetry server)
    if opts.headless || (opts.log_file.is_some() && opts.max_time_secs.is_some()) {
        let _server = if opts.server_bind.is_some() || opts.log_file.is_none() {
            let bind = config.read().unwrap().remote_server_bind.clone();
            let srv = RemoteHttpServer::start(&bind, Arc::clone(&inventory), Arc::clone(&snapshot));
            if srv.running {
                println!("[HWForge Pro] Telemetry Server listening on http://{bind} (/ , /metrics , /api/v1/sensors)");
            } else if let Some(ref e) = srv.last_error {
                eprintln!("[HWForge Pro] Server bind warning: {e}");
            }
            Some(srv)
        } else {
            None
        };

        if opts.log_delay_secs > 0 {
            println!("[HWForge Pro] Waiting {}s before logging...", opts.log_delay_secs);
            std::thread::sleep(Duration::from_secs(opts.log_delay_secs));
        }
        if let Some(ref log_path) = opts.log_file {
            match controller.start_logging(log_path, opts.log_format) {
                Ok(()) => println!("[HWForge Pro] Logging sensors -> {log_path} (format={})", opts.log_format),
                Err(e) => {
                    eprintln!("[HWForge Pro] Failed to start logging: {e}");
                    return;
                }
            }
        }

        let start = Instant::now();
        let max_dur = opts.max_time_secs.map(Duration::from_secs);
        println!("[HWForge Pro] Headless telemetry engine running (Ctrl+C to stop)...");
        loop {
            runtime.poll_once();
            if let Some(limit) = max_dur {
                if start.elapsed() >= limit {
                    let rows = snapshot.read().unwrap().logging_rows_written;
                    println!("[HWForge Pro] Completed max_time={}s ({rows} rows written).", limit.as_secs());
                    break;
                }
            }
            let wait_ms = config.read().unwrap().poll_interval_ms.clamp(100, 10_000);
            std::thread::sleep(Duration::from_millis(wait_ms));
        }
        controller.stop_logging();
        return;
    }

    // Start automated logging if -l passed alongside GUI
    if let Some(ref log_path) = opts.log_file {
        let _ = controller.start_logging(log_path, opts.log_format);
    }

    // Spawn background polling thread
    let _bg_handle = runtime.spawn_background();

    // Start embedded Telemetry/Prometheus/Remote HTTP Server
    let server = {
        let cfg_r = config.read().unwrap();
        if cfg_r.remote_server_enabled {
            Some(RemoteHttpServer::start(
                &cfg_r.remote_server_bind,
                Arc::clone(&inventory),
                Arc::clone(&snapshot),
            ))
        } else {
            None
        }
    };

    let initial_tab = match opts.initial_tab.as_deref() {
        Some("visualizer") | Some("viz") | Some("graphs") => ui::ActiveTab::Visualizer,
        Some("forensics") | Some("lag") | Some("bottleneck") => ui::ActiveTab::Forensics,
        Some("sensors") => ui::ActiveTab::Sensors,
        Some("power") | Some("freq") => ui::ActiveTab::PowerFreq,
        Some("flight") => ui::ActiveTab::FlightRecorder,
        Some("events") | Some("bsod") | Some("whea") => ui::ActiveTab::EventsCrash,
        Some("processes") | Some("procs") => ui::ActiveTab::Processes,
        Some("netguard") | Some("firewall") | Some("guard") => ui::ActiveTab::NetGuard,
        Some("connections") | Some("net") => ui::ActiveTab::Connections,
        Some("ipscan") | Some("scanner") => ui::ActiveTab::IpScanner,
        Some("wifi") | Some("wlan") => ui::ActiveTab::WifiAnalyzer,
        Some("bluetooth") | Some("ble") | Some("bt") => ui::ActiveTab::BluetoothScanner,
        Some("automator") | Some("affinity") | Some("lasso") => ui::ActiveTab::Automator,
        Some("drift") | Some("diff") | Some("snapshots") => ui::ActiveTab::SystemDrift,
        Some("startup") => ui::ActiveTab::StartupApps,
        Some("services") => ui::ActiveTab::Services,
        Some("apps") => ui::ActiveTab::InstalledApps,
        Some("disk") => ui::ActiveTab::DiskSpace,
        Some("users") => ui::ActiveTab::Users,
        Some("tree") => ui::ActiveTab::SystemTree,
        Some("benchmarks") | Some("bench") => ui::ActiveTab::Benchmarks,
        Some("custom") | Some("alerts") => ui::ActiveTab::CustomAlerts,
        Some("pro") => ui::ActiveTab::ProHub,
        Some("help") | Some("guide") | Some("eli5") => ui::ActiveTab::HelpGuide,
        _ if opts.sensors_only => ui::ActiveTab::Sensors,
        _ => ui::ActiveTab::Summary,
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("HWForge Pro — {}", inventory.computer_name))
            .with_icon(Arc::new(build_app_icon()))
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([860.0, 560.0]),
        ..Default::default()
    };

    let app = ui::HwForgeApp::new(
        inventory,
        snapshot,
        flight_recorder,
        config,
        controller,
        server,
        initial_tab,
        opts.screenshot_path,
    );

    if let Err(e) = eframe::run_native(
        "HWForge Pro",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    ) {
        eprintln!("[HWForge Pro] Failed to start GUI: {e}");
    }
}
