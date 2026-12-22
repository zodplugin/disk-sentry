// src-tauri/src/updates.rs
use crate::models::{PendingUpdateItem, UpdateHistoryItem, UpdateImpactReport};
use crate::win_utils::{is_admin, run_powershell};
use chrono::Utc;
use std::path::Path;
use walkdir::WalkDir;

const RELEASE_HEALTH_URL: &str = "https://learn.microsoft.com/en-us/windows/release-health/";
const OFFICIAL_DISM_CMD: &str = "DISM /Online /Cleanup-Image /StartComponentCleanup";

pub fn probe_updates(run_dism_analysis: bool) -> UpdateImpactReport {
    #[cfg(windows)]
    {
        probe_windows_updates(run_dism_analysis)
    }
    #[cfg(not(windows))]
    {
        let _ = run_dism_analysis;
        UpdateImpactReport {
            scanned_utc: Utc::now().timestamp(),
            windows_version: std::env::consts::OS.to_string(),
            release_health_url: RELEASE_HEALTH_URL.to_string(),
            pending_reboot: false,
            pending_updates: Vec::new(),
            history_90d: Vec::new(),
            software_distribution_bytes: 0,
            winsxs_actual_bytes: None,
            winsxs_reclaimable_bytes: None,
            winsxs_cleanup_recommended: false,
            winsxs_note: Some("Laporan Windows Update hanya tersedia di Windows 10/11.".to_string()),
            official_cleanup_command: OFFICIAL_DISM_CMD.to_string(),
            disclaimer_id: "Efek aktual pembaruan dapat berbeda di setiap perangkat.".to_string(),
            disclaimer_en: "Actual update impact may vary per device.".to_string(),
        }
    }
}

#[cfg(windows)]
fn probe_windows_updates(run_dism_analysis: bool) -> UpdateImpactReport {
    let windows_version = sysinfo::System::long_os_version().unwrap_or_else(|| "Windows".to_string());
    let pending_reboot = check_pending_reboot();
    let sd_bytes = measure_dir_bytes(Path::new("C:\\Windows\\SoftwareDistribution\\Download"));
    let history_90d = query_update_history_90d();
    let pending_updates = query_pending_updates();

    let (winsxs_actual, winsxs_reclaim, winsxs_rec, winsxs_note) = if run_dism_analysis {
        if is_admin() {
            analyze_winsxs_dism()
        } else {
            (
                None,
                None,
                false,
                Some("Analisis DISM /AnalyzeComponentStore membutuhkan hak Administrator.".to_string()),
            )
        }
    } else {
        (
            None,
            None,
            false,
            Some("Tekan 'Analisis WinSxS (DISM)' untuk menghitung perkiraan ruang yang dapat direklamasi secara resmi.".to_string()),
        )
    };

    UpdateImpactReport {
        scanned_utc: Utc::now().timestamp(),
        windows_version,
        release_health_url: RELEASE_HEALTH_URL.to_string(),
        pending_reboot,
        pending_updates,
        history_90d,
        software_distribution_bytes: sd_bytes,
        winsxs_actual_bytes: winsxs_actual,
        winsxs_reclaimable_bytes: winsxs_reclaim,
        winsxs_cleanup_recommended: winsxs_rec,
        winsxs_note,
        official_cleanup_command: OFFICIAL_DISM_CMD.to_string(),
        disclaimer_id: "Catatan: Efek aktual setiap Windows Update dapat berbeda pada tiap konfigurasi perangkat. DiskSentry tidak pernah mengarang efek KB — rujuk tautan resmi Microsoft untuk detail penuh.".to_string(),
        disclaimer_en: "Note: Actual impact of each Windows Update may vary across device configurations. DiskSentry never fabricates KB effects — consult the official Microsoft link for full details.".to_string(),
    }
}

#[cfg(windows)]
fn measure_dir_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total = 0u64;
    for entry in WalkDir::new(path).follow_links(false).into_iter().flatten() {
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

#[cfg(windows)]
fn check_pending_reboot() -> bool {
    let script = r#"
$cbs = Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending'
$wu  = Test-Path 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired'
if ($cbs -or $wu) { 'true' } else { 'false' }
"#;
    run_powershell(script)
        .map(|s| s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false)
}

#[cfg(windows)]
fn query_update_history_90d() -> Vec<UpdateHistoryItem> {
    let script = r#"
$since = (Get-Date).AddDays(-90)
$session = New-Object -ComObject Microsoft.Update.Session
$searcher = $session.CreateUpdateSearcher()
$count = $searcher.GetTotalHistoryCount()
if ($count -gt 200) { $count = 200 }
$hist = $searcher.QueryHistory(0, $count)
$out = @()
foreach ($h in $hist) {
    if ($h.Date -ge $since) {
        $url = ''
        if ($h.SupportUrl) { $url = [string]$h.SupportUrl }
        $out += @{
            title = [string]$h.Title
            date = $h.Date.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
            result = [int]$h.ResultCode
            url = $url
        }
    }
}
$out | ConvertTo-Json -Compress -Depth 3
"#;

    let Ok(raw) = run_powershell(script) else {
        return Vec::new();
    };
    let trimmed = raw.trim();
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

    let mut items = Vec::new();
    for item in arr {
        let title = item.get("title").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if title.is_empty() {
            continue;
        }
        let date_utc = item.get("date").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let rc = item.get("result").and_then(|v| v.as_i64()).unwrap_or(0);
        let result = match rc {
            2 => "succeeded",
            3 | 4 => "failed",
            1 => "in_progress",
            _ => "other",
        };
        let kb = extract_kb(&title);
        let raw_url = item.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let support_url = if !raw_url.is_empty() {
            Some(raw_url)
        } else {
            kb.as_ref().map(|k| format!("https://support.microsoft.com/help/{}", k.trim_start_matches("KB")))
        };

        let (utype, sum_id, sum_en) = classify_update(&title);
        items.push(UpdateHistoryItem {
            kb,
            title,
            update_type: utype.to_string(),
            date_utc,
            result: result.to_string(),
            support_url,
            summary_id: sum_id.to_string(),
            summary_en: sum_en.to_string(),
        });
    }
    items
}

#[cfg(windows)]
fn query_pending_updates() -> Vec<PendingUpdateItem> {
    // Non-blocking quick check against cached offline catalog only (no forced internet call)
    let script = r#"
try {
    $session = New-Object -ComObject Microsoft.Update.Session
    $searcher = $session.CreateUpdateSearcher()
    $searcher.Online = $false
    $res = $searcher.Search("IsInstalled=0 and Type='Software'")
    $out = @()
    foreach ($u in $res.Updates) {
        $out += @{
            title = [string]$u.Title
            downloaded = [bool]$u.IsDownloaded
        }
    }
    $out | ConvertTo-Json -Compress -Depth 3
} catch { '[]' }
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
        .filter_map(|v| {
            let title = v.get("title")?.as_str()?.to_string();
            Some(PendingUpdateItem {
                kb: extract_kb(&title),
                title,
                is_downloaded: v.get("downloaded").and_then(|x| x.as_bool()).unwrap_or(false),
            })
        })
        .collect()
}

pub fn extract_kb(title: &str) -> Option<String> {
    let bytes = title.as_bytes();
    let mut i = 0;
    while i + 4 < bytes.len() {
        if (bytes[i] == b'K' || bytes[i] == b'k') && (bytes[i + 1] == b'B' || bytes[i + 1] == b'b') {
            let start = i + 2;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end - start >= 6 {
                return Some(format!("KB{}", &title[start..end]));
            }
        }
        i += 1;
    }
    None
}

fn classify_update(title: &str) -> (&'static str, &'static str, &'static str) {
    let t = title.to_lowercase();
    if t.contains("defender") || t.contains("security intelligence") || t.contains("definition") {
        (
            "definition",
            "Pembaruan definisi keamanan Windows Defender harian.",
            "Daily Windows Defender security intelligence definition update.",
        )
    } else if t.contains("feature update") || t.contains("windows 11, version") || t.contains("windows 10, version") {
        (
            "feature",
            "Pembaruan fitur besar yang mengubah versi Windows dan menambah cadangan sementara (Windows.old).",
            "Major feature update that upgrades the Windows version and creates temporary rollback files.",
        )
    } else if t.contains("driver") || t.contains("intel") || t.contains("amd") || t.contains("nvidia") || t.contains("realtek") {
        (
            "driver",
            "Pembaruan driver perangkat keras untuk stabilitas dan kompatibilitas komponen.",
            "Hardware driver update for component stability and compatibility.",
        )
    } else if t.contains("cumulative") || t.contains("security update") || t.contains(".net") || t.contains("malicious software") {
        (
            "quality",
            "Pembaruan kualitas bulanan berisi tambalan keamanan dan perbaikan bug.",
            "Monthly quality update containing security patches and bug fixes.",
        )
    } else {
        (
            "other",
            "Pembaruan sistem atau komponen Microsoft lainnya.",
            "General Microsoft system or component update.",
        )
    }
}

#[cfg(windows)]
fn analyze_winsxs_dism() -> (Option<u64>, Option<u64>, bool, Option<String>) {
    use crate::win_utils::hidden_command;
    let out = match hidden_command("DISM.exe")
        .args(["/Online", "/Cleanup-Image", "/AnalyzeComponentStore"])
        .output()
    {
        Ok(o) => o,
        Err(e) => return (None, None, false, Some(format!("Gagal menjalankan DISM: {e}"))),
    };
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mut actual_size: Option<u64> = None;
    let mut reclaimable_size: Option<u64> = None;
    let mut recommended = false;

    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("actual size of component store") {
            actual_size = parse_dism_size_bytes(line);
        } else if lower.contains("backups and disabled features") {
            reclaimable_size = parse_dism_size_bytes(line);
        } else if lower.contains("component store cleanup recommended") && lower.contains("yes") {
            recommended = true;
        }
    }
    let note = if recommended {
        Some("DISM merekomendasikan pembersihan component store menggunakan /StartComponentCleanup.".to_string())
    } else {
        Some("Analisis DISM selesai. Component store dalam kondisi rapi.".to_string())
    };
    (actual_size, reclaimable_size, recommended, note)
}

pub fn run_official_winsxs_cleanup() -> Result<String, String> {
    #[cfg(windows)]
    {
        use crate::win_utils::hidden_command;
        if !is_admin() {
            return Err("DISM /StartComponentCleanup membutuhkan hak Administrator.".to_string());
        }
        let out = hidden_command("DISM.exe")
            .args(["/Online", "/Cleanup-Image", "/StartComponentCleanup"])
            .output()
            .map_err(|e| format!("Gagal menjalankan DISM: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !out.status.success() {
            return Err(format!("DISM selesai dengan galat: {text}"));
        }
        Ok(text)
    }
    #[cfg(not(windows))]
    {
        Err("DISM hanya tersedia di Windows.".to_string())
    }
}

fn parse_dism_size_bytes(line: &str) -> Option<u64> {
    let (_, rhs) = line.split_once(':')?;
    let tokens: Vec<&str> = rhs.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let num: f64 = tokens[0].replace(',', ".").parse().ok()?;
    let unit = tokens[1].to_uppercase();
    let mult = match unit.as_str() {
        "GB" => 1024.0 * 1024.0 * 1024.0,
        "MB" => 1024.0 * 1024.0,
        "KB" => 1024.0,
        _ => 1.0,
    };
    Some((num * mult) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_kb_and_dism_parse() {
        assert_eq!(
            extract_kb("2026-12 Cumulative Update for Windows 11 (KB5049999)"),
            Some("KB5049999".to_string())
        );
        assert_eq!(
            parse_dism_size_bytes("Actual Size of Component Store : 8.50 GB"),
            Some((8.5 * 1024.0 * 1024.0 * 1024.0) as u64)
        );
    }
}
