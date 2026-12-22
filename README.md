# DiskSentry

**Asisten Kesehatan PC & Storage Pribadi untuk Windows 10/11 (dan fondasi Linux Desktop)**

![Version](https://img.shields.io/badge/version-1.0.0-2563eb)
![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64%20%7C%20Linux--ready-0284c7)
![Size](https://img.shields.io/badge/portable%20exe-4.85%20MB-059669)
![License](https://img.shields.io/badge/license-MIT-64748b)
![Privacy](https://img.shields.io/badge/telemetry-0%20bytes%20offline-0f766e)

DiskSentry menyatukan kebutuhan perawatan PC pribadi yang biasanya tersebar di banyak utilitas ke dalam **satu aplikasi desktop portabel berukuran 4.85 MB**, tanpa installer, tanpa layanan latar belakang permanen, tanpa iklan, tanpa akun, dan **100% offline** (0 byte telemetri keluar dari PC).

---

## Fitur Utama

| Kode | Modul | Ringkasan |
| --- | --- | --- |
| **F1** | Pemindaian Cepat | Pembacaan langsung NTFS `$MFT` (`DeviceIoControl` + USA fixup + deduplikasi hardlink) saat berjalan sebagai Admin, fallback otomatis ke pejalan pohon folder untuk non-admin/exFAT/FAT32/Linux, kontrol jeda/lanjut/batal, dan snapshot SQLite mode WAL. |
| **F2** | Audit Cache & Temp | Katalog **28 lokasi cache Windows** ([rules.json](rules.json)) berlabel **Aman / Hati-hati / Jangan Hapus**, deteksi aplikasi/browser yang sedang aktif, dan pembersihan wajib **2 langkah** (*dry-run* pratinjau → Recycle Bin). `WinSxS`, `hiberfil.sys`, dan `pagefile.sys` dikunci agar tidak pernah dihapus manual. |
| **F3** | Biang Kerok Storage | Treemap interaktif dengan zoom & breadcrumb, daftar Top 50 folder & Top 50 berkas terbesar, statistik per ekstensi & folder profil pengguna, pencari duplikat (hash parsial + penuh **BLAKE3**), filter berkas lama (bawaan 180 hari), dan pembanding snapshot antar waktu. |
| **F4** | Pencarian Instan | Indeks in-memory mendukung substring & wildcard (`*.mp4`, `report*`), filter ekstensi/ukuran, buka lokasi di Explorer, salin jalur, dan hapus ke Recycle Bin. |
| **F5** | Kesehatan Baterai | Pembungkus resmi `powercfg /batteryreport /xml` dengan klasifikasi **Sehat (≥90%) / Mulai menua (80–89%) / Perlu perhatian (<80%)**, siklus baterai, riwayat & grafik tren penurunan kapasitas, serta pesan eksplisit untuk PC desktop. Pada Linux membaca `/sys/class/power_supply/BAT*`. |
| **F6** | Deteksi Anomali Hardware | Pembacaan SMART (`Get-PhysicalDisk` + `Get-StorageReliabilityCounter`), pemindaian Event Log 90 hari terakhir untuk 7 pola penting (`Kernel-Power 41`, `EventLog 6008`, `WHEA-Logger 17–20`, `disk 7`, `disk 153`, `Ntfs 55`, `MemoryDiagnostics-Results`), dan informasi dasar sistem. |
| **F7** | Dampak Windows Update | Riwayat update 90 hari via COM `Microsoft.Update.Session`, tautan artikel KB & Windows Release Health, status *pending reboot* & update tertunda, ukuran `SoftwareDistribution\Download`, serta analisis & pembersihan resmi `DISM /Online /Cleanup-Image /StartComponentCleanup`. |
| **F8** | Portabilitas & Laporan | Pengaturan portabel `settings.json` di samping `.exe`, mode tanpa jejak (hapus indeks saat aplikasi ditutup), tema terang/gelap mengikuti OS, bahasa **Indonesia** (bawaan) & **English**, tooltip glosarium istilah teknis, skor kesehatan 0–100, salin ringkasan teks, ekspor HTML/CSV, dan mode CLI. |

---

## Non-Tujuan & Prinsip Keamanan

DiskSentry sengaja **bukan** antivirus, registry cleaner, driver updater, RAM booster, atau pembersih otomatis latar belakang.

- **0 proses latar belakang** saat aplikasi ditutup.
- **0 byte telemetri** — nama berkas tidak pernah dikirim keluar PC.
- **Selalu dua langkah**: pratinjau daftar berkas (*dry-run*) → konfirmasi eksplisit → dipindahkan ke **Recycle Bin** jika memungkinkan.
- **Proteksi sistem**: folder inti seperti `C:\Windows\WinSxS`, `System32`, `SysWOW64`, `pagefile.sys`, dan `hiberfil.sys` tidak dapat dihapus oleh aplikasi.

---

## Cara Menggunakan (Windows 10/11 Portabel)

1. Unduh atau ambil berkas dari folder rilis:
   - `release/DiskSentry.exe` (4.85 MB, berdiri sendiri — tidak butuh installer maupun runtime tambahan selain WebView2 bawaan Windows 10/11).
   - `release/rules.json` *(opsional — katalog cache eksternal agar dapat diperbarui tanpa rilis ulang; sudah tertanam juga sebagai fallback di dalam `.exe`)*.
2. Jalankan `DiskSentry.exe`.
3. *(Disarankan)* Klik **Minta Admin (UAC)** di tab Ringkasan bila ingin:
   - Pemindaian langsung NTFS `$MFT` berkecepatan tinggi.
   - Pembacaan atribut SMART lengkap (suhu, wear, jam operasi).
   - Analisis & pembersihan resmi `DISM` pada component store `WinSxS`.

### Mode CLI (Baris Perintah)

```powershell
# Tampilkan bantuan CLI
.\DiskSentry.exe --help

# Pindai drive & simpan snapshot SQLite
.\DiskSentry.exe --scan C:

# Audit cache ringkas di terminal
.\DiskSentry.exe --audit-cache

# Pindai drive & ekspor laporan CSV
.\DiskSentry.exe --scan D: --export-csv storage_d.csv

# Ekspor laporan kesehatan lengkap ke HTML
.\DiskSentry.exe --scan C: --export-html laporan_pc.html
```

---

## Verifikasi Rilis v1.0.0

| Atribut | Nilai |
| --- | --- |
| Versi | `1.0.0` (2026-12-22) |
| Berkas | `release/DiskSentry.exe` |
| Ukuran | `4.85 MB` (`5,085,184 bytes`) |
| RAM Idle | `~24.33 MB` |
| SHA-256 | `E2384F815145BF67BC4C3BAE4D70D7DEB2E79079864ED947AA244409340C8118` |

Cek checksum di PowerShell:

```powershell
Get-FileHash .\release\DiskSentry.exe -Algorithm SHA256
```

Detail lengkap perubahan tersedia di [CHANGELOG.md](CHANGELOG.md) dan `release/SHA256SUMS.txt`.

---

## Struktur Proyek

```text
DiskSentry/
├── rules.json                   # Katalog 28 lokasi cache eksternal (Lampiran A)
├── package.json                 # Dependensi React + Vite + Tailwind + TypeScript
├── src/                         # Antarmuka desktop (5 tab + modal + i18n ID/EN)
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
├── src-tauri/                   # Inti Rust + Tauri v2
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── main.rs              # GUI + dispatcher CLI
│       ├── lib.rs               # Command registry & AppState
│       ├── scanner.rs           # NTFS $MFT reader + tree-walk fallback
│       ├── index_store.rs       # SQLite WAL snapshot persistence
│       ├── analyzer.rs          # Top-N, treemap, BLAKE3 duplicates, stale, diff
│       ├── search.rs            # In-memory instant search
│       ├── cache_rules.rs       # 28-rule cache engine & dry-run cleaner
│       ├── battery.rs           # powercfg XML & Linux power_supply
│       ├── hardware.rs          # SMART & Event Log 90 hari (7 pola)
│       ├── updates.rs           # Windows Update COM & DISM WinSxS
│       ├── exporter.rs          # Ekspor HTML, CSV, ringkasan teks, skor 0–100
│       ├── settings.rs          # settings.json portabel
│       └── win_utils.rs         # Helper OS, UAC, Recycle Bin, proteksi sistem
├── CHANGELOG.md
├── LICENSE                      # MIT License
└── README.md
```

---

## Build dari Source

### Prasyarat

- **Node.js** 18+ dan `npm`
- **Rust** `1.90+` (`rustup`)
- **Windows**: Visual Studio 2022 Build Tools (MSVC + Windows 10/11 SDK) dan WebView2 Runtime (bawaan Windows 11)
- **Linux**: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `pkg-config`, `build-essential`

### Langkah Build Frontend & Backend

```powershell
# 1. Install dependensi frontend & build dist/
npm install
npm run build

# 2. Jalankan unit test Rust
cd src-tauri
cargo test --lib

# 3. Build single portable executable (dist/ otomatis tertanam via custom-protocol)
cargo build --release --bin disksentry
```

Binary hasil build akan berada di:
- Windows: `src-tauri/target/release/disksentry.exe`
- Linux: `src-tauri/target/release/disksentry`

> **Catatan `Cargo.lock`**: Versi Tauri di `src-tauri/Cargo.toml` dipin ke `2.6.2` agar kompatibel dengan `rustc 1.90.0`. Untuk pengguna Linux, pastikan dependensi `webkit2gtk-4.1` terpasang sebelum menjalankan `cargo build --release`.

---

## Lisensi

Proyek ini dirilis di bawah lisensi **MIT** — lihat berkas [LICENSE](LICENSE) untuk detail lengkap.
