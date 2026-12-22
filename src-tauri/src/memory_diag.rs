// src-tauri/src/memory_diag.rs
use crate::action_log::record_action;
use crate::battery::get_battery_report;
use crate::driver_center::scan_driver_center;
use crate::hardware::probe_hardware;
use crate::models::{AppSettings, FullInventoryReport, MemoryDiagResult, MemoryReport};
use crate::win_utils::run_powershell;
use chrono::{Local, Utc};
use sysinfo::System;

const MEMTEST86_URL: &str = "https://www.memtest86.com/";

pub fn get_memory_report() -> MemoryReport {
    let mut sys = System::new();
    sys.refresh_memory();

    let last_results = read_memory_diagnostic_logs();
    let hw = probe_hardware();
    let crash_triggers = hw.events.iter().any(|e| {
        let s = e.source.to_lowercase();
        (s.contains("kernel-power") && e.count >= 2)
            || s.contains("whea")
            || (s.contains("memorydiagnostics") && e.severity == "critical")
    });
    let failed_last = last_results.iter().any(|r| r.status == "failed");

    let (recommended, rec_en, rec_id) = if failed_last {
        (
            true,
            "Windows Memory Diagnostic reported errors. Test each RAM stick individually and plan replacement.",
            "Windows Memory Diagnostic menemukan kesalahan RAM. Uji tiap keping RAM satu per satu dan siapkan penggantian.",
        )
    } else if crash_triggers {
        (
            true,
            "Recent unexpected shutdowns or WHEA hardware events were detected. Running a RAM test is recommended.",
            "Terdeteksi mati mendadak berulang atau error WHEA. Disarankan menjalankan uji memori RAM.",
        )
    } else {
        (
            false,
            "No memory-related warning triggers found in the last 90 days.",
            "Tidak ditemukan pemicu peringatan terkait RAM dalam 90 hari terakhir.",
        )
    };

    MemoryReport {
        scanned_utc: Utc::now().timestamp(),
        total_ram_bytes: sys.total_memory(),
        available_ram_bytes: sys.available_memory(),
        recommended,
        recommendation_reason_en: rec_en.into(),
        recommendation_reason_id: rec_id.into(),
        last_results,
        memtest86_url: MEMTEST86_URL.into(),
    }
}

fn read_memory_diagnostic_logs() -> Vec<MemoryDiagResult> {
    #[cfg(windows)]
    {
        let script = r#"
$evs = Get-WinEvent -FilterHashtable @{ LogName='System'; ProviderName='Microsoft-Windows-MemoryDiagnostics-Results' } -MaxEvents 10 -ErrorAction SilentlyContinue
$out = @()
foreach ($e in $evs) {
    $msg = [string]$e.Message
    if ($msg.Length -gt 320) { $msg = $msg.Substring(0, 320) + '...' }
    $out += @{
        ts = $e.TimeCreated.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        id = [int]$e.Id
        msg = $msg
    }
}
$out | ConvertTo-Json -Compress -Depth 3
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
            .map(|v| {
                let id = v.get("id").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
                let msg = v.get("msg").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let lower = msg.to_lowercase();
                let failed = id == 1102 || id == 1202 || lower.contains("detected") || lower.contains("error");
                let passed = id == 1101 || id == 1201 || lower.contains("no errors");
                let (status, s_en, s_id) = if failed && !passed {
                    (
                        "failed",
                        "Memory errors detected — test each RAM module individually.",
                        "Kesalahan memori terdeteksi — uji tiap modul RAM satu per satu.",
                    )
                } else if passed {
                    (
                        "passed",
                        "Passed — no RAM errors found by Windows Memory Diagnostic.",
                        "Lolos — tidak ada error RAM ditemukan oleh Windows Memory Diagnostic.",
                    )
                } else {
                    (
                        "unknown",
                        "Diagnostic entry recorded — inspect message details.",
                        "Entri diagnostik tercatat — periksa detail pesan.",
                    )
                };
                MemoryDiagResult {
                    timestamp_utc: v.get("ts").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    event_id: id,
                    status: status.into(),
                    summary_en: s_en.into(),
                    summary_id: s_id.into(),
                    raw_message: msg,
                }
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn launch_memory_diagnostic(settings: &AppSettings) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("mdsched.exe")
            .spawn()
            .map_err(|e| format!("Failed to launch mdsched.exe: {e}"))?;
        record_action(
            settings,
            "memory",
            "mdsched.exe",
            "scheduled",
            "Launched Windows Memory Diagnostic scheduler",
        );
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = settings;
        Err("Windows Memory Diagnostic (mdsched.exe) is only available on Windows.".into())
    }
}

pub fn build_full_inventory(settings: &AppSettings) -> FullInventoryReport {
    let hw = probe_hardware();
    let bat = get_battery_report(settings);
    let drv = scan_driver_center(settings);
    FullInventoryReport {
        generated_local: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        system: hw.system,
        oem_manufacturer: drv.oem_manufacturer,
        system_model: drv.system_model,
        disks: hw.disks,
        battery: if bat.has_battery { Some(bat) } else { None },
        key_drivers: drv.devices.into_iter().take(40).collect(),
    }
}
