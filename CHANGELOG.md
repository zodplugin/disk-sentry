# Changelog

All notable changes to **DiskSentry** are documented in this file, following [Semantic Versioning](https://semver.org/).

## [1.0.0] — 2026-12-22

Initial release of **DiskSentry v1.0.0** for Windows 10/11 x64 (with a cross-platform Rust core ready to build on Linux).

### Release Artifacts

| File | Size | SHA-256 |
| --- | --- | --- |
| `release/DiskSentry.exe` | 4.85 MB (`5,085,184 bytes`) | `E2384F815145BF67BC4C3BAE4D70D7DEB2E79079864ED947AA244409340C8118` |
| `release/rules.json` | 19.0 KB | External 28-location Windows cache catalog |

### Added

- **F1 — Fast Storage Scanning**: Direct NTFS `$MFT` parsing (`DeviceIoControl`, USA fixup, runlist decoding, base-record hardlink deduplication) when running elevated; automatic fallback to directory tree walking for non-admin, exFAT/FAT32, and Linux; pause/resume/cancel controls; SQLite WAL snapshots with automatic pruning (max 5 snapshots/drive, 100 MB default index limit).
- **F2 — Cache & Temporary File Audit**: 28-location Windows cache catalog in `rules.json` (external + embedded fallback) labeled **Safe / Caution / Do Not Delete**, running browser/app detection, mandatory two-step cleanup (dry-run preview → Recycle Bin), and hard protection blocking manual deletion of `WinSxS`, `hiberfil.sys`, and `pagefile.sys`.
- **F3 — Storage Culprits Analysis**: Interactive zoomable treemap with breadcrumbs, Top 50 folders and Top 50 files, extension and user-profile breakdowns, duplicate finder (partial + full BLAKE3 hashing), stale-file filter (default 180 days), and snapshot diff comparison.
- **F4 — Instant File Search**: In-memory search index supporting substring and wildcard matching, extension/size filters, reveal in Explorer, copy path, and move to Recycle Bin.
- **F5 — Battery Health Report**: Official `powercfg /batteryreport /xml` parser with 3-tier status (**Healthy / Aging / Needs attention**), cycle count, capacity history trend chart, explicit no-battery message for desktops, and `/sys/class/power_supply` support on Linux.
- **F6 — Hardware Anomaly Detection**: SMART disk health (`Get-PhysicalDisk` + `Get-StorageReliabilityCounter`), 90-day Windows Event Log scan covering 7 patterns (`Kernel-Power 41`, `EventLog 6008`, `WHEA-Logger 17–20`, `disk 7`, `disk 153`, `Ntfs 55`, `MemoryDiagnostics-Results`), and basic system specifications.
- **F7 — Windows Update Impact Report**: 90-day update history via `Microsoft.Update.Session` COM, official KB support & Windows Release Health links, pending reboot and pending update status, `SoftwareDistribution\Download` size, and official `DISM /Online /Cleanup-Image /StartComponentCleanup` analysis/cleanup.
- **F8 — Portability & Reporting**: Portable `settings.json` beside the executable, optional traceless mode, Light/Dark theme following OS, English (default) & Indonesian UI toggle in Settings with glossary tooltips, combined 0–100 health score, copyable text summary, HTML/CSV export, and CLI mode (`--help`, `--scan`, `--audit-cache`, `--export-html`, `--export-csv`).

### Verification

- `tsc && vite build`: passed (0 errors).
- `cargo test --lib`: **7/7** unit tests passed (`0.00s`).
- `cargo build --release --bin disksentry` (`custom-protocol`, `lto`, `strip`): passed (**4.85 MB**).
- WebView2 GUI smoke test: launches cleanly, **24.33 MB** idle working set.
- CLI smoke tests (`--help`, `--scan`, `--export-csv`): passed (exit `0`).

### Known Notes

- Full `--audit-cache` runs that walk `C:\Windows\WinSxS` sequentially can take noticeable time on systems with many files; optimizing with a single cached process snapshot and `rayon` parallelism is planned for v1.0.1.
