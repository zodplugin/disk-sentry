// src-tauri/src/battery_care.rs
use crate::action_log::record_action;
use crate::battery::get_battery_report;
use crate::cache_rules::load_rules;
use crate::models::{
    AppSettings, BatteryCareReport, BatteryFinding, BatteryReport, CalibrationState,
};
use crate::settings::calibration_state_path;
use crate::win_utils::run_powershell;
use chrono::Utc;
use std::fs;

const HONEST_NOTE_EN: &str = "Software cannot restore degraded lithium-ion cells. Calibration aligns the fuel gauge so battery percentages, runtime estimates, and auto-hibernation timing become accurate again.";
const HONEST_NOTE_ID: &str = "Perangkat lunak tidak dapat memperbaiki sel kimia baterai yang sudah terdegradasi. Kalibrasi menyelaraskan fuel gauge agar persentase baterai, estimasi pemakaian, dan momen hibernasi kembali akurat.";

pub fn load_calibration_state(settings: &AppSettings) -> CalibrationState {
    let path = calibration_state_path(settings);
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<CalibrationState>(&s).ok())
        .unwrap_or_default()
}

pub fn save_calibration_state(settings: &AppSettings, state: &CalibrationState) -> Result<(), String> {
    let path = calibration_state_path(settings);
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| format!("Failed to save calibration state: {e}"))
}

pub fn detect_oem_manufacturer() -> String {
    #[cfg(windows)]
    {
        if let Ok(out) = run_powershell(
            "(Get-CimInstance Win32_ComputerSystemProduct -ErrorAction SilentlyContinue).Vendor",
        ) {
            let v = out.trim().to_string();
            if !v.is_empty() {
                return v;
            }
        }
    }
    String::new()
}

pub fn build_battery_care_report(settings: &AppSettings) -> BatteryCareReport {
    let report = get_battery_report(settings);
    let oem_vendor = detect_oem_manufacturer();
    let (rules_file, _) = load_rules();
    let oem_lower = oem_vendor.to_lowercase();

    let hint = rules_file
        .charge_limit_hints
        .iter()
        .find(|h| oem_lower.contains(&h.vendor_match.to_lowercase()));

    let care_tier = if !report.has_battery {
        "none"
    } else if report.health_percent >= 90.0 {
        "healthy"
    } else if report.health_percent >= 80.0 {
        "aging"
    } else if report.health_percent >= 60.0 {
        "worn"
    } else {
        "critical"
    }
    .to_string();

    let calibration = load_calibration_state(settings);
    let (findings, charge_limit_suspected) = analyze_findings(&report, &care_tier);

    BatteryCareReport {
        report,
        care_tier,
        oem_vendor,
        charge_limit_app: hint.map(|h| h.app_name.clone()),
        charge_limit_guide_en: hint.map(|h| h.guide_en.clone()),
        charge_limit_guide_id: hint.map(|h| h.guide_id.clone()),
        charge_limit_suspected,
        findings,
        calibration,
        honest_note_en: HONEST_NOTE_EN.to_string(),
        honest_note_id: HONEST_NOTE_ID.to_string(),
    }
}

fn analyze_findings(report: &BatteryReport, care_tier: &str) -> (Vec<BatteryFinding>, bool) {
    let mut findings = Vec::new();
    let mut charge_limit_suspected = false;

    if !report.has_battery {
        return (findings, false);
    }

    // 1. Capacity tier finding (PRD Table 6 — 4 tiers)
    match care_tier {
        "healthy" => findings.push(BatteryFinding {
            severity: "info".into(),
            code: "HEALTH_GOOD".into(),
            title_en: format!("Healthy battery ({:.1}%)", report.health_percent),
            title_id: format!("Baterai sehat ({:.1}%)", report.health_percent),
            detail_en: "Full charge capacity matches factory expectations.".into(),
            detail_id: "Kapasitas penuh saat ini sesuai dengan kondisi pabrik.".into(),
            action_en: "Enable an OEM charge limit (e.g. 80%) if mostly plugged in; check every 3 months.".into(),
            action_id: "Aktifkan batas pengisian OEM (misal 80%) bila sering tercolok; cek tiap 3 bulan.".into(),
        }),
        "aging" => findings.push(BatteryFinding {
            severity: "info".into(),
            code: "HEALTH_AGING".into(),
            title_en: format!("Normal early aging ({:.1}%)", report.health_percent),
            title_id: format!("Mulai menua ({:.1}%)", report.health_percent),
            detail_en: "Mild wear from normal charging cycles.".into(),
            detail_id: "Penurunan normal akibat pemakaian siklus pengisian.".into(),
            action_en: "Monitor trend monthly; calibrate only if percentage jumps or dies early.".into(),
            action_id: "Pantau tren bulanan; kalibrasi hanya jika persen melompat atau mati mendadak.".into(),
        }),
        "worn" => findings.push(BatteryFinding {
            severity: "warning".into(),
            code: "HEALTH_WORN".into(),
            title_en: format!("Noticeably worn ({:.1}%)", report.health_percent),
            title_id: format!("Menua ({:.1}%)", report.health_percent),
            detail_en: "Runtime is noticeably reduced compared to factory design capacity.".into(),
            detail_id: "Umur pemakaian turun terasa dibandingkan kapasitas desain pabrik.".into(),
            action_en: "Calibrate once to keep gauge readings accurate and plan a replacement.".into(),
            action_id: "Lakukan kalibrasi agar indikator akurat dan siapkan rencana penggantian.".into(),
        }),
        "critical" => findings.push(BatteryFinding {
            severity: "critical".into(),
            code: "HEALTH_CRITICAL".into(),
            title_en: format!("Severely degraded ({:.1}%)", report.health_percent),
            title_id: format!("Rusak berat ({:.1}%)", report.health_percent),
            detail_en: "Remaining capacity is below 60% of design capacity.".into(),
            detail_id: "Kapasitas tersisa sudah di bawah 60% dari kapasitas desain.".into(),
            action_en: "Plan a physical battery replacement and export this report as supporting data.".into(),
            action_id: "Rencanakan penggantian baterai fisik dan simpan laporan ini sebagai data pendukung.".into(),
        }),
        _ => {}
    }

    // 2. Rapid month-over-month drop or volatile fuel gauge jumps
    if report.history.len() >= 3 {
        let mut jumps = 0u32;
        for pair in report.history.windows(2) {
            let delta = pair[1].health_percent - pair[0].health_percent;
            if delta.abs() >= 6.0 {
                jumps += 1;
            }
        }
        if jumps >= 2 {
            findings.push(BatteryFinding {
                severity: "warning".into(),
                code: "GAUGE_UNSTABLE".into(),
                title_en: "Possible fuel gauge miscalibration".into(),
                title_id: "Indikasi fuel gauge tidak selaras".into(),
                detail_en: format!("Capacity history shows {jumps} abrupt shifts (≥6%)."),
                detail_id: format!("Riwayat kapasitas menunjukkan {jumps} lonjakan tajam (≥6%)."),
                action_en: "Run the guided 6-step calibration wizard to realign the fuel gauge.".into(),
                action_id: "Jalankan wizard kalibrasi 6 langkah untuk menyelaraskan fuel gauge.".into(),
            });
        }
        let first = report.history.first().unwrap().health_percent;
        let last = report.history.last().unwrap().health_percent;
        if first - last >= 10.0 {
            findings.push(BatteryFinding {
                severity: "warning".into(),
                code: "FAST_DROP".into(),
                title_en: "Rapid capacity decline recorded".into(),
                title_id: "Penurunan kapasitas cepat tercatat".into(),
                detail_en: format!("Health dropped from {first:.1}% to {last:.1}% across recorded history."),
                detail_id: format!("Kesehatan turun dari {first:.1}% ke {last:.1}% pada riwayat tercatat."),
                action_en: "Keep laptop temperatures cool and check for battery firmware updates from OEM.".into(),
                action_id: "Jaga suhu laptop tetap sejuk dan cek pembaruan firmware baterai dari OEM.".into(),
            });
        }
    }

    // 3. Cycle count check
    if let Some(cycles) = report.cycle_count {
        if cycles >= 500 {
            findings.push(BatteryFinding {
                severity: "warning".into(),
                code: "HIGH_CYCLES".into(),
                title_en: format!("High cycle count ({cycles})"),
                title_id: format!("Jumlah siklus tinggi ({cycles})"),
                detail_en: "Many laptop batteries are rated around 300–500 cycles before dropping near 80%.".into(),
                detail_id: "Mayoritas baterai laptop dirancang sekitar 300–500 siklus sebelum turun ke ~80%.".into(),
                action_en: "Normal aging indicator; back up your report when deciding on replacement.".into(),
                action_id: "Indikator pemakaian normal; simpan laporan ini saat mempertimbangkan penggantian.".into(),
            });
        }
    }

    // 4. Heuristic charge-limit detection (plugged in, not charging, sitting around 55–85%)
    if let (Some(pct), Some(charging)) = (report.charge_percent, report.is_charging) {
        if !charging && (55.0..=85.0).contains(&pct) {
            charge_limit_suspected = true;
            findings.push(BatteryFinding {
                severity: "info".into(),
                code: "CHARGE_LIMIT_HINT".into(),
                title_en: format!("Battery paused near {pct:.0}% — charge limit may be active"),
                title_id: format!("Pengisian berhenti di sekitar {pct:.0}% — charge limit mungkin aktif"),
                detail_en: "An OEM battery protection mode (60–80% cap) is normal and helps prolong battery lifespan.".into(),
                detail_id: "Mode perlindungan baterai OEM (batas 60–80%) normal dan membantu memperpanjang umur baterai.".into(),
                action_en: "Temporarily disable it before running calibration, then re-enable afterward.".into(),
                action_id: "Matikan sementara sebelum kalibrasi, lalu aktifkan kembali setelah selesai.".into(),
            });
        }
    }

    (findings, charge_limit_suspected)
}

pub fn update_calibration_wizard(
    settings: &AppSettings,
    action: &str,
    charge_limit_ack: Option<bool>,
) -> Result<CalibrationState, String> {
    let mut state = load_calibration_state(settings);
    let now = Utc::now().timestamp();

    match action {
        "start" => {
            let rep = get_battery_report(settings);
            if !rep.has_battery {
                return Err("No internal battery detected on this device.".to_string());
            }
            state = CalibrationState {
                active: true,
                step: 1,
                started_utc: Some(now),
                step_started_utc: Some(now),
                baseline_health_pct: Some(rep.health_percent),
                baseline_full_mwh: Some(rep.full_charge_capacity_mwh),
                final_health_pct: None,
                final_full_mwh: None,
                completed_utc: None,
                charge_limit_acknowledged: charge_limit_ack.unwrap_or(false),
                notes: vec![format!(
                    "Started baseline: {:.1}% ({} mWh)",
                    rep.health_percent, rep.full_charge_capacity_mwh
                )],
            };
            record_action(settings, "battery", "calibration:start", "ok", "Wizard started");
        }
        "ack_limit" => {
            state.charge_limit_acknowledged = true;
        }
        "next" => {
            if !state.active {
                return Err("Calibration wizard is not active.".to_string());
            }
            if state.step < 6 {
                state.step += 1;
                state.step_started_utc = Some(now);
            }
            if state.step == 6 {
                let rep = get_battery_report(settings);
                state.final_health_pct = Some(rep.health_percent);
                state.final_full_mwh = Some(rep.full_charge_capacity_mwh);
            }
        }
        "prev" => {
            if state.step > 1 {
                state.step -= 1;
                state.step_started_utc = Some(now);
            }
        }
        "complete" => {
            let rep = get_battery_report(settings);
            state.active = false;
            state.step = 6;
            state.final_health_pct = Some(rep.health_percent);
            state.final_full_mwh = Some(rep.full_charge_capacity_mwh);
            state.completed_utc = Some(now);
            let msg = format!(
                "Completed: {:.1}% ({} mWh)",
                rep.health_percent, rep.full_charge_capacity_mwh
            );
            state.notes.push(msg.clone());
            record_action(settings, "battery", "calibration:complete", "ok", &msg);
        }
        "reset" => {
            state = CalibrationState::default();
            record_action(settings, "battery", "calibration:reset", "ok", "Wizard reset");
        }
        _ => return Err(format!("Unknown calibration action: {action}")),
    }

    save_calibration_state(settings, &state)?;
    Ok(state)
}
