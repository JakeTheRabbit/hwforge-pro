# ⚡ HWForge Pro

**Next-generation, open-source Windows hardware diagnostics, real-time telemetry suite, wireless analyzer, and time-travel task manager — built from scratch in Rust with shadcn/ui design.**

[![Rust](https://img.shields.io/badge/Rust-Edition%202024-orange?logo=rust)](https://www.rust-lang.org/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?logo=windows)](https://github.com/JakeTheRabbit/hwforge-pro/releases)
[![Design](https://img.shields.io/badge/Design-shadcn%2Fui-09090B)](https://ui.shadcn.com/)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](LICENSE)

**HWForge Pro v2.0** unites the full capabilities of **HWiNFO64 Pro**, **TMOG Pro (Task Manager OG)**, **Process Lasso**, **GlassWire / Little Snitch**, **WhoCrashed / Windows Event Viewer**, **Angry IP Scanner**, **WinDirStat**, **inSSIDer / NetSpot / WinFi / WifiInfoView**, and **nRF Connect / Microsoft BLE Explorer** into a single **native Rust executable** — zero Electron, zero JVM runtime, zero garbage-collection pauses, zero telemetry sent home, and **zero paywalls or 12-hour caps**.

![HWForge Pro — shadcn/ui Dark (Zinc) Summary](docs/screenshots/01_summary_m3_dark.png)

---

## 🚀 What's New in v2.0.0 ("Mission Control & Diagnostics Suite")

- **📖 Comprehensive ELI5 Help Center (`F1` / `? Help`) & Universal Setting Tooltips (v2.1.0)**: Hover over **every single button, toggle, slider, dropdown, sidebar item, split-screen layout, or `(?)` badge** in the entire app to see a crisp plain-English popover explaining **What it does (ELI5)**, **Why it matters**, and **What it impacts / Safe Guidance**. Press **`F1`** anytime for the searchable ELI5 Encyclopedia, Healthy Numbers Cheat Sheet, and All 25 Tabs & Shortcuts directory (also indexed in `Ctrl+K`!).
- **🔍 Global Command Palette & Instant Search (`Ctrl+K`)**: Raycast / VS Code-style fuzzy command palette searching all 25 views, ELI5 help entries, quick actions, multi-pane split layouts, themes, **100+ live hardware sensors**, running processes, Wi-Fi SSIDs, and BLE devices (`Enter` to navigate/copy, `Shift+Enter` to open in a new tab).
- **⏱ Real-Time Bottleneck & Stutter Forensics (`Lag Forensics` — "Why Did My PC Lag?")**: Continuously analyzes every telemetry tick to produce a live **Bottleneck Verdict** (CPU-Bound, GPU-Bound, Thermal Throttling, GPU Power-Cap, RAM Pressure, Disk Queue Stall, or Driver/DPC Latency) with a timestamped anomaly timeline, culprit process attribution, and plain-English fixes.
- **🔒 Net Guard — Visual Network & Port Inspector + 1-Click Windows Firewall Block/Unblock**: Enriched TCP/UDP sockets with non-blocking **Reverse-DNS**, **Public WAN vs. Private LAN vs. Listening** classification, per-app connection maps, a **New-Connection Watchdog**, and **1-Click Block / Unblock** via Windows Defender Firewall (`netsh advfirewall`, automatic UAC elevation when needed).
- **📋 Windows Event Log, WHEA Hardware Errors & BSOD Crash Dump Inspector (`Events & BSOD`)**: Pulls Critical/Error System & Application events, auto-tags **WHEA hardware errors, GPU TDR resets (`nvlddmkm`/`amdkmdag`), Kernel-Power 41, and Disk I/O faults**, parses `C:\Windows\Minidump\*.dmp` & `MEMORY.DMP` natively in Rust (`PAGEDU64` stop code decoder), and computes a live **0–10 System Stability Score**.
- **🔄 Hardware & System Drift Diff (`System Drift` — "What Changed?")**: Saves timestamped hardware/software baselines (`%APPDATA%\HWForge\snapshots.json`) and generates a git-diff changelog across **BIOS, OS Build, GPU Drivers, RAM Speed, NVMe Health/Wear, Startup Apps, Installed Apps, Windows Services, and ForgeScore Benchmarks** with 1-click Markdown export.
- **🔧 Process Lasso-Style Automator (`Power & Affinity`)**: Live **Windows Power Plan Switcher** (`powercfg`), native Win32 **`SetProcessAffinityMask`** with automatic **Hybrid Intel P-Core vs. E-Core topology pinning**, plus persistent per-process rules (`%APPDATA%\HWForge\automator_rules.json`) enforced automatically every 3 seconds.
- **📄 One-Click Diagnostic Dossier Export**: From the Top Bar (**`Dossier`**), `Ctrl+K`, or `Lag Forensics`, copy a complete Markdown diagnostic report for Reddit/Discord/GitHub Issues or save a self-contained **shadcn Dark HTML Dossier** directly to your Desktop.

---

## ✨ Full Feature List

### 🖥 Deep Hardware Inventory (No Admin Required for Core Probes)
- **Central Processor (Direct `CPUID` + `GetLogicalProcessorInformationEx`)**: Brand, vendor, family/model/stepping, socket, **hybrid P-Core / E-Core topology**, L1d/L1i/L2/L3 cache totals, virtualization flags, and complete ISA instruction set list.
- **Motherboard, BIOS & Memory DIMMs (Raw SMBIOS `GetSystemFirmwareTable('RSMB')`)**: Baseboard model/revision, BIOS/UEFI vendor/version/date, SMBIOS version, per-slot **Type 17 DIMM inspector** (size, DDR4/DDR5, manufacturer, part number, serial, voltage, rated vs. configured speed), plus **automatic XMP/EXPO speed mismatch diagnostics**.
- **Graphics Processors (DXGI + Direct `nvml.dll`)**: Full NVIDIA NVML hardware telemetry (GPU temperature, board power draw & power limit %, core/SM/memory clocks, fan %, GPU/memory controller/video encoder/decoder utilization, VRAM used/free, PCIe link generation/width & TX/RX throughput, P-State, thermal/power-cap throttle flags) plus DXGI multi-adapter detection.
- **Storage Drives & NVMe S.M.A.R.T.**: Direct `IOCTL_STORAGE_QUERY_PROPERTY` including **NVMe Health Information Log Page `0x02`** (composite temperature, wear / percentage used, available spare, power-on hours, host data read/written, media errors) and logical volume usage.
- **Monitors (Raw EDID Decoding + GDI)**: Decoded monitor model names, PNP manufacturer IDs, manufacture year, active resolution/refresh rate, physical panel dimensions, diagonal inches, and PPI.
- **System Buses & Peripherals**: Pure-Win32 enumerators for **PCI/PCIe Bus devices**, **USB controllers & peripherals**, **Audio devices**, **Network adapters** (IP Helper API, MAC, IPv4/IPv6, link speed, live RX/TX), and **OS/Security** (UEFI Secure Boot, VBS/HVCI, power state).

### 📊 Real-Time Sensor Engine & All HWiNFO64 Pro Features (Unlimited)
- **Live Sensors Table**: Current / Min / Max / Avg, inline rolling sparklines, search, category pills (`Temp`, `Power`, `Clock`, `Usage`, `Fan`, `Other`), global **°C / °F** toggle, and configurable polling rate (`200 ms` – `3000 ms`).
- **Interactive Multi-Series Live Plotting**: Plot unlimited sensors simultaneously with hover inspection and zoom/pan.
- **Baseline Snapshot & Live Delta (`Δ`)**: Capture an idle/before baseline and inspect live deltas (`+°C`, `+W`, `+MHz`) side-by-side on every sensor.
- **Sensor Customization**: Rename any sensor, apply calibration (`scale` & `offset`), or hide/unhide sensors — automatically persisted to `%APPDATA%\HWForge\config.json`.
- **Unlimited Shared Memory v2 (`HWiNFO_SENS_SM2` ABI)**: Binary-compatible `HWiNFO_SENSORS_SHARED_MEM2` (`"HWiS"`) export with **no 12-hour timeout** plus a live hex header inspector.
- **Unlimited Floating OSD HUD + Direct RTSS In-Game OSD**: Translucent always-on-top native overlay (adjustable opacity, font size, `[Min/Max]`) **and** direct **`RTSSSharedMemoryV2`** writer pushing unlimited pinned sensors into fullscreen DirectX/Vulkan games (removing the 5-item cap).
- **Built-In Prometheus `/metrics`, REST JSON API & Live Web Dashboard**: Embedded zero-bloat HTTP server (`/`, `/metrics`, `/api/v1/sensors`, `/api/v1/system`, `/api/v1/summary`) — no 3rd-party PromDapter required.
- **Unlimited Remote Sensor Monitoring (Server + Client)**: Monitor unlimited remote HWForge Pro machines over LAN/WAN with `[HOSTNAME]` sensor grouping and zero per-seat licensing.
- **GUI Custom User Formula Sensors**: Recursive-descent expression engine (`+ - * / () min max avg abs clamp round sqrt`) with live preview + automatic import of legacy `HKCU\Software\HWiNFO64\Sensors\Custom` registry sensors.
- **Unlimited Threshold Alerts**: Above/below rules, cooldowns, audio beep, custom shell/webhook actions (`{sensor}`, `{value}`, `{threshold}`), and event log.
- **Pro CLI Reports & Automated Logging**: Full HWiNFO64 Pro CLI compatibility (`-r`, `-c`, `-x`, `-h`, `-m`, `-j`, `--md-report`, `{comp_name}` substitution, `-l`, `-log_delay`, `-max_time`, `-poll_rate`, `-log_format=0|1`, plus `.jsonl`).

### 📼 All TMOG & TMOG Pro Features (Task Manager OG)
- **Flight Recorder (Time-Travel Telemetry & `.hwtrace` Replay)**: Continuously records up to **3,600 frames (1 hour)** of synchronized CPU/GPU/RAM/Disk/Net telemetry **and** the top running processes at every tick. Pause, scrub backward frame-by-frame to pinpoint exactly which process caused a spike or fan ramp, and save/load `.hwtrace` files. Explicit pause gaps are preserved (never interpolated).
- **Identity-Safe Full Process Manager**: Tracks every process by **`(PID, Windows CreationTime)`** so terminating or changing priority can never hit a recycled PID. Includes Flat vs. Parent-Child Hierarchy Tree view, CPU %, RAM MB, Disk Read/Write KB/s (`GetProcessIoCounters`), Energy Impact score, **Self-Monitoring toggle** (inspect HWForge's own cost), Priority Control, Terminate, and Open File Location.
- **Power & Frequency Matrix**: Color-coded **P-Core vs. E-Core** live frequency & utilization tiles, instantaneous GPU Watts, and Top Energy-Spending Processes.
- **Complete System Operations Suite**:
  - **Live Network Connections** (`GetExtendedTcpTable` / `GetExtendedUdpTable` — TCP/UDP sockets with owning process & state filters)
  - **Startup Apps Manager** (HKCU/HKLM Run & Startup folders with Enable/Disable)
  - **Windows Services Manager** (SCM live status, PID, search, Start/Stop)
  - **Installed Applications Inventory** (64-bit/32-bit/User Uninstall registry scan sortable by size)
  - **Disk Space Analyzer** (Volume usage bars + background folder space scanner)
  - **Users & Sessions** (`WTSAPI32` active sessions)
- **9-Domain Full-System Benchmark Suite + Storable History & Comparison**: One-click full-suite or individual benchmarks for **CPU (Single/Multi-Core + Crypto)**, **RAM (Bandwidth + Random Pointer-Chase Latency)**, **Storage (Sequential + Random 4K IOPS on any drive)**, **GPU (Compute & Raster)**, **Wi-Fi (Active Scan, PHY Speed & Clean Channel Score)**, **Bluetooth / BLE (Classic Enum + Active BLE Packet Throughput)**, **LAN (Gateway Ping, Jitter, Loss & ARP)**, **WAN (DNS, 1.1.1.1 Ping & Real Cloudflare Download Mbps)**, and **OS (Thread Spawn & FS Stat)** — save labeled snapshots to `%APPDATA%\HWForge\benchmarks.json` and compare any two runs side-by-side with grouped bar charts & `%` deltas!
- **Mission Control Visualizer & Graphs Studio (`Visualizer` tab)**: Unified interactive charts for CPU/GPU/RAM/Thermal timelines, P-Core vs E-Core bar charts, Power/Network/Disk I/O graphs, Top 12 Process RAM & Energy charts, Live Wi-Fi & BLE RF distributions, and a **9-Axis Benchmark Spider Radar & Historical Trend Chart**!
- **shadcn/ui Workspace UX**: Minimisable icon-only sidebar (`Ctrl+B`) with strictly left-justified navigation, 5 collapsible categories, full **multi-tab workspace bar** (`Ctrl+W` close, `Ctrl+Tab` switch, `+` new tab menu, right-click context actions), and 6 shadcn themes (**shadcn Dark (Zinc)**, **shadcn Light**, **shadcn Green**, **shadcn Amber**, **shadcn Blue**, **shadcn Slate**).

### 📡 Network & IP Scanner (Angry IP Scanner Engine — Zero JVM Bloat)
- **Feeders**: Auto-detected LAN **IP Range**, **CIDR Subnet** (`/20`–`/32`), **IP / Host List**, **Random in `/24`**, **Rescan Alive**, and **Persistent Saved Favorites**.
- **Native Multi-Threaded Win32 Engine (16–256 Worker Threads)**: Direct `iphlpapi.dll` **`IcmpSendEcho`** (real RTT ms, TTL & OS hint, Packet Loss % — no Admin needed), **`SendARP`** Layer-2 discovery & MAC address + OUI Vendor decoding, TCP ping fallback, configurable TCP port scanning, Reverse DNS (`GetNameInfoW`), **UDP/137 NetBIOS Computer Name** discovery, and **HTTP WebDetect** (`Server:` header + `<title>`).
- **Openers, Actions & Exporters**: One-click **HTTP / HTTPS / SMB (`\\ip`) / RDP / SSH**, **Wake-on-LAN (Magic Packet)**, persistent per-IP comments, and export to **CSV, JSON, XML, TXT, or IP List**.

### 💾 Disk Usage Visualizer & Cushion Treemap (WinDirStat Engine)
- **Synchronized 3-Pane Workspace**: Expandable size-sorted **Directory Tree** with subtree `%` bars, color-coded **File Extension Statistics List** (click any extension to highlight all matching files), and an interactive **Squarified 3D Cushion-Shaded Treemap** with hover tooltips, click-to-select, and double-click subtree zoom with breadcrumbs.
- **Top 100 Largest Files Finder & Safe Cleanup**: Direct Win32 **Recycle Bin** size/item readout (`SHQueryRecycleBinW`), **Move to Recycle Bin** (`SHFileOperationW` with safety confirm), **Empty Recycle Bin**, Open in Explorer, Open Terminal Here, and Copy Path.

### 📶 Wi-Fi 6E / 7 RF Analyzer & IE Dissector (inSSIDer + NetSpot + WinFi + WifiInfoView Engine)
- **Native Windows WLAN API (`wlanapi.dll`)**: Multi-adapter selector, connected link Rx/Tx PHY speeds, active scan trigger, auto-refresh (`4s`), and Windows 11 24H2 Location permission guidance.
- **Deep 802.11 Information Element (IE) Dissector**: Parses raw `WLAN_BSS_ENTRY` beacon IEs — Wi-Fi 4/5/6/6E/7 (`802.11n/ac/ax/be`), exact **2.4 / 5 / 6 GHz** band, channel & **20 / 40 / 80 / 160 / 320 MHz** channel width, **BSS Load** (Connected Stations & Channel Utilization %), **RSN / WPA2 / WPA3-SAE / OWE / PMF**, **WPS Router Model**, **802.11k/v/r Fast Roaming**, Country Code, BSS Color, TSF AP Uptime, OUI Vendor, plus a full lower-pane **Raw IE Hex & Field Inspector**.
- **Interactive RF Graphs & Smart Channel Advisor**: Raised-cosine **RF Channel Spectrum Overlap Canvas** (2.4 / 5 / 6 GHz), **Live RSSI Signal-Over-Time Chart**, **Channel Interference Scorer (0–100)** highlighting the cleanest channel per band, **Summary Breakdown Mode** (by Channel/Vendor/Gen/Security), and **Wireshark `.pcap` Beacon Frame Export** + CSV/JSON.

### 🔵 Bluetooth Classic & BLE Scanner + Live GATT Explorer (nRF Connect + MS BLE + BluetoothView Engine)
- **Dual-Stack Discovery**: Native Win32 Radio & Classic BR/EDR enumerator (`BluetoothApis.dll` — Major/Minor/Service Class, Raw CoD, Paired/Connected status) paired with a live **WinRT Active BLE 5.x Advertisement Watcher** (`BluetoothLEAdvertisementWatcher`).
- **Beacon & Protocol Dissector**: Bluetooth SIG Company ID database + automatic decoding of **Apple iBeacon** (Major/Minor/TxPower), **Apple Continuity / AirPods / Find My / AirTag**, **Microsoft Swift Pair / CDP**, **Google Fast Pair & Eddystone**, **Tile**, and **Samsung SmartTag** + raw Manufacturer Data hex dump.
- **Live Interactive GATT Explorer**: Click **Inspect GATT** on any connectable BLE device to enumerate Services & Characteristics (`GAP`, `GATT`, `Battery Service`, `Device Information`, vendor services) and read live **Battery %**, device name, manufacturer, and firmware strings.
- **BLE Signal Timeline, Proximity Radar & Activity Log**: Real-time RSSI dBm chart, concentric **Estimated Distance Radar** (log-distance path loss in meters), Arrival/GATT event log, and CSV/JSON export.

---

## 📸 Screenshots

| Live Sensors & Multi-Series Chart | Power & Frequency (P-Core vs. E-Core Matrix) |
| :---: | :---: |
| ![Live Sensors](docs/screenshots/02_sensors_chart.png) | ![Power and Frequency](docs/screenshots/03_power_freq_pe_cores.png) |

| Flight Recorder (Time-Travel Scrubbing) | Identity-Safe Process Manager (shadcn/ui Light) |
| :---: | :---: |
| ![Flight Recorder](docs/screenshots/04_flight_recorder.png) | ![Processes Light](docs/screenshots/05_processes_m3_light.png) |

| Pro Hub (shadcn Green Theme) | Benchmarks & Poll Diagnostics (shadcn Amber) |
| :---: | :---: |
| ![Pro Hub Green](docs/screenshots/06_pro_hub_green_phosphor.png) | ![Benchmarks Amber](docs/screenshots/07_benchmarks_amber_phosphor.png) |

| Network & IP Scanner (Angry IP Scanner Engine) | Disk Usage Cushion Treemap (WinDirStat Engine) |
| :---: | :---: |
| ![IP Scanner](docs/screenshots/08_ip_scanner.png) | ![WinDirStat Cushion Treemap](docs/screenshots/09_windirstat_treemap.png) |

| Wi-Fi 6E / 7 RF Analyzer & Spectrum (inSSIDer / WinFi Engine) | Bluetooth Classic, BLE & GATT Explorer (nRF Connect / BLE Engine) |
| :---: | :---: |
| ![Wi-Fi Analyzer](docs/screenshots/10_wifi_analyzer.png) | ![Bluetooth & BLE Scanner](docs/screenshots/11_bluetooth_ble.png) |

| Mission Control Visualizer & Unified Graphs Studio | 9-Domain Storable Benchmark Suite & Comparison Lab |
| :---: | :---: |
| ![Visualizer](docs/screenshots/12_visualizer_studio.png) | ![Benchmarks v1.3](docs/screenshots/13_benchmarks_suite.png) |

| Real-Time Bottleneck & Lag Forensics (v2.0) | Net Guard & 1-Click Windows Firewall Inspector (v2.0) |
| :---: | :---: |
| ![Lag Forensics](docs/screenshots/14_forensics_lag.png) | ![Net Guard](docs/screenshots/15_net_guard.png) |

| Windows Event Log, WHEA & BSOD Dump Inspector (v2.0) | Process Lasso Automator — Hybrid P/E-Core Affinity (v2.0) |
| :---: | :---: |
| ![Events & BSOD](docs/screenshots/16_events_bsod.png) | ![Power & Affinity Automator](docs/screenshots/17_automator_affinity.png) |

| System Hardware & Software Drift Diff (v2.0) | Comprehensive ELI5 Help Center & Encyclopedia (v2.1) |
| :---: | :---: |
| ![System Drift Diff](docs/screenshots/18_system_drift.png) | ![Help & ELI5 Guide](docs/screenshots/19_help_eli5_guide.png) |

---

## 📊 Comparison Matrix

| Feature | HWiNFO64 Free | HWiNFO64 Pro | TMOG Pro | **HWForge Pro** |
| :--- | :---: | :---: | :---: | :---: |
| Deep Hardware Tree (CPU/SMBIOS/DIMMs/NVML/NVMe/EDID/PCI/USB/Audio) | ✅ | ✅ | Partial | **✅ Full** |
| Shared Memory v2 (`HWiNFO_SENS_SM2`) | 12h limit | Unlimited | ❌ | **✅ Unlimited** |
| Remote Sensor Monitoring | 5 hosts / 12h | Paid/seat | ❌ | **✅ Unlimited** |
| In-Game RTSS OSD & Floating HUD | 5 items max | Unlimited | ❌ | **✅ Unlimited** |
| Built-in Prometheus `/metrics`, REST API & Web UI | 3rd-party | 3rd-party | ❌ | **✅ Built-in** |
| Flight Recorder (Time-Travel Scrubbing + Trace Save/Load) | ❌ | ❌ | $39.95 | **✅ Built-in** |
| Identity-Safe Process Manager, Connections, Services, Startup, Disk Space | ❌ | ❌ | ✅ | **✅ Built-in** |
| shadcn/ui (Zinc/Light/Green/Amber/Blue/Slate) Design | ❌ | ❌ | Phosphor | **✅ shadcn/ui** |
| CLI Automated Reports & Sensor Logging | ❌ | Pro Only | ❌ | **✅ Built-in** |
| CPU & RAM Bandwidth Benchmarks + Thermal Stress Lab | ❌ | ❌ | Basic | **✅ Built-in** |
| License / Commercial Use | 14-day eval | Paid | Paid Pro | **✅ MIT Open Source** |

---

## 🚀 Installation

### Option 1: Compiled Windows Setup Wizard (Recommended)
1. Download **`HWForge-Pro-Setup-x64.exe`** from the [**Latest GitHub Release**](https://github.com/JakeTheRabbit/hwforge-pro/releases/latest).
2. Run the installer — no UAC Administrator prompt required for per-user install (`%LOCALAPPDATA%\Programs\HWForge`).
3. Choose Start Menu shortcut, Desktop shortcut, and optional Launch on Windows Startup.
   - Supports silent enterprise deployment: `HWForge-Pro-Setup-x64.exe --silent`
   - Cleanly registers in **Windows Settings → Installed Apps** for one-click uninstall.

### Option 2: Standalone Portable Binary
Download **`hwforge-x64.exe`** from Releases and run it from anywhere (no installation required).

### Option 3: Build from Source (Rust 1.85+ / Edition 2024 on Windows x64)
```powershell
git clone https://github.com/JakeTheRabbit/hwforge-pro.git
cd hwforge-pro
cargo test
cargo build --release
# Output: target\release\hwforge.exe

# Optional: build the self-contained Windows Setup Wizard
cd installer
cargo build --release
# Output: installer\target\release\HWForge-Pro-Setup-x64.exe
```

---

## 💻 CLI Automation Reference (HWiNFO64 Pro Compatible)

```powershell
# Export standalone HTML, JSON, XML, CSV, Text, or Markdown hardware reports ({comp_name} auto-expands):
hwforge.exe -h{comp_name}.html -j{comp_name}.json -x{comp_name}.xml -c{comp_name}.csv -r{comp_name}.txt --md-report={comp_name}.md

# Automated headless sensor logging (CSV Format 0/1 or .jsonl):
hwforge.exe -l{comp_name}_sensors.csv -poll_rate=500 -max_time=60 -log_format=1 --headless

# Headless Telemetry Server (Web Dashboard + JSON API + Prometheus /metrics + Remote Node):
hwforge.exe --headless --server 0.0.0.0:19850

# Launch directly into a specific view & Material 3 / Phosphor theme:
hwforge.exe --tab=flight --theme=green
hwforge.exe --tab=processes --theme=light
hwforge.exe --tab=sensors --theme=amber

# Capture an automated GPU-framebuffer PNG screenshot of any tab:
hwforge.exe --tab=summary --theme=dark --screenshot=summary.png
```

---

## 🏗 Architecture & Clean-Room Methodology

HWForge Pro was architected cleanly from scratch in Rust using static artifact and behavioral analysis recorded in [docs/REA_ANALYSIS.md](docs/REA_ANALYSIS.md). All hardware probes use documented public Windows Win32/NT/DXGI/SMBIOS/NVML/IP-Helper/SCM/WTS/IOCTL APIs — **no proprietary code, no kernel rootkit drivers, and zero telemetry phoning home**.

## 📄 License

Released under the [MIT License](LICENSE).
