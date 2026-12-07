use crate::ui::ActiveTab;
use egui::{Color32, RichText, Ui};

#[derive(Debug, Clone, Copy)]
pub struct HelpEntry {
    pub key: &'static str,
    pub category: &'static str,
    pub title: &'static str,
    pub what_it_does: &'static str,
    pub why_it_matters: &'static str,
    pub what_it_impacts: &'static str,
    pub related_tab: Option<ActiveTab>,
}

/// Complete ELI5 Knowledge Base covering EVERY setting, metric, tool, and view in HWForge Pro.
pub const HELP_ENTRIES: &[HelpEntry] = &[
    // ─── TOP BAR & WORKSPACE ──────────────────────────────────────────────────
    HelpEntry {
        key: "top_sidebar",
        category: "Top Bar & Workspace",
        title: "Minimize / Expand Sidebar (Ctrl+B)",
        what_it_does: "Shrinks the left navigation menu down to compact icons so your tables, charts, and treemaps get more horizontal screen space.",
        why_it_matters: "Useful on laptops or when using 2-column / 2x2 split-screen panes where every extra pixel of width makes data easier to read.",
        what_it_impacts: "UI layout only — saved automatically to config.json. Zero performance impact. Hover any icon when collapsed to see its full ELI5 description.",
        related_tab: None,
    },
    HelpEntry {
        key: "top_palette",
        category: "Top Bar & Workspace",
        title: "Command Palette & Global Search (Ctrl+K)",
        what_it_does: "Opens a spotlight-style instant search box that searches every screen, setting, theme, split layout, 100+ live hardware sensors, running processes, Wi-Fi networks, and Bluetooth devices all at once.",
        why_it_matters: "Instead of hunting through 25 tabs, just type 'gpu temp', 'chrome', 'split', or 'dossier' and press Enter to jump right there or copy the live value.",
        what_it_impacts: "Productivity shortcut only. Hold Shift+Enter on any view to open it in a brand-new browser tab.",
        related_tab: None,
    },
    HelpEntry {
        key: "top_pause",
        category: "Top Bar & Workspace",
        title: "Pause / Resume Live Telemetry",
        what_it_does: "Freezes all background hardware sensor polling and chart scrolling so numbers stop moving.",
        why_it_matters: "Great when you want to read a fast-changing spike, take a clean screenshot, or keep CPU wakeups at absolute zero while gaming.",
        what_it_impacts: "Stops sensor updates and Flight Recorder frames until resumed. Flight Recorder explicitly marks the paused gap instead of faking data.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "top_reset",
        category: "Top Bar & Workspace",
        title: "Reset Min / Max / Average Counters",
        what_it_does: "Wipes the recorded lowest (Min), highest (Max), and Average values on every sensor back to the current reading.",
        why_it_matters: "Think of it like pressing 'Reset Trip Odometer' in a car right before starting a game or stress test so you measure ONLY that session's peak heat and power.",
        what_it_impacts: "Clears in-memory Min/Max/Avg stats only. Does not touch saved files, benchmarks, or hardware settings.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "top_osd",
        category: "Top Bar & Workspace",
        title: "Floating Always-On-Top OSD HUD",
        what_it_does: "Opens a small, semi-transparent floating window that stays on top of your desktop apps showing any sensors you pinned.",
        why_it_matters: "Lets you watch CPU/GPU temperatures, FPS/load, or Wi-Fi signal in the corner of your screen without switching back to HWForge.",
        what_it_impacts: "Tiny GPU compositing cost. Works over borderless windowed games and desktop apps; for exclusive fullscreen DirectX/Vulkan games, enable RTSS in Pro Hub.",
        related_tab: Some(ActiveTab::ProHub),
    },
    HelpEntry {
        key: "top_specs",
        category: "Top Bar & Workspace",
        title: "Copy PC Spec Sheet (Markdown)",
        what_it_does: "Copies a neat, ready-to-paste summary of your CPU, Motherboard, BIOS, RAM speed, GPU, NVMe drives, monitors, and OS straight to your clipboard.",
        why_it_matters: "Perfect for pasting into Reddit, Discord, or tech forums when someone asks 'What are your PC specs?' without typing everything manually.",
        what_it_impacts: "Clipboard only — never uploads anything to the internet.",
        related_tab: Some(ActiveTab::Summary),
    },
    HelpEntry {
        key: "top_dossier",
        category: "Top Bar & Workspace",
        title: "One-Click Diagnostic Dossier (HTML)",
        what_it_does: "Generates a complete, self-contained health report (hardware specs, NVMe wear, bottleneck verdict, recent Windows crashes/WHEA errors, Wi-Fi status, and benchmark scores) as a styled HTML page on your Desktop and opens it.",
        why_it_matters: "Think of it as a full medical chart for your PC — ideal for troubleshooting lag, proving hardware issues for warranty/RMA, or sharing with a repair technician.",
        what_it_impacts: "Writes one local .html file to your Desktop. 100% offline — no data ever leaves your computer.",
        related_tab: Some(ActiveTab::Forensics),
    },
    HelpEntry {
        key: "top_temp_unit",
        category: "Top Bar & Workspace",
        title: "Temperature Unit Toggle (°C / °F)",
        what_it_does: "Instantly converts every temperature readout, chart axis, OSD item, and exported dossier between Celsius (°C) and Fahrenheit (°F).",
        why_it_matters: "PC builders usually compare temps in °C (where 80–90°C is hot), while everyday users in the US may prefer °F.",
        what_it_impacts: "Display conversion only (saved in config.json). Note: custom alert thresholds stay in °C internally so alerts never misfire.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "top_theme",
        category: "Top Bar & Workspace",
        title: "UI Theme Selector (6 shadcn/ui Themes)",
        what_it_does: "Switches the entire app's color palette between shadcn Dark (Zinc), Light Studio, Green, Amber, Blue, and Monochrome.",
        why_it_matters: "Pick Light Studio for bright daylight offices, Dark (Zinc) for OLED/night viewing, or Phosphor themes for classic terminal contrast.",
        what_it_impacts: "Purely visual — saved automatically in config.json.",
        related_tab: None,
    },
    HelpEntry {
        key: "top_tray",
        category: "Top Bar & Workspace",
        title: "Minimize to System Tray on Close",
        what_it_does: "When ON, clicking the window's 'X' button hides HWForge Pro into the Windows taskbar notification tray instead of shutting it down.",
        why_it_matters: "Keeps Flight Recorder, Lag Forensics, Threshold Alerts, Process Lasso rules, and Shared Memory running silently in the background while keeping your taskbar clean.",
        what_it_impacts: "App stays alive in RAM (~40–80 MB) polling sensors. Use the red 'Quit' button (or tray right-click -> Quit) to exit completely.",
        related_tab: None,
    },
    HelpEntry {
        key: "top_quit",
        category: "Top Bar & Workspace",
        title: "Full Exit (Quit HWForge Pro)",
        what_it_does: "Cleanly stops background sensor polling, HTTP telemetry server, BLE watcher, stress tests, and removes the System Tray icon before closing.",
        why_it_matters: "Use this when you want HWForge completely unloaded (for example, before running a pure benchmark or updating).",
        what_it_impacts: "Saves your config.json, then frees 100% of RAM and CPU.",
        related_tab: None,
    },
    HelpEntry {
        key: "workspace_tabs",
        category: "Top Bar & Workspace",
        title: "Browser-Style Workspace Tabs & Split Screen",
        what_it_does: "Lets you open multiple views in tabs (click '+' or press Ctrl+T, middle-click a sidebar item) and view 1, 2, 3, or 4 tabs side-by-side using the Split selector.",
        why_it_matters: "Like having multiple monitors inside one window — watch Live Sensors on the left while running Benchmarks or watching Lag Forensics on the right!",
        what_it_impacts: "Showing 4 live animated panes at once uses slightly more GPU UI redraw (~1–2%). Click any pane to focus it.",
        related_tab: None,
    },
    HelpEntry {
        key: "table_kit",
        category: "Top Bar & Workspace",
        title: "Interactive Resizable & Multi-Filter Tables",
        what_it_does: "Every major table lets you drag column borders to resize, click headers to sort, open 'Column Filters' to filter each column individually, select rows, and export directly to Markdown or Excel/TSV.",
        why_it_matters: "Makes finding a needle in a haystack (like one sketchy port among 500 sockets or one rogue process among 600) effortless.",
        what_it_impacts: "All filters are non-destructive — they only change what is shown on screen. Click 'Reset Cols' anytime to restore defaults.",
        related_tab: None,
    },

    // ─── HARDWARE INVENTORY & SENSORS ─────────────────────────────────────────
    HelpEntry {
        key: "hw_cpu_topology",
        category: "Hardware & Sensors",
        title: "CPU Cores, Threads & Hybrid P-Core / E-Core Topology",
        what_it_does: "Shows how many physical 'brains' (cores) your CPU has, how many simultaneous work lanes (threads), and on modern Intel CPUs splits them into fast Performance (P) cores and power-saving Efficiency (E) cores.",
        why_it_matters: "Games and snappy UI apps love fast P-cores; background downloads, Discord, and Windows updates run quietly on E-cores without stealing speed.",
        what_it_impacts: "Read directly via CPUID & Windows topology APIs. Safe read-only diagnostic; used by the Power & Affinity Automator to pin apps accurately.",
        related_tab: Some(ActiveTab::PowerFreq),
    },
    HelpEntry {
        key: "hw_xmp_expo",
        category: "Hardware & Sensors",
        title: "RAM Speed & XMP / EXPO Profile Check",
        what_it_does: "Compares what speed your memory sticks are actually running at (MT/s) versus the maximum speed printed on their box.",
        why_it_matters: "Many custom PCs accidentally run DDR4/DDR5 at slow factory fallback speeds (like 2133 or 4800 MT/s) because XMP (Intel) or EXPO (AMD) was never turned on in BIOS — leaving 10–20% free FPS on the table!",
        what_it_impacts: "Pure diagnostic check via raw SMBIOS Type 17 tables. If warned, enable XMP/EXPO in your motherboard BIOS.",
        related_tab: Some(ActiveTab::Summary),
    },
    HelpEntry {
        key: "hw_nvme_smart",
        category: "Hardware & Sensors",
        title: "NVMe S.M.A.R.T. Health, Wear % & Spare",
        what_it_does: "Reads your SSD's built-in health log: 'Wear / % Used' tracks how much of its rated write lifespan has been used (0% = brand new, 100% = end of rated life); 'Available Spare' is backup flash blocks left for bad cells.",
        why_it_matters: "SSDs don't click like old spinning hard drives before dying — S.M.A.R.T. wear and temperature are your only early warning before data loss!",
        what_it_impacts: "Healthy SSDs stay under 65°C, have Wear < 80%, Spare >= 90%, and 0 Media Errors. Above 70°C an NVMe drive slows down (thermal throttles).",
        related_tab: Some(ActiveTab::SystemTree),
    },
    HelpEntry {
        key: "hw_secure_boot_vbs",
        category: "Hardware & Sensors",
        title: "UEFI Secure Boot & VBS / HVCI (Core Isolation)",
        what_it_does: "Secure Boot checks that Windows hasn't been tampered with at startup. VBS/HVCI (Memory Integrity) puts critical Windows kernel code inside a protected virtual vault.",
        why_it_matters: "Modern anti-cheats (Valorant, Battlefield) require Secure Boot. VBS dramatically boosts malware protection, though it can cost ~3–5% gaming FPS on older CPUs.",
        what_it_impacts: "Read-only status check from Windows registry/firmware state.",
        related_tab: Some(ActiveTab::SystemTree),
    },
    HelpEntry {
        key: "hw_gpu_nvml",
        category: "Hardware & Sensors",
        title: "GPU Telemetry (Temp, Power Limit %, PCIe Link, P-State)",
        what_it_does: "Reads directly from the graphics driver (NVML): chip heat, how many Watts it draws vs its limit, which PCIe lane speed it's running (e.g. Gen4 x16), and its power gear (P0 = full gaming speed, P8 = desktop idle).",
        why_it_matters: "If a GPU runs at PCIe x4 instead of x16 (loose slot) or stays stuck in P8, games stutter badly. If Temp hits ~83–88°C, it cuts clock speed to protect itself.",
        what_it_impacts: "Safe GPU sensors. Ideal load temps: 60–80°C; idle: 30–48°C.",
        related_tab: Some(ActiveTab::Summary),
    },
    HelpEntry {
        key: "sensor_poll_rate",
        category: "Hardware & Sensors",
        title: "Sensor Polling Interval (ms)",
        what_it_does: "Controls how often HWForge asks your hardware for fresh readings (e.g., 1000 ms = once per second, 250 ms = 4 times per second).",
        why_it_matters: "Faster polling (250–500 ms) catches brief micro-spikes and makes graphs silky smooth. Slower polling (1000–2000 ms) saves laptop battery and reduces background wakeups.",
        what_it_impacts: "Directly affects HWForge's own CPU usage. 1000 ms is the sweet spot for everyday use (<0.5% CPU); drop to 250–500 ms when actively hunting stutters.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "sensor_baseline",
        category: "Hardware & Sensors",
        title: "Baseline Snapshot & Live Delta (Δ)",
        what_it_does: "Memorizes every sensor's current number right now, then adds a 'Δ' column showing how much higher (+12.4°C) or lower (-5.0 W) each sensor is compared to that baseline.",
        why_it_matters: "Super useful for A/B testing! Capture a baseline before repasting your CPU, cleaning dust filters, or undervolting — then instantly see exact before-vs-after gains.",
        what_it_impacts: "In-memory comparison only. Click 'Clear Baseline' anytime to hide the delta column.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "sensor_customize",
        category: "Hardware & Sensors",
        title: "Sensor Rename, Calibration (Scale/Offset) & Hide",
        what_it_does: "Lets you give any cryptic sensor a friendly label (like 'Front Intake Fan'), apply a math correction (`value * scale + offset`), or hide noisy sensors you don't care about.",
        why_it_matters: "Makes your sensor list, graphs, and OSD clean and accurate even if a motherboard sensor reports a known fixed offset.",
        what_it_impacts: "Saved permanently to config.json. Calibration changes how values display and trigger alerts.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "sensor_pin_osd",
        category: "Hardware & Sensors",
        title: "Pin to OSD / RTSS In-Game Overlay",
        what_it_does: "Adds a specific sensor to your floating desktop HUD and (when RTSS is enabled) your fullscreen DirectX/Vulkan in-game overlay.",
        why_it_matters: "Unlike HWiNFO Free's 5-item cap, HWForge lets you pin unlimited sensors in any order.",
        what_it_impacts: "Adds one text row to the overlay. Persisted in config.json.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "sensor_logging",
        category: "Hardware & Sensors",
        title: "Continuous Sensor CSV / JSONL Logging",
        what_it_does: "Records every live sensor reading at every tick into a timestamped spreadsheet file (.csv) or machine-readable stream (.jsonl).",
        why_it_matters: "If your PC crashes mid-game or overheats 30 minutes into a render, the log file survives on disk so you can inspect the exact final readings before shutdown.",
        what_it_impacts: "Tiny sequential disk write (~1–5 KB/sec). Format 0 matches classic HWiNFO CSV; Format 1 merges sensor group & name into single columns.",
        related_tab: Some(ActiveTab::Sensors),
    },
    HelpEntry {
        key: "flight_recorder",
        category: "Hardware & Sensors",
        title: "Flight Recorder (Time-Travel Scrubbing & .hwtrace)",
        what_it_does: "Acts like an airplane black box — continuously remembers the last 3,600 ticks (up to 1 hour) of CPU, GPU, RAM, Disk, Network AND which exact processes were active at every second.",
        why_it_matters: "Ever hear your fans suddenly scream for 5 seconds, open Task Manager, and the culprit is already gone? Just scrub backward on the Flight Recorder timeline to catch it red-handed!",
        what_it_impacts: "Uses a fixed ring buffer in RAM (~10–25 MB max). You can Save/Load .hwtrace files to inspect lag incidents later.",
        related_tab: Some(ActiveTab::FlightRecorder),
    },

    // ─── LAG FORENSICS, EVENTS & BSOD ─────────────────────────────────────────
    HelpEntry {
        key: "forensics_verdict",
        category: "Lag Forensics & Events/BSOD",
        title: "Live Bottleneck Verdict ('Why Did My PC Lag?')",
        what_it_does: "A real-time detective that checks CPU, GPU, RAM, Disk, Thermals, and Windows poll timing every second and tells you in plain English what is currently holding your PC back.",
        why_it_matters: "Instead of staring at 100 raw numbers wondering why a game or app stuttered, it points straight at the culprit (e.g., 'Thermal Throttling', 'Memory Thrashing', or 'Disk I/O Stall') and explains how to fix it.",
        what_it_impacts: "Runs lightweight math once per second in memory (~0.01% CPU). Never modifies your system automatically.",
        related_tab: Some(ActiveTab::Forensics),
    },
    HelpEntry {
        key: "forensics_meters",
        category: "Lag Forensics & Events/BSOD",
        title: "Subsystem Pressure Meters (CPU / GPU / RAM / Disk / Thermal)",
        what_it_does: "Five quick-glance health bars showing how close each major part of your PC is to hitting a wall (0% = relaxed, 100% = maxed out).",
        why_it_matters: "Green = smooth sailing, Amber = heavy load, Red = active bottleneck likely causing frame drops, audio crackles, or mouse stutter.",
        what_it_impacts: "Read-only visualization derived from live sensors and process counters.",
        related_tab: Some(ActiveTab::Forensics),
    },
    HelpEntry {
        key: "events_stability",
        category: "Lag Forensics & Events/BSOD",
        title: "Windows Stability Score (0–10)",
        what_it_does: "Grades your PC's recent health from 0 to 10 by checking Windows System & Application Event Logs for crashes, hardware faults, GPU driver resets, unexpected power loss, and BSOD dumps.",
        why_it_matters: "A score of 9–10 means rock-solid stability. Below 6 means something (a bad driver, unstable overclock, dying SSD, or weak power supply) is quietly crashing in the background.",
        what_it_impacts: "Read-only audit of Windows Event Logs and C:\\Windows\\Minidump. Does not clear or edit Windows logs.",
        related_tab: Some(ActiveTab::EventsCrash),
    },
    HelpEntry {
        key: "events_whea",
        category: "Lag Forensics & Events/BSOD",
        title: "WHEA Hardware Errors (Windows Hardware Error Architecture)",
        what_it_does: "Counts hardware-level errors reported directly by your CPU, RAM, motherboard chipset, or PCIe/NVMe bus.",
        why_it_matters: "Software bugs don't trigger WHEA errors — physical hardware instability does! Even 1 WHEA error usually points to an unstable CPU undervolt/overclock, flaky XMP RAM, or overheating SSD.",
        what_it_impacts: "Always investigate non-zero WHEA counts: reset BIOS overclocks to default, test RAM stability, or update motherboard BIOS.",
        related_tab: Some(ActiveTab::EventsCrash),
    },
    HelpEntry {
        key: "events_tdr",
        category: "Lag Forensics & Events/BSOD",
        title: "GPU Driver TDR (Timeout Detection & Recovery)",
        what_it_does: "Detects events (like nvlddmkm / amdkmdag / Display 4101) where your graphics card froze for more than 2 seconds and Windows had to forcibly restart the GPU driver.",
        why_it_matters: "This is the #1 cause of sudden black screens, game crashes to desktop, or 'DXGI_ERROR_DEVICE_HUNG' popups.",
        what_it_impacts: "Common fixes: dial back GPU overclock/undervolt, clean-reinstall GPU drivers (DDU), check GPU power cables, and watch VRAM/hotspot temps.",
        related_tab: Some(ActiveTab::EventsCrash),
    },
    HelpEntry {
        key: "events_kp41",
        category: "Lag Forensics & Events/BSOD",
        title: "Kernel-Power Event ID 41 (Unexpected Shutdown)",
        what_it_does: "Logged by Windows whenever the computer lost power or rebooted abruptly without a clean Windows shutdown.",
        why_it_matters: "Could be as innocent as holding the power button during a freeze or a power outage — or if it happens mid-game, a classic warning sign of an overloaded Power Supply (PSU) or severe thermal trip.",
        what_it_impacts: "Diagnostic indicator only. Pair with BSOD minidumps and Flight Recorder logs to distinguish power cuts from driver crashes.",
        related_tab: Some(ActiveTab::EventsCrash),
    },
    HelpEntry {
        key: "events_bsod",
        category: "Lag Forensics & Events/BSOD",
        title: "BSOD Minidump Parser (PAGEDU64 / MEMORY.DMP)",
        what_it_does: "Scans C:\\Windows\\Minidump\\*.dmp and C:\\Windows\\MEMORY.DMP natively in Rust and translates cryptic hex Stop Codes (like 0x00000124 or 0x00000116) into plain-English causes.",
        why_it_matters: "When a Blue Screen flashes by too fast to read, Windows saves a mini 'black box' file. HWForge reads the exact crash code and parameters without needing giant Windbg downloads.",
        what_it_impacts: "Read-only file scan. Note: Windows may require Administrator rights to read kernel dumps inside C:\\Windows\\Minidump.",
        related_tab: Some(ActiveTab::EventsCrash),
    },

    // ─── NETWORK, WI-FI, BLUETOOTH & NET GUARD ────────────────────────────────
    HelpEntry {
        key: "netguard_scopes",
        category: "Network, Wi-Fi & Bluetooth",
        title: "Net Guard Socket Scopes (Public WAN / Private LAN / Listening)",
        what_it_does: "Groups every open internet connection by who your PC is talking to: 'Public WAN' = outside internet servers, 'Private LAN' = devices on your home/office Wi-Fi, 'Listening' = ports open waiting for incoming connections.",
        why_it_matters: "Lets you spot sketchy background apps phoning home to unknown foreign servers or unexpected open ports on your machine.",
        what_it_impacts: "Read-only live socket view via Windows IP Helper API + non-blocking Reverse-DNS lookup (turns raw IPs into readable domain names).",
        related_tab: Some(ActiveTab::NetGuard),
    },
    HelpEntry {
        key: "netguard_firewall",
        category: "Network, Wi-Fi & Bluetooth",
        title: "1-Click Windows Firewall Block / Unblock",
        what_it_does: "Creates or removes real Windows Defender Firewall outbound + inbound block rules (prefixed 'HWForge-Block-') for a specific executable path.",
        why_it_matters: "Stops a noisy updater, telemetry daemon, or untrusted app from using the internet without uninstalling it or buying a paid firewall app.",
        what_it_impacts: "Immediately cuts all network access for that exact .exe (Windows will prompt UAC Admin approval if HWForge isn't elevated). Reversible anytime with 1 click ('Unblock').",
        related_tab: Some(ActiveTab::NetGuard),
    },
    HelpEntry {
        key: "netguard_watchdog",
        category: "Network, Wi-Fi & Bluetooth",
        title: "New External Connection Watchdog",
        what_it_does: "Logs an alert every time a process connects to a brand-new external Public WAN IP address it hasn't talked to earlier in this session.",
        why_it_matters: "Acts like a motion sensor for your internet connection — great for noticing when a newly launched program phones home.",
        what_it_impacts: "Passive monitoring only — never blocks connections unless you explicitly click Block.",
        related_tab: Some(ActiveTab::NetGuard),
    },
    HelpEntry {
        key: "wifi_rssi_snr",
        category: "Network, Wi-Fi & Bluetooth",
        title: "Wi-Fi Signal Strength (RSSI dBm) & Link Quality",
        what_it_does: "Measures how loud a Wi-Fi router's radio signal reaches your PC, in negative decibels (closer to 0 is stronger).",
        why_it_matters: "-30 to -55 dBm = Excellent (right next to router); -56 to -67 dBm = Good (smooth gaming/video calls); -68 to -78 dBm = Weak (expect lag spikes); below -80 dBm = barely usable.",
        what_it_impacts: "Weak signal forces your Wi-Fi card to drop down to slower speeds and retry packets, which causes huge ping spikes even on fast gigabit internet.",
        related_tab: Some(ActiveTab::WifiAnalyzer),
    },
    HelpEntry {
        key: "wifi_band_width",
        category: "Network, Wi-Fi & Bluetooth",
        title: "Wi-Fi Bands (2.4 / 5 / 6 GHz) & Channel Width (20–320 MHz)",
        what_it_does: "2.4 GHz travels far through walls but is slow and crowded. 5 GHz & 6 GHz (Wi-Fi 6E/7) are super fast with cleaner airwaves, though walls block them more easily. Channel Width is like highway lanes (wider = faster, but overlaps more neighbors).",
        why_it_matters: "Choosing an uncrowded 5/6 GHz channel (or only channels 1, 6, or 11 on 2.4 GHz) fixes most mysterious Wi-Fi lag.",
        what_it_impacts: "Check the Smart Channel Advisor score (0–100) to find the cleanest channel to set in your router's admin page.",
        related_tab: Some(ActiveTab::WifiAnalyzer),
    },
    HelpEntry {
        key: "wifi_bss_load",
        category: "Network, Wi-Fi & Bluetooth",
        title: "BSS Load (Channel Utilization % & Connected Clients) + IE Dissector",
        what_it_does: "Decodes hidden technical announcements (Information Elements) inside every Wi-Fi beacon — showing how busy the airtime is (Channel Util %), how many devices are on that AP, security (WPA2/WPA3), and fast-roaming support (802.11k/v/r).",
        why_it_matters: "Even with 'full bars', if Channel Utilization is >60%, everyone on that channel has to wait in line to talk, causing jitter.",
        what_it_impacts: "Passive beacon inspection via native Windows wlanapi.dll. Export '.pcap' to open beacons directly in Wireshark.",
        related_tab: Some(ActiveTab::WifiAnalyzer),
    },
    HelpEntry {
        key: "bt_classic_vs_ble",
        category: "Network, Wi-Fi & Bluetooth",
        title: "Bluetooth Classic (BR/EDR) vs. BLE 5.x & GATT Explorer",
        what_it_does: "Classic Bluetooth handles continuous audio/controllers (headphones, Xbox pads). BLE (Low Energy) handles beacons, AirTags, smartwatches, and sensors broadcasting tiny packets. 'Inspect GATT' connects to a BLE device to read its live battery % and internal attributes.",
        why_it_matters: "Helps locate nearby lost BLE trackers (via the Distance Radar), check real battery levels, or debug IoT/smart-home hardware.",
        what_it_impacts: "Active BLE scanning uses a tiny amount of radio power while running. Inspecting GATT briefly connects to the chosen device without pairing.",
        related_tab: Some(ActiveTab::BluetoothScanner),
    },
    HelpEntry {
        key: "ipscan_engine",
        category: "Network, Wi-Fi & Bluetooth",
        title: "LAN IP Scanner (ICMP Ping, ARP MAC, NetBIOS, Ports & Wake-on-LAN)",
        what_it_does: "Sweeps your local network (e.g. 192.168.1.1–254) using up to 256 fast threads to find every live phone, router, printer, NAS, and PC — revealing its latency, MAC vendor, Windows name, open ports, and web admin page.",
        why_it_matters: "Lets you spot unknown intruders on your Wi-Fi, find a headless Raspberry Pi's IP address, or wake up a sleeping PC remotely with Wake-on-LAN (Magic Packet).",
        what_it_impacts: "Only scan networks you own or have permission to inspect! Higher thread counts finish faster; TCP Ping Fallback helps find devices that block standard ICMP ping.",
        related_tab: Some(ActiveTab::IpScanner),
    },

    // ─── POWER, AFFINITY, DRIFT & SYSTEM CONTROL ──────────────────────────────
    HelpEntry {
        key: "automator_power_plan",
        category: "Power, Affinity & System Control",
        title: "Windows Power Plan Switcher (Balanced / High Performance / Power Saver)",
        what_it_does: "Changes Windows' built-in CPU clock and sleep aggressiveness via powercfg: Power Saver caps clocks for battery, Balanced ramps up/down on demand, High Performance keeps cores awake and ready for instant response.",
        why_it_matters: "Switching to Balanced or High Performance can eliminate micro-stutters on desktops; Power Saver adds hours of laptop battery life on flights.",
        what_it_impacts: "Takes effect immediately across Windows. High Performance draws more idle Watts and heat; Balanced is best for modern hybrid Intel/AMD CPUs unless testing.",
        related_tab: Some(ActiveTab::Automator),
    },
    HelpEntry {
        key: "automator_affinity",
        category: "Power, Affinity & System Control",
        title: "CPU Core Affinity Pinning (P-Cores vs. E-Cores)",
        what_it_does: "Tells Windows which specific CPU cores a running program is allowed to use (via Win32 SetProcessAffinityMask). On hybrid Intel CPUs, HWForge auto-calculates exact P-Core and E-Core bitmasks.",
        why_it_matters: "Pinning heavy background clutter (browsers, Docker, video encoders) to E-Cores keeps your fast P-Cores 100% free and stutter-free for games or audio production!",
        what_it_impacts: "Pinning an app to fewer cores lowers its maximum speed in exchange for keeping the rest of your PC snappy. Never pin anti-cheat protected games if the anti-cheat blocks process handles.",
        related_tab: Some(ActiveTab::Automator),
    },
    HelpEntry {
        key: "automator_rules",
        category: "Power, Affinity & System Control",
        title: "Auto-Enforce Process Lasso Rules (Every 3s)",
        what_it_does: "Watches running processes every 3 seconds and automatically applies your saved Core Affinity and Priority rules whenever a matching app (like chrome.exe) launches.",
        why_it_matters: "Windows forgets manual Task Manager affinity/priority changes the moment an app restarts. Auto-Enforce keeps your tuning permanent.",
        what_it_impacts: "Rules are saved in %APPDATA%\\HWForge\\automator_rules.json. Uncheck 'Auto-Enforce' anytime to pause all automatic changes.",
        related_tab: Some(ActiveTab::Automator),
    },
    HelpEntry {
        key: "procs_identity_safe",
        category: "Power, Affinity & System Control",
        title: "Identity-Safe Process Manager (PID + CreationTime)",
        what_it_does: "Lists every running app with live CPU %, RAM MB, Disk Read/Write KB/s, Energy Impact, and parent-child tree — verifying BOTH Process ID and exact Windows start timestamp before taking any action.",
        why_it_matters: "Windows rapidly reuses Process IDs (PIDs) when short tasks close. Checking CreationTime guarantees clicking 'Terminate' can NEVER accidentally kill a brand-new unrelated process!",
        what_it_impacts: "Terminating a process immediately closes it without saving unsaved work! Raising priority to 'High' helps audio/games; avoid 'RealTime' as it can freeze mouse/keyboard input.",
        related_tab: Some(ActiveTab::Processes),
    },
    HelpEntry {
        key: "procs_self_monitor",
        category: "Power, Affinity & System Control",
        title: "Highlight Self (Self-Monitoring Mode)",
        what_it_does: "Highlights HWForge Pro's own process row so you can transparently audit exactly how much CPU, RAM, and disk I/O HWForge itself is using.",
        why_it_matters: "Honest diagnostics: if your monitoring tool uses 15% CPU (like bloated Electron tools), it spoils the measurement! HWForge stays around ~0.5–1.5% CPU.",
        what_it_impacts: "Visual highlight only.",
        related_tab: Some(ActiveTab::Processes),
    },
    HelpEntry {
        key: "drift_snapshots",
        category: "Power, Affinity & System Control",
        title: "Hardware & System Drift Snapshots ('What Changed?')",
        what_it_does: "Takes a complete fingerprint of your BIOS, OS build, GPU driver, RAM speed, NVMe wear, Startup Apps, Installed Apps, Windows Services, and latest Benchmark score — then diffs any two snapshots like 'git diff'.",
        why_it_matters: "When your PC suddenly feels slower or starts crashing after a Tuesday Windows Update or driver install, Drift Diff shows you the exact list of everything that changed!",
        what_it_impacts: "Saved locally in %APPDATA%\\HWForge\\snapshots.json (~100 KB per snapshot). Purely read-only — never reverts or uninstalls anything.",
        related_tab: Some(ActiveTab::SystemDrift),
    },
    HelpEntry {
        key: "disk_treemap",
        category: "Power, Affinity & System Control",
        title: "Disk Usage Cushion Treemap & Safe Cleanup (WinDirStat Engine)",
        what_it_does: "Scans any drive or folder and draws every file as a colored 3D rectangle proportional to its size — giant rectangles = giant space hogs! Click any file extension to highlight every matching file.",
        why_it_matters: "Turns finding 'where did 200 GB of my SSD go?' from a 30-minute chore into a 2-second visual glance.",
        what_it_impacts: "Scanning is read-only. 'Move to Recycle Bin' sends selected files safely to the Windows Recycle Bin (recoverable until you empty it). Never delete files inside C:\\Windows unless you know what they are!",
        related_tab: Some(ActiveTab::DiskSpace),
    },
    HelpEntry {
        key: "startup_services",
        category: "Power, Affinity & System Control",
        title: "Startup Apps & Windows Services Manager",
        what_it_does: "Startup Apps shows programs that auto-launch every time you sign into Windows (with safe reversible Disable/Enable for user HKCU entries). Services shows low-level Windows background daemons with Start/Stop controls.",
        why_it_matters: "Disabling unnecessary updaters and launchers cuts boot time and frees gigabytes of RAM every day.",
        what_it_impacts: "Disabling a Startup App is reversible (HWForge moves it to a safe backup registry key). Be careful stopping Windows Services — stopping core OS services can interrupt networking or audio until reboot.",
        related_tab: Some(ActiveTab::StartupApps),
    },

    // ─── BENCHMARKS & VISUALIZER ──────────────────────────────────────────────
    HelpEntry {
        key: "bench_9domain",
        category: "Benchmarks & Visualizer",
        title: "9-Domain Full-System Benchmark Suite & ForgeScore",
        what_it_does: "Tests 9 real-world subsystems and computes a unified 0–10,000 ForgeScore: CPU (Single/Multi/Crypto), RAM (Bandwidth + Latency), Storage (Seq + 4K IOPS), GPU, Wi-Fi, Bluetooth/BLE, LAN (Gateway Ping/Jitter), WAN (DNS + Real Download Mbps), and OS.",
        why_it_matters: "Unlike single-purpose CPU benchmarks, this tests your ENTIRE daily experience — catching slow SSDs, laggy Wi-Fi, or throttled RAM in one run.",
        what_it_impacts: "Temporarily pushes CPU/RAM/Disk/Network hard for ~15–25 seconds. Close heavy games before running for consistent scores. Save runs to compare before/after upgrades!",
        related_tab: Some(ActiveTab::Benchmarks),
    },
    HelpEntry {
        key: "bench_stress",
        category: "Benchmarks & Visualizer",
        title: "Thermal Stress Test (CPU Burn)",
        what_it_does: "Runs continuous heavy math across all your CPU threads to generate maximum real-world heat and power draw.",
        why_it_matters: "Used to verify your CPU cooler mounting, fan curves, and thermal stability after building a PC or applying an undervolt.",
        what_it_impacts: "Pushes CPU to 100% load and high temperatures/fan noise! Watch your temps and click Stop immediately if CPU exceeds ~95–100°C.",
        related_tab: Some(ActiveTab::Benchmarks),
    },
    HelpEntry {
        key: "visualizer_studio",
        category: "Benchmarks & Visualizer",
        title: "Graph Builder & Unified Mission Control Visualizer",
        what_it_does: "Provides pre-built charts for every subsystem (Thermals, P/E Cores, Power/Net/Disk, Processes, Wi-Fi/BLE RF, Benchmark Radar) PLUS a Custom Graph Studio where you combine any sensors onto your own saved graphs.",
        why_it_matters: "Seeing CPU Watts, GPU Temp, and Fan RPM plotted on the same timeline reveals cause-and-effect patterns raw numbers hide.",
        what_it_impacts: "Custom graphs save automatically to %APPDATA%\\HWForge\\graphs.json. Purely read-only visualization.",
        related_tab: Some(ActiveTab::Visualizer),
    },

    // ─── PRO INTEGRATIONS, ALERTS & CLI ───────────────────────────────────────
    HelpEntry {
        key: "pro_shm",
        category: "Pro Integrations & CLI",
        title: "HWiNFO Shared Memory v2 (SHM — Unlimited)",
        what_it_does: "Publishes all live sensors into a standard Windows memory-mapped buffer (`Global\\HWiNFO_SENS_SM2`) that third-party apps (Stream Deck, Rainmeter, RivaTuner, LCD case screens) already know how to read.",
        why_it_matters: "Gives you 100% compatibility with HWiNFO ecosystem gadgets and dashboards — WITHOUT HWiNFO Free's 12-hour cutoff!",
        what_it_impacts: "Uses negligible memory (~128 KB). Local-machine only; never exposed to the network.",
        related_tab: Some(ActiveTab::ProHub),
    },
    HelpEntry {
        key: "pro_rtss",
        category: "Pro Integrations & CLI",
        title: "Direct RTSS In-Game OSD Writer (RivaTuner Statistics Server)",
        what_it_does: "Writes your pinned sensors directly into RivaTuner Statistics Server's shared memory (`RTSSSharedMemoryV2`) so they render natively inside fullscreen DirectX 11/12, Vulkan, and OpenGL games.",
        why_it_matters: "Removes the 5-item cap — display as many custom sensors as you want directly over your game.",
        what_it_impacts: "Requires RivaTuner Statistics Server (RTSS) to be running on your PC. Zero impact if RTSS isn't running ('RTSS Idle').",
        related_tab: Some(ActiveTab::ProHub),
    },
    HelpEntry {
        key: "pro_http_prom",
        category: "Pro Integrations & CLI",
        title: "Embedded HTTP Web Dashboard, REST JSON API & Prometheus /metrics",
        what_it_does: "Runs a tiny built-in web server inside HWForge exposing a live browser dashboard (/), Prometheus scraper endpoint (/metrics), and JSON APIs (/api/v1/sensors) — default 127.0.0.1:19850.",
        why_it_matters: "Check your PC's temps from your phone/tablet on your home Wi-Fi, or feed metrics directly into Grafana with zero extra helper apps.",
        what_it_impacts: "Default bind `127.0.0.1:19850` is ONLY reachable from this PC (safest). Binding `0.0.0.0:19850` lets other devices on your LAN read your live sensor values.",
        related_tab: Some(ActiveTab::ProHub),
    },
    HelpEntry {
        key: "pro_remote_peers",
        category: "Pro Integrations & CLI",
        title: "Remote Machine Monitoring (Unlimited Nodes)",
        what_it_does: "Polls other PCs running HWForge Pro over your LAN/WAN and imports their sensors right into your local Sensors table prefixed with `[HOSTNAME]`.",
        why_it_matters: "Watch your home server, NAS, or rendering rig's temperatures right beside your main desktop — no per-seat Pro fees.",
        what_it_impacts: "Light HTTP JSON fetch once per poll interval over LAN. Saved in config.json.",
        related_tab: Some(ActiveTab::ProHub),
    },
    HelpEntry {
        key: "custom_formula",
        category: "Pro Integrations & CLI",
        title: "Custom Formula Sensors",
        what_it_does: "Lets you invent your own virtual sensors using simple math formulas referencing real sensor IDs — e.g. `85.0 - gpu0_temp` (Thermal Headroom) or `max(cpu_total_util, gpu0_util)`.",
        why_it_matters: "Create derived metrics like liquid-cooling delta-T (Water Temp minus Room Temp) or total system Wattage.",
        what_it_impacts: "Evaluated safely in pure Rust (no shell execution). Saved in config.json and immediately usable in graphs, OSD, and alerts!",
        related_tab: Some(ActiveTab::CustomAlerts),
    },
    HelpEntry {
        key: "custom_alerts",
        category: "Pro Integrations & CLI",
        title: "Threshold Alerts, Cooldowns & Shell Actions",
        what_it_does: "Watches any sensor and fires an alert when it goes Above (`>`) or Below (`<`) your chosen limit — optionally playing an audio beep or running a custom command/webhook.",
        why_it_matters: "Your safety net! Get warned immediately if a liquid cooler pump dies (CPU > 92°C) or RAM hits 95% before an app crashes.",
        what_it_impacts: "Cooldown (seconds) prevents alert spam by waiting before firing again. Be careful with custom shell commands — they execute directly on Windows when triggered!",
        related_tab: Some(ActiveTab::CustomAlerts),
    },
];

pub const HELP_CATEGORIES: &[&str] = &[
    "All",
    "Top Bar & Workspace",
    "Hardware & Sensors",
    "Lag Forensics & Events/BSOD",
    "Network, Wi-Fi & Bluetooth",
    "Power, Affinity & System Control",
    "Benchmarks & Visualizer",
    "Pro Integrations & CLI",
];

pub fn lookup_help(key: &str) -> Option<&'static HelpEntry> {
    HELP_ENTRIES.iter().find(|e| e.key == key)
}

/// Concise ELI5 description for every single sidebar tab (used on sidebar/tab hover & quick context help).
pub fn tab_eli5(tab: ActiveTab) -> (&'static str, &'static str, &'static str) {
    match tab {
        ActiveTab::Summary => (
            "Your PC's live dashboard: CPU, GPU, RAM, Drives, Network, and OS specs at a glance.",
            "Gives you an instant health & hardware checkup without digging through menus.",
            "Read-only overview. Automatically flags XMP/EXPO RAM speed mismatches and high temps.",
        ),
        ActiveTab::Visualizer => (
            "Interactive graphs for every subsystem + a Custom Graph Builder where you mix any sensors.",
            "Charts reveal trends (thermal soak, memory leaks, periodic spikes) that raw numbers hide.",
            "Custom graphs save to graphs.json. Zero impact on system settings.",
        ),
        ActiveTab::Forensics => (
            "Real-time 'Why did my PC lag?' engine with bottleneck verdict, pressure bars & anomaly log.",
            "Tells you in plain English whether CPU, GPU, RAM, Disk, Heat, or Drivers caused a stutter.",
            "Passive analysis every second. Includes 1-click Markdown & HTML Diagnostic Dossier export.",
        ),
        ActiveTab::SystemTree => (
            "Deep hardware encyclopedia: raw SMBIOS RAM sticks, PCIe devices, USB tree, EDID monitors, NVMe SMART.",
            "Exact part numbers, BIOS versions, and serials for upgrades, warranty claims, or compatibility checks.",
            "100% read-only hardware inventory.",
        ),
        ActiveTab::Sensors => (
            "All 100+ live hardware sensors with Min/Max/Avg, sparklines, multi-series plot, baselines & CSV logging.",
            "The core HWiNFO64 Pro telemetry workbench — track exact temps, Watts, clocks, voltages, and fans.",
            "Adjust Poll Rate, pin sensors to OSD/RTSS, rename/calibrate, or log to disk.",
        ),
        ActiveTab::PowerFreq => (
            "Per-core P-Core vs E-Core live frequency/load matrix, GPU power draw, and top energy-hungry apps.",
            "See whether your CPU is boosting properly, parking E-cores, or burning laptop battery.",
            "Read-only live telemetry view.",
        ),
        ActiveTab::FlightRecorder => (
            "Time-travel 'black box' recording 1 hour of system load + top processes so you can scrub backward.",
            "Catches brief spikes or mystery fan ramps that disappear before you can open Task Manager.",
            "Fixed RAM ring buffer. Export/import .hwtrace files anytime.",
        ),
        ActiveTab::EventsCrash => (
            "Scans Windows Event Logs for crashes, WHEA hardware errors, GPU TDR resets & BSOD minidumps.",
            "Explains mystery crashes, black screens, and reboots with a clear 0–10 Stability Score.",
            "Read-only audit of Windows Event Logs and C:\\Windows\\Minidump.",
        ),
        ActiveTab::WifiAnalyzer => (
            "Professional Wi-Fi 6E/7 RF spectrum overlap graph, RSSI timeline, Channel Advisor, IE dissector & .pcap export.",
            "Shows why Wi-Fi is slow (neighbor overlap, weak signal, busy airtime) and which channel is cleanest.",
            "Uses native Windows wlanapi.dll. Enable Windows Location permission if nearby networks are hidden.",
        ),
        ActiveTab::BluetoothScanner => (
            "Discovers Classic Bluetooth & live BLE 5.x beacons (AirPods, AirTags, iBeacon) + live GATT battery inspector.",
            "Find nearby wireless devices, estimate distance in meters, and read real BLE battery percentages.",
            "Active BLE watcher uses minor radio power while open; stops cleanly on exit.",
        ),
        ActiveTab::IpScanner => (
            "High-speed multi-threaded LAN scanner: ICMP ping, ARP MAC vendors, NetBIOS names, open ports & Wake-on-LAN.",
            "See every device connected to your home/office router and wake sleeping PCs remotely.",
            "Only scan networks you own or have authorization to audit.",
        ),
        ActiveTab::NetGuard => (
            "Live network socket inspector with Reverse-DNS, WAN/LAN/Listening scopes, watchdog & 1-click Firewall Block.",
            "See exactly which apps are talking to the internet and instantly block unwanted traffic.",
            "Clicking Block/Unblock adds/removes real Windows Defender Firewall rules (reversible anytime).",
        ),
        ActiveTab::Connections => (
            "Classic fast table of all active TCP & UDP sockets mapped to owning processes.",
            "Quickly verify listening ports during local dev or spot active network streams.",
            "Read-only Windows IP Helper snapshot.",
        ),
        ActiveTab::Processes => (
            "Identity-safe Task Manager with Flat/Tree view, Disk I/O, Energy Impact, Priority & Terminate controls.",
            "Tracks (PID + Start Time) so actions can never accidentally hit a recycled process ID.",
            "Terminating apps discards unsaved work; avoid setting untrusted apps to RealTime priority.",
        ),
        ActiveTab::Automator => (
            "Process Lasso-style control center: Windows Power Plans, P-Core/E-Core pinning & auto-enforced rules.",
            "Keep background bloat on E-Cores so your games and main apps enjoy dedicated fast P-Cores.",
            "Changes Windows power scheme or process CPU affinity/priority. Pause anytime with 1 checkbox.",
        ),
        ActiveTab::SystemDrift => (
            "Hardware & software 'git diff' comparing saved baselines against your live PC state.",
            "Instantly answers 'What changed since yesterday?' across BIOS, drivers, apps, services & benchmarks.",
            "Saves local snapshots to snapshots.json. Strictly read-only — never modifies installed software.",
        ),
        ActiveTab::DiskSpace => (
            "WinDirStat-style 3D cushion treemap, extension stats, Top 100 giant files & safe Recycle Bin cleanup.",
            "Visually pinpoint giant forgotten files eating up your SSD in seconds.",
            "Cleanup moves files to the Recycle Bin (recoverable) with confirmation.",
        ),
        ActiveTab::StartupApps => (
            "Inspects every app configured to auto-start at Windows login, with safe Enable/Disable toggles.",
            "Trimming startup clutter speeds up Windows boot and lowers idle RAM/CPU usage.",
            "User (HKCU) disables are 100% reversible via HWForge's backup registry key.",
        ),
        ActiveTab::Services => (
            "Lists all Windows background services with live status, PID, search, and Start/Stop buttons.",
            "Troubleshoot stuck services (Print Spooler, Docker, Audio) without opening legacy MMC snap-ins.",
            "Stopping critical Windows OS services may require Admin rights or a reboot to restore.",
        ),
        ActiveTab::InstalledApps => (
            "Complete inventory of installed 64-bit, 32-bit, and per-user Windows software sorted by disk size.",
            "Audit what's installed, spot bloated apps, and check exact version numbers.",
            "Read-only Windows Registry inventory.",
        ),
        ActiveTab::Users => (
            "Displays active and disconnected Windows user sessions (Console, RDP, Services).",
            "Confirm no stray remote desktop sessions are lingering in the background.",
            "Read-only WTSAPI32 session list.",
        ),
        ActiveTab::Benchmarks => (
            "9-Domain Full-System Benchmark Suite (CPU, RAM, Disk, GPU, Wi-Fi, BT, LAN, WAN, OS) + Stress Lab.",
            "Score your whole PC (0–10,000 ForgeScore), save runs, and compare before/after upgrades.",
            "Benchmarks & Stress Test briefly push hardware to 100% load and heat.",
        ),
        ActiveTab::CustomAlerts => (
            "Build custom math formula sensors and automated high/low threshold alerts with audio or commands.",
            "Get warned automatically before overheating, low spare disk space, or runaway RAM usage.",
            "Saved in config.json. Shell alert commands execute directly on Windows when triggered.",
        ),
        ActiveTab::ProHub => (
            "Unlimited Pro integrations: HWiNFO Shared Memory v2, RTSS In-Game OSD, Prometheus/Web Server & Remote PCs.",
            "Connect HWForge to Stream Deck, Grafana, phone browsers, or monitor a fleet of PCs with zero paywalls.",
            "Configure local vs LAN server binding, OSD appearance, and remote peer addresses.",
        ),
        ActiveTab::HelpGuide => (
            "Searchable ELI5 Encyclopedia explaining every setting, metric, acronym, and safety tip in HWForge Pro.",
            "Press F1 anytime to understand what any feature measures, why it matters, and what it impacts.",
            "100% offline built-in documentation with 1-click jump links to every feature.",
        ),
    }
}

/// Renders a crisp, theme-adaptive shadcn/ui ELI5 popover tooltip inside `on_hover_ui`.
pub fn render_eli5_popover(ui: &mut Ui, title: &str, what: &str, why: &str, impact: &str) {
    ui.set_max_width(370.0);
    let is_dark = ui.visuals().dark_mode;
    let title_col = ui.visuals().strong_text_color();
    let body_col = ui.visuals().text_color();
    let what_col = if is_dark {
        Color32::from_rgb(96, 165, 250) // crisp sky/blue
    } else {
        Color32::from_rgb(37, 99, 235)
    };
    let why_col = if is_dark {
        Color32::from_rgb(52, 211, 153) // emerald
    } else {
        Color32::from_rgb(5, 150, 105)
    };
    let impact_col = if is_dark {
        Color32::from_rgb(251, 191, 36) // amber
    } else {
        Color32::from_rgb(180, 83, 9)
    };

    ui.label(RichText::new(title).size(12.5).strong().color(title_col));
    ui.add_space(4.0);

    ui.label(RichText::new("What it does (ELI5)").size(10.5).strong().color(what_col));
    ui.label(RichText::new(what).size(11.0).color(body_col));
    ui.add_space(4.0);

    ui.label(RichText::new("Why it matters").size(10.5).strong().color(why_col));
    ui.label(RichText::new(why).size(11.0).color(body_col));
    ui.add_space(4.0);

    ui.label(RichText::new("Impact & Guidance").size(10.5).strong().color(impact_col));
    ui.label(RichText::new(impact).size(11.0).color(body_col));
}

/// Extension trait on `egui::Response` so ANY button, toggle, slider, or dropdown gets a rich ELI5 popover in 1 call!
pub trait Eli5Ext {
    fn eli5(self, key: &str) -> Self;
    fn eli5_inline(self, title: &str, what: &str, why: &str, impact: &str) -> Self;
}

impl Eli5Ext for egui::Response {
    fn eli5(self, key: &str) -> Self {
        if let Some(entry) = lookup_help(key) {
            self.on_hover_ui(move |ui| {
                render_eli5_popover(
                    ui,
                    entry.title,
                    entry.what_it_does,
                    entry.why_it_matters,
                    entry.what_it_impacts,
                );
            })
        } else {
            self
        }
    }

    fn eli5_inline(self, title: &str, what: &str, why: &str, impact: &str) -> Self {
        let t = title.to_string();
        let w = what.to_string();
        let y = why.to_string();
        let i = impact.to_string();
        self.on_hover_ui(move |ui| {
            render_eli5_popover(ui, &t, &w, &y, &i);
        })
    }
}

/// Small, subtle `(?)` shadcn pill you can place next to any card header or setting to explain it on hover.
pub fn eli5_badge(ui: &mut Ui, key: &str) {
    let is_dark = ui.visuals().dark_mode;
    let bg = if is_dark {
        Color32::from_rgb(39, 39, 42)
    } else {
        Color32::from_rgb(244, 244, 245)
    };
    let fg = ui.visuals().weak_text_color();
    let resp = ui.add(
        egui::Button::new(RichText::new("?").size(10.0).strong().color(fg))
            .fill(bg)
            .corner_radius(egui::CornerRadius::same(9))
            .min_size(egui::Vec2::new(18.0, 18.0)),
    );
    let _ = resp.eli5(key);
}

#[allow(dead_code)]
pub fn eli5_badge_inline(ui: &mut Ui, title: &str, what: &str, why: &str, impact: &str) {
    let is_dark = ui.visuals().dark_mode;
    let bg = if is_dark {
        Color32::from_rgb(39, 39, 42)
    } else {
        Color32::from_rgb(244, 244, 245)
    };
    let fg = ui.visuals().weak_text_color();
    let resp = ui.add(
        egui::Button::new(RichText::new("?").size(10.0).strong().color(fg))
            .fill(bg)
            .corner_radius(egui::CornerRadius::same(9))
            .min_size(egui::Vec2::new(18.0, 18.0)),
    );
    let _ = resp.eli5_inline(title, what, why, impact);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_help_kb_keys_unique_and_non_empty() {
        let mut seen = HashSet::new();
        assert!(HELP_ENTRIES.len() >= 35, "Expected comprehensive ELI5 KB");
        for e in HELP_ENTRIES {
            assert!(seen.insert(e.key), "Duplicate help key: {}", e.key);
            assert!(!e.title.is_empty());
            assert!(!e.what_it_does.is_empty());
            assert!(!e.why_it_matters.is_empty());
            assert!(!e.what_it_impacts.is_empty());
            assert!(HELP_CATEGORIES.contains(&e.category), "Unknown category: {}", e.category);
        }
        assert!(lookup_help("top_dossier").is_some());
        assert!(lookup_help("automator_affinity").is_some());
        assert!(lookup_help("events_whea").is_some());
    }
}
