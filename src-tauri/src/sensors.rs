// src-tauri/src/sensors.rs
use crate::hardware::probe_hardware;
use crate::models::{AppSettings, SensorPeakPoint, SensorReading, SensorReport};
use crate::settings::sensor_history_path;
use crate::win_utils::run_powershell;
use chrono::{Local, Utc};
use std::collections::HashMap;
use std::fs;
use std::sync::Mutex;

static SESSION_PEAKS: std::sync::OnceLock<Mutex<HashMap<String, f64>>> = std::sync::OnceLock::new();

fn peaks_map() -> &'static Mutex<HashMap<String, f64>> {
    SESSION_PEAKS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn update_peak(id: &str, value: f64) -> f64 {
    let mut map = peaks_map().lock().unwrap();
    let entry = map.entry(id.to_string()).or_insert(value);
    if value > *entry {
        *entry = value;
    }
    *entry
}

fn temp_status(temp_c: f64, warn_c: f64) -> &'static str {
    if temp_c >= warn_c + 12.0 {
        "hot"
    } else if temp_c >= warn_c {
        "warm"
    } else {
        "normal"
    }
}

pub fn read_sensors(settings: &AppSettings) -> SensorReport {
    let mut readings = Vec::new();
    let hw = probe_hardware();

    // 1. Disk temperatures from SMART (always available when SMART reads succeed)
    for d in &hw.disks {
        if let Some(t) = d.temperature_c {
            let val = t as f64;
            let warn = if d.media_type.contains("NVMe") { 65.0 } else { 52.0 };
            let id = format!("disk_{}", d.device_id);
            let peak = update_peak(&id, val);
            readings.push(SensorReading {
                id,
                label: format!("Disk: {}", d.model),
                category: "disk".into(),
                value: val,
                unit: "°C".into(),
                threshold_warn: Some(warn),
                status: temp_status(val, warn).into(),
                source: "SMART".into(),
                peak_session: peak,
            });
        }
    }

    // 2. Windows ACPI thermal zones + optional running LibreHardwareMonitor WMI bridge
    let mut lhm_detected = false;
    #[cfg(windows)]
    {
        // ACPI Thermal Zones (often unavailable on some laptops; hidden cleanly if invalid)
        let tz_script = r#"
Get-CimInstance -Namespace root/WMI -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction SilentlyContinue | ForEach-Object {
    $c = [math]::Round(($_.CurrentTemperature / 10.0) - 273.15, 1)
    if ($c -gt 5 -and $c -lt 125) {
        @{ name = [string]$_.InstanceName; c = $c }
    }
} | ConvertTo-Json -Compress
"#;
        if let Ok(out) = run_powershell(tz_script) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(out.trim()) {
                let arr: Vec<&serde_json::Value> = match val {
                    serde_json::Value::Array(ref a) => a.iter().collect(),
                    ref obj @ serde_json::Value::Object(_) => vec![obj],
                    _ => Vec::new(),
                };
                for (i, item) in arr.into_iter().enumerate() {
                    if let Some(c) = item.get("c").and_then(|v| v.as_f64()) {
                        let id = format!("tz_{i}");
                        let peak = update_peak(&id, c);
                        readings.push(SensorReading {
                            id,
                            label: format!("Thermal Zone #{}", i + 1),
                            category: "thermal_zone".into(),
                            value: c,
                            unit: "°C".into(),
                            threshold_warn: Some(85.0),
                            status: temp_status(c, 85.0).into(),
                            source: "WMI".into(),
                            peak_session: peak,
                        });
                    }
                }
            }
        }

        // Optional LibreHardwareMonitor WMI namespace (only if user started it explicitly!)
        let lhm_script = r#"
Get-CimInstance -Namespace root/LibreHardwareMonitor -ClassName Sensor -ErrorAction SilentlyContinue |
    Where-Object { $_.SensorType -in @('Temperature','Fan') -and $_.Value -gt 0 } |
    Select-Object -First 24 Name,SensorType,Value,Parent |
    ConvertTo-Json -Compress
"#;
        if let Ok(out) = run_powershell(lhm_script) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(out.trim()) {
                let arr: Vec<&serde_json::Value> = match val {
                    serde_json::Value::Array(ref a) => a.iter().collect(),
                    ref obj @ serde_json::Value::Object(_) => vec![obj],
                    _ => Vec::new(),
                };
                if !arr.is_empty() {
                    lhm_detected = true;
                    for item in arr {
                        let name = item.get("Name").and_then(|v| v.as_str()).unwrap_or("Sensor");
                        let stype = item.get("SensorType").and_then(|v| v.as_str()).unwrap_or("Temperature");
                        let v = item.get("Value").and_then(|x| x.as_f64()).unwrap_or(0.0);
                        let is_fan = stype.eq_ignore_ascii_case("Fan");
                        let cat = if is_fan {
                            "fan"
                        } else if name.to_lowercase().contains("gpu") {
                            "gpu"
                        } else {
                            "cpu"
                        };
                        let id = format!("lhm_{}_{}", cat, name.replace(' ', "_"));
                        let peak = update_peak(&id, v);
                        let warn = if is_fan { None } else { Some(85.0) };
                        let status = if is_fan { "normal" } else { temp_status(v, 85.0) };
                        readings.push(SensorReading {
                            id,
                            label: name.to_string(),
                            category: cat.into(),
                            value: (v * 10.0).round() / 10.0,
                            unit: if is_fan { "RPM" } else { "°C" }.into(),
                            threshold_warn: warn,
                            status: status.into(),
                            source: "LibreHardwareMonitor".into(),
                            peak_session: (peak * 10.0).round() / 10.0,
                        });
                    }
                }
            }
        }
    }

    let history_peaks = append_peak_history(settings, &readings);

    SensorReport {
        scanned_utc: Utc::now().timestamp(),
        readings,
        lhm_detected,
        lhm_note_en: if lhm_detected {
            "Connected to running LibreHardwareMonitor WMI bridge (no kernel driver bundled in DiskSentry).".into()
        } else {
            "CPU/GPU core temps & fan RPM require kernel access. DiskSentry keeps its main .exe driver-free; run LibreHardwareMonitor optionally when you want those extra sensors.".into()
        },
        lhm_note_id: if lhm_detected {
            "Terhubung ke LibreHardwareMonitor yang sedang berjalan (DiskSentry tidak membundel driver kernel).".into()
        } else {
            "Suhu inti CPU/GPU dan RPM kipas butuh akses kernel. DiskSentry menjaga .exe utama tetap bebas driver kernel; jalankan LibreHardwareMonitor secara opsional jika ingin sensor tambahan.".into()
        },
        history_peaks,
    }
}

fn append_peak_history(settings: &AppSettings, readings: &[SensorReading]) -> Vec<SensorPeakPoint> {
    let path = sensor_history_path(settings);
    let mut hist: Vec<SensorPeakPoint> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let now_local = Local::now().format("%Y-%m-%d %H:%M").to_string();
    for r in readings {
        if r.unit == "°C" {
            hist.insert(
                0,
                SensorPeakPoint {
                    timestamp_local: now_local.clone(),
                    sensor_id: r.id.clone(),
                    label: r.label.clone(),
                    peak_c: r.peak_session,
                },
            );
        }
    }
    hist.truncate(80);
    if let Ok(json) = serde_json::to_string_pretty(&hist) {
        let _ = fs::write(&path, json);
    }
    hist
}
