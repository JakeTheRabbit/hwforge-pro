use crate::model::{RemotePeer, SensorKind, SystemInventory, TelemetrySnapshot};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tiny_http::{Header, Response, Server};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireSensor {
    pub id: String,
    pub group_id: String,
    pub group_name: String,
    pub label: String,
    pub unit: String,
    pub kind: SensorKind,
    pub current: f64,
    pub min: f64,
    pub max: f64,
    pub avg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WireSensorsPayload {
    pub app: String,
    pub version: String,
    pub hostname: String,
    pub timestamp: String,
    pub poll_duration_ms: f64,
    pub sensors: Vec<WireSensor>,
}

pub struct RemoteHttpServer {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    pub bind_addr: String,
    pub running: bool,
    pub last_error: Option<String>,
}

impl RemoteHttpServer {
    pub fn start(
        bind_addr: &str,
        inventory: Arc<SystemInventory>,
        telemetry: Arc<RwLock<TelemetrySnapshot>>,
    ) -> Self {
        let stop_flag = Arc::new(AtomicBool::new(false));
        match Server::http(bind_addr) {
            Ok(server) => {
                let stop_clone = Arc::clone(&stop_flag);
                let addr_str = bind_addr.to_string();
                let handle = std::thread::spawn(move || {
                    while !stop_clone.load(Ordering::Relaxed) {
                        match server.recv_timeout(Duration::from_millis(250)) {
                            Ok(Some(req)) => {
                                handle_request(req, &inventory, &telemetry);
                            }
                            Ok(None) => {}
                            Err(_) => break,
                        }
                    }
                });
                Self {
                    stop_flag,
                    handle: Some(handle),
                    bind_addr: addr_str,
                    running: true,
                    last_error: None,
                }
            }
            Err(e) => Self {
                stop_flag,
                handle: None,
                bind_addr: bind_addr.to_string(),
                running: false,
                last_error: Some(format!("Failed to bind {bind_addr}: {e}")),
            },
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.running = false;
    }
}

impl Drop for RemoteHttpServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn handle_request(
    req: tiny_http::Request,
    inventory: &SystemInventory,
    telemetry: &RwLock<TelemetrySnapshot>,
) {
    let url = req.url().split('?').next().unwrap_or("/");
    let cors = Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap();

    match url {
        "/" | "/index.html" => {
            let ct = Header::from_bytes(&b"Content-Type"[..], &b"text/html; charset=utf-8"[..]).unwrap();
            let resp = Response::from_string(WEB_DASHBOARD_HTML)
                .with_header(ct)
                .with_header(cors);
            let _ = req.respond(resp);
        }
        "/api/v1/sensors" => {
            let payload = build_wire_payload(inventory, telemetry);
            let body = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
            let ct = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
            let resp = Response::from_string(body).with_header(ct).with_header(cors);
            let _ = req.respond(resp);
        }
        "/api/v1/system" => {
            let body = serde_json::to_string_pretty(inventory).unwrap_or_else(|_| "{}".to_string());
            let ct = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
            let resp = Response::from_string(body).with_header(ct).with_header(cors);
            let _ = req.respond(resp);
        }
        "/api/v1/summary" => {
            let snap = telemetry.read().unwrap();
            let summary = serde_json::json!({
                "hostname": inventory.computer_name,
                "cpu": inventory.cpu.brand,
                "cores": format!("{}C/{}T", inventory.cpu.physical_cores, inventory.cpu.logical_processors),
                "ram_gb": (inventory.memory.total_physical_bytes as f64 / 1073741824.0).round(),
                "gpus": inventory.gpus.iter().map(|g| &g.name).collect::<Vec<_>>(),
                "os": inventory.os.os_name,
                "sensor_count": snap.readings.len(),
                "poll_ms": snap.poll_duration_ms,
                "shared_mem_active": snap.shared_mem.active,
            });
            let body = serde_json::to_string_pretty(&summary).unwrap_or_else(|_| "{}".to_string());
            let ct = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
            let resp = Response::from_string(body).with_header(ct).with_header(cors);
            let _ = req.respond(resp);
        }
        "/metrics" => {
            let prom = build_prometheus_metrics(inventory, telemetry);
            let ct = Header::from_bytes(
                &b"Content-Type"[..],
                &b"text/plain; version=0.0.4; charset=utf-8"[..],
            )
            .unwrap();
            let resp = Response::from_string(prom).with_header(ct).with_header(cors);
            let _ = req.respond(resp);
        }
        _ => {
            let resp = Response::from_string("404 Not Found").with_status_code(404);
            let _ = req.respond(resp);
        }
    }
}

fn build_wire_payload(
    inventory: &SystemInventory,
    telemetry: &RwLock<TelemetrySnapshot>,
) -> WireSensorsPayload {
    let snap = telemetry.read().unwrap();
    let mut sensors = Vec::with_capacity(snap.readings_order.len());
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            if r.source == "Local" {
                sensors.push(WireSensor {
                    id: r.id.clone(),
                    group_id: r.group_id.clone(),
                    group_name: r.group_name.clone(),
                    label: r.label.clone(),
                    unit: r.unit.clone(),
                    kind: r.kind,
                    current: r.current,
                    min: r.min,
                    max: r.max,
                    avg: r.avg,
                });
            }
        }
    }
    WireSensorsPayload {
        app: "HWForge Pro".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        hostname: inventory.computer_name.clone(),
        timestamp: snap.timestamp.to_rfc3339(),
        poll_duration_ms: snap.poll_duration_ms,
        sensors,
    }
}

fn build_prometheus_metrics(
    inventory: &SystemInventory,
    telemetry: &RwLock<TelemetrySnapshot>,
) -> String {
    let snap = telemetry.read().unwrap();
    let mut out = String::with_capacity(8192);
    out.push_str("# HELP hwforge_sensor_value Live hardware sensor reading from HWForge Pro\n");
    out.push_str("# TYPE hwforge_sensor_value gauge\n");
    let host = prom_escape(&inventory.computer_name);
    for id in &snap.readings_order {
        if let Some(r) = snap.readings.get(id) {
            out.push_str(&format!(
                "hwforge_sensor_value{{host=\"{}\",source=\"{}\",id=\"{}\",group=\"{}\",label=\"{}\",unit=\"{}\",kind=\"{}\"}} {:.4}\n",
                host,
                prom_escape(&r.source),
                prom_escape(&r.id),
                prom_escape(&r.group_name),
                prom_escape(&r.label),
                prom_escape(&r.unit),
                r.kind.label(),
                r.current
            ));
        }
    }
    out.push_str("# HELP hwforge_poll_duration_ms Sensor polling cycle latency in milliseconds\n");
    out.push_str("# TYPE hwforge_poll_duration_ms gauge\n");
    out.push_str(&format!("hwforge_poll_duration_ms{{host=\"{host}\"}} {:.3}\n", snap.poll_duration_ms));
    out
}

fn prom_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

/// Polls one remote HWForge Pro node (unlimited remote nodes supported, zero 12-hour limit!)
pub fn poll_remote_peer(peer: &mut RemotePeer) -> Option<WireSensorsPayload> {
    if !peer.enabled {
        peer.connected = false;
        return None;
    }
    let base = peer.endpoint.trim().trim_end_matches('/');
    let url = if base.starts_with("http://") || base.starts_with("https://") {
        format!("{base}/api/v1/sensors")
    } else {
        format!("http://{base}/api/v1/sensors")
    };

    let t0 = Instant::now();
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(1200))
        .timeout_read(Duration::from_millis(1500))
        .build();

    match agent.get(&url).call() {
        Ok(resp) => match resp.into_json::<WireSensorsPayload>() {
            Ok(payload) => {
                peer.connected = true;
                peer.last_error = None;
                peer.last_latency_ms = Some(t0.elapsed().as_secs_f64() * 1000.0);
                peer.remote_hostname = Some(payload.hostname.clone());
                peer.sensor_count = payload.sensors.len();
                Some(payload)
            }
            Err(e) => {
                peer.connected = false;
                peer.last_error = Some(format!("JSON parse error: {e}"));
                None
            }
        },
        Err(e) => {
            peer.connected = false;
            peer.last_error = Some(format!("{e}"));
            None
        }
    }
}

const WEB_DASHBOARD_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>HWForge Pro — Live Telemetry</title>
<style>
  :root { --bg:#0b0f17; --card:#131a26; --border:#223047; --text:#e6edf7; --muted:#8b9bb4; --accent:#38bdf8; --ok:#22c55e; --warn:#f59e0b; }
  * { box-sizing:border-box; }
  body { margin:0; font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif; background:var(--bg); color:var(--text); padding:20px; }
  header { display:flex; flex-wrap:wrap; align-items:center; justify-content:space-between; gap:12px; margin-bottom:18px; border-bottom:1px solid var(--border); padding-bottom:12px; }
  h1 { margin:0; font-size:20px; letter-spacing:0.3px; }
  .badge { background:#102a43; color:var(--accent); border:1px solid #1e4e79; padding:3px 10px; border-radius:999px; font-size:12px; font-weight:600; }
  .meta { color:var(--muted); font-size:13px; display:flex; gap:14px; align-items:center; }
  .grid { display:grid; grid-template-columns:repeat(auto-fit,minmax(240px,1fr)); gap:12px; margin-bottom:18px; }
  .card { background:var(--card); border:1px solid var(--border); border-radius:10px; padding:14px; }
  .card h3 { margin:0 0 6px; font-size:12px; text-transform:uppercase; color:var(--muted); letter-spacing:0.6px; }
  .card .val { font-size:16px; font-weight:600; }
  input { background:var(--card); color:var(--text); border:1px solid var(--border); border-radius:8px; padding:8px 12px; width:100%; max-width:360px; margin-bottom:12px; }
  table { width:100%; border-collapse:collapse; background:var(--card); border:1px solid var(--border); border-radius:10px; overflow:hidden; font-size:13px; }
  th, td { text-align:left; padding:8px 12px; border-bottom:1px solid #1c2638; }
  th { background:#0f1520; color:var(--muted); font-weight:600; text-transform:uppercase; font-size:11px; }
  tr.grp td { background:#101929; color:var(--accent); font-weight:700; }
  .num { font-family:ui-monospace,Consolas,monospace; text-align:right; }
  a { color:var(--accent); text-decoration:none; }
</style>
</head>
<body>
<header>
  <div>
    <h1>HWForge Pro <span class="badge">LIVE WEB TELEMETRY</span></h1>
  </div>
  <div class="meta">
    <span id="host">Loading...</span>
    <span id="poll">Poll: -- ms</span>
    <a href="/api/v1/sensors" target="_blank">JSON API</a>
    <a href="/metrics" target="_blank">Prometheus /metrics</a>
  </div>
</header>
<div class="grid" id="summary"></div>
<input id="filter" placeholder="Filter sensors (e.g. GPU, Temp, Core, RAM, NVMe)..." />
<table>
  <thead><tr><th>Sensor</th><th class="num">Current</th><th class="num">Min</th><th class="num">Max</th><th class="num">Avg</th></tr></thead>
  <tbody id="tbody"></tbody>
</table>
<script>
let lastData = null;
async function loadSummary() {
  const r = await fetch('/api/v1/summary');
  const s = await r.json();
  document.getElementById('host').textContent = s.hostname;
  document.getElementById('summary').innerHTML = `
    <div class="card"><h3>Processor</h3><div class="val">${s.cpu}</div><div class="meta">${s.cores}</div></div>
    <div class="card"><h3>Graphics</h3><div class="val">${(s.gpus||[]).join(', ')}</div></div>
    <div class="card"><h3>Memory</h3><div class="val">${s.ram_gb} GB RAM</div></div>
    <div class="card"><h3>Operating System</h3><div class="val">${s.os}</div></div>
  `;
}
function render() {
  if (!lastData) return;
  const q = document.getElementById('filter').value.trim().toLowerCase();
  document.getElementById('poll').textContent = `Poll: ${lastData.poll_duration_ms.toFixed(1)} ms (${lastData.sensors.length} sensors)`;
  const groups = {};
  for (const s of lastData.sensors) {
    if (q && !s.label.toLowerCase().includes(q) && !s.group_name.toLowerCase().includes(q)) continue;
    (groups[s.group_name] ||= []).push(s);
  }
  let html = '';
  for (const [g, list] of Object.entries(groups)) {
    html += `<tr class="grp"><td colspan="5">${g}</td></tr>`;
    for (const s of list) {
      const f = v => `${v.toFixed(s.unit==='MHz'||s.unit==='MB'||s.unit==='Count'?0:1)} ${s.unit}`;
      html += `<tr><td>${s.label}</td><td class="num">${f(s.current)}</td><td class="num">${f(s.min)}</td><td class="num">${f(s.max)}</td><td class="num">${f(s.avg)}</td></tr>`;
    }
  }
  document.getElementById('tbody').innerHTML = html;
}
async function poll() {
  try {
    const r = await fetch('/api/v1/sensors');
    lastData = await r.json();
    render();
  } catch (e) {}
}
document.getElementById('filter').addEventListener('input', render);
loadSummary();
poll();
setInterval(poll, 1000);
</script>
</body>
</html>"#;
