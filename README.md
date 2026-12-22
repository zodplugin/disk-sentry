# DiskSentry

**Personal PC & Storage Health Assistant for Windows 10/11 (with a Linux-ready Rust core)**

![Version](https://img.shields.io/badge/version-2.0.0-2563eb)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64%20%7C%20Linux--ready-0284c7)
![Size](https://img.shields.io/badge/portable%20exe-4.85%20MB-059669)
![License](https://img.shields.io/badge/license-MIT-64748b)
![Privacy](https://img.shields.io/badge/telemetry-0%20bytes%20offline-0f766e)

DiskSentry brings everyday PC maintenance tools that are normally scattered across separate utilities into **one portable 4.85 MB desktop executable** — no installer, no persistent background service, no ads, no account required, and **100% offline** (0 bytes of telemetry).

---

## Key Features

| Code | Module | Summary |
| --- | --- | --- |
| **F1** | Fast Storage Scan | Direct NTFS `$MFT` reading (`DeviceIoControl` + USA fixup + hardlink deduplication) when running elevated; automatic fallback to directory tree walking for non-admin, exFAT/FAT32, and Linux; pause/resume/cancel controls; SQLite WAL snapshots. |
| **F2** | Cache & Temp Audit | **28-location Windows catalog** ([rules.json](rules.json)) labeled **Safe / Caution / Do Not Delete**, running browser/app detection, and mandatory **2-step cleanup** (dry-run preview → Recycle Bin). `WinSxS`, `hiberfil.sys`, and `pagefile.sys` are locked from direct deletion. |
| **F3** | Storage Culprits | Interactive zoomable treemap with breadcrumbs, Top 50 folders & Top 50 files, extension & user-profile breakdowns, duplicate finder (partial + full **BLAKE3** hashing), stale-file filter (default 180 days), and snapshot comparison. |
| **F4** | Instant File Search | In-memory name index with substring & wildcard matching (`*.mp4`, `report*`), extension and minimum-size filters, reveal in Explorer, copy path, and move to Recycle Bin. |
| **F5** | Battery Health Report | Wraps the official `powercfg /batteryreport /xml` command with **Healthy (≥90%) / Aging (80–89%) / Needs attention (<80%)** tiers, cycle count, historical capacity trend chart, explicit desktop no-battery messaging, and `/sys/class/power_supply/BAT*` support on Linux. |
| **F6** | Hardware Anomaly Detection | Reads disk SMART data (`Get-PhysicalDisk` + `Get-StorageReliabilityCounter`), scans the last 90 days of Windows Event Log for 7 cross-vendor patterns (`Kernel-Power 41`, `EventLog 6008`, `WHEA-Logger 17–20`, `disk 7`, `disk 153`, `Ntfs 55`, `MemoryDiagnostics-Results`), and reports basic system info. |
| **F7** | Windows Update Impact | Lists 90-day update history via `Microsoft.Update.Session` COM, official KB support & Windows Release Health links, pending reboot & pending updates status, `SoftwareDistribution\Download` size, and official `DISM /Online /Cleanup-Image /StartComponentCleanup` analysis/cleanup. |
| **F8** | Portability & Reporting | Portable `settings.json` beside the `.exe`, optional traceless mode (deletes index on exit), Light/Dark theme following OS, **English (default)** & **Indonesian** UI toggle in Settings with glossary tooltips, combined 0–100 health score, copyable text summary, HTML/CSV export, and CLI mode. |
| **F9** | Battery Care & Calibration | 4-tier battery health diagnosis (**Healthy / Aging / Worn / Critically Degraded**), OEM charge-limit guidance from `rules.json`, fuel-gauge anomaly findings, and a persistent cross-day **6-step guided calibration wizard**. |
| **F10** | Guided Disk Repair (`chkdsk`) | Mandatory **non-bypassable SMART + HealthStatus gate** blocking repairs on Unhealthy disks, `fsutil dirty query`, `/scan`, `/spotfix`, `/offlinescanandfix`, `/f`, `/r` with honest duration estimates, exit-code 0–3 interpretation, `Chkdsk`/`Wininit` Event Log reader, and history log. |
| **F11** | Driver Center (Official Sources) | Device enumeration (`Get-PnpDevice` / `Win32_PnPSignedDriver` / `CM_PROB` codes 28, 10, 22, 18, 31, 43, 45, 52), 10-category install ordering (Chipset → GPU → Wi-Fi → LAN → Bluetooth → Audio → Camera → Biometric → Card Reader → Other), **strict allowlisted official domains only** (OEM support, Intel/NVIDIA/AMD, Microsoft Update Catalog HWID search), `pnputil /enable-device`, mandatory `pnputil /export-driver` backup, and System Restore point creation. |
| **F12** | Sensors & Fans | SMART disk temperatures, ACPI thermal zones (when valid), session peak tracking, and optional bridge to a user-started LibreHardwareMonitor WMI namespace (no kernel driver bundled inside the main `.exe`). |
| **F13** | Memory Diagnostics & Inventory | Built-in Windows Memory Diagnostic (`mdsched.exe`) launcher with save-work confirmation, `MemoryDiagnostics-Results` Event Log reader, proactive crash/WHEA recommendation, MemTest86 external reference, full hardware inventory JSON export, and local action audit log. |

---

## Non-Goals & Safety Principles

DiskSentry is intentionally **not** an antivirus, registry cleaner, driver updater, RAM booster, or automatic background cleaner.

- **0 background processes** when the app is closed.
- **0 bytes of telemetry** — your filenames never leave your PC.
- **Always two-step cleanup**: dry-run file preview → explicit confirmation → **Recycle Bin** whenever possible.
- **Protected system paths**: core locations such as `C:\Windows\WinSxS`, `System32`, `SysWOW64`, `pagefile.sys`, and `hiberfil.sys` can never be deleted directly.

---

## Quick Start (Portable Windows 10/11)

1. Download or locate the release files in `release/`:
   - `release/DiskSentry.exe` (4.85 MB standalone — no installer required; uses the built-in Windows 10/11 WebView2 Runtime).
   - `release/rules.json` *(optional — external cache catalog so rules can be updated without rebuilding; also embedded inside the `.exe` as a fallback)*.
2. Launch `DiskSentry.exe`.
3. *(Recommended)* Click **Elevate (UAC)** inside the app when you want:
   - Direct high-speed NTFS `$MFT` scanning.
   - Full SMART attributes (temperature, wear, power-on hours).
   - Official `DISM` analysis and cleanup for the `WinSxS` component store.

### CLI Mode

```powershell
# Show CLI usage
.\DiskSentry.exe --help

# Scan a drive and save a SQLite snapshot
.\DiskSentry.exe --scan C:

# Run a quick cache audit summary
.\DiskSentry.exe --audit-cache

# Scan a drive and export a CSV report
.\DiskSentry.exe --scan D: --export-csv storage_d.csv

# Export a full HTML health report
.\DiskSentry.exe --scan C: --export-html pc_health_report.html
```

---

## Release v1.0.0 Verification

| Field | Value |
| --- | --- |
| Version | `1.0.0` (2026-12-22) |
| Artifact | `release/DiskSentry.exe` |
| Size | `4.85 MB` (`5,085,184 bytes`) |
| Idle RAM | `~24.33 MB` |
| SHA-256 | `E2384F815145BF67BC4C3BAE4D70D7DEB2E79079864ED947AA244409340C8118` |

Verify checksum in PowerShell:

```powershell
Get-FileHash .\release\DiskSentry.exe -Algorithm SHA256
```

See [CHANGELOG.md](CHANGELOG.md) and `release/SHA256SUMS.txt` for full release details.

---

## Project Structure

```text
DiskSentry/
├── rules.json                   # External 28-location cache catalog
├── package.json                 # React + Vite + Tailwind + TypeScript dependencies
├── src/                         # Desktop UI (5 tabs + modals + ID/EN i18n)
│   ├── components/
│   │   ├── SummaryTab.tsx
│   │   ├── StorageTab.tsx
│   │   ├── CacheTab.tsx
│   │   ├── HealthTab.tsx
│   │   ├── UpdateTab.tsx
│   │   ├── TreemapChart.tsx
│   │   ├── ConfirmCleanModal.tsx
│   │   ├── SettingsModal.tsx
│   │   └── GlossaryTip.tsx
│   ├── api.ts
│   ├── i18n.ts
│   ├── types.ts
│   └── App.tsx
├── src-tauri/                   # Rust + Tauri v2 backend
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── main.rs              # GUI launcher + CLI dispatcher
│       ├── lib.rs               # Tauri command registry & AppState
│       ├── scanner.rs           # NTFS $MFT reader + tree-walk fallback
│       ├── index_store.rs       # SQLite WAL snapshot persistence
│       ├── analyzer.rs          # Top-N, treemap, BLAKE3 duplicates, stale, diff
│       ├── search.rs            # In-memory instant search
│       ├── cache_rules.rs       # 28-rule cache engine & dry-run cleaner
│       ├── battery.rs           # powercfg XML & Linux power_supply
│       ├── hardware.rs          # SMART & 90-day Event Log analyzer
│       ├── updates.rs           # Windows Update COM & DISM WinSxS
│       ├── exporter.rs          # HTML, CSV, text summary & 0–100 score
│       ├── settings.rs          # Portable settings.json loader/saver
│       └── win_utils.rs         # OS helpers, UAC, Recycle Bin, path protection
├── CHANGELOG.md
├── LICENSE                      # MIT License
└── README.md
```

---

## Building from Source

### Prerequisites

- **Node.js** 18+ and `npm`
- **Rust** `1.90+` (`rustup`)
- **Windows**: Visual Studio 2022 Build Tools (MSVC + Windows 10/11 SDK) and WebView2 Runtime (preinstalled on Windows 11)
- **Linux**: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `pkg-config`, `build-essential`

### Build Steps

```powershell
# 1. Install frontend dependencies & build dist/
npm install
npm run build

# 2. Run Rust unit tests
cd src-tauri
cargo test --lib

# 3. Build single portable executable (dist/ is embedded via custom-protocol)
cargo build --release --bin disksentry
```

Output binary paths:
- Windows: `src-tauri/target/release/disksentry.exe`
- Linux: `src-tauri/target/release/disksentry`

> **Note**: Tauri is pinned to `2.6.2` in `src-tauri/Cargo.toml` for compatibility with `rustc 1.90.0`. On Linux, install `webkit2gtk-4.1` development headers before running `cargo build --release`.

---

## License

Released under the **MIT License** — see [LICENSE](LICENSE) for full details.
