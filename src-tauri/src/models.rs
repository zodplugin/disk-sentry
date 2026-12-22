// src-tauri/src/models.rs
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub language: String,             // "id" | "en"
    pub theme: String,                // "system" | "dark" | "light"
    pub battery_healthy_min: f64,     // default 90.0
    pub battery_aging_min: f64,       // default 80.0
    pub stale_days: u32,              // default 180
    pub max_snapshots: usize,         // default 5
    pub max_index_mb: u64,            // default 100
    pub traceless_mode: bool,         // delete index on close
    pub default_drives: Vec<String>,  // e.g. ["C:", "D:"]
    pub portable_mode: bool,          // store data beside exe if writable
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "en".to_string(),
            theme: "system".to_string(),
            battery_healthy_min: 90.0,
            battery_aging_min: 80.0,
            stale_days: 180,
            max_snapshots: 5,
            max_index_mb: 100,
            traceless_mode: false,
            default_drives: if cfg!(windows) {
                vec!["C:".to_string(), "D:".to_string()]
            } else {
                vec!["/".to_string()]
            },
            portable_mode: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub letter: String,         // "C:" or "/"
    pub label: String,
    pub filesystem: String,     // "NTFS", "exFAT", "ext4", etc.
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub is_removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub id: u64,
    pub parent_id: u64,
    pub name: String,
    pub path: String,
    pub size_logical: u64,
    pub size_allocated: u64,
    pub modified_utc: i64,      // unix epoch seconds
    pub accessed_utc: i64,      // unix epoch seconds
    pub is_dir: bool,
    pub is_hardlink_dup: bool,
    pub extension: String,      // lowercase without dot
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub drive: String,
    pub method: String,         // "mft" | "walk"
    pub entries_scanned: u64,
    pub bytes_scanned: u64,
    pub elapsed_ms: u64,
    pub is_running: bool,
    pub is_paused: bool,
    pub is_cancelled: bool,
    pub current_path: String,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: i64,
    pub drive: String,
    pub created_utc: i64,
    pub created_local: String,
    pub method: String,         // "mft" | "walk"
    pub total_files: u64,
    pub total_dirs: u64,
    pub total_logical_bytes: u64,
    pub total_allocated_bytes: u64,
    pub duration_ms: u64,
    pub is_partial: bool,
    pub notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FolderSizeItem {
    pub path: String,
    pub name: String,
    pub size_logical: u64,
    pub size_allocated: u64,
    pub file_count: u64,
    pub percent_of_drive: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileSizeItem {
    pub path: String,
    pub name: String,
    pub extension: String,
    pub size_logical: u64,
    pub size_allocated: u64,
    pub modified_utc: i64,
    pub accessed_utc: i64,
    pub percent_of_drive: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionStat {
    pub extension: String,
    pub file_count: u64,
    pub total_bytes: u64,
    pub percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreemapNode {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
    pub file_count: u64,
    pub children: Vec<TreemapNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveAnalysis {
    pub snapshot: SnapshotMeta,
    pub top_folders: Vec<FolderSizeItem>,
    pub top_files: Vec<FileSizeItem>,
    pub extensions: Vec<ExtensionStat>,
    pub profile_breakdown: Vec<FolderSizeItem>,
    pub treemap: TreemapNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub file_size: u64,
    pub wasted_bytes: u64,
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotDiffItem {
    pub path: String,
    pub is_dir: bool,
    pub old_bytes: u64,
    pub new_bytes: u64,
    pub delta_bytes: i64,
    pub status: String, // "new" | "grown" | "shrunk" | "removed"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotDiffResult {
    pub old_snapshot: SnapshotMeta,
    pub new_snapshot: SnapshotMeta,
    pub delta_total_bytes: i64,
    pub items: Vec<SnapshotDiffItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuery {
    pub text: String,
    pub drive: Option<String>,
    pub extension: Option<String>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
    pub folder_prefix: Option<String>,
    pub modified_after: Option<i64>,
    pub modified_before: Option<i64>,
    pub dirs_only: bool,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultItem {
    pub name: String,
    pub path: String,
    pub size_logical: u64,
    pub size_allocated: u64,
    pub modified_utc: i64,
    pub is_dir: bool,
    pub extension: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub total_matches: usize,
    pub indexed_entries: usize,
    pub elapsed_us: u64,
    pub items: Vec<SearchResultItem>,
}

// --- F2 Cache Rules ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheRule {
    pub id: String,
    pub name: String,
    pub name_id: String,
    pub paths: Vec<String>,
    #[serde(default)]
    pub pattern: Option<String>,
    pub safety: String, // "safe" | "caution" | "never"
    pub category: String,
    pub description_id: String,
    pub description_en: String,
    pub note_id: String,
    pub note_en: String,
    pub method: String, // "files" | "recycle_bin" | "dism" | "info_official"
    #[serde(default)]
    pub official_command: Option<String>,
    #[serde(default)]
    pub process_names: Vec<String>,
    #[serde(default)]
    pub requires_admin: bool,
    #[serde(default)]
    pub linux_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OemSupportTemplate {
    pub vendor_match: String,
    pub name: String,
    pub url: String,
    pub domain: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HwidVendorRule {
    pub pattern: String,
    pub vendor: String,
    pub url: String,
    pub note_en: String,
    pub note_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChargeLimitHint {
    pub vendor_match: String,
    pub app_name: String,
    pub guide_en: String,
    pub guide_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RulesFile {
    pub version: String,
    pub updated: String,
    pub rules: Vec<CacheRule>,
    #[serde(default)]
    pub driver_allowlist: Vec<String>,
    #[serde(default)]
    pub oem_support_templates: Vec<OemSupportTemplate>,
    #[serde(default)]
    pub hwid_vendor_map: Vec<HwidVendorRule>,
    #[serde(default)]
    pub charge_limit_hints: Vec<ChargeLimitHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheAuditItem {
    pub rule: CacheRule,
    pub resolved_paths: Vec<String>,
    pub size_bytes: u64,
    pub file_count: u64,
    pub exists: bool,
    pub locked_process: Option<String>,
    pub access_denied: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheAuditReport {
    pub scanned_utc: i64,
    pub total_safe_bytes: u64,
    pub total_caution_bytes: u64,
    pub total_never_bytes: u64,
    pub rules_source: String, // "external" | "embedded"
    pub items: Vec<CacheAuditItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanPreviewItem {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanPreview {
    pub rule_id: String,
    pub total_files: usize,
    pub total_bytes: u64,
    pub sample_files: Vec<CleanPreviewItem>,
    pub truncated: bool,
    pub locked_process: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanResult {
    pub rule_id: String,
    pub deleted_count: usize,
    pub skipped_count: usize,
    pub freed_bytes: u64,
    pub errors: Vec<String>,
}

// --- F5 Battery ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryHistoryPoint {
    pub date: String,
    pub full_charge_mwh: u64,
    pub design_mwh: u64,
    pub health_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryReport {
    pub has_battery: bool,
    pub manufacturer: String,
    pub model_name: String,
    pub chemistry: String,
    pub design_capacity_mwh: u64,
    pub full_charge_capacity_mwh: u64,
    pub health_percent: f64,
    pub cycle_count: Option<u32>,
    pub status_tier: String, // "healthy" | "aging" | "attention" | "none"
    pub status_label_id: String,
    pub status_label_en: String,
    pub advice_id: String,
    pub advice_en: String,
    pub charge_percent: Option<f32>,
    pub is_charging: Option<bool>,
    pub history: Vec<BatteryHistoryPoint>,
    pub tracked_history: Vec<BatteryHistoryPoint>,
    pub drain_rate_mw: Option<i64>,
    pub estimated_runtime_text: Option<String>,
    pub note: Option<String>,
    pub report_utc: i64,
}

// --- F6 Hardware ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskSmartInfo {
    pub device_id: String,
    pub model: String,
    pub media_type: String,     // "SSD" | "NVMe" | "HDD" | "Unknown"
    pub interface_type: String,
    pub size_bytes: u64,
    pub status_tier: String,    // "good" | "caution" | "bad" | "unknown"
    pub temperature_c: Option<i32>,
    pub wear_percent: Option<u32>,
    pub reallocated_sectors: Option<u64>,
    pub pending_sectors: Option<u64>,
    pub uncorrectable_errors: Option<u64>,
    pub crc_errors: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub read_errors_total: Option<u64>,
    pub write_errors_total: Option<u64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventAnomaly {
    pub source: String,
    pub event_id: u32,
    pub count: u32,
    pub last_seen_utc: String,
    pub severity: String,       // "info" | "warning" | "critical"
    pub meaning_id: String,
    pub meaning_en: String,
    pub action_id: String,
    pub action_en: String,
    pub sample_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemBasicInfo {
    pub os_name: String,
    pub os_version: String,
    pub hostname: String,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub motherboard: String,
    pub bios_version: String,
    pub uptime_seconds: u64,
    pub is_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareReport {
    pub scanned_utc: i64,
    pub disks: Vec<DiskSmartInfo>,
    pub events: Vec<EventAnomaly>,
    pub system: SystemBasicInfo,
    pub is_admin: bool,
    pub note: Option<String>,
}

// --- F7 Windows Update ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateHistoryItem {
    pub kb: Option<String>,
    pub title: String,
    pub update_type: String, // "quality" | "feature" | "driver" | "definition" | "other"
    pub date_utc: String,
    pub result: String,      // "succeeded" | "failed" | "in_progress" | "other"
    pub support_url: Option<String>,
    pub summary_id: String,
    pub summary_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingUpdateItem {
    pub title: String,
    pub kb: Option<String>,
    pub is_downloaded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateImpactReport {
    pub scanned_utc: i64,
    pub windows_version: String,
    pub release_health_url: String,
    pub pending_reboot: bool,
    pub pending_updates: Vec<PendingUpdateItem>,
    pub history_90d: Vec<UpdateHistoryItem>,
    pub software_distribution_bytes: u64,
    pub winsxs_actual_bytes: Option<u64>,
    pub winsxs_reclaimable_bytes: Option<u64>,
    pub winsxs_cleanup_recommended: bool,
    pub winsxs_note: Option<String>,
    pub official_cleanup_command: String,
    pub disclaimer_id: String,
    pub disclaimer_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthScoreSummary {
    pub overall: u8,
    pub storage_score: u8,
    pub battery_score: Option<u8>,
    pub hardware_score: u8,
    pub update_score: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub version: String,
    pub os: String,
    pub is_admin: bool,
    pub data_dir: String,
    pub settings_path: String,
    pub index_path: String,
    pub index_size_bytes: u64,
}

// =========================================================================
// DiskSentry v2.0 Models (F9–F13 + Action Audit Log)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionLogEntry {
    pub timestamp_utc: i64,
    pub timestamp_local: String,
    pub category: String,   // "chkdsk" | "driver" | "battery" | "memory"
    pub command: String,
    pub result: String,     // "ok" | "blocked" | "scheduled" | "error"
    pub details: String,
}

// --- F9 Battery Care & Calibration Wizard ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryFinding {
    pub severity: String, // "info" | "warning" | "critical"
    pub code: String,
    pub title_en: String,
    pub title_id: String,
    pub detail_en: String,
    pub detail_id: String,
    pub action_en: String,
    pub action_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationState {
    pub active: bool,
    pub step: u8, // 0=idle, 1=prep, 2=charge_100, 3=discharge, 4=rest, 5=recharge_100, 6=verify
    pub started_utc: Option<i64>,
    pub step_started_utc: Option<i64>,
    pub baseline_health_pct: Option<f64>,
    pub baseline_full_mwh: Option<u64>,
    pub final_health_pct: Option<f64>,
    pub final_full_mwh: Option<u64>,
    pub completed_utc: Option<i64>,
    pub charge_limit_acknowledged: bool,
    pub notes: Vec<String>,
}

impl Default for CalibrationState {
    fn default() -> Self {
        Self {
            active: false,
            step: 0,
            started_utc: None,
            step_started_utc: None,
            baseline_health_pct: None,
            baseline_full_mwh: None,
            final_health_pct: None,
            final_full_mwh: None,
            completed_utc: None,
            charge_limit_acknowledged: false,
            notes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryCareReport {
    pub report: BatteryReport,
    pub care_tier: String, // "healthy" | "aging" | "worn" | "critical" | "none"
    pub oem_vendor: String,
    pub charge_limit_app: Option<String>,
    pub charge_limit_guide_en: Option<String>,
    pub charge_limit_guide_id: Option<String>,
    pub charge_limit_suspected: bool,
    pub findings: Vec<BatteryFinding>,
    pub calibration: CalibrationState,
    pub honest_note_en: String,
    pub honest_note_id: String,
}

// --- F10 Guided Disk Repair (chkdsk) ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskGateStatus {
    pub drive: String,
    pub filesystem: String,
    pub media_type: String,
    pub model: String,
    pub smart_tier: String,        // "good" | "caution" | "bad" | "unknown"
    pub health_status: String,     // "Healthy" | "Warning" | "Unhealthy" | "Unknown"
    pub is_dirty: Option<bool>,
    pub allow_scan: bool,
    pub allow_spotfix: bool,
    pub allow_offline_fix: bool,
    pub allow_full_sector_r: bool,
    pub gate_reason_en: String,
    pub gate_reason_id: String,
    pub estimated_duration_scan: String,
    pub estimated_duration_fix: String,
    pub estimated_duration_r: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChkdskRunResult {
    pub id: String,
    pub timestamp_utc: i64,
    pub timestamp_local: String,
    pub drive: String,
    pub mode: String, // "scan" | "spotfix" | "offlinescanandfix" | "f" | "r"
    pub command: String,
    pub exit_code: i32,
    pub scheduled_for_reboot: bool,
    pub summary_en: String,
    pub summary_id: String,
    pub next_step_en: String,
    pub next_step_id: String,
    pub raw_output: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChkdskEventEntry {
    pub source: String, // "Chkdsk" | "Wininit"
    pub timestamp_utc: String,
    pub event_id: u32,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskRepairOverview {
    pub scanned_utc: i64,
    pub gates: Vec<DiskGateStatus>,
    pub history: Vec<ChkdskRunResult>,
    pub recent_logs: Vec<ChkdskEventEntry>,
    pub is_admin: bool,
}

// --- F11 Official-Source Driver Assistant ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceDriverItem {
    pub instance_id: String,
    pub friendly_name: String,
    pub class_name: String,
    pub category: String, // "chipset" | "gpu" | "wifi" | "bluetooth" | "audio" | "camera" | "ethernet" | "card_reader" | "biometric" | "other"
    pub install_order: u8,
    pub manufacturer: String,
    pub hardware_ids: Vec<String>,
    pub primary_hwid: String,
    pub driver_version: Option<String>,
    pub driver_date: Option<String>,
    pub is_signed: Option<bool>,
    pub problem_code: u32, // CM_PROB code (0 = OK)
    pub problem_label_en: String,
    pub problem_label_id: String,
    pub status: String,    // "ok" | "missing" | "error" | "disabled" | "phantom" | "unsigned"
    pub suggested_source_label: String,
    pub suggested_source_type: String, // "oem" | "vendor" | "catalog"
    pub suggested_url: Option<String>,
    pub catalog_url: Option<String>,
    pub action_hint_en: String,
    pub action_hint_id: String,
    pub is_completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverCenterReport {
    pub scanned_utc: i64,
    pub duration_ms: u64,
    pub oem_manufacturer: String,
    pub system_model: String,
    pub oem_support_url: Option<String>,
    pub total_devices: usize,
    pub issue_count: usize,
    pub unsigned_count: usize,
    pub allowlist: Vec<String>,
    pub devices: Vec<DeviceDriverItem>,
    pub restore_point_created_utc: Option<i64>,
    pub backup_folder: Option<String>,
    pub is_admin: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DriverProgressStore {
    pub completed_instance_ids: Vec<String>,
    pub last_backup_folder: Option<String>,
    pub last_restore_point_utc: Option<i64>,
}

// --- F12 Sensors, Temperatures & Fans ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReading {
    pub id: String,
    pub label: String,
    pub category: String, // "disk" | "thermal_zone" | "battery" | "cpu" | "gpu" | "fan"
    pub value: f64,
    pub unit: String,     // "°C" | "RPM"
    pub threshold_warn: Option<f64>,
    pub status: String,   // "normal" | "warm" | "hot"
    pub source: String,   // "SMART" | "WMI" | "LibreHardwareMonitor"
    pub peak_session: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorReport {
    pub scanned_utc: i64,
    pub readings: Vec<SensorReading>,
    pub lhm_detected: bool,
    pub lhm_note_en: String,
    pub lhm_note_id: String,
    pub history_peaks: Vec<SensorPeakPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorPeakPoint {
    pub timestamp_local: String,
    pub sensor_id: String,
    pub label: String,
    pub peak_c: f64,
}

// --- F13 Memory Diagnostics & Full Inventory Export ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryDiagResult {
    pub timestamp_utc: String,
    pub event_id: u32,
    pub status: String, // "passed" | "failed" | "unknown"
    pub summary_en: String,
    pub summary_id: String,
    pub raw_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryReport {
    pub scanned_utc: i64,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub recommended: bool,
    pub recommendation_reason_en: String,
    pub recommendation_reason_id: String,
    pub last_results: Vec<MemoryDiagResult>,
    pub memtest86_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FullInventoryReport {
    pub generated_local: String,
    pub system: SystemBasicInfo,
    pub oem_manufacturer: String,
    pub system_model: String,
    pub disks: Vec<DiskSmartInfo>,
    pub battery: Option<BatteryReport>,
    pub key_drivers: Vec<DeviceDriverItem>,
}
