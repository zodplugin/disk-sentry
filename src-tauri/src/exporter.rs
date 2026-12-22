// src-tauri/src/exporter.rs
use crate::models::{
    BatteryReport, CacheAuditReport, DriveAnalysis, HardwareReport, HealthScoreSummary,
    UpdateImpactReport,
};
use chrono::Local;

pub fn fmt_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes as f64;
    let mut idx = 0usize;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

pub fn compute_health_score(
    drive_free_pct: Option<f64>,
    battery: Option<&BatteryReport>,
    hardware: Option<&HardwareReport>,
    updates: Option<&UpdateImpactReport>,
) -> HealthScoreSummary {
    let storage_score: u8 = match drive_free_pct {
        Some(pct) if pct >= 20.0 => 100,
        Some(pct) if pct >= 12.0 => 82,
        Some(pct) if pct >= 6.0 => 60,
        Some(_) => 35,
        None => 80,
    };

    let battery_score: Option<u8> = battery
        .filter(|b| b.has_battery)
        .map(|b| b.health_percent.round().clamp(10.0, 100.0) as u8);

    let mut hw = 100i32;
    if let Some(h) = hardware {
        for d in &h.disks {
            match d.status_tier.as_str() {
                "bad" => hw -= 45,
                "caution" => hw -= 18,
                _ => {}
            }
        }
        for e in &h.events {
            match e.severity.as_str() {
                "critical" => hw -= 20,
                "warning" => hw -= 7,
                _ => {}
            }
        }
    }
    let hardware_score = hw.clamp(5, 100) as u8;

    let mut up = 100i32;
    if let Some(u) = updates {
        if u.pending_reboot {
            up -= 15;
        }
        if !u.pending_updates.is_empty() {
            up -= 10;
        }
        if u.software_distribution_bytes > 5 * 1024 * 1024 * 1024 {
            up -= 10;
        }
        if u.winsxs_cleanup_recommended {
            up -= 10;
        }
    }
    let update_score = up.clamp(20, 100) as u8;

    let overall = if let Some(bs) = battery_score {
        ((storage_score as u32 * 30 + bs as u32 * 25 + hardware_score as u32 * 30 + update_score as u32 * 15) / 100) as u8
    } else {
        ((storage_score as u32 * 40 + hardware_score as u32 * 40 + update_score as u32 * 20) / 100) as u8
    };

    HealthScoreSummary {
        overall,
        storage_score,
        battery_score,
        hardware_score,
        update_score,
    }
}

pub fn build_text_summary(
    analysis: Option<&DriveAnalysis>,
    cache: Option<&CacheAuditReport>,
    battery: Option<&BatteryReport>,
    hardware: Option<&HardwareReport>,
    updates: Option<&UpdateImpactReport>,
) -> String {
    let now = Local::now().format("%Y-%m-%d %H:%M");
    let mut s = format!("=== Laporan Kesehatan PC DiskSentry ({now}) ===\n");

    if let Some(hw) = hardware {
        s.push_str(&format!(
            "\n[Sistem]\n- OS: {} ({})\n- CPU: {} ({} core)\n- RAM: {} / {}\n",
            hw.system.os_name,
            hw.system.os_version,
            hw.system.cpu_model,
            hw.system.cpu_cores,
            fmt_bytes(hw.system.total_ram_bytes.saturating_sub(hw.system.available_ram_bytes)),
            fmt_bytes(hw.system.total_ram_bytes)
        ));
        s.push_str(&format!("\n[Disk & SMART]\n"));
        for d in &hw.disks {
            let temp = d
                .temperature_c
                .map(|t| format!("{t}°C"))
                .unwrap_or_else(|| "N/A".into());
            s.push_str(&format!(
                "- {} ({}, {}): status={}, suhu={}\n",
                d.model,
                d.media_type,
                fmt_bytes(d.size_bytes),
                d.status_tier,
                temp
            ));
        }
        if !hw.events.is_empty() {
            s.push_str(&format!("\n[Anomali Event Log 90 Hari]\n"));
            for e in &hw.events {
                s.push_str(&format!(
                    "- [{}] {} {} (x{}): {}\n",
                    e.severity.to_uppercase(),
                    e.source,
                    e.event_id,
                    e.count,
                    e.meaning_id
                ));
            }
        }
    }

    if let Some(b) = battery {
        s.push_str("\n[Baterai]\n");
        if b.has_battery {
            s.push_str(&format!(
                "- Kesehatan: {:.1}% ({}) | {} mWh / {} mWh | Siklus: {}\n",
                b.health_percent,
                b.status_label_id,
                b.full_charge_capacity_mwh,
                b.design_capacity_mwh,
                b.cycle_count
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "N/A".into())
            ));
        } else {
            s.push_str("- Tidak ada baterai internal terdeteksi (PC desktop).\n");
        }
    }

    if let Some(a) = analysis {
        s.push_str(&format!(
            "\n[Storage {}]\n- Total terindeks: {} ({} berkas, {} folder)\n- Top 5 folder terbesar:\n",
            a.snapshot.drive,
            fmt_bytes(a.snapshot.total_logical_bytes),
            a.snapshot.total_files,
            a.snapshot.total_dirs
        ));
        for f in a.top_folders.iter().take(5) {
            s.push_str(&format!("  * {} — {}\n", f.path, fmt_bytes(f.size_logical)));
        }
    }

    if let Some(c) = cache {
        s.push_str(&format!(
            "\n[Audit Cache]\n- Aman dibersihkan: {}\n- Perlu hati-hati: {}\n- Informasi saja (Jangan hapus manual): {}\n",
            fmt_bytes(c.total_safe_bytes),
            fmt_bytes(c.total_caution_bytes),
            fmt_bytes(c.total_never_bytes)
        ));
    }

    if let Some(u) = updates {
        s.push_str(&format!(
            "\n[Windows Update]\n- Pending reboot: {}\n- Cache SoftwareDistribution\\Download: {}\n- Riwayat 90 hari: {} entri\n",
            if u.pending_reboot { "Ya" } else { "Tidak" },
            fmt_bytes(u.software_distribution_bytes),
            u.history_90d.len()
        ));
    }

    s
}

pub fn build_html_report(
    analysis: Option<&DriveAnalysis>,
    cache: Option<&CacheAuditReport>,
    battery: Option<&BatteryReport>,
    hardware: Option<&HardwareReport>,
    updates: Option<&UpdateImpactReport>,
) -> String {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S");
    let mut html = format!(
        r#"<!doctype html>
<html lang="id">
<head>
<meta charset="utf-8" />
<title>DiskSentry Report — {now}</title>
<style>
  body {{ font-family: "Segoe UI", system-ui, sans-serif; background:#0f172a; color:#e2e8f0; margin:0; padding:32px; line-height:1.5; }}
  .wrap {{ max-width:1040px; margin:0 auto; }}
  h1 {{ margin:0 0 6px; font-size:26px; color:#f8fafc; }}
  h2 {{ margin:28px 0 10px; font-size:18px; border-bottom:1px solid #334155; padding-bottom:6px; color:#93c5fd; }}
  .muted {{ color:#94a3b8; font-size:13px; }}
  .grid {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(200px,1fr)); gap:12px; margin:16px 0; }}
  .card {{ background:#1e293b; border:1px solid #334155; border-radius:10px; padding:14px 16px; }}
  .kpi {{ font-size:22px; font-weight:700; color:#f8fafc; margin-top:4px; }}
  table {{ width:100%; border-collapse:collapse; margin-top:8px; background:#1e293b; border-radius:8px; overflow:hidden; }}
  th, td {{ text-align:left; padding:8px 12px; border-bottom:1px solid #334155; font-size:13px; }}
  th {{ background:#0f172a; color:#94a3b8; font-weight:600; }}
  .badge {{ display:inline-block; padding:2px 8px; border-radius:999px; font-size:11px; font-weight:600; }}
  .good {{ background:#14532d; color:#86efac; }}
  .warn {{ background:#713f12; color:#fde047; }}
  .bad {{ background:#7f1d1d; color:#fca5a5; }}
</style>
</head>
<body><div class="wrap">
<h1>DiskSentry — Laporan Kesehatan PC &amp; Storage</h1>
<p class="muted">Dibuat secara lokal &amp; offline pada {now} · 0 byte telemetri</p>
"#
    );

    if let Some(a) = analysis {
        html.push_str(&format!(
            r#"<h2>Storage ({drive})</h2>
<div class="grid">
  <div class="card"><div class="muted">Total Terindeks</div><div class="kpi">{tot}</div></div>
  <div class="card"><div class="muted">Jumlah Berkas</div><div class="kpi">{files}</div></div>
  <div class="card"><div class="muted">Jumlah Folder</div><div class="kpi">{dirs}</div></div>
  <div class="card"><div class="muted">Metode Pindai</div><div class="kpi">{method}</div></div>
</div>
<table><thead><tr><th>Folder Terbesar</th><th>Ukuran</th><th>% Drive</th></tr></thead><tbody>"#,
            drive = esc(&a.snapshot.drive),
            tot = fmt_bytes(a.snapshot.total_logical_bytes),
            files = a.snapshot.total_files,
            dirs = a.snapshot.total_dirs,
            method = esc(&a.snapshot.method.to_uppercase()),
        ));
        for f in a.top_folders.iter().take(20) {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{:.1}%</td></tr>",
                esc(&f.path),
                fmt_bytes(f.size_logical),
                f.percent_of_drive
            ));
        }
        html.push_str("</tbody></table>");
    }

    if let Some(c) = cache {
        html.push_str(&format!(
            r#"<h2>Audit Cache</h2>
<div class="grid">
  <div class="card"><div class="muted">Aman Dibersihkan</div><div class="kpi">{safe}</div></div>
  <div class="card"><div class="muted">Hati-hati</div><div class="kpi">{caution}</div></div>
  <div class="card"><div class="muted">Informasi Saja</div><div class="kpi">{never}</div></div>
</div>
<table><thead><tr><th>Kategori</th><th>Label</th><th>Ukuran</th><th>Catatan</th></tr></thead><tbody>"#,
            safe = fmt_bytes(c.total_safe_bytes),
            caution = fmt_bytes(c.total_caution_bytes),
            never = fmt_bytes(c.total_never_bytes),
        ));
        for item in &c.items {
            if item.size_bytes == 0 && !item.exists {
                continue;
            }
            let cls = match item.rule.safety.as_str() {
                "safe" => "good",
                "caution" => "warn",
                _ => "bad",
            };
            html.push_str(&format!(
                "<tr><td>{}</td><td><span class='badge {cls}'>{}</span></td><td>{}</td><td>{}</td></tr>",
                esc(&item.rule.name_id),
                esc(&item.rule.safety),
                fmt_bytes(item.size_bytes),
                esc(&item.rule.note_id)
            ));
        }
        html.push_str("</tbody></table>");
    }

    if let Some(b) = battery {
        html.push_str("<h2>Kesehatan Baterai</h2>");
        if b.has_battery {
            let cls = match b.status_tier.as_str() {
                "healthy" => "good",
                "aging" => "warn",
                _ => "bad",
            };
            html.push_str(&format!(
                r#"<div class="grid">
  <div class="card"><div class="muted">Kesehatan</div><div class="kpi">{pct:.1}% <span class="badge {cls}">{lbl}</span></div></div>
  <div class="card"><div class="muted">Full Charge</div><div class="kpi">{full} mWh</div></div>
  <div class="card"><div class="muted">Design Capacity</div><div class="kpi">{des} mWh</div></div>
  <div class="card"><div class="muted">Siklus</div><div class="kpi">{cyc}</div></div>
</div><p class="muted">{adv}</p>"#,
                pct = b.health_percent,
                lbl = esc(&b.status_label_id),
                full = b.full_charge_capacity_mwh,
                des = b.design_capacity_mwh,
                cyc = b.cycle_count.map(|c| c.to_string()).unwrap_or_else(|| "N/A".into()),
                adv = esc(&b.advice_id)
            ));
        } else {
            html.push_str(&format!("<p class='muted'>{}</p>", esc(&b.advice_id)));
        }
    }

    if let Some(h) = hardware {
        html.push_str(&format!(
            "<h2>Hardware &amp; Event Log (90 Hari)</h2><p class='muted'>{} · {} · RAM {}</p>",
            esc(&h.system.os_version),
            esc(&h.system.cpu_model),
            fmt_bytes(h.system.total_ram_bytes)
        ));
        html.push_str("<table><thead><tr><th>Disk</th><th>Tipe</th><th>Status</th><th>Suhu</th><th>Wear</th></tr></thead><tbody>");
        for d in &h.disks {
            let cls = match d.status_tier.as_str() {
                "good" => "good",
                "caution" => "warn",
                "bad" => "bad",
                _ => "warn",
            };
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td><span class='badge {cls}'>{}</span></td><td>{}</td><td>{}</td></tr>",
                esc(&d.model),
                esc(&d.media_type),
                esc(&d.status_tier),
                d.temperature_c.map(|t| format!("{t}°C")).unwrap_or_else(|| "N/A".into()),
                d.wear_percent.map(|w| format!("{w}%")).unwrap_or_else(|| "N/A".into())
            ));
        }
        html.push_str("</tbody></table>");
        if !h.events.is_empty() {
            html.push_str("<table><thead><tr><th>Sumber</th><th>ID</th><th>Jumlah</th><th>Level</th><th>Makna</th></tr></thead><tbody>");
            for e in &h.events {
                let cls = match e.severity.as_str() {
                    "critical" => "bad",
                    "warning" => "warn",
                    _ => "good",
                };
                html.push_str(&format!(
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td><span class='badge {cls}'>{}</span></td><td>{}</td></tr>",
                    esc(&e.source),
                    e.event_id,
                    e.count,
                    esc(&e.severity),
                    esc(&e.meaning_id)
                ));
            }
            html.push_str("</tbody></table>");
        }
    }

    if let Some(u) = updates {
        html.push_str(&format!(
            "<h2>Windows Update</h2><p class='muted'>Pending reboot: {} · SoftwareDistribution\\Download: {}</p>",
            if u.pending_reboot { "Ya" } else { "Tidak" },
            fmt_bytes(u.software_distribution_bytes)
        ));
        html.push_str("<table><thead><tr><th>Tanggal</th><th>KB</th><th>Jenis</th><th>Judul</th></tr></thead><tbody>");
        for h in u.history_90d.iter().take(40) {
            html.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(&h.date_utc.chars().take(10).collect::<String>()),
                esc(h.kb.as_deref().unwrap_or("-")),
                esc(&h.update_type),
                esc(&h.title)
            ));
        }
        html.push_str("</tbody></table>");
    }

    html.push_str("</div></body></html>");
    html
}

pub fn build_csv_report(analysis: &DriveAnalysis) -> String {
    let mut csv = String::from("type,path,name,extension,size_logical_bytes,size_allocated_bytes,percent_of_drive\n");
    for f in &analysis.top_folders {
        csv.push_str(&format!(
            "folder,\"{}\",\"{}\",\"\",{},{},{:.2}\n",
            f.path.replace('"', "\"\""),
            f.name.replace('"', "\"\""),
            f.size_logical,
            f.size_allocated,
            f.percent_of_drive
        ));
    }
    for f in &analysis.top_files {
        csv.push_str(&format!(
            "file,\"{}\",\"{}\",\"{}\",{},{},{:.2}\n",
            f.path.replace('"', "\"\""),
            f.name.replace('"', "\"\""),
            f.extension.replace('"', "\"\""),
            f.size_logical,
            f.size_allocated,
            f.percent_of_drive
        ));
    }
    csv
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
