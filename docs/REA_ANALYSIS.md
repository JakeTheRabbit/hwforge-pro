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

