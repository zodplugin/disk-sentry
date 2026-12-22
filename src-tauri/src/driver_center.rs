// src-tauri/src/driver_center.rs
use crate::action_log::record_action;
use crate::cache_rules::load_rules;
use crate::models::{
    AppSettings, DeviceDriverItem, DriverCenterReport, DriverProgressStore, RulesFile,
};
use crate::settings::driver_progress_path;
use crate::win_utils::{hidden_command, is_admin, run_powershell};
use chrono::Utc;
use std::collections::HashMap;
use std::fs;
use std::time::Instant;

pub fn load_driver_progress(settings: &AppSettings) -> DriverProgressStore {
    let path = driver_progress_path(settings);
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<DriverProgressStore>(&s).ok())
        .unwrap_or_default()
}

pub fn save_driver_progress(settings: &AppSettings, prog: &DriverProgressStore) -> Result<(), String> {
    let path = driver_progress_path(settings);
    let json = serde_json::to_string_pretty(prog).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

pub fn toggle_driver_completed(
    settings: &AppSettings,
    instance_id: &str,
    completed: bool,
) -> Result<DriverProgressStore, String> {
    let mut prog = load_driver_progress(settings);
    prog.completed_instance_ids.retain(|id| id != instance_id);
    if completed {
        prog.completed_instance_ids.push(instance_id.to_string());
    }
    save_driver_progress(settings, &prog)?;
    Ok(prog)
}

pub fn is_url_allowlisted(url: &str, allowlist: &[String]) -> bool {
    let lower = url.to_lowercase();
    let Some(rest) = lower.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("").split('?').next().unwrap_or("");
    allowlist.iter().any(|allowed| {
        let a = allowed.to_lowercase();
        host == a || host.ends_with(&format!(".{a}"))
    })
}

pub fn cm_prob_info(code: u32) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
    match code {
        0 => (
            "ok",
            "Working properly",
            "Berfungsi normal",
            "No action required.",
            "Tidak perlu tindakan.",
        ),
        28 => (
            "missing",
            "CM_PROB_FAILED_INSTALL (code 28): Driver not installed",
            "CM_PROB_FAILED_INSTALL (kode 28): Driver belum terpasang",
            "Install the official driver package from OEM, component vendor, or Microsoft Update Catalog.",
            "Pasang paket driver resmi dari OEM, vendor komponen, atau Microsoft Update Catalog.",
        ),
        10 => (
            "error",
            "CM_PROB_FAILED_START (code 10): Device failed to start",
            "CM_PROB_FAILED_START (kode 10): Perangkat gagal dimulai",
            "Download the latest official driver from OEM/vendor and reinstall cleanly.",
            "Unduh driver resmi terbaru dari OEM/vendor lalu pasang ulang.",
        ),
        22 => (
            "disabled",
            "CM_PROB_DISABLED (code 22): Device is disabled",
            "CM_PROB_DISABLED (kode 22): Perangkat dinonaktifkan",
            "Try enabling this device with PnPUtil before installing another driver (confirm it wasn't disabled intentionally).",
            "Coba aktifkan kembali lewat PnPUtil sebelum menginstal driver baru (pastikan tidak dimatikan sengaja).",
        ),
        18 => (
            "error",
            "CM_PROB_REINSTALL (code 18): Driver requires reinstall",
            "CM_PROB_REINSTALL (kode 18): Driver perlu dipasang ulang",
            "Reinstall the official matching driver package.",
            "Pasang ulang paket driver resmi yang sesuai.",
        ),
        31 => (
            "error",
            "CM_PROB_FAILED_ADD (code 31): Driver failed to load",
            "CM_PROB_FAILED_ADD (kode 31): Driver gagal dimuat",
            "Install the OEM-recommended driver package for this model.",
            "Pasang paket driver rekomendasi OEM untuk model ini.",
        ),
        43 => (
            "error",
            "CM_PROB_FAILED_POST_START (code 43): Device stopped reporting errors",
            "CM_PROB_FAILED_POST_START (kode 43): Perangkat gagal setelah mulai",
            "Check Event Log and install the latest official driver package.",
            "Periksa Event Log dan pasang driver resmi terbaru.",
        ),
        45 => (
            "phantom",
            "CM_PROB_PHANTOM (code 45): Disconnected device (historical entry)",
            "CM_PROB_PHANTOM (kode 45): Perangkat sedang tidak terhubung",
            "Informational only — DiskSentry never removes phantom entries automatically.",
            "Informasi saja — DiskSentry tidak pernah menghapus entri phantom otomatis.",
        ),
        52 => (
            "unsigned",
            "CM_PROB_UNSIGNED_DRIVER (code 52): Unsigned driver blocked",
            "CM_PROB_UNSIGNED_DRIVER (kode 52): Driver tidak bertanda tangan",
            "Security warning: replace with a WHQL-signed driver from an official source.",
            "Peringatan keamanan: ganti dengan driver bertanda tangan resmi (WHQL) dari sumber resmi.",
        ),
        _ => (
            "error",
            "Device reported a configuration problem",
            "Perangkat melaporkan masalah konfigurasi",
            "Inspect the official OEM/vendor driver page for this hardware ID.",
            "Periksa halaman driver resmi OEM/vendor untuk hardware ID ini.",
        ),
    }
}

pub fn categorize_device(class_name: &str, name: &str, hwid: &str) -> (&'static str, u8) {
    let cls = class_name.to_lowercase();
    let n = name.to_lowercase();
    let h = hwid.to_lowercase();

    if cls == "display" || n.contains("nvidia") || n.contains("radeon") || n.contains("iris") || n.contains("uhd graphics") {
        return ("gpu", 2);
    }
    if n.contains("wi-fi") || n.contains("wireless") || n.contains("802.11") || n.contains("wlan") {
        return ("wifi", 3);
    }
    if cls == "bluetooth" || n.contains("bluetooth") {
        return ("bluetooth", 5);
    }
    if cls == "net" && (n.contains("ethernet") || n.contains("lan") || n.contains("gigabit") || n.contains("gbe")) {
        return ("ethernet", 4);
    }
    if cls == "media" || cls == "sound" || n.contains("realtek") && n.contains("audio") || h.starts_with("hdaudio") {
        return ("audio", 6);
    }
    if cls == "camera" || cls == "image" || n.contains("webcam") || n.contains("camera") {
        return ("camera", 7);
    }
    if cls == "biometric" || cls == "sensor" || n.contains("fingerprint") {
        return ("biometric", 8);
    }
    if n.contains("card reader") || n.contains("sd host") || cls == "sdhost" {
        return ("card_reader", 9);
    }
    if cls == "system" && (n.contains("chipset") || n.contains("smbus") || n.contains("mei") || n.contains("management engine") || h.contains("ven_8086") || h.contains("ven_1022")) {
        return ("chipset", 1);
    }
    ("other", 10)
}

fn resolve_oem_url(vendor: &str, model: &str, rules: &RulesFile) -> Option<(String, String)> {
    let v_low = vendor.to_lowercase();
    for tpl in &rules.oem_support_templates {
        if v_low.contains(&tpl.vendor_match.to_lowercase()) {
            let encoded_model = model.replace(' ', "%20");
            let url = tpl.url.replace("{model}", &encoded_model);
            if is_url_allowlisted(&url, &rules.driver_allowlist) {
                return Some((tpl.name.clone(), url));
            }
        }
    }
    None
}

fn resolve_source_for_hwid(
    hwid: &str,
    category: &str,
    oem: &Option<(String, String)>,
    rules: &RulesFile,
) -> (String, String, Option<String>, Option<String>) {
    let catalog_q = if !hwid.is_empty() {
        let short = hwid.split('&').take(2).collect::<Vec<_>>().join("&");
        Some(format!(
            "https://catalog.update.microsoft.com/Search.aspx?q={}",
            short.replace('\\', "%5C").replace('&', "%26").replace(' ', "%20")
        ))
    } else {
        None
    };

    let h_up = hwid.to_uppercase();
    let vendor_match = rules
        .hwid_vendor_map
        .iter()
        .find(|r| h_up.starts_with(&r.pattern.to_uppercase()) || h_up.contains(&r.pattern.to_uppercase()));

    // Chipset / GPU prioritize component vendor; Audio / Camera / Bluetooth / ACPI prioritize OEM
    let prefer_vendor = matches!(category, "chipset" | "gpu");

    if prefer_vendor {
        if let Some(vm) = vendor_match {
            if is_url_allowlisted(&vm.url, &rules.driver_allowlist) {
                return (vm.vendor.clone(), "vendor".into(), Some(vm.url.clone()), catalog_q);
            }
        }
        if let Some((oem_name, oem_url)) = oem {
            return (oem_name.clone(), "oem".into(), Some(oem_url.clone()), catalog_q);
        }
    } else {
        if let Some((oem_name, oem_url)) = oem {
            return (oem_name.clone(), "oem".into(), Some(oem_url.clone()), catalog_q);
        }
        if let Some(vm) = vendor_match {
            if is_url_allowlisted(&vm.url, &rules.driver_allowlist) {
                return (vm.vendor.clone(), "vendor".into(), Some(vm.url.clone()), catalog_q);
            }
        }
    }

    (
        "Microsoft Update Catalog".into(),
        "catalog".into(),
        catalog_q.clone(),
        catalog_q,
    )
}

pub fn scan_driver_center(settings: &AppSettings) -> DriverCenterReport {
    let start = Instant::now();
    let admin = is_admin();
    let (rules, _) = load_rules();
    let progress = load_driver_progress(settings);

    #[cfg(not(windows))]
    {
        return DriverCenterReport {
            scanned_utc: Utc::now().timestamp(),
            duration_ms: start.elapsed().as_millis() as u64,
            oem_manufacturer: std::env::consts::OS.into(),
            system_model: "Linux Desktop".into(),
            oem_support_url: None,
            total_devices: 0,
            issue_count: 0,
            unsigned_count: 0,
            allowlist: rules.driver_allowlist,
            devices: Vec::new(),
            restore_point_created_utc: progress.last_restore_point_utc,
            backup_folder: progress.last_backup_folder,
            is_admin: admin,
            note: Some("Windows Driver Center (PnPUtil / CM_PROB) is available on Windows 10/11.".into()),
        };
    }

    #[cfg(windows)]
    {
        let script = r#"
$prod = Get-CimInstance Win32_ComputerSystemProduct -ErrorAction SilentlyContinue | Select-Object -First 1 Vendor,Name
$signed = @{}
try {
    Get-CimInstance Win32_PnPSignedDriver -ErrorAction SilentlyContinue | ForEach-Object {
        if ($_.DeviceID) {
            $signed[$_.DeviceID.ToUpper()] = @{
                ver = [string]$_.DriverVersion
                date = if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') } else { '' }
                signed = [bool]$_.IsSigned
                mfg = [string]$_.Manufacturer
            }
        }
    }
} catch {}

$devs = Get-PnpDevice -ErrorAction SilentlyContinue | Where-Object {
    $_.Class -in @('Display','Net','Bluetooth','MEDIA','Camera','Image','Biometric','Sensor','System','Unknown','SDHost') -or
    $_.Problem -ne 0
} | Select-Object -First 250

$out = @()
foreach ($d in $devs) {
    $key = ([string]$d.InstanceId).ToUpper()
    $si = $signed[$key]
    $out += @{
        id = [string]$d.InstanceId
        name = [string]$d.FriendlyName
        cls = [string]$d.Class
        mfg = if ($si -and $si.mfg) { $si.mfg } else { [string]$d.Manufacturer }
        prob = [int]$d.Problem
        hwids = @($d.HardwareID | Where-Object { $_ } | Select-Object -First 4)
        ver = if ($si) { $si.ver } else { '' }
        date = if ($si) { $si.date } else { '' }
        signed = if ($si) { [bool]$si.signed } else { $null }
    }
}
@{
    vendor = [string]$prod.Vendor
    model = [string]$prod.Name
    devices = $out
} | ConvertTo-Json -Compress -Depth 4
"#;

        let raw = run_powershell(script).unwrap_or_default();
        let val: serde_json::Value = serde_json::from_str(raw.trim()).unwrap_or(serde_json::Value::Null);
        let oem_mfg = val.get("vendor").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let model = val.get("model").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let oem_resolved = resolve_oem_url(&oem_mfg, &model, &rules);

        let arr = val
            .get("devices")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut items: Vec<DeviceDriverItem> = Vec::with_capacity(arr.len());
        let mut seen_cats: HashMap<String, usize> = HashMap::new();
        let mut issue_count = 0usize;
        let mut unsigned_count = 0usize;

        for dv in arr {
            let instance_id = dv.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let friendly_name = dv.get("name").and_then(|v| v.as_str()).unwrap_or("Unknown Device").to_string();
            let class_name = dv.get("cls").and_then(|v| v.as_str()).unwrap_or("Unknown").to_string();
            let manufacturer = dv.get("mfg").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let prob_code = dv.get("prob").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let hwids: Vec<String> = dv
                .get("hwids")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let primary_hwid = hwids.first().cloned().unwrap_or_default();
            let driver_version = dv
                .get("ver")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let driver_date = dv
                .get("date")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            let is_signed = dv.get("signed").and_then(|v| v.as_bool());

            let (cat, order) = categorize_device(&class_name, &friendly_name, &primary_hwid);
            // Keep all problem devices + top representative devices per key category so list stays actionable
            let is_problem = prob_code != 0 || is_signed == Some(false);
            if !is_problem {
                if cat == "other" {
                    continue;
                }
                let cnt = seen_cats.entry(cat.to_string()).or_insert(0);
                if *cnt >= 4 {
                    continue;
                }
                *cnt += 1;
            }

            let (status_raw, p_en, p_id, a_en, a_id) = cm_prob_info(prob_code);
            let status = if is_signed == Some(false) && prob_code == 0 {
                unsigned_count += 1;
                "unsigned".to_string()
            } else {
                if prob_code == 52 {
                    unsigned_count += 1;
                }
                status_raw.to_string()
            };
            if prob_code != 0 && prob_code != 45 {
                issue_count += 1;
            }

            let (src_lbl, src_type, src_url, catalog_url) =
                resolve_source_for_hwid(&primary_hwid, cat, &oem_resolved, &rules);
            let is_completed = progress.completed_instance_ids.contains(&instance_id);

            items.push(DeviceDriverItem {
                instance_id,
                friendly_name,
                class_name,
                category: cat.to_string(),
                install_order: order,
                manufacturer,
                hardware_ids: hwids,
                primary_hwid,
                driver_version,
                driver_date,
                is_signed,
                problem_code: prob_code,
                problem_label_en: p_en.to_string(),
                problem_label_id: p_id.to_string(),
                status,
                suggested_source_label: src_lbl,
                suggested_source_type: src_type,
                suggested_url: src_url,
                catalog_url,
                action_hint_en: a_en.to_string(),
                action_hint_id: a_id.to_string(),
                is_completed,
            });
        }

        // Order: issues first, then recommended install order (Chipset -> GPU -> Wi-Fi -> ...)
        items.sort_by(|a, b| {
            let a_bad = a.problem_code != 0 && a.problem_code != 45;
            let b_bad = b.problem_code != 0 && b.problem_code != 45;
            b_bad
                .cmp(&a_bad)
                .then_with(|| a.install_order.cmp(&b.install_order))
                .then_with(|| a.friendly_name.cmp(&b.friendly_name))
        });

        let total_devices = items.len();
        DriverCenterReport {
            scanned_utc: Utc::now().timestamp(),
            duration_ms: start.elapsed().as_millis() as u64,
            oem_manufacturer: oem_mfg,
            system_model: model,
            oem_support_url: oem_resolved.map(|(_, u)| u),
            total_devices,
            issue_count,
            unsigned_count,
            allowlist: rules.driver_allowlist,
            devices: items,
            restore_point_created_utc: progress.last_restore_point_utc,
            backup_folder: progress.last_backup_folder,
            is_admin: admin,
            note: None,
        }
    }
}

pub fn enable_device_pnputil(settings: &AppSettings, instance_id: &str) -> Result<String, String> {
    #[cfg(not(windows))]
    {
        let _ = (settings, instance_id);
        return Err("PnPUtil is only available on Windows.".into());
    }
    #[cfg(windows)]
    {
        if !is_admin() {
            return Err("Enabling a device requires Administrator mode.".into());
        }
        let out = hidden_command("pnputil.exe")
            .args(["/enable-device", instance_id])
            .output()
            .map_err(|e| format!("Failed to run pnputil: {e}"))?;
        let text = format!(
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
        .trim()
        .to_string();
        record_action(
            settings,
            "driver",
            &format!("pnputil /enable-device {instance_id}"),
            if out.status.success() { "ok" } else { "error" },
            &text,
        );
        if !out.status.success() {
            return Err(text);
        }
        Ok(text)
    }
}

pub fn backup_drivers_pnputil(settings: &AppSettings, dest_dir: &str) -> Result<String, String> {
    #[cfg(not(windows))]
    {
        let _ = (settings, dest_dir);
        return Err("pnputil /export-driver is only available on Windows.".into());
    }
    #[cfg(windows)]
    {
        if !is_admin() {
            return Err("Driver backup requires Administrator mode.".into());
        }
        fs::create_dir_all(dest_dir).map_err(|e| format!("Failed to create folder: {e}"))?;
        let out = hidden_command("pnputil.exe")
            .args(["/export-driver", "*", dest_dir])
            .output()
            .map_err(|e| format!("Failed to launch pnputil: {e}"))?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        record_action(
            settings,
            "driver",
            &format!("pnputil /export-driver * {dest_dir}"),
            if out.status.success() { "ok" } else { "error" },
            &text,
        );
        if !out.status.success() {
            return Err(format!("Driver export failed: {text}"));
        }
        let mut prog = load_driver_progress(settings);
        prog.last_backup_folder = Some(dest_dir.to_string());
        let _ = save_driver_progress(settings, &prog);
        Ok(text)
    }
}

pub fn create_system_restore_point(settings: &AppSettings) -> Result<String, String> {
    #[cfg(not(windows))]
    {
        let _ = settings;
        return Err("System Restore is only available on Windows.".into());
    }
    #[cfg(windows)]
    {
        if !is_admin() {
            return Err("Creating a restore point requires Administrator mode.".into());
        }
        let script = r#"Checkpoint-Computer -Description 'DiskSentry Driver Safety Backup' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop"#;
        match run_powershell(script) {
            Ok(_) => {
                let mut prog = load_driver_progress(settings);
                prog.last_restore_point_utc = Some(Utc::now().timestamp());
                let _ = save_driver_progress(settings, &prog);
                record_action(
                    settings,
                    "driver",
                    "Checkpoint-Computer (DiskSentry)",
                    "ok",
                    "System restore point created",
                );
                Ok("System restore point created successfully.".into())
            }
            Err(e) => {
                record_action(settings, "driver", "Checkpoint-Computer", "error", &e);
                Err(format!(
                    "Could not create restore point (System Protection may be disabled or created within the last 24h): {e}"
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowlist_and_categorization() {
        let allow = vec!["intel.com".to_string(), "catalog.update.microsoft.com".to_string()];
        assert!(is_url_allowlisted("https://www.intel.com/support", &allow));
        assert!(is_url_allowlisted("https://catalog.update.microsoft.com/Search.aspx?q=test", &allow));
        assert!(!is_url_allowlisted("https://fake-drivers-free.example.com/setup.exe", &allow));
        assert!(!is_url_allowlisted("http://intel.com/insecure", &allow));
        assert_eq!(categorize_device("Display", "NVIDIA GeForce RTX", "PCI\\VEN_10DE").0, "gpu");
        assert_eq!(categorize_device("MEDIA", "Realtek High Definition Audio", "HDAUDIO\\FUNC_01").0, "audio");
    }
}
