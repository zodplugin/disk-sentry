// src-tauri/src/disk_repair.rs
use crate::action_log::record_action;
use crate::hardware::probe_hardware;
use crate::models::{
    AppSettings, ChkdskEventEntry, ChkdskRunResult, DiskGateStatus, DiskRepairOverview,
};
use crate::settings::chkdsk_history_path;
use crate::win_utils::{hidden_command, is_admin, list_drives, run_powershell};
use chrono::{Local, Utc};
use std::fs;

pub fn get_disk_repair_overview(settings: &AppSettings) -> DiskRepairOverview {
    let admin = is_admin();
    let drives = list_drives();
    let hw = probe_hardware();
    let mut gates = Vec::new();

    // Map drive letter -> physical disk info via PowerShell if on Windows
    let drive_phys_map = query_drive_to_physical_disk();

    for d in drives {
        let fs_upper = d.filesystem.to_uppercase();
        if fs_upper != "NTFS" && fs_upper != "EXFAT" && fs_upper != "FAT32" {
            continue;
        }
        let letter_only = d.letter.trim_end_matches(':').to_uppercase();
        let (model, media_type, smart_tier, health_status) = if let Some(dev_id) = drive_phys_map.get(&letter_only) {
            if let Some(pd) = hw.disks.iter().find(|pd| pd.device_id == *dev_id) {
                let hs = match pd.status_tier.as_str() {
                    "good" => "Healthy",
                    "caution" => "Warning",
                    "bad" => "Unhealthy",
                    _ => "Unknown",
                };
                (pd.model.clone(), pd.media_type.clone(), pd.status_tier.clone(), hs.to_string())
            } else {
                ("Physical Disk".into(), "Unknown".into(), "unknown".into(), "Unknown".into())
            }
        } else if let Some(first) = hw.disks.first() {
            let hs = match first.status_tier.as_str() {
                "good" => "Healthy",
                "caution" => "Warning",
                "bad" => "Unhealthy",
                _ => "Unknown",
            };
            (first.model.clone(), first.media_type.clone(), first.status_tier.clone(), hs.to_string())
        } else {
            ("Local Disk".into(), "Unknown".into(), "unknown".into(), "Unknown".into())
        };

        let is_dirty = query_dirty_bit(&d.letter);
        let is_hdd = media_type.to_uppercase().contains("HDD");

        // Mandatory non-bypassable SMART gate per PRD Table 8
        let (allow_scan, allow_spotfix, allow_offline_fix, allow_full_sector_r, reason_en, reason_id) =
            match smart_tier.as_str() {
                "bad" => (
                    true,
                    false,
                    false,
                    false,
                    "BLOCKED: Disk SMART/HealthStatus is Unhealthy. Do NOT run repairs — back up data immediately and prepare a replacement.",
                    "DIBLOKIR: Status SMART/HealthStatus disk Buruk (Unhealthy). Jangan jalankan perbaikan — backup data segera dan siapkan penggantian.",
                ),
                "caution" => (
                    true,
                    true,
                    false,
                    false,
                    "CAUTION: Disk reports Warning. Read-only scan and quick SpotFix are allowed; deep offline repair and /r are blocked to avoid stressing the disk.",
                    "PERHATIAN: Disk berstatus Warning. Pemindaian read-only dan SpotFix cepat diizinkan; perbaikan penuh dan /r diblokir agar tidak membebani disk.",
                ),
                "good" => (
                    true,
                    true,
                    true,
                    true,
                    "SAFE: SMART and HealthStatus are Healthy. Back up important files before any repair mode.",
                    "AMAN: Status SMART dan HealthStatus Baik (Healthy). Pastikan data penting sudah di-backup sebelum perbaikan.",
                ),
                _ => (
                    true,
                    true,
                    false,
                    false,
                    "LIMITED: Full SMART health could not be verified (try running as Admin). Only scan and SpotFix are enabled until physical health is confirmed.",
                    "TERBATAS: Kesehatan SMART belum terverifikasi penuh (coba jalankan sebagai Admin). Hanya scan dan SpotFix yang diizinkan sampai status fisik pasti.",
                ),
            };

        gates.push(DiskGateStatus {
            drive: d.letter,
            filesystem: fs_upper,
            media_type,
            model,
            smart_tier,
            health_status,
            is_dirty,
            allow_scan,
            allow_spotfix,
            allow_offline_fix,
            allow_full_sector_r,
            gate_reason_en: reason_en.to_string(),
            gate_reason_id: reason_id.to_string(),
            estimated_duration_scan: if is_hdd { "5–20 min" } else { "1–5 min" }.to_string(),
            estimated_duration_fix: if is_hdd { "15–60 min" } else { "3–15 min" }.to_string(),
            estimated_duration_r: if is_hdd { "2–6 hours (reads every sector)" } else { "20–60 min (adds SSD write wear)" }.to_string(),
        });
    }

    DiskRepairOverview {
        scanned_utc: Utc::now().timestamp(),
        gates,
        history: load_chkdsk_history(settings),
        recent_logs: read_chkdsk_wininit_logs(),
        is_admin: admin,
    }
}

fn query_drive_to_physical_disk() -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    #[cfg(windows)]
    {
        let script = r#"
Get-Partition -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter } | ForEach-Object {
    @{ l = [string]$_.DriveLetter; d = [string]$_.DiskNumber }
} | ConvertTo-Json -Compress
"#;
        if let Ok(out) = run_powershell(script) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(out.trim()) {
                let arr: Vec<&serde_json::Value> = match val {
                    serde_json::Value::Array(ref a) => a.iter().collect(),
                    ref obj @ serde_json::Value::Object(_) => vec![obj],
                    _ => Vec::new(),
                };
                for item in arr {
                    if let (Some(l), Some(d)) = (
                        item.get("l").and_then(|v| v.as_str()),
                        item.get("d").and_then(|v| v.as_str()),
                    ) {
                        map.insert(l.to_uppercase(), d.to_string());
                    }
                }
            }
        }
    }
    map
}

fn query_dirty_bit(drive: &str) -> Option<bool> {
    #[cfg(windows)]
    {
        let out = hidden_command("fsutil.exe")
            .args(["dirty", "query", drive])
            .output()
            .ok()?;
        let txt = format!(
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .to_lowercase();
        if txt.contains("is dirty") {
            Some(true)
        } else if txt.contains("is not dirty") {
            Some(false)
        } else {
            None
        }
    }
    #[cfg(not(windows))]
    {
        let _ = drive;
        None
    }
}

pub fn interpret_chkdsk_code(code: i32, scheduled: bool) -> (&'static str, &'static str, &'static str, &'static str) {
    if scheduled {
        return (
            "Repair is scheduled to run on the next Windows restart.",
            "Perbaikan dijadwalkan berjalan saat restart Windows berikutnya.",
            "Save your work, restart when ready, and reopen DiskSentry to view the Wininit log result.",
            "Simpan pekerjaan Anda, restart saat siap, lalu buka kembali DiskSentry untuk melihat hasil log Wininit.",
        );
    }
    match code {
        0 => (
            "Disk is clean — no file system errors found.",
            "Disk bersih — tidak ditemukan masalah pada sistem berkas.",
            "No further action needed. Result saved to history.",
            "Tidak perlu tindakan lanjutan. Riwayat pemeriksaan tersimpan.",
        ),
        1 => (
            "Errors were found and fixed successfully.",
            "Ada masalah yang ditemukan dan sudah berhasil diperbaiki.",
            "Monitor drive health and run another /scan next month.",
            "Pantau kesehatan drive dan ulangi /scan bulan depan.",
        ),
        2 => (
            "Cleanup performed, or errors detected in read-only mode (no fixes applied yet).",
            "Pembersihan dilakukan atau ditemukan temuan dalam mode baca-saja (belum diperbaiki).",
            "Run SpotFix (/spotfix) if you want Windows to repair the recorded issues.",
            "Jalankan SpotFix (/spotfix) jika Anda ingin Windows memperbaiki temuan tersebut.",
        ),
        _ => (
            "Check did not complete or some errors could not be repaired.",
            "Pemeriksaan tidak selesai atau sebagian kesalahan belum dapat diperbaiki.",
            "Retry with the recommended mode; if it fails again, check SMART health and back up immediately.",
            "Ulangi dengan mode yang disarankan; bila gagal lagi, cek kesehatan SMART dan backup segera.",
        ),
    }
}

pub fn run_chkdsk_mode(
    settings: &AppSettings,
    drive: &str,
    mode: &str,
    backup_confirmed: bool,
) -> Result<ChkdskRunResult, String> {
    #[cfg(not(windows))]
    {
        let _ = (settings, drive, mode, backup_confirmed);
        return Err("chkdsk is only available on Windows.".to_string());
    }

    #[cfg(windows)]
    {
        if !is_admin() {
            return Err("chkdsk requires Administrator privileges. Click Elevate (UAC) first.".to_string());
        }

        let clean_drive = drive.trim().trim_end_matches('\\').to_uppercase();
        if mode != "scan" && !backup_confirmed {
            return Err("Please confirm that you have backed up important data before running repair.".to_string());
        }

        // Enforce mandatory SMART gate (non-bypassable per PRD Table 8 & Table 16)
        let overview = get_disk_repair_overview(settings);
        let gate = overview
            .gates
            .iter()
            .find(|g| g.drive.eq_ignore_ascii_case(&clean_drive))
            .ok_or_else(|| format!("Drive {clean_drive} not found."))?;

        let allowed = match mode {
            "scan" => gate.allow_scan,
            "spotfix" | "f" => gate.allow_spotfix,
            "offlinescanandfix" => gate.allow_offline_fix,
            "r" => gate.allow_full_sector_r,
            _ => return Err(format!("Unsupported chkdsk mode: {mode}")),
        };
        if !allowed {
            record_action(
                settings,
                "chkdsk",
                &format!("chkdsk {clean_drive} /{mode}"),
                "blocked",
                &gate.gate_reason_en,
            );
            return Err(gate.gate_reason_en.clone());
        }

        let flag = format!("/{mode}");
        let cmd_str = format!("chkdsk {clean_drive} {flag}");

        let output = hidden_command("chkdsk.exe")
            .args([clean_drive.as_str(), flag.as_str()])
            .output()
            .map_err(|e| format!("Failed to launch chkdsk: {e}"))?;

        let code = output.status.code().unwrap_or(-1);
        let raw_out = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .trim()
        .to_string();

        let lower = raw_out.to_lowercase();
        let scheduled = lower.contains("next time the system restarts")
            || lower.contains("volume is in use")
            || lower.contains("cannot lock current drive");

        let (sum_en, sum_id, next_en, next_id) = interpret_chkdsk_code(code, scheduled);

        let result = ChkdskRunResult {
            id: format!("{}-{}", Utc::now().timestamp(), clean_drive.trim_end_matches(':')),
            timestamp_utc: Utc::now().timestamp(),
            timestamp_local: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            drive: clean_drive,
            mode: mode.to_string(),
            command: cmd_str.clone(),
            exit_code: code,
            scheduled_for_reboot: scheduled,
            summary_en: sum_en.to_string(),
            summary_id: sum_id.to_string(),
            next_step_en: next_en.to_string(),
            next_step_id: next_id.to_string(),
            raw_output: raw_out.chars().take(4000).collect(),
        };

        append_chkdsk_history(settings, &result);
        record_action(
            settings,
            "chkdsk",
            &cmd_str,
            if scheduled { "scheduled" } else if code <= 1 { "ok" } else { "error" },
            sum_en,
        );
        Ok(result)
    }
}

pub fn load_chkdsk_history(settings: &AppSettings) -> Vec<ChkdskRunResult> {
    let path = chkdsk_history_path(settings);
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<ChkdskRunResult>>(&s).ok())
        .unwrap_or_default()
}

fn append_chkdsk_history(settings: &AppSettings, item: &ChkdskRunResult) {
    let path = chkdsk_history_path(settings);
    let mut list = load_chkdsk_history(settings);
    list.insert(0, item.clone());
    list.truncate(50);
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(&path, json);
    }
}

fn read_chkdsk_wininit_logs() -> Vec<ChkdskEventEntry> {
    #[cfg(windows)]
    {
        let script = r#"
$since = (Get-Date).AddDays(-90)
$out = @()
foreach ($prov in @('Chkdsk','Microsoft-Windows-Wininit')) {
    try {
        $evs = Get-WinEvent -FilterHashtable @{ LogName='Application'; ProviderName=$prov; StartTime=$since } -MaxEvents 15 -ErrorAction SilentlyContinue
        foreach ($e in $evs) {
            $msg = [string]$e.Message
            if ($prov -eq 'Microsoft-Windows-Wininit' -and $msg -notmatch 'chkdsk|Checking file system|volume') { continue }
            if ($msg.Length -gt 320) { $msg = $msg.Substring(0, 320) + '...' }
            $out += @{
                source = if ($prov -eq 'Chkdsk') { 'Chkdsk' } else { 'Wininit' }
                ts = $e.TimeCreated.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
                id = [int]$e.Id
                summary = $msg
            }
        }
    } catch {}
}
$out | Sort-Object ts -Descending | Select-Object -First 20 | ConvertTo-Json -Compress -Depth 3
"#;
        let Ok(raw) = run_powershell(script) else {
            return Vec::new();
        };
        let Ok(val) = serde_json::from_str::<serde_json::Value>(raw.trim()) else {
            return Vec::new();
        };
        let arr: Vec<&serde_json::Value> = match val {
            serde_json::Value::Array(ref a) => a.iter().collect(),
            ref obj @ serde_json::Value::Object(_) => vec![obj],
            _ => Vec::new(),
        };
        arr.into_iter()
            .map(|v| ChkdskEventEntry {
                source: v.get("source").and_then(|x| x.as_str()).unwrap_or("Chkdsk").to_string(),
                timestamp_utc: v.get("ts").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                event_id: v.get("id").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                summary: v.get("summary").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_interpret_chkdsk_codes() {
        let (s0, _, _, _) = interpret_chkdsk_code(0, false);
        assert!(s0.contains("clean"));
        let (s1, _, _, _) = interpret_chkdsk_code(1, false);
        assert!(s1.contains("fixed"));
        let (ss, _, _, _) = interpret_chkdsk_code(0, true);
        assert!(ss.contains("scheduled"));
    }
}
