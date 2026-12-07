#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportFormat {
    Text,
    Csv,
    Xml,
    Html,
    Mhtml,
    Json,
    Markdown,
}

#[derive(Debug, Clone)]
pub struct ReportJob {
    pub format: ReportFormat,
    pub output_path: String,
}

#[derive(Debug, Clone, Default)]
pub struct CliOptions {
    pub show_help: bool,
    pub show_version: bool,
    pub sensors_only: bool,
    pub summary_only: bool,
    pub headless: bool,
    pub utf8: bool,
    pub reports: Vec<ReportJob>,
    pub log_file: Option<String>,
    pub log_delay_secs: u64,
    pub max_time_secs: Option<u64>,
    pub poll_rate_ms: Option<u64>,
    pub log_format: u8, // 0 = HWiNFO standard, 1 = single concatenated "Sensor|Reading"
    pub server_bind: Option<String>,
    pub json_snapshot: bool,
    pub initial_tab: Option<String>,
    pub initial_theme: Option<String>,
    pub screenshot_path: Option<String>,
}

impl CliOptions {
    pub fn parse_args(args: &[String], computer_name: &str) -> Self {
        let mut opts = CliOptions::default();
        let mut i = 1;
        while i < args.len() {
            let arg = &args[i];
            let subst = |s: &str| s.replace("{comp_name}", computer_name);

            if arg == "--help" || arg == "-?" || arg == "/?" {
                opts.show_help = true;
            } else if arg == "--version" || arg == "-v" {
                opts.show_version = true;
            } else if arg == "--sensors-only" || arg == "-sensors_only" {
                opts.sensors_only = true;
            } else if arg == "--summary-only" || arg == "-summary_only" {
                opts.summary_only = true;
            } else if arg == "--headless" {
                opts.headless = true;
            } else if arg == "--snapshot" || arg == "--json" {
                opts.json_snapshot = true;
                opts.headless = true;
            } else if arg == "-utf8" || arg == "--utf8" {
                opts.utf8 = true;
            } else if let Some(val) = arg.strip_prefix("-log_delay=").or_else(|| arg.strip_prefix("--log-delay=")) {
                opts.log_delay_secs = val.parse().unwrap_or(0);
            } else if let Some(val) = arg.strip_prefix("-max_time=").or_else(|| arg.strip_prefix("--max-time=")) {
                opts.max_time_secs = val.parse().ok();
            } else if let Some(val) = arg.strip_prefix("-poll_rate=").or_else(|| arg.strip_prefix("--poll-rate=")) {
                opts.poll_rate_ms = val.parse().ok();
            } else if let Some(val) = arg.strip_prefix("-log_format=").or_else(|| arg.strip_prefix("--log-format=")) {
                opts.log_format = val.parse().unwrap_or(0);
            } else if let Some(val) = arg.strip_prefix("--server=") {
                opts.server_bind = Some(val.to_string());
            } else if let Some(val) = arg.strip_prefix("--tab=") {
                opts.initial_tab = Some(val.to_lowercase());
            } else if let Some(val) = arg.strip_prefix("--theme=") {
                opts.initial_theme = Some(val.to_lowercase());
            } else if let Some(val) = arg.strip_prefix("--screenshot=") {
                opts.screenshot_path = Some(val.to_string());
            } else if arg == "--server" {
                if let Some(next) = args.get(i + 1) {
                    opts.server_bind = Some(next.clone());
                    i += 1;
                }
            } else if let Some(path) = arg.strip_prefix("-r") {
                let p = if path.is_empty() {
                    i += 1;
                    args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}.txt"))
                } else {
                    path.to_string()
                };
                opts.reports.push(ReportJob {
                    format: ReportFormat::Text,
                    output_path: subst(&p),
                });
            } else if let Some(path) = arg.strip_prefix("-c") {
                let p = if path.is_empty() {
                    i += 1;
                    args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}.csv"))
                } else {
                    path.to_string()
                };
                opts.reports.push(ReportJob {
                    format: ReportFormat::Csv,
                    output_path: subst(&p),
                });
            } else if let Some(path) = arg.strip_prefix("-x") {
                let p = if path.is_empty() {
                    i += 1;
                    args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}.xml"))
                } else {
                    path.to_string()
                };
                opts.reports.push(ReportJob {
                    format: ReportFormat::Xml,
                    output_path: subst(&p),
                });
            } else if let Some(path) = arg.strip_prefix("-h") {
                if path.is_empty() && args.get(i + 1).is_none() {
                    opts.show_help = true;
                } else {
                    let p = if path.is_empty() {
                        i += 1;
                        args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}.html"))
                    } else {
                        path.to_string()
                    };
                    opts.reports.push(ReportJob {
                        format: ReportFormat::Html,
                        output_path: subst(&p),
                    });
                }
            } else if let Some(path) = arg.strip_prefix("-m") {
                let p = if path.is_empty() {
                    i += 1;
                    args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}.mhtml"))
                } else {
                    path.to_string()
                };
                opts.reports.push(ReportJob {
                    format: ReportFormat::Mhtml,
                    output_path: subst(&p),
                });
            } else if let Some(path) = arg.strip_prefix("-j").or_else(|| arg.strip_prefix("--json-report=")) {
                let p = if path.is_empty() {
                    i += 1;
                    args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}.json"))
                } else {
                    path.to_string()
                };
                opts.reports.push(ReportJob {
                    format: ReportFormat::Json,
                    output_path: subst(&p),
                });
            } else if let Some(path) = arg.strip_prefix("--md-report=") {
                opts.reports.push(ReportJob {
                    format: ReportFormat::Markdown,
                    output_path: subst(path),
                });
            } else if let Some(path) = arg.strip_prefix("-l") {
                let p = if path.is_empty() {
                    i += 1;
                    args.get(i).cloned().unwrap_or_else(|| format!("{computer_name}_sensors.csv"))
                } else {
                    path.to_string()
                };
                opts.log_file = Some(subst(&p));
            }
            i += 1;
        }
        opts
    }

    pub fn help_text() -> &'static str {
        r#"HWForge Pro 2.1.0 — Hardware Diagnostics, Real-Time Telemetry & Pro Sensor Suite (Rust)

USAGE:
  hwforge [OPTIONS]

HWiNFO64 PRO-COMPATIBLE AUTOMATED REPORT FLAGS (no license required):
  -r<file>             Export Text hardware report (supports {comp_name})
  -c<file>             Export CSV hardware report
  -x<file>             Export XML hardware report
  -h<file>             Export standalone interactive HTML hardware report
  -m<file>             Export MHTML hardware report
  -j<file>             Export structured JSON hardware report
  --md-report=<file>   Export Markdown hardware report
  -utf8                Force UTF-8 encoding (default is UTF-8)

HWiNFO64 PRO-COMPATIBLE SENSOR LOGGING FLAGS:
  -l<file>             Start automatic sensor logging to CSV or JSONL (by extension)
  -log_delay=<sec>     Delay before logging starts (default: 0)
  -max_time=<sec>      Stop logging automatically after N seconds
  -poll_rate=<ms>      Sensor polling interval in milliseconds (default: 1000)
  -log_format=<0|1>    0 = Standard HWiNFO CSV, 1 = Concatenated "Sensor|Reading" header

MODES & TELEMETRY SERVER:
  --sensors-only       Launch directly into Sensors tab
  --summary-only       Launch directly into System Summary tab
  --headless           Run without GUI (for CLI logging / Prometheus / Remote server)
  --snapshot           Print live hardware + sensor JSON snapshot to stdout and exit
  --server <addr:port> Bind HTTP/JSON/Prometheus/Remote server (default: 127.0.0.1:19850)
  --version, -v        Print version info
  --help               Show this help

EXAMPLES:
  hwforge -h{comp_name}_report.html -j{comp_name}.json
  hwforge -l{comp_name}_sensors.csv -poll_rate=500 -max_time=30 -log_format=1 --headless
  hwforge --headless --server 0.0.0.0:19850
"#
    }
}
