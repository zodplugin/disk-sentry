// src-tauri/src/lib.rs
pub mod action_log;
pub mod analyzer;
pub mod battery;
pub mod battery_care;
pub mod cache_rules;
pub mod disk_repair;
pub mod driver_center;
pub mod exporter;
pub mod hardware;
pub mod index_store;
pub mod memory_diag;
pub mod models;
pub mod scanner;
pub mod search;
pub mod sensors;
pub mod settings;
pub mod updates;
pub mod win_utils;

use crate::index_store::IndexStore;
use crate::models::{
    ActionLogEntry, AppInfo, AppSettings, BatteryCareReport, BatteryReport, CacheAuditReport,
    CalibrationState, ChkdskRunResult, CleanPreview, CleanResult, DiskRepairOverview,
    DriveAnalysis, DriveInfo, DriverCenterReport, DriverProgressStore, DuplicateGroup, FileEntry,
    FileSizeItem, HardwareReport, HealthScoreSummary, MemoryReport, ScanProgress, SearchQuery,
    SearchResponse, SensorReport, SnapshotDiffResult, SnapshotMeta, TreemapNode,
    UpdateImpactReport,
};
use crate::scanner::ScanController;
use crate::search::SearchIndex;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::State;

pub struct AppState {
    pub settings: Mutex<AppSettings>,
    pub scanner: ScanController,
    pub search_index: Mutex<SearchIndex>,
    pub active_entries: Mutex<HashMap<String, (SnapshotMeta, Vec<FileEntry>)>>,
    pub last_analysis: Mutex<Option<DriveAnalysis>>,
    pub last_cache: Mutex<Option<CacheAuditReport>>,
    pub last_battery: Mutex<Option<BatteryReport>>,
    pub last_hardware: Mutex<Option<HardwareReport>>,
    pub last_updates: Mutex<Option<UpdateImpactReport>>,
}

impl AppState {
    pub fn new() -> Self {
        let loaded = settings::load_settings();
        Self {
            settings: Mutex::new(loaded),
            scanner: ScanController::default(),
            search_index: Mutex::new(SearchIndex::default()),
            active_entries: Mutex::new(HashMap::new()),
            last_analysis: Mutex::new(None),
            last_cache: Mutex::new(None),
            last_battery: Mutex::new(None),
            last_hardware: Mutex::new(None),
            last_updates: Mutex::new(None),
        }
    }
}

#[tauri::command]
fn get_app_info(state: State<'_, Arc<AppState>>) -> AppInfo {
    let st = state.settings.lock().unwrap().clone();
    let idx_path = settings::index_db_path(&st);
    let idx_size = std::fs::metadata(&idx_path).map(|m| m.len()).unwrap_or(0);
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        is_admin: win_utils::is_admin(),
        data_dir: settings::app_data_dir(st.portable_mode).to_string_lossy().to_string(),
        settings_path: settings::settings_path().to_string_lossy().to_string(),
        index_path: idx_path.to_string_lossy().to_string(),
        index_size_bytes: idx_size,
    }
}

#[tauri::command]
fn get_settings(state: State<'_, Arc<AppState>>) -> AppSettings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(new_settings: AppSettings, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    settings::save_settings(&new_settings)?;
    *state.settings.lock().unwrap() = new_settings;
    Ok(())
}

#[tauri::command]
fn list_drives() -> Vec<DriveInfo> {
    win_utils::list_drives()
}

#[tauri::command]
fn relaunch_admin() -> Result<(), String> {
    win_utils::relaunch_as_admin()
}

#[tauri::command]
fn get_scan_progress(state: State<'_, Arc<AppState>>) -> ScanProgress {
    state.scanner.progress.lock().unwrap().clone()
}

#[tauri::command]
fn cancel_scan(state: State<'_, Arc<AppState>>) {
    state.scanner.cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn toggle_pause_scan(state: State<'_, Arc<AppState>>) -> bool {
    let next = !state.scanner.paused.load(Ordering::Relaxed);
    state.scanner.paused.store(next, Ordering::SeqCst);
    if let Ok(mut p) = state.scanner.progress.lock() {
        p.is_paused = next;
    }
    next
}

#[tauri::command]
async fn scan_drive_cmd(drive: String, state: State<'_, Arc<AppState>>) -> Result<DriveAnalysis, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let output = scanner::scan_drive(&drive, &app.scanner)?;
        let st = app.settings.lock().unwrap().clone();
        let store = IndexStore::open(&st)?;
        let meta = store.save_snapshot(&output, &st)?;
        let analysis = analyzer::analyze_snapshot(&meta, &output.entries);

        {
            let mut idx = app.search_index.lock().unwrap();
            idx.replace_drive(&meta.drive, &output.entries);
        }
        {
            let mut active = app.active_entries.lock().unwrap();
            active.insert(meta.drive.to_uppercase(), (meta, output.entries));
        }
        *app.last_analysis.lock().unwrap() = Some(analysis.clone());
        Ok(analysis)
    })
    .await
    .map_err(|e| format!("Scan task failed: {e}"))?
}

#[tauri::command]
fn list_snapshots(drive: Option<String>, state: State<'_, Arc<AppState>>) -> Result<Vec<SnapshotMeta>, String> {
    let st = state.settings.lock().unwrap().clone();
    let store = IndexStore::open(&st)?;
    store.list_snapshots(drive.as_deref())
}

#[tauri::command]
async fn load_snapshot_cmd(snapshot_id: i64, state: State<'_, Arc<AppState>>) -> Result<DriveAnalysis, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        let store = IndexStore::open(&st)?;
        let (meta, entries) = store.load_snapshot_entries(snapshot_id)?;
        let analysis = analyzer::analyze_snapshot(&meta, &entries);
        {
            let mut idx = app.search_index.lock().unwrap();
            idx.replace_drive(&meta.drive, &entries);
        }
        {
            let mut active = app.active_entries.lock().unwrap();
            active.insert(meta.drive.to_uppercase(), (meta, entries));
        }
        *app.last_analysis.lock().unwrap() = Some(analysis.clone());
        Ok(analysis)
    })
    .await
    .map_err(|e| format!("Snapshot load failed: {e}"))?
}

#[tauri::command]
fn get_treemap_subtree(drive: String, focus_path: String, state: State<'_, Arc<AppState>>) -> Result<TreemapNode, String> {
    let active = state.active_entries.lock().unwrap();
    let key = drive.to_uppercase();
    let (meta, entries) = active
        .get(&key)
        .ok_or_else(|| "Drive snapshot not loaded yet.".to_string())?;
    Ok(analyzer::build_treemap(meta, entries, Some(&focus_path), 3))
}

#[tauri::command]
fn search_files(query: SearchQuery, state: State<'_, Arc<AppState>>) -> SearchResponse {
    let idx = state.search_index.lock().unwrap();
    idx.query(&query)
}

#[tauri::command]
async fn find_duplicates_cmd(
    drive: String,
    folder_filter: Option<String>,
    min_size_mb: u64,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<DuplicateGroup>, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let entries = {
            let active = app.active_entries.lock().unwrap();
            let key = drive.to_uppercase();
            active
                .get(&key)
                .map(|(_, e)| e.clone())
                .ok_or_else(|| "Silakan pindai atau muat snapshot drive terlebih dahulu.".to_string())?
        };
        let min_bytes = min_size_mb.max(1) * 1024 * 1024;
        Ok(analyzer::find_duplicates(&entries, folder_filter.as_deref(), min_bytes, 60))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn find_stale_files_cmd(drive: String, days: u32, state: State<'_, Arc<AppState>>) -> Result<Vec<FileSizeItem>, String> {
    let active = state.active_entries.lock().unwrap();
    let key = drive.to_uppercase();
    let (_, entries) = active
        .get(&key)
        .ok_or_else(|| "Silakan pindai atau muat snapshot drive terlebih dahulu.".to_string())?;
    Ok(analyzer::find_stale_files(entries, days.max(1), 100))
}

#[tauri::command]
async fn compare_snapshots_cmd(
    old_id: i64,
    new_id: i64,
    state: State<'_, Arc<AppState>>,
) -> Result<SnapshotDiffResult, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        let store = IndexStore::open(&st)?;
        let (old_meta, old_entries) = store.load_snapshot_entries(old_id)?;
        let (new_meta, new_entries) = store.load_snapshot_entries(new_id)?;
        Ok(analyzer::diff_snapshots(&old_meta, &old_entries, &new_meta, &new_entries))
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- F2 Cache ---

#[tauri::command]
async fn audit_caches_cmd(state: State<'_, Arc<AppState>>) -> Result<CacheAuditReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let report = cache_rules::audit_caches();
        *app.last_cache.lock().unwrap() = Some(report.clone());
        report
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn preview_clean_cmd(rule_id: String) -> Result<CleanPreview, String> {
    tauri::async_runtime::spawn_blocking(move || cache_rules::preview_clean(&rule_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn execute_clean_cmd(rule_id: String) -> Result<CleanResult, String> {
    tauri::async_runtime::spawn_blocking(move || cache_rules::execute_clean(&rule_id))
        .await
        .map_err(|e| e.to_string())?
}

// --- F4 File actions ---

#[tauri::command]
fn reveal_path(path: String) -> Result<(), String> {
    win_utils::reveal_in_explorer(&path)
}

#[tauri::command]
fn delete_file_to_trash(path: String, state: State<'_, Arc<AppState>>) -> Result<Option<DriveAnalysis>, String> {
    if win_utils::is_protected_system_path(&path) {
        return Err("Refused: protected system file/folder.".to_string());
    }
    win_utils::move_to_trash(&path)?;

    // Keep in-memory search index in sync immediately
    if let Ok(mut idx) = state.search_index.lock() {
        idx.remove_path(&path);
    }

    let target = path.trim_end_matches(['\\', '/']).to_lowercase();
    let prefix_win = format!("{target}\\");
    let prefix_unix = format!("{target}/");
    let mut updated_analysis: Option<DriveAnalysis> = None;
    let mut matched_snapshot_id: Option<i64> = None;

    if let Ok(mut active) = state.active_entries.lock() {
        for (_drive, (meta, entries)) in active.iter_mut() {
            let prev_len = entries.len();
            let mut removed_files = 0u64;
            let mut removed_dirs = 0u64;
            let mut removed_logical = 0u64;
            let mut removed_alloc = 0u64;

            entries.retain(|e| {
                let p = e.path.trim_end_matches(['\\', '/']).to_lowercase();
                let drop = p == target || p.starts_with(&prefix_win) || p.starts_with(&prefix_unix);
                if drop {
                    if e.is_dir {
                        removed_dirs += 1;
                    } else if !e.is_hardlink_dup {
                        removed_files += 1;
                        removed_logical = removed_logical.saturating_add(e.size_logical);
                        removed_alloc = removed_alloc.saturating_add(e.size_allocated);
                    }
                }
                !drop
            });

            if entries.len() != prev_len {
                meta.total_files = meta.total_files.saturating_sub(removed_files);
                meta.total_dirs = meta.total_dirs.saturating_sub(removed_dirs);
                meta.total_logical_bytes = meta.total_logical_bytes.saturating_sub(removed_logical);
                meta.total_allocated_bytes = meta.total_allocated_bytes.saturating_sub(removed_alloc);
                scanner::aggregate_directory_sizes(entries);
                matched_snapshot_id = Some(meta.id);
                updated_analysis = Some(analyzer::analyze_snapshot(meta, entries));
                break;
            }
        }
    }

    if let Some(snap_id) = matched_snapshot_id {
        let st = state.settings.lock().unwrap().clone();
        if let Ok(store) = IndexStore::open(&st) {
            let _ = store.remove_entry_path(snap_id, &path);
        }
    }

    if let Some(ref a) = updated_analysis {
        *state.last_analysis.lock().unwrap() = Some(a.clone());
    }

    Ok(updated_analysis)
}

// --- F5 Battery ---

#[tauri::command]
async fn get_battery_report_cmd(state: State<'_, Arc<AppState>>) -> Result<BatteryReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        let rep = battery::get_battery_report(&st);
        *app.last_battery.lock().unwrap() = Some(rep.clone());
        rep
    })
    .await
    .map_err(|e| e.to_string())
}

// --- F6 Hardware ---

#[tauri::command]
async fn probe_hardware_cmd(state: State<'_, Arc<AppState>>) -> Result<HardwareReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let rep = hardware::probe_hardware();
        *app.last_hardware.lock().unwrap() = Some(rep.clone());
        rep
    })
    .await
    .map_err(|e| e.to_string())
}

// --- F7 Updates ---

#[tauri::command]
async fn probe_updates_cmd(run_dism: bool, state: State<'_, Arc<AppState>>) -> Result<UpdateImpactReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let rep = updates::probe_updates(run_dism);
        *app.last_updates.lock().unwrap() = Some(rep.clone());
        rep
    })
    .await
    .map_err(|e| e.to_string())?
    .pipe(Ok)
}

trait PipeExt: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> PipeExt for T {}

#[tauri::command]
async fn run_dism_cleanup_cmd() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(updates::run_official_winsxs_cleanup)
        .await
        .map_err(|e| e.to_string())?
}

// --- F8 Reports & Score ---

// --- v2.0 F9: Battery Care & Calibration Wizard ---

#[tauri::command]
async fn get_battery_care_cmd(state: State<'_, Arc<AppState>>) -> Result<BatteryCareReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        let rep = battery_care::build_battery_care_report(&st);
        *app.last_battery.lock().unwrap() = Some(rep.report.clone());
        rep
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_calibration_cmd(
    action: String,
    charge_limit_ack: Option<bool>,
    state: State<'_, Arc<AppState>>,
) -> Result<CalibrationState, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        battery_care::update_calibration_wizard(&st, &action, charge_limit_ack)
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- v2.0 F10: Guided Disk Repair (chkdsk) ---

#[tauri::command]
async fn get_disk_repair_overview_cmd(state: State<'_, Arc<AppState>>) -> Result<DiskRepairOverview, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        disk_repair::get_disk_repair_overview(&st)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn run_chkdsk_cmd(
    drive: String,
    mode: String,
    backup_confirmed: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<ChkdskRunResult, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        disk_repair::run_chkdsk_mode(&st, &drive, &mode, backup_confirmed)
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- v2.0 F11: Official-Source Driver Assistant ---

#[tauri::command]
async fn scan_driver_center_cmd(state: State<'_, Arc<AppState>>) -> Result<DriverCenterReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        driver_center::scan_driver_center(&st)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_driver_completed_cmd(
    instance_id: String,
    completed: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<DriverProgressStore, String> {
    let st = state.settings.lock().unwrap().clone();
    driver_center::toggle_driver_completed(&st, &instance_id, completed)
}

#[tauri::command]
async fn enable_device_cmd(instance_id: String, state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        driver_center::enable_device_pnputil(&st, &instance_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn backup_drivers_cmd(dest_dir: String, state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        driver_center::backup_drivers_pnputil(&st, &dest_dir)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn create_restore_point_cmd(state: State<'_, Arc<AppState>>) -> Result<String, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        driver_center::create_system_restore_point(&st)
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- v2.0 F12: Sensors ---

#[tauri::command]
async fn read_sensors_cmd(state: State<'_, Arc<AppState>>) -> Result<SensorReport, String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        sensors::read_sensors(&st)
    })
    .await
    .map_err(|e| e.to_string())
}

// --- v2.0 F13: Memory Diagnostics & Inventory Export ---

#[tauri::command]
async fn get_memory_report_cmd() -> Result<MemoryReport, String> {
    tauri::async_runtime::spawn_blocking(memory_diag::get_memory_report)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn launch_memory_diagnostic_cmd(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let st = state.settings.lock().unwrap().clone();
    memory_diag::launch_memory_diagnostic(&st)
}

#[tauri::command]
async fn export_full_inventory_cmd(path: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let app = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let st = app.settings.lock().unwrap().clone();
        let inv = memory_diag::build_full_inventory(&st);
        let json = serde_json::to_string_pretty(&inv).map_err(|e| e.to_string())?;
        std::fs::write(&path, json).map_err(|e| format!("Failed to save inventory JSON: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_action_log_cmd(state: State<'_, Arc<AppState>>) -> Vec<ActionLogEntry> {
    let st = state.settings.lock().unwrap().clone();
    action_log::load_action_log(&st)
}

#[tauri::command]
fn get_health_score(state: State<'_, Arc<AppState>>) -> HealthScoreSummary {
    let drives = win_utils::list_drives();
    let free_pct = drives
        .iter()
        .find(|d| d.letter.eq_ignore_ascii_case("C:") || d.letter == "/")
        .map(|d| (d.free_bytes as f64 / d.total_bytes.max(1) as f64) * 100.0);

    let bat = state.last_battery.lock().unwrap().clone();
    let hw = state.last_hardware.lock().unwrap().clone();
    let up = state.last_updates.lock().unwrap().clone();
    exporter::compute_health_score(free_pct, bat.as_ref(), hw.as_ref(), up.as_ref())
}

#[tauri::command]
fn get_text_summary(state: State<'_, Arc<AppState>>) -> String {
    let a = state.last_analysis.lock().unwrap().clone();
    let c = state.last_cache.lock().unwrap().clone();
    let b = state.last_battery.lock().unwrap().clone();
    let h = state.last_hardware.lock().unwrap().clone();
    let u = state.last_updates.lock().unwrap().clone();
    exporter::build_text_summary(a.as_ref(), c.as_ref(), b.as_ref(), h.as_ref(), u.as_ref())
}

#[tauri::command]
fn export_report_html(path: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let a = state.last_analysis.lock().unwrap().clone();
    let c = state.last_cache.lock().unwrap().clone();
    let b = state.last_battery.lock().unwrap().clone();
    let h = state.last_hardware.lock().unwrap().clone();
    let u = state.last_updates.lock().unwrap().clone();
    let html = exporter::build_html_report(a.as_ref(), c.as_ref(), b.as_ref(), h.as_ref(), u.as_ref());
    std::fs::write(&path, html).map_err(|e| format!("Failed to save HTML report: {e}"))
}

#[tauri::command]
fn export_report_csv(path: String, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    let a = state.last_analysis.lock().unwrap().clone();
    let Some(analysis) = a else {
        return Err("Belum ada data pemindaian drive untuk diekspor ke CSV.".to_string());
    };
    let csv = exporter::build_csv_report(&analysis);
    std::fs::write(&path, csv).map_err(|e| format!("Failed to save CSV report: {e}"))
}

pub fn run_cli(args: &[String]) -> Option<i32> {
    if args.len() < 2 {
        return None;
    }
    let has_cli = args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--help" | "-h" | "--scan" | "--export-html" | "--export-csv" | "--audit-cache"
        )
    });
    if !has_cli {
        return None;
    }

    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!("DiskSentry v{} — Asisten Kesehatan PC & Storage", env!("CARGO_PKG_VERSION"));
        println!("Usage:");
        println!("  DiskSentry.exe                    Launch GUI");
        println!("  DiskSentry.exe --scan <DRIVE>     Scan drive and save snapshot");
        println!("  DiskSentry.exe --audit-cache      Print cache audit summary");
        println!("  DiskSentry.exe --export-html <F>  Export full HTML report");
        println!("  DiskSentry.exe --export-csv <F>   Export last scan CSV report");
        return Some(0);
    }

    let st = settings::load_settings();
    let mut analysis: Option<DriveAnalysis> = None;

    if let Some(pos) = args.iter().position(|a| a == "--scan") {
        let drive = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("C:");
        let ctrl = ScanController::default();
        match scanner::scan_drive(drive, &ctrl) {
            Ok(out) => {
                match IndexStore::open(&st).and_then(|s| s.save_snapshot(&out, &st)) {
                    Ok(meta) => {
                        let a = analyzer::analyze_snapshot(&meta, &out.entries);
                        println!(
                            "Scanned {} ({}) in {} ms — {} files, {}",
                            meta.drive,
                            meta.method,
                            meta.duration_ms,
                            meta.total_files,
                            exporter::fmt_bytes(meta.total_logical_bytes)
                        );
                        analysis = Some(a);
                    }
                    Err(e) => {
                        eprintln!("Snapshot error: {e}");
                        return Some(1);
                    }
                }
            }
            Err(e) => {
                eprintln!("Scan error: {e}");
                return Some(1);
            }
        }
    }

    let cache = if args.iter().any(|a| a == "--audit-cache") {
        let r = cache_rules::audit_caches();
        println!(
            "Cache audit: safe={} caution={} never={}",
            exporter::fmt_bytes(r.total_safe_bytes),
            exporter::fmt_bytes(r.total_caution_bytes),
            exporter::fmt_bytes(r.total_never_bytes)
        );
        Some(r)
    } else {
        None
    };

    if let Some(pos) = args.iter().position(|a| a == "--export-html") {
        if let Some(out_path) = args.get(pos + 1) {
            let bat = battery::get_battery_report(&st);
            let hw = hardware::probe_hardware();
            let up = updates::probe_updates(false);
            let html = exporter::build_html_report(
                analysis.as_ref(),
                cache.as_ref(),
                Some(&bat),
                Some(&hw),
                Some(&up),
            );
            if let Err(e) = std::fs::write(out_path, html) {
                eprintln!("HTML export error: {e}");
                return Some(1);
            }
            println!("Saved HTML report to {out_path}");
        }
    }

    if let Some(pos) = args.iter().position(|a| a == "--export-csv") {
        if let Some(out_path) = args.get(pos + 1) {
            if let Some(ref a) = analysis {
                let csv = exporter::build_csv_report(a);
                if let Err(e) = std::fs::write(out_path, csv) {
                    eprintln!("CSV export error: {e}");
                    return Some(1);
                }
                println!("Saved CSV report to {out_path}");
            } else {
                eprintln!("CSV export requires --scan <DRIVE>.");
                return Some(1);
            }
        }
    }

    Some(0)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = run_cli(&args) {
        std::process::exit(code);
    }

    let app_state = Arc::new(AppState::new());
    let exit_state = app_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_app_info,
            get_settings,
            update_settings,
            list_drives,
            relaunch_admin,
            get_scan_progress,
            cancel_scan,
            toggle_pause_scan,
            scan_drive_cmd,
            list_snapshots,
            load_snapshot_cmd,
            get_treemap_subtree,
            search_files,
            find_duplicates_cmd,
            find_stale_files_cmd,
            compare_snapshots_cmd,
            audit_caches_cmd,
            preview_clean_cmd,
            execute_clean_cmd,
            reveal_path,
            delete_file_to_trash,
            get_battery_report_cmd,
            probe_hardware_cmd,
            probe_updates_cmd,
            run_dism_cleanup_cmd,
            get_health_score,
            get_text_summary,
            export_report_html,
            export_report_csv,
            get_battery_care_cmd,
            update_calibration_cmd,
            get_disk_repair_overview_cmd,
            run_chkdsk_cmd,
            scan_driver_center_cmd,
            toggle_driver_completed_cmd,
            enable_device_cmd,
            backup_drivers_cmd,
            create_restore_point_cmd,
            read_sensors_cmd,
            get_memory_report_cmd,
            launch_memory_diagnostic_cmd,
            export_full_inventory_cmd,
            get_action_log_cmd,
        ])
        .on_window_event(move |_window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                let st = exit_state.settings.lock().unwrap().clone();
                if st.traceless_mode {
                    let p = settings::index_db_path(&st);
                    IndexStore::delete_index_files(&p);
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running DiskSentry");
}
