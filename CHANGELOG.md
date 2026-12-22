# Changelog

Semua perubahan penting pada **DiskSentry** dicatat pada dokumen ini mengikuti format [Semantic Versioning](https://semver.org/).

## [1.0.0] — 2026-12-22

Rilis perdana **DiskSentry v1.0.0** untuk Windows 10/11 x64 (dengan inti Rust lintas-platform yang siap dikompilasi di Linux).

### Artefak Rilis

| Berkas | Ukuran | SHA-256 |
| --- | --- | --- |
| `release/DiskSentry.exe` | 4.85 MB (`5,085,184 bytes`) | `E2384F815145BF67BC4C3BAE4D70D7DEB2E79079864ED947AA244409340C8118` |
| `release/rules.json` | 19.0 KB | Katalog 28 lokasi cache Windows (Lampiran A) |

### Ditambahkan

- **F1 — Pemindaian Cepat Storage**: Pembacaan langsung NTFS `$MFT` (`DeviceIoControl`, USA fixup, runlist decoding, deduplikasi base record hardlink) saat berjalan sebagai Admin; fallback otomatis ke pejalan pohon folder untuk non-admin, exFAT/FAT32, dan Linux; kontrol jeda/lanjut/batal; snapshot SQLite mode WAL dengan pemangkasan otomatis (maks. 5 snapshot/drive, batas ukuran indeks 100 MB).
- **F2 — Audit Cache & Berkas Sementara**: Katalog 28 lokasi cache Windows di `rules.json` (eksternal + fallback tertanam), label keamanan **Aman / Hati-hati / Jangan Hapus**, deteksi proses aplikasi/browser yang sedang berjalan, pembersihan wajib 2 langkah (*dry-run* pratinjau → Recycle Bin), serta proteksi keras untuk `WinSxS`, `hiberfil.sys`, dan `pagefile.sys`.
- **F3 — Identifikasi Biang Kerok Storage**: Treemap interaktif dengan zoom & breadcrumb, daftar Top 50 folder dan Top 50 berkas terbesar, rincian per ekstensi dan folder profil pengguna, pencari duplikat (hash parsial + penuh BLAKE3), filter berkas lama (bawaan 180 hari), dan pembanding dua snapshot.
- **F4 — Pencarian & Navigasi Instan**: Indeks in-memory mendukung substring & wildcard, filter ekstensi/ukuran, aksi buka lokasi di Explorer, salin jalur, dan hapus ke Recycle Bin.
- **F5 — Laporan Kesehatan Baterai**: Integrasi resmi `powercfg /batteryreport /xml`, label 3 tingkat (**Sehat / Mulai menua / Perlu perhatian**), jumlah siklus, grafik tren & penyimpanan riwayat lokal, pesan eksplisit untuk PC desktop, dan dukungan `/sys/class/power_supply` di Linux.
- **F6 — Deteksi Anomali Hardware**: Pembacaan SMART disk (`Get-PhysicalDisk` + `Get-StorageReliabilityCounter`), pemindaian Event Log 90 hari untuk 7 pola Lampiran B (`Kernel-Power 41`, `EventLog 6008`, `WHEA-Logger 17–20`, `disk 7`, `disk 153`, `Ntfs 55`, `MemoryDiagnostics-Results`), dan informasi sistem dasar.
- **F7 — Laporan Dampak Windows Update**: Riwayat 90 hari via COM `Microsoft.Update.Session`, tautan artikel KB & Windows Release Health, status *pending reboot* dan update tertunda, ukuran `SoftwareDistribution\Download`, serta analisis dan pembersihan resmi `DISM /Online /Cleanup-Image /StartComponentCleanup`.
- **F8 — Fitur Lanjutan & Portabilitas**: Pengaturan portabel `settings.json` di samping `.exe`, mode tanpa jejak, tema terang/gelap mengikuti Windows, antarmuka Indonesia (bawaan) & Inggris dengan tooltip glosarium, skor kesehatan 0–100, salin ringkasan teks, ekspor HTML & CSV, serta mode CLI (`--help`, `--scan`, `--audit-cache`, `--export-html`, `--export-csv`).

### Hasil Verifikasi

- `tsc && vite build`: lolos (0 error).
- `cargo test --lib`: **7/7** unit test lolos (`0.00s`).
- `cargo build --release --bin disksentry` (`custom-protocol`, `lto`, `strip`): lolos (**4.85 MB**).
- Smoke test GUI WebView2: berjalan stabil, penggunaan RAM idle **24.33 MB**.
- Smoke test CLI `--help`, `--scan`, `--export-csv`: lolos (exit `0`).

### Catatan Diketahui

- Audit cache penuh (`--audit-cache`) saat memindai `C:\Windows\WinSxS` secara sinkron membutuhkan waktu agak lama pada sistem dengan jumlah berkas besar; direncanakan dioptimalkan dengan cache daftar proses tunggal dan paralelisasi `rayon` pada v1.0.1.
