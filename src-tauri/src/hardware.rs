// src-tauri/src/hardware.rs
use crate::models::{DiskSmartInfo, EventAnomaly, HardwareReport, SystemBasicInfo};
use crate::win_utils::{is_admin, run_powershell};
use chrono::Utc;
use sysinfo::System;

pub fn probe_hardware() -> HardwareReport {
    let admin = is_admin();
    let system = collect_system_info(admin);

    #[cfg(windows)]
    {
        let (disks, disk_note) = probe_windows_disks(admin);
        let events = probe_windows_event_log();
        HardwareReport {
            scanned_utc: Utc::now().timestamp(),
            disks,
            events,
            system,
            is_admin: admin,
            note: disk_note,
        }
    }

    #[cfg(not(windows))]
    {
        let disks = probe_linux_disks();
        HardwareReport {
            scanned_utc: Utc::now().timestamp(),
            disks,
            events: Vec::new(),
            system,
            is_admin: admin,
            note: Some("Pemindaian Event Log Windows hanya tersedia pada Windows.".to_string()),
        }
    }
}

fn collect_system_info(admin: bool) -> SystemBasicInfo {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_model = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());

    let mut motherboard = String::new();
    let mut bios_version = String::new();

    #[cfg(windows)]
    {
        let script = r#"
$mb = Get-CimInstance Win32_BaseBoard -ErrorAction SilentlyContinue | Select-Object -First 1 Manufacturer,Product
$bios = Get-CimInstance Win32_BIOS -ErrorAction SilentlyContinue | Select-Object -First 1 SMBIOSBIOSVersion
@{ mb = "$($mb.Manufacturer) $($mb.Product)".Trim(); bios = "$($bios.SMBIOSBIOSVersion)".Trim() } | ConvertTo-Json -Compress
"#;
        if let Ok(out) = run_powershell(script) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) {
                motherboard = v.get("mb").and_then(|x| x.as_str()).unwrap_or("").to_string();
                bios_version = v.get("bios").and_then(|x| x.as_str()).unwrap_or("").to_string();
            }
        }
    }

    SystemBasicInfo {
        os_name: System::name().unwrap_or_else(|| std::env::consts::OS.to_string()),
        os_version: System::long_os_version().unwrap_or_default(),
        hostname: System::host_name().unwrap_or_default(),
        cpu_model,
        cpu_cores: sys.cpus().len(),
        total_ram_bytes: sys.total_memory(),
        available_ram_bytes: sys.available_memory(),
        motherboard,
        bios_version,
        uptime_seconds: System::uptime(),
        is_admin: admin,
    }
}

#[cfg(windows)]
fn probe_windows_disks(admin: bool) -> (Vec<DiskSmartInfo>, Option<String>) {
    let script = r#"
$disks = Get-PhysicalDisk -ErrorAction SilentlyContinue
$out = @()
foreach ($d in $disks) {
    $rel = $null
    try { $rel = Get-StorageReliabilityCounter -PhysicalDisk $d -ErrorAction SilentlyContinue } catch {}
    $out += @{
        device_id = [string]$d.DeviceId
        model = [string]$d.FriendlyName
        media_type = [string]$d.MediaType
        bus_type = [string]$d.BusType
        size = [uint64]$d.Size
        health = [string]$d.HealthStatus
        temp = if ($rel -and $null -ne $rel.Temperature) { [int]$rel.Temperature } else { $null }
        wear = if ($rel -and $null -ne $rel.Wear) { [int]$rel.Wear } else { $null }
        poh = if ($rel -and $null -ne $rel.PowerOnHours) { [uint64]$rel.PowerOnHours } else { $null }
        read_err = if ($rel -and $null -ne $rel.ReadErrorsTotal) { [uint64]$rel.ReadErrorsTotal } else { $null }
        write_err = if ($rel -and $null -ne $rel.WriteErrorsTotal) { [uint64]$rel.WriteErrorsTotal } else { $null }
        read_uncorr = if ($rel -and $null -ne $rel.ReadErrorsUncorrected) { [uint64]$rel.ReadErrorsUncorrected } else { $null }
        write_uncorr = if ($rel -and $null -ne $rel.WriteErrorsUncorrected) { [uint64]$rel.WriteErrorsUncorrected } else { $null }
    }
}
$out | ConvertTo-Json -Compress -Depth 4
"#;

    let mut note = None;
    let raw = match run_powershell(script) {
        Ok(s) => s,
        Err(e) => {
            return (
                Vec::new(),
                Some(format!("Tidak dapat membaca data SMART disk: {e}")),
            );
        }
    };

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (
            Vec::new(),
            Some("Windows tidak mengembalikan informasi PhysicalDisk.".to_string()),
        );
    }

    let val: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => {
            return (
                Vec::new(),
                Some("Format keluaran disk dari Windows tidak dapat dibaca.".to_string()),
            );
        }
    };

    let arr: Vec<&serde_json::Value> = match val {
        serde_json::Value::Array(ref a) => a.iter().collect(),
        ref obj @ serde_json::Value::Object(_) => vec![obj],
        _ => Vec::new(),
    };

    let mut disks = Vec::new();
    let mut missing_smart = false;

    for item in arr {
        let model = item.get("model").and_then(|v| v.as_str()).unwrap_or("Disk").to_string();
        let bus = item.get("bus_type").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();
        let media = item.get("media_type").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();
        let health = item.get("health").and_then(|v| v.as_str()).unwrap_or("Unknown");
        let temp = item.get("temp").and_then(|v| v.as_i64()).map(|n| n as i32).filter(|&n| n > 0 && n < 120);
        let wear = item.get("wear").and_then(|v| v.as_u64()).map(|n| n as u32);
        let poh = item.get("poh").and_then(|v| v.as_u64());
        let read_err = item.get("read_err").and_then(|v| v.as_u64());
        let write_err = item.get("write_err").and_then(|v| v.as_u64());
        let uncorr = match (
            item.get("read_uncorr").and_then(|v| v.as_u64()),
            item.get("write_uncorr").and_then(|v| v.as_u64()),
        ) {
            (Some(r), Some(w)) => Some(r + w),
            (Some(r), None) => Some(r),
            (None, Some(w)) => Some(w),
            _ => None,
        };

        if temp.is_none() && poh.is_none() && wear.is_none() {
            missing_smart = true;
        }

        // Cross-vendor conservative status tier (avoid false alarms per PRD Table 10 & R7)
        let mut status = match health.to_lowercase().as_str() {
            "healthy" => "good",
            "warning" => "caution",
            "unhealthy" => "bad",
            _ => "unknown",
        };
        if let Some(u) = uncorr {
            if u > 0 {
                status = "bad";
            }
        }
        if let Some(t) = temp {
            if t >= 70 && status == "good" {
                status = "caution";
            }
        }
        if let Some(w) = wear {
            if w >= 90 {
                status = "bad";
            } else if w >= 75 && status == "good" {
                status = "caution";
            }
        }

        let display_media = if bus.eq_ignore_ascii_case("NVMe") {
            "NVMe SSD".to_string()
        } else {
            media
        };

        disks.push(DiskSmartInfo {
            device_id: item.get("device_id").and_then(|v| v.as_str()).unwrap_or("0").to_string(),
            model,
            media_type: display_media,
            interface_type: bus,
            size_bytes: item.get("size").and_then(|v| v.as_u64()).unwrap_or(0),
            status_tier: status.to_string(),
            temperature_c: temp,
            wear_percent: wear,
            reallocated_sectors: None,
            pending_sectors: None,
            uncorrectable_errors: uncorr,
            crc_errors: None,
            power_on_hours: poh,
            read_errors_total: read_err,
            write_errors_total: write_err,
            note: if temp.is_none() && !admin {
                Some("Jalankan sebagai Administrator untuk membaca suhu dan atribut SMART lengkap.".to_string())
            } else {
                None
            },
        });
    }

    if missing_smart && !admin {
        note = Some("Sebagian atribut SMART detail (suhu, wear, jam operasi) membutuhkan hak Administrator.".to_string());
    }
    (disks, note)
}

#[cfg(windows)]
fn probe_windows_event_log() -> Vec<EventAnomaly> {
    // Lampiran B: 7 event log patterns across last 90 days
    let script = r#"
$since = (Get-Date).AddDays(-90)
$queries = @(
    @{ log='System'; prov='Microsoft-Windows-Kernel-Power'; ids=@(41) },
    @{ log='System'; prov='EventLog'; ids=@(6008) },
    @{ log='System'; prov='Microsoft-Windows-WHEA-Logger'; ids=@(17,18,19,20) },
    @{ log='System'; prov='disk'; ids=@(7,153) },
    @{ log='System'; prov='Ntfs'; ids=@(55) },
    @{ log='System'; prov='Microsoft-Windows-MemoryDiagnostics-Results'; ids=@(1101,1102,1201,1202) }
)
$res = @()
foreach ($q in $queries) {
    try {
        $ev = Get-WinEvent -FilterHashtable @{ LogName=$q.log; ProviderName=$q.prov; Id=$q.ids; StartTime=$since } -MaxEvents 100 -ErrorAction SilentlyContinue
        if ($ev) {
            $groups = $ev | Group-Object Id
            foreach ($g in $groups) {
                $latest = $g.Group | Sort-Object TimeCreated -Descending | Select-Object -First 1
                $msg = [string]$latest.Message
                if ($msg.Length -gt 240) { $msg = $msg.Substring(0, 240) + '...' }
                $res += @{
                    source = $q.prov
                    id = [int]$g.Name
                    count = [int]$g.Count
                    last_seen = $latest.TimeCreated.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
                    message = $msg
                }
            }
        }
    } catch {}
}
$res | ConvertTo-Json -Compress -Depth 3
"#;

    let Ok(out) = run_powershell(script) else {
        return Vec::new();
    };
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Vec::new();
    };
    let arr: Vec<&serde_json::Value> = match val {
        serde_json::Value::Array(ref a) => a.iter().collect(),
        ref obj @ serde_json::Value::Object(_) => vec![obj],
        _ => Vec::new(),
    };

    let mut anomalies = Vec::new();
    for item in arr {
        let source = item.get("source").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let event_id = item.get("id").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let count = item.get("count").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
        let last_seen_utc = item.get("last_seen").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let sample_message = item.get("message").and_then(|v| v.as_str()).unwrap_or("").to_string();

        let (severity, m_id, m_en, a_id, a_en) = interpret_event(&source, event_id, count, &sample_message);
        anomalies.push(EventAnomaly {
            source: source.replace("Microsoft-Windows-", ""),
            event_id,
            count,
            last_seen_utc,
            severity: severity.to_string(),
            meaning_id: m_id.to_string(),
            meaning_en: m_en.to_string(),
            action_id: a_id.to_string(),
            action_en: a_en.to_string(),
            sample_message,
        });
    }

    // Critical first, then warning, then info
    anomalies.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "critical" => 0,
            "warning" => 1,
            _ => 2,
        };
        rank(&a.severity)
            .cmp(&rank(&b.severity))
            .then_with(|| b.count.cmp(&a.count))
    });
    anomalies
}

pub fn interpret_event(source: &str, id: u32, count: u32, msg: &str) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
    let s = source.to_lowercase();
    if s.contains("kernel-power") && id == 41 {
        let sev = if count >= 5 { "critical" } else { "warning" };
        return (
            sev,
            "Sistem mati atau restart tanpa shutdown bersih.",
            "System shut down or restarted unexpectedly without a clean shutdown.",
            "Periksa suhu perangkat, charger/catu daya, dan baterai. Jika sering terjadi, cek driver GPU/chipset.",
            "Check temperatures, power supply/charger, and battery. If frequent, update GPU/chipset drivers.",
        );
    }
    if s.contains("eventlog") && id == 6008 {
        return (
            "warning",
            "Shutdown sebelumnya berlangsung tidak terduga.",
            "The previous system shutdown was unexpected.",
            "Cocokkan waktunya dengan kejadian Kernel-Power 41 untuk mengetahui pemicunya.",
            "Cross-check the timestamp with Kernel-Power 41 to identify the trigger.",
        );
    }
    if s.contains("whea-logger") {
        let sev = if id == 18 || id == 20 { "critical" } else { "warning" };
        return (
            sev,
            "Error hardware tercatat (CPU, PCIe, atau memori).",
            "Hardware error recorded (CPU, PCIe, or memory).",
            "Perbarui BIOS dan driver chipset; lakukan uji stabilitas hardware bila terus berulang.",
            "Update BIOS and chipset drivers; run hardware diagnostics if it recurs.",
        );
    }
    if s == "disk" && id == 7 {
        return (
            "critical",
            "Blok cacat (bad block) terdeteksi pada disk.",
            "A bad block was detected on a disk.",
            "Backup data penting segera dan pantau status SMART disk.",
            "Back up important data immediately and monitor disk SMART health.",
        );
    }
    if s == "disk" && id == 153 {
        return (
            "warning",
            "Kegagalan I/O pada disk yang memerlukan percobaan ulang.",
            "Disk I/O operation had to be retried.",
            "Periksa koneksi kabel SATA/NVMe dan pantau kesehatan SMART.",
            "Inspect SATA/NVMe connections and monitor SMART health.",
        );
    }
    if s == "ntfs" && id == 55 {
        return (
            "warning",
            "Struktur metadata sistem berkas NTFS bermasalah.",
            "NTFS file system metadata corruption detected.",
            "Jadwalkan pemeriksaan disk (chkdsk) saat restart berikutnya dan pastikan backup aman.",
            "Schedule chkdsk on the next reboot and ensure backups are current.",
        );
    }
    if s.contains("memorydiagnostics") {
        let lower_msg = msg.to_lowercase();
        let failed = id == 1202 || id == 1102 || lower_msg.contains("error") || lower_msg.contains("masalah");
        return (
            if failed { "critical" } else { "info" },
            if failed {
                "Windows Memory Diagnostic menemukan kesalahan pada RAM."
            } else {
                "Windows Memory Diagnostic selesai tanpa kesalahan."
            },
            if failed {
                "Windows Memory Diagnostic detected RAM errors."
            } else {
                "Windows Memory Diagnostic completed with no errors."
            },
            if failed {
                "Uji ulang tiap keping RAM dan pertimbangkan penggantian modul yang bermasalah."
            } else {
                "Tidak ada tindakan diperlukan."
            },
            if failed {
                "Re-test each RAM stick individually and consider replacing faulty modules."
            } else {
                "No action required."
            },
        );
    }
    (
        "info",
        "Peristiwa informatif sistem.",
        "Informational system event.",
        "Pantau saja bila muncul berulang.",
        "Monitor only if it recurs frequently.",
    )
}

#[cfg(not(windows))]
fn probe_linux_disks() -> Vec<DiskSmartInfo> {
    use sysinfo::Disks;
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .enumerate()
        .map(|(i, d)| DiskSmartInfo {
            device_id: i.to_string(),
            model: d.name().to_string_lossy().to_string(),
            media_type: format!("{:?}", d.kind()),
            interface_type: d.file_system().to_string_lossy().to_string(),
            size_bytes: d.total_space(),
            status_tier: "unknown".to_string(),
            temperature_c: None,
            wear_percent: None,
            reallocated_sectors: None,
            pending_sectors: None,
            uncorrectable_errors: None,
            crc_errors: None,
            power_on_hours: None,
            read_errors_total: None,
            write_errors_total: None,
            note: Some("Install smartmontools (smartctl) untuk atribut SMART lengkap di Linux.".to_string()),
        })
        .collect()
}
