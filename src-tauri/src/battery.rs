// src-tauri/src/battery.rs
use crate::models::{AppSettings, BatteryHistoryPoint, BatteryReport};
use crate::settings::battery_history_path;
use chrono::{Local, Utc};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs;

pub fn get_battery_report(settings: &AppSettings) -> BatteryReport {
    #[cfg(windows)]
    {
        generate_windows_battery_report(settings)
    }
    #[cfg(target_os = "linux")]
    {
        generate_linux_battery_report(settings)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        no_battery_report("Platform tidak didukung untuk pembacaan baterai otomatis.")
    }
}

fn no_battery_report(note: &str) -> BatteryReport {
    BatteryReport {
        has_battery: false,
        manufacturer: String::new(),
        model_name: String::new(),
        chemistry: String::new(),
        design_capacity_mwh: 0,
        full_charge_capacity_mwh: 0,
        health_percent: 0.0,
        cycle_count: None,
        status_tier: "none".to_string(),
        status_label_id: "Tidak ada baterai".to_string(),
        status_label_en: "No battery detected".to_string(),
        advice_id: "PC desktop atau perangkat ini tidak melaporkan baterai internal. Fitur kesehatan baterai hanya berlaku pada laptop/tablet.".to_string(),
        advice_en: "This desktop PC or device does not report an internal battery. Battery health applies only to laptops/tablets.".to_string(),
        charge_percent: None,
        is_charging: None,
        history: Vec::new(),
        tracked_history: Vec::new(),
        drain_rate_mw: None,
        estimated_runtime_text: None,
        note: Some(note.to_string()),
        report_utc: Utc::now().timestamp(),
    }
}

fn classify_battery(health: f64, settings: &AppSettings) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
    if health >= settings.battery_healthy_min {
        (
            "healthy",
            "Sehat",
            "Healthy",
            "Degradasi normal pemakaian. Hindari mengosongkan baterai hingga 0% secara berulang dan jaga suhu laptop tetap sejuk.",
            "Normal wear. Avoid repeatedly draining to 0% and keep the laptop cool.",
        )
    } else if health >= settings.battery_aging_min {
        (
            "aging",
            "Mulai menua",
            "Aging",
            "Penurunan kapasitas mulai terasa. Pertimbangkan penggantian baterai dalam 6–12 bulan ke depan bila mobilitas tinggi.",
            "Capacity decline is noticeable. Consider replacing the battery within 6–12 months if you rely on mobility.",
        )
    } else {
        (
            "attention",
            "Perlu perhatian",
            "Needs attention",
            "Runtime jauh menurun dari kapasitas pabrik. Siapkan penggantian baterai dan hindari panas berlebih saat mengisi daya.",
            "Runtime is significantly reduced from factory capacity. Plan a replacement and avoid overheating while charging.",
        )
    }
}

fn load_and_append_tracked_history(
    settings: &AppSettings,
    full_mwh: u64,
    design_mwh: u64,
    health: f64,
) -> Vec<BatteryHistoryPoint> {
    let path = battery_history_path(settings);
    let mut history: Vec<BatteryHistoryPoint> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    let today = Local::now().format("%Y-%m-%d").to_string();
    let point = BatteryHistoryPoint {
        date: today.clone(),
        full_charge_mwh: full_mwh,
        design_mwh,
        health_percent: (health * 10.0).round() / 10.0,
    };

    if let Some(last) = history.last_mut() {
        if last.date == today {
            *last = point;
        } else {
            history.push(point);
        }
    } else {
        history.push(point);
    }

    // Keep last 120 data points
    if history.len() > 120 {
        let start = history.len() - 120;
        history = history[start..].to_vec();
    }

    if let Ok(json) = serde_json::to_string_pretty(&history) {
        let _ = fs::write(&path, json);
    }
    history
}

#[cfg(windows)]
fn generate_windows_battery_report(settings: &AppSettings) -> BatteryReport {
    use crate::win_utils::{hidden_command, run_powershell};

    let tmp_xml = std::env::temp_dir().join("disksentry_battery_report.xml");
    let tmp_str = tmp_xml.to_string_lossy().to_string();
    let _ = fs::remove_file(&tmp_xml);

    let output = hidden_command("powercfg.exe")
        .args(["/batteryreport", "/xml", "/output", &tmp_str])
        .output();

    let xml_content = match output {
        Ok(o) if o.status.success() && tmp_xml.exists() => {
            let s = fs::read_to_string(&tmp_xml).unwrap_or_default();
            let _ = fs::remove_file(&tmp_xml);
            s
        }
        Ok(o) => {
            let stderr = String::from_utf8_lossy(&o.stderr);
            let stdout = String::from_utf8_lossy(&o.stdout);
            let msg = format!("{stdout} {stderr}").to_lowercase();
            if msg.contains("no battery") || msg.contains("cannot perform") || msg.contains("unexpected") {
                return no_battery_report("powercfg melaporkan tidak ada baterai internal yang terdeteksi.");
            }
            return no_battery_report(&format!("powercfg /batteryreport gagal dijalankan: {}", msg.trim()));
        }
        Err(e) => return no_battery_report(&format!("Gagal menjalankan powercfg: {e}")),
    };

    let mut report = parse_powercfg_xml(&xml_content, settings);
    if !report.has_battery {
        return no_battery_report("Tidak ditemukan modul baterai pada laporan resmi powercfg.");
    }

    // Grab current charge % and charging state quickly via WMI (optional enrichment)
    if let Ok(out) = run_powershell(
        "Get-CimInstance -ClassName Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1 EstimatedChargeRemaining,BatteryStatus | ConvertTo-Json -Compress",
    ) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) {
            if let Some(pct) = v.get("EstimatedChargeRemaining").and_then(|x| x.as_f64()) {
                report.charge_percent = Some(pct as f32);
            }
            if let Some(st) = v.get("BatteryStatus").and_then(|x| x.as_u64()) {
                report.is_charging = Some(st == 2 || st == 6 || st == 7 || st == 8 || st == 9);
            }
        }
    }

    let tracked = load_and_append_tracked_history(
        settings,
        report.full_charge_capacity_mwh,
        report.design_capacity_mwh,
        report.health_percent,
    );
    report.tracked_history = tracked;
    report
}

pub fn parse_powercfg_xml(xml: &str, settings: &AppSettings) -> BatteryReport {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let mut stack: Vec<String> = Vec::new();
    let mut manufacturer = String::new();
    let mut model_name = String::new();
    let mut chemistry = String::new();
    let mut design_mwh = 0u64;
    let mut full_mwh = 0u64;
    let mut cycle_count: Option<u32> = None;
    let mut history: Vec<BatteryHistoryPoint> = Vec::new();
    let mut buf = Vec::new();

    // Temp fields while inside HistoryEntry
    let mut in_battery = false;
    let mut hist_date = String::new();
    let mut estimated_runtime: Option<String> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "Battery" {
                    in_battery = true;
                } else if tag == "HistoryEntry" {
                    hist_date.clear();
                    let mut hist_full = 0u64;
                    let mut hist_design = 0u64;
                    for attr in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(attr.key.as_ref());
                        let v = String::from_utf8_lossy(&attr.value).to_string();
                        match k.as_ref() {
                            "StartDate" | "EndDate" if hist_date.is_empty() => {
                                hist_date = v.chars().take(10).collect();
                            }
                            "FullChargeCapacity" => {
                                hist_full = v.parse::<u64>().unwrap_or(0);
                            }
                            "DesignCapacity" => {
                                hist_design = v.parse::<u64>().unwrap_or(0);
                            }
                            _ => {}
                        }
                    }
                    if hist_full > 0 && hist_design > 0 {
                        let hp = (hist_full as f64 / hist_design as f64 * 100.0).min(120.0);
                        history.push(BatteryHistoryPoint {
                            date: hist_date.clone(),
                            full_charge_mwh: hist_full,
                            design_mwh: hist_design,
                            health_percent: (hp * 10.0).round() / 10.0,
                        });
                    }
                } else if tag == "BatteryLifeEstimate" || tag == "DesignCapacityEstimate" {
                    for attr in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(attr.key.as_ref());
                        if k == "ActiveRuntime" {
                            let val = String::from_utf8_lossy(&attr.value).to_string();
                            if !val.is_empty() && estimated_runtime.is_none() {
                                estimated_runtime = Some(val);
                            }
                        }
                    }
                }
                stack.push(tag);
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "HistoryEntry" {
                    let mut d = String::new();
                    let mut f = 0u64;
                    let mut ds = 0u64;
                    for attr in e.attributes().flatten() {
                        let k = String::from_utf8_lossy(attr.key.as_ref());
                        let v = String::from_utf8_lossy(&attr.value).to_string();
                        match k.as_ref() {
                            "StartDate" | "EndDate" if d.is_empty() => {
                                d = v.chars().take(10).collect();
                            }
                            "FullChargeCapacity" => f = v.parse().unwrap_or(0),
                            "DesignCapacity" => ds = v.parse().unwrap_or(0),
                            _ => {}
                        }
                    }
                    if f > 0 && ds > 0 {
                        let hp = (f as f64 / ds as f64 * 100.0).min(120.0);
                        history.push(BatteryHistoryPoint {
                            date: d,
                            full_charge_mwh: f,
                            design_mwh: ds,
                            health_percent: (hp * 10.0).round() / 10.0,
                        });
                    }
                }
            }
            Ok(Event::Text(t)) => {
                let text = t.unescape().map(|s| s.to_string()).unwrap_or_default();
                if in_battery && !text.is_empty() {
                    if let Some(current) = stack.last() {
                        match current.as_str() {
                            "Manufacturer" if manufacturer.is_empty() => manufacturer = text,
                            "Id" if model_name.is_empty() => model_name = text,
                            "Chemistry" if chemistry.is_empty() => chemistry = text,
                            "DesignCapacity" if design_mwh == 0 => {
                                design_mwh = text.parse::<u64>().unwrap_or(0)
                            }
                            "FullChargeCapacity" if full_mwh == 0 => {
                                full_mwh = text.parse::<u64>().unwrap_or(0)
                            }
                            "CycleCount" if cycle_count.is_none() => {
                                let c = text.parse::<u32>().unwrap_or(0);
                                if c > 0 {
                                    cycle_count = Some(c);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "Battery" {
                    in_battery = false;
                }
                stack.pop();
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    if design_mwh == 0 && full_mwh == 0 {
        return no_battery_report("Data kapasitas baterai tidak ditemukan pada laporan powercfg.");
    }

    let health = if design_mwh > 0 {
        ((full_mwh as f64 / design_mwh as f64) * 100.0).min(120.0)
    } else {
        0.0
    };
    let health_rounded = (health * 10.0).round() / 10.0;
    let (tier, lbl_id, lbl_en, adv_id, adv_en) = classify_battery(health_rounded, settings);

    // Keep latest 40 history points for clean trend graph
    if history.len() > 40 {
        history = history[history.len() - 40..].to_vec();
    }

    BatteryReport {
        has_battery: true,
        manufacturer,
        model_name,
        chemistry,
        design_capacity_mwh: design_mwh,
        full_charge_capacity_mwh: full_mwh,
        health_percent: health_rounded,
        cycle_count,
        status_tier: tier.to_string(),
        status_label_id: lbl_id.to_string(),
        status_label_en: lbl_en.to_string(),
        advice_id: adv_id.to_string(),
        advice_en: adv_en.to_string(),
        charge_percent: None,
        is_charging: None,
        history,
        tracked_history: Vec::new(),
        drain_rate_mw: None,
        estimated_runtime_text: estimated_runtime,
        note: None,
        report_utc: Utc::now().timestamp(),
    }
}

#[cfg(target_os = "linux")]
fn generate_linux_battery_report(settings: &AppSettings) -> BatteryReport {
    let base = std::path::Path::new("/sys/class/power_supply");
    let Ok(rd) = fs::read_dir(base) else {
        return no_battery_report("Tidak dapat membaca /sys/class/power_supply.");
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = entry.path();
        let read_u64 = |f: &str| -> u64 {
            fs::read_to_string(dir.join(f))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0)
        };
        let read_str = |f: &str| -> String {
            fs::read_to_string(dir.join(f))
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let design = read_u64("energy_full_design") / 1000;
        let full = read_u64("energy_full") / 1000;
        if design == 0 && full == 0 {
            continue;
        }
        let health = ((full as f64 / design.max(1) as f64) * 100.0).min(120.0);
        let health_rounded = (health * 10.0).round() / 10.0;
        let (tier, lbl_id, lbl_en, adv_id, adv_en) = classify_battery(health_rounded, settings);
        let cycles = read_u64("cycle_count");
        let cap = read_u64("capacity") as f32;
        let status = read_str("status");
        let tracked = load_and_append_tracked_history(settings, full, design, health_rounded);

        return BatteryReport {
            has_battery: true,
            manufacturer: read_str("manufacturer"),
            model_name: read_str("model_name"),
            chemistry: read_str("technology"),
            design_capacity_mwh: design,
            full_charge_capacity_mwh: full,
            health_percent: health_rounded,
            cycle_count: if cycles > 0 { Some(cycles as u32) } else { None },
            status_tier: tier.to_string(),
            status_label_id: lbl_id.to_string(),
            status_label_en: lbl_en.to_string(),
            advice_id: adv_id.to_string(),
            advice_en: adv_en.to_string(),
            charge_percent: Some(cap),
            is_charging: Some(status.eq_ignore_ascii_case("charging")),
            history: tracked.clone(),
            tracked_history: tracked,
            drain_rate_mw: None,
            estimated_runtime_text: None,
            note: Some("Dibaca dari /sys/class/power_supply Linux.".to_string()),
            report_utc: Utc::now().timestamp(),
        };
    }
    no_battery_report("Tidak ada modul baterai (BAT*) pada sistem Linux ini.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_powercfg_xml() {
        let sample = r#"<?xml version="1.0" encoding="utf-8"?>
        <BatteryReport>
          <Batteries>
            <Battery>
              <Id>BAT0</Id>
              <Manufacturer>LGC</Manufacturer>
              <Chemistry>LIon</Chemistry>
              <DesignCapacity>56000</DesignCapacity>
              <FullChargeCapacity>47600</FullChargeCapacity>
              <CycleCount>185</CycleCount>
            </Battery>
          </Batteries>
          <History>
            <HistoryEntry StartDate="2026-10-01T00:00:00Z" FullChargeCapacity="48500" DesignCapacity="56000" />
          </History>
        </BatteryReport>"#;
        let rep = parse_powercfg_xml(sample, &AppSettings::default());
        assert!(rep.has_battery);
        assert_eq!(rep.health_percent, 85.0);
        assert_eq!(rep.status_tier, "aging");
        assert_eq!(rep.cycle_count, Some(185));
        assert_eq!(rep.history.len(), 1);
    }
}
