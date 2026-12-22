export type Language = "id" | "en";
export type ThemeMode = "system" | "dark" | "light";
export type TabId = "summary" | "storage" | "cache" | "health" | "drivers" | "system" | "update";

export interface AppSettings {
  language: Language;
  theme: ThemeMode;
  battery_healthy_min: number;
  battery_aging_min: number;
  stale_days: number;
  max_snapshots: number;
  max_index_mb: number;
  traceless_mode: boolean;
  default_drives: string[];
  portable_mode: boolean;
}

export interface AppInfo {
  version: string;
  os: string;
  is_admin: boolean;
  data_dir: string;
  settings_path: string;
  index_path: string;
  index_size_bytes: number;
}

export interface DriveInfo {
  letter: string;
  label: string;
  filesystem: string;
  total_bytes: number;
  free_bytes: number;
  used_bytes: number;
  is_removable: boolean;
}

export interface ScanProgress {
  drive: string;
  method: string;
  entries_scanned: number;
  bytes_scanned: number;
  elapsed_ms: number;
  is_running: boolean;
  is_paused: boolean;
  is_cancelled: boolean;
  current_path: string;
  notice: string | null;
}

export interface SnapshotMeta {
  id: number;
  drive: string;
  created_utc: number;
  created_local: string;
  method: string;
  total_files: number;
  total_dirs: number;
  total_logical_bytes: number;
  total_allocated_bytes: number;
  duration_ms: number;
  is_partial: boolean;
  notice: string | null;
}

export interface FolderSizeItem {
  path: string;
  name: string;
  size_logical: number;
  size_allocated: number;
  file_count: number;
  percent_of_drive: number;
}

export interface FileSizeItem {
  path: string;
  name: string;
  extension: string;
  size_logical: number;
  size_allocated: number;
  modified_utc: number;
  accessed_utc: number;
  percent_of_drive: number;
}

export interface ExtensionStat {
  extension: string;
  file_count: number;
  total_bytes: number;
  percent: number;
}

export interface TreemapNode {
  name: string;
  path: string;
  size: number;
  is_dir: boolean;
  file_count: number;
  children: TreemapNode[];
}

export interface DriveAnalysis {
  snapshot: SnapshotMeta;
  top_folders: FolderSizeItem[];
  top_files: FileSizeItem[];
  extensions: ExtensionStat[];
  profile_breakdown: FolderSizeItem[];
  treemap: TreemapNode;
}

export interface DuplicateGroup {
  hash: string;
  file_size: number;
  wasted_bytes: number;
  files: string[];
}

export interface SnapshotDiffItem {
  path: string;
  is_dir: boolean;
  old_bytes: number;
  new_bytes: number;
  delta_bytes: number;
  status: "new" | "grown" | "shrunk" | "removed";
}

export interface SnapshotDiffResult {
  old_snapshot: SnapshotMeta;
  new_snapshot: SnapshotMeta;
  delta_total_bytes: number;
  items: SnapshotDiffItem[];
}

export interface SearchQuery {
  text: string;
  drive: string | null;
  extension: string | null;
  min_size: number | null;
  max_size: number | null;
  folder_prefix: string | null;
  modified_after: number | null;
  modified_before: number | null;
  dirs_only: boolean;
  limit: number;
}

export interface SearchResultItem {
  name: string;
  path: string;
  size_logical: number;
  size_allocated: number;
  modified_utc: number;
  is_dir: boolean;
  extension: string;
}

export interface SearchResponse {
  total_matches: number;
  indexed_entries: number;
  elapsed_us: number;
  items: SearchResultItem[];
}

export interface CacheRule {
  id: string;
  name: string;
  name_id: string;
  paths: string[];
  pattern?: string | null;
  safety: "safe" | "caution" | "never";
  category: string;
  description_id: string;
  description_en: string;
  note_id: string;
  note_en: string;
  method: "files" | "recycle_bin" | "dism" | "info_official";
  official_command?: string | null;
  process_names: string[];
  requires_admin: boolean;
  linux_paths: string[];
}

export interface CacheAuditItem {
  rule: CacheRule;
  resolved_paths: string[];
  size_bytes: number;
  file_count: number;
  exists: boolean;
  locked_process: string | null;
  access_denied: boolean;
}

export interface CacheAuditReport {
  scanned_utc: number;
  total_safe_bytes: number;
  total_caution_bytes: number;
  total_never_bytes: number;
  rules_source: string;
  items: CacheAuditItem[];
}

export interface CleanPreviewItem {
  path: string;
  size_bytes: number;
}

export interface CleanPreview {
  rule_id: string;
  total_files: number;
  total_bytes: number;
  sample_files: CleanPreviewItem[];
  truncated: boolean;
  locked_process: string | null;
  warnings: string[];
}

export interface CleanResult {
  rule_id: string;
  deleted_count: number;
  skipped_count: number;
  freed_bytes: number;
  errors: string[];
}

export interface BatteryHistoryPoint {
  date: string;
  full_charge_mwh: number;
  design_mwh: number;
  health_percent: number;
}

export interface BatteryReport {
  has_battery: boolean;
  manufacturer: string;
  model_name: string;
  chemistry: string;
  design_capacity_mwh: number;
  full_charge_capacity_mwh: number;
  health_percent: number;
  cycle_count: number | null;
  status_tier: "healthy" | "aging" | "attention" | "none";
  status_label_id: string;
  status_label_en: string;
  advice_id: string;
  advice_en: string;
  charge_percent: number | null;
  is_charging: boolean | null;
  history: BatteryHistoryPoint[];
  tracked_history: BatteryHistoryPoint[];
  drain_rate_mw: number | null;
  estimated_runtime_text: string | null;
  note: string | null;
  report_utc: number;
}

export interface DiskSmartInfo {
  device_id: string;
  model: string;
  media_type: string;
  interface_type: string;
  size_bytes: number;
  status_tier: "good" | "caution" | "bad" | "unknown";
  temperature_c: number | null;
  wear_percent: number | null;
  reallocated_sectors: number | null;
  pending_sectors: number | null;
  uncorrectable_errors: number | null;
  crc_errors: number | null;
  power_on_hours: number | null;
  read_errors_total: number | null;
  write_errors_total: number | null;
  note: string | null;
}

export interface EventAnomaly {
  source: string;
  event_id: number;
  count: number;
  last_seen_utc: string;
  severity: "info" | "warning" | "critical";
  meaning_id: string;
  meaning_en: string;
  action_id: string;
  action_en: string;
  sample_message: string;
}

export interface SystemBasicInfo {
  os_name: string;
  os_version: string;
  hostname: string;
  cpu_model: string;
  cpu_cores: number;
  total_ram_bytes: number;
  available_ram_bytes: number;
  motherboard: string;
  bios_version: string;
  uptime_seconds: number;
  is_admin: boolean;
}

export interface HardwareReport {
  scanned_utc: number;
  disks: DiskSmartInfo[];
  events: EventAnomaly[];
  system: SystemBasicInfo;
  is_admin: boolean;
  note: string | null;
}

export interface UpdateHistoryItem {
  kb: string | null;
  title: string;
  update_type: "quality" | "feature" | "driver" | "definition" | "other";
  date_utc: string;
  result: "succeeded" | "failed" | "in_progress" | "other";
  support_url: string | null;
  summary_id: string;
  summary_en: string;
}

export interface PendingUpdateItem {
  title: string;
  kb: string | null;
  is_downloaded: boolean;
}

export interface UpdateImpactReport {
  scanned_utc: number;
  windows_version: string;
  release_health_url: string;
  pending_reboot: boolean;
  pending_updates: PendingUpdateItem[];
  history_90d: UpdateHistoryItem[];
  software_distribution_bytes: number;
  winsxs_actual_bytes: number | null;
  winsxs_reclaimable_bytes: number | null;
  winsxs_cleanup_recommended: boolean;
  winsxs_note: string | null;
  official_cleanup_command: string;
  disclaimer_id: string;
  disclaimer_en: string;
}

export interface HealthScoreSummary {
  overall: number;
  storage_score: number;
  battery_score: number | null;
  hardware_score: number;
  update_score: number;
}

// --- DiskSentry v2.0 Types (F9–F13 + Action Log) ---

export interface ActionLogEntry {
  timestamp_utc: number;
  timestamp_local: string;
  category: string;
  command: string;
  result: string;
  details: string;
}

export interface BatteryFinding {
  severity: "info" | "warning" | "critical";
  code: string;
  title_en: string;
  title_id: string;
  detail_en: string;
  detail_id: string;
  action_en: string;
  action_id: string;
}

export interface CalibrationState {
  active: boolean;
  step: number;
  started_utc: number | null;
  step_started_utc: number | null;
  baseline_health_pct: number | null;
  baseline_full_mwh: number | null;
  final_health_pct: number | null;
  final_full_mwh: number | null;
  completed_utc: number | null;
  charge_limit_acknowledged: boolean;
  notes: string[];
}

export interface BatteryCareReport {
  report: BatteryReport;
  care_tier: "healthy" | "aging" | "worn" | "critical" | "none";
  oem_vendor: string;
  charge_limit_app: string | null;
  charge_limit_guide_en: string | null;
  charge_limit_guide_id: string | null;
  charge_limit_suspected: boolean;
  findings: BatteryFinding[];
  calibration: CalibrationState;
  honest_note_en: string;
  honest_note_id: string;
}

export interface DiskGateStatus {
  drive: string;
  filesystem: string;
  media_type: string;
  model: string;
  smart_tier: "good" | "caution" | "bad" | "unknown";
  health_status: string;
  is_dirty: boolean | null;
  allow_scan: boolean;
  allow_spotfix: boolean;
  allow_offline_fix: boolean;
  allow_full_sector_r: boolean;
  gate_reason_en: string;
  gate_reason_id: string;
  estimated_duration_scan: string;
  estimated_duration_fix: string;
  estimated_duration_r: string;
}

export interface ChkdskRunResult {
  id: string;
  timestamp_utc: number;
  timestamp_local: string;
  drive: string;
  mode: string;
  command: string;
  exit_code: number;
  scheduled_for_reboot: boolean;
  summary_en: string;
  summary_id: string;
  next_step_en: string;
  next_step_id: string;
  raw_output: string;
}

export interface ChkdskEventEntry {
  source: string;
  timestamp_utc: string;
  event_id: number;
  summary: string;
}

export interface DiskRepairOverview {
  scanned_utc: number;
  gates: DiskGateStatus[];
  history: ChkdskRunResult[];
  recent_logs: ChkdskEventEntry[];
  is_admin: boolean;
}

export interface DeviceDriverItem {
  instance_id: string;
  friendly_name: string;
  class_name: string;
  category: string;
  install_order: number;
  manufacturer: string;
  hardware_ids: string[];
  primary_hwid: string;
  driver_version: string | null;
  driver_date: string | null;
  is_signed: boolean | null;
  problem_code: number;
  problem_label_en: string;
  problem_label_id: string;
  status: "ok" | "missing" | "error" | "disabled" | "phantom" | "unsigned";
  suggested_source_label: string;
  suggested_source_type: "oem" | "vendor" | "catalog";
  suggested_url: string | null;
  catalog_url: string | null;
  action_hint_en: string;
  action_hint_id: string;
  is_completed: boolean;
}

export interface DriverCenterReport {
  scanned_utc: number;
  duration_ms: number;
  oem_manufacturer: string;
  system_model: string;
  oem_support_url: string | null;
  total_devices: number;
  issue_count: number;
  unsigned_count: number;
  allowlist: string[];
  devices: DeviceDriverItem[];
  restore_point_created_utc: number | null;
  backup_folder: string | null;
  is_admin: boolean;
  note: string | null;
}

export interface DriverProgressStore {
  completed_instance_ids: string[];
  last_backup_folder: string | null;
  last_restore_point_utc: number | null;
}

export interface SensorReading {
  id: string;
  label: string;
  category: string;
  value: number;
  unit: string;
  threshold_warn: number | null;
  status: "normal" | "warm" | "hot";
  source: string;
  peak_session: number;
}

export interface SensorPeakPoint {
  timestamp_local: string;
  sensor_id: string;
  label: string;
  peak_c: number;
}

export interface SensorReport {
  scanned_utc: number;
  readings: SensorReading[];
  lhm_detected: boolean;
  lhm_note_en: string;
  lhm_note_id: string;
  history_peaks: SensorPeakPoint[];
}

export interface MemoryDiagResult {
  timestamp_utc: string;
  event_id: number;
  status: "passed" | "failed" | "unknown";
  summary_en: string;
  summary_id: string;
  raw_message: string;
}

export interface MemoryReport {
  scanned_utc: number;
  total_ram_bytes: number;
  available_ram_bytes: number;
  recommended: boolean;
  recommendation_reason_en: string;
  recommendation_reason_id: string;
  last_results: MemoryDiagResult[];
  memtest86_url: string;
}
