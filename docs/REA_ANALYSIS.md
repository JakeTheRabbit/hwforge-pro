# REA Clean-Room Reverse-Engineering Dossier: HWiNFO64 -> HWForge Pro

This document records the static artifact analysis performed using **REA (`rea@7.0.0`, Reverse Engineer Anything)** against the locally installed `C:\Program Files\HWiNFO64` distribution, followed by the clean-room architecture and feature parity specification for **HWForge Pro** (written in **Rust**).

---

## 1. REA Evidence Inventory

All observations below were collected execution-free via `rea@7.0.0` CLI probes stored in `../rea_evidence/`:

| Probe Command | Evidence ID | Target | Key Findings |
| :--- | :--- | :--- | :--- |
| `rea inspect-artifact` | `ev_96e1298b4b9925236dc6f00da4b3636edf15946631b6ccfd11ce37e07bad6415` | `C:\Program Files\HWiNFO64` | 6 files (`HWiNFO64.EXE` PE x86_64 11,552,232 bytes, `HWiNFO Manual.pdf` 1,418,006 bytes, `HWiNFO64.INI`, uninstaller). Directory tree SHA-256: `c1ae6b5219e4f72fba49e3a7082c7228efb50c3cd8bb7f6d28fa61b092df842e`. |
| `rea audit-release-exposure` | `ev_131ccc3e5c5a1b6a40001351363ac3b70af380cae9fd3f6ff7b9aee18bcd7040` | `HWiNFO64.EXE` | PE32+ x86_64 (`sha256: 670a7f202ec2086b34e46e9c11d8a00643a44e2f6cff314b13016828fc9efb3f`). No debug companions, no PDB path exposed, no extractable archive payload. |
| `rea inspect-pe-imports` | `ev_a721cb8f22d093ecc6210c804b5baf30a2dda6c3098beb32a5be4f3e96684f09` | `HWiNFO64.EXE` | 23 DLLs, 26 stub imports (`imphash: 6fd0466fd936fbfa570226aeba0ba996`). Each DLL exposes 1 placeholder entry plus `KERNEL32.DLL` (`LoadLibraryA`, `GetProcAddress`, `VirtualProtect`, `ExitProcess`) — classic UPX packer stub signature. Key native subsystems revealed: `ADVAPI32`/`tdh.dll` (ETW/PresentMon), `WS2_32.dll` (Remote Sensor Monitoring TCP), `GDI32`/`gdiplus`/`UxTheme`/`COMCTL32` (Win32/MFC UI), `WINMM.dll` (Alert sounds), `WINTRUST`/`CRYPT32` (signed driver/cert verification), `WTSAPI32` (session services). |
| `rea inspect-pe-resources` | *(malformed-packed)* | `HWiNFO64.EXE` | Resource RVA `0x11bb8e0` is virtual-only inside UPX unpacked image (`UPX0`/`UPX1`/`.rsrc` 3-section layout). |
| `rea inspect-binary-hardening` | `ev_8ea7a04b5c1a6f5e9063125272553869f3e247962a10aac21eebb530a70b40c8` | `HWiNFO64.EXE` | `dynamic_base: disabled` (no ASLR), `nx_compat: enabled`, `high_entropy_va: enabled`, `guard_cf: disabled` (linker CFG flag present in load config), `authenticode_present: enabled`. |
| `rea inspect-pe-certificates` | `ev_7065d6c9f3b2054adbcc91854b76bd7fa7ac018950f8b14566a7356424830dc6` | `HWiNFO64.EXE` | PKCS#7 Authenticode (`sha256WithRSAEncryption`), Certum EV Code Signing CA, signed by `REALiX, s.r.o.`. |

### Architectural Observations from REA
1. **Legacy Win32/MFC GUI Stack**: Imports (`COMCTL32`, `GDI32`, `gdiplus`, `UxTheme`, `OLEACC`) confirm a traditional multi-window Win32/MFC interface with separate modal/floating dialogs for Startup, Main Tree, Summary, and Sensors.
2. **Hardening Gap**: `DYNAMIC_BASE` (ASLR) and `GUARD_CF` are disabled in the packed PE header. A clean-room Rust MSVC build enables full ASLR, DEP/NX, memory safety without UB, and zero UPX runtime unpacking overhead.
3. **Behavioral Feature Set**: Cross-referencing REA subsystem imports with `HWiNFO Manual.pdf` (66 pages) establishes the complete HWiNFO64 Free vs. HWiNFO64 Pro capability surface.

---

## 2. Why Rust Is the Optimal Language for HWForge Pro

| Criterion | HWiNFO64 (C/C++ + MFC) | HWForge Pro (Rust Edition 2024) |
| :--- | :--- | :--- |
| **Memory & Thread Safety** | Manual memory & lock management | Compile-time borrow checking & fearless multi-threaded polling |
| **Real-Time Polling Jitter** | Native, no GC | Native, zero GC, lock-minimized snapshots (`Arc<RwLock<...>>`) |
| **Low-Level Hardware Access** | Win32/NT/CPUID/SMBIOS/NVML | Identical zero-cost FFI via `windows` crate, `core::arch::x86_64::__cpuid_count`, `libloading` (`nvml.dll`), `#[repr(C, packed)]` |
| **UI Rendering** | Legacy GDI/MFC multi-window | Hardware-accelerated GPU Immediate-Mode UI (`eframe`/`egui` + `egui_plot`) at 60 FPS |
| **Networking & Telemetry API** | Custom Winsock protocol + 3rd-party PromDapter | Native embedded HTTP/JSON REST API, Prometheus `/metrics`, Web Dashboard, & Unlimited Remote Client |
| **Binary Security** | ASLR disabled, UPX packed | Full ASLR, NX/DEP, memory-safe parsers for raw SMBIOS/EDID/NVMe bytes |

---

## 3. Complete Feature & Premium (Pro) Parity Matrix

| Feature | HWiNFO64 Free | HWiNFO64 Pro | **HWForge Pro (Rust)** |
| :--- | :---: | :---: | :---: |
| Deep Hardware Inventory (CPU/SMBIOS/RAM/GPU/Monitors/Drives/NIC/OS) | Yes | Yes | **Yes (Direct CPUID, raw SMBIOS, DXGI, NVML, EDID, Storage, IP Helper)** |
| Real-Time Sensors (Current / Min / Max / Avg + Graphs) | Yes | Yes | **Yes + Inline Sparklines & Multi-Series Interactive Plots** |
| **Shared Memory v2 Support (`HWiNFO_SENS_SM2` ABI)** | 12-hour limit | Unlimited | **Unlimited + Live Struct/Byte Inspector** |
| **Remote Sensor Monitoring (Server + Client)** | 5 machines, 12h limit | 5 + N (paid per seat) | **Unlimited Machines, Unlimited Runtime, Zero Licensing** |
| **On-Screen Display (OSD) HUD** | Max 5 items | Unlimited | **Unlimited Translucent Always-On-Top Native HUD** |
| **CLI Automated Hardware Reports (`-r`, `-c`, `-x`, `-h`, `-j`, `{comp_name}`)** | Pro Only | Yes | **Yes (TXT, CSV, XML, Interactive HTML, JSON, Markdown)** |
| **CLI Automated Sensor Logging (`-l`, `-log_delay`, `-max_time`, `-poll_rate`, `-log_format`)** | Pro Only | Yes | **Yes (HWiNFO CSV Format 0 & 1 + JSONL)** |
| **Custom User Formula Sensors** | Registry-only editing | Registry-only editing | **Built-in GUI Formula Builder + Live Preview + Registry Import** |
| **Threshold Alerts & Actions** | Basic | Basic | **Unlimited Rules, Hysteresis/Cooldown, Sound, Command/Webhook & Event Log** |
| **Prometheus `/metrics` & REST API & Web UI** | 3rd-party add-on | 3rd-party add-on | **Built-In Native Server (`/metrics`, `/api/v1/*`, `/`)** |
| **Hybrid P-Core / E-Core & XMP Speed Diagnostics** | Partial | Partial | **Automatic P/E Core Topology + RAM Speed vs. Rated Speed Check** |
| **Commercial & Enterprise Use** | 14-day eval | Paid License | **Unrestricted** |

---

## 4. REA Clean-Room Analysis: WinDirStat & Angry IP Scanner (Added in v1.1.0)

### WinDirStat (`C:\Program Files\WinDirStat\WinDirStat.exe`)
- **REA Artifact & PE Import Probes (`rea inspect-artifact`, `rea inspect-pe-imports`, `rea inspect-pe-resources`)**:
  - Single unpacked PE (`2,910,384 bytes`), 12 imported DLLs (`KERNEL32`, `USER32`, `GDI32`, `gdiplus`, `SHELL32`, `COMCTL32`, `ADVAPI32`, `ole32`, `Cabinet`, `UxTheme`, `dwmapi`, `ntdll`).
  - Core Win32 capabilities observed: `FindFirstFileExW`, `GetCompressedFileSizeW`, `GetDiskFreeSpaceExW`, `DeviceIoControl`, `SHQueryRecycleBinW`, `SHEmptyRecycleBinW`, `ShellExecuteExW`, `NtOpenFile`.
- **Clean-Room Rust Reconstruction (`src/pro/windirstat.rs`, `src/ui/windirstat_view.rs`)**:
  - Synchronized 3-pane workspace: Expandable Size-Sorted Directory Tree, Color-Coded File Extension List (click to highlight), and an interactive **Bruls-Huizing-van Wijk Squarified Cushion Treemap** with 3D bevel shading, hover tooltips, click-to-select, double-click subtree zoom, Top 100 Largest Files finder, `SHQueryRecycleBinW`/`SHEmptyRecycleBinW`, and safe `SHFileOperationW` Move-to-Recycle-Bin cleanup.

### Angry IP Scanner (`C:\Program Files\Angry IP Scanner\ipscan.exe` + `ipscan.jar`)
- **REA Artifact & Archive Inventory (`rea inspect-artifact` on `ipscan.jar`, Evidence ID `ev_659ce6cf904fc9f998f931be1c4fbe18eb497738d682e64a99e727cfb5f1fbf9`, SHA-256 `cc6a0627792c640178399b6fb5309d21b6b4bf3125d13b825c3edab13c8f443f`)**:
  - Ships with a `~45 MB` bundled Java Runtime (`jre/`) + `ipscan.jar` (952 entries).
  - REA class inventory recovered its full modular design:
    - **Feeders (`net/azib/ipscan/feeders/`)**: `RangeFeeder`, `SmartTextFeeder` (CIDR/list), `RandomFeeder`, `FileFeeder`, `RescanFeeder`.
    - **Pingers (`net/azib/ipscan/core/net/`)**: `WindowsPinger` (`IcmpSendEcho`), `ARPPinger` (`SendARP`), `TCPPinger`.
    - **Fetchers (`net/azib/ipscan/fetchers/`)**: `PingFetcher`, `PingTTLFetcher`, `PacketLossFetcher`, `HostnameFetcher`, `WinMACFetcher`, `MACVendorFetcher`, `NetBIOSInfoFetcher`, `PortsFetcher`, `WebDetectFetcher`, `CommentFetcher`.
    - **Exporters (`net/azib/ipscan/exporters/`)**: `CSVExporter`, `TXTExporter`, `XMLExporter`, `IPListExporter` (+ JSON).
    - **Openers & Actions (`net/azib/ipscan/gui/actions/`)**: HTTP/HTTPS Browser, SMB Share, RDP, SSH, Favorites, Rescan Alive, plus Wake-on-LAN Magic Packets.
- **Clean-Room Rust Reconstruction (`src/pro/ipscan.rs`, `src/ui/ipscan_view.rs`)**:
  - Zero JVM bloat — native multi-threaded Rust pool (16–256 workers) using direct Win32 `iphlpapi.dll` (`IcmpSendEcho` + `SendARP`), WinSock2 `GetNameInfoW`, RFC 1002 UDP/137 NetBIOS NBSTAT queries, non-blocking TCP port checks, HTTP `Server:`/`<title>` WebDetect, built-in OUI MAC vendor lookup, Wake-on-LAN, persistent comments & favorites, and 5 export formats.

---

## 5. REA Clean-Room Analysis: Wi-Fi 6E/7 Analyzer & Bluetooth/BLE Scanner (Added in v1.2.0)

### Target Binaries & Market Benchmarks Analyzed
1. **WifiInfoView v3.00 (`WifiInfoView.exe`, x86_64 PE, 423,936 bytes, SHA-256 `3172b8981775dbf0fa5b1ad56a3e369c223a9f20447344cc757c7391c2d59228`)**:
   - **REA Probes**: `inspect-pe-imports` (`ev_c3bc94b8c93b32e3d5df2b516af070801ec1df38bae3bc6a3f4d8aff2c647f0e`), `inspect-binary-hardening` (`ev_0c19a66e525063be28d699214c621b628b04145949fc85040555bfa51a83587e`).
   - **Observed Architecture**: UPX-packed Win32 PE dynamically resolving `wlanapi.dll` (`WlanOpenHandle`, `WlanEnumInterfaces`, `WlanScan`, `WlanGetNetworkBssList`, `WlanGetAvailableNetworkList`, `WlanQueryInterface`), raw 802.11 Information Element (IE) hex/field lower pane, Summary Grouping mode (Channel/Vendor/PHY/Speed), and Wireshark `.pcap` IEEE 802.11 Beacon frame export.
   - **Combined with Market Leaders**: **inSSIDer** (channel overlap spectral masks, interference scoring & cleanest channel advisor, live RSSI time-series), **NetSpot Discover** (2.4/5/6 GHz tri-band telemetry & BSS Load), **WinFi** (deep RSN/WPA3/PMF/802.11k/v/r roaming & WPS device model dissection), and **Acrylic Wi-Fi** (Wi-Fi 6E/7 160/320 MHz channel width & real-time signal charts).
2. **BluetoothView v1.70 (`BluetoothView.exe`, x86 PE, 42,496 bytes, SHA-256 `0918786d0c1aacd1caeb69b740e2d054ac28b9675e3c6b3edf0500e11eb14145`)**:
   - **REA Probes**: `inspect-pe-imports` (`ev_56ab3b56a4b4dc639f4425b87f5f01f5f77fc2b0cb66f30ceda560feb6561a4c`), `inspect-binary-hardening` (`ev_28c1a51fdcd6eefcf1d1f2abbc371588f82d452fa83677824adf719f12f17680`), `inspect-pe-resources` (`ev_a973e7818bd7c68e01bdd500f84aca701c0e97b6b643140802453e1848f090f5`).
   - **Observed Architecture**: UPX-packed Win32 PE using `BluetoothApis.dll` (`BluetoothFindFirstRadio`, `BluetoothGetRadioInfo`, `BluetoothFindFirstDevice`/`NextDevice`), Raw Class of Device (`CoD`) + Major/Minor/Service Class decoding, Hide Paired toggle, and Arrival/Departure Activity Logging.
   - **Combined with Market Leaders**: **nRF Connect for Desktop** & **Microsoft Bluetooth LE Explorer** (WinRT `BluetoothLEAdvertisementWatcher` active BLE 5.x scanning, Bluetooth SIG Company IDs, Apple iBeacon/Continuity/AirTag/Swift Pair/Fast Pair/Eddystone decoding, interactive live **GATT Service & Characteristic Explorer** with live Battery % & Device Info reads), and **Acrylic Bluetooth LE Analyzer** (live RSSI time-series chart & concentric proximity distance radar in meters).

### Clean-Room Rust Reconstruction
- **Wi-Fi Analyzer (`src/pro/wifi.rs`, `src/ui/wifi_view.rs`)**: Native `Win32_NetworkManagement_WiFi` (`wlanapi.dll`) engine with full raw 802.11 IE dissector (HT/VHT/HE/EHT 20–320 MHz, RSN WPA2/WPA3/PMF, BSS Load stations & utilization %, 802.11k/v/r, WPS model names, TSF uptime), raised-cosine RF Channel Spectrum Overlap Canvas (2.4 / 5 / 6 GHz), Live RSSI Time-Series Plot, Smart Channel Interference Advisor (0–100 score), Summary Grouping Mode, and Wireshark `.pcap` + CSV/JSON exports.
- **Bluetooth & BLE Scanner (`src/pro/bluetooth.rs`, `src/ui/bluetooth_view.rs`)**: Dual-stack native Win32 Radio/Classic (`Win32_Devices_Bluetooth`) + WinRT Active BLE Watcher & GATT Explorer (`windows_ble`), beacon/protocol decoder, log-distance proximity radar, live RSSI timeline, Arrival/GATT event log, and CSV/JSON exports.


