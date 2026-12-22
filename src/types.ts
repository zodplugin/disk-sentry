export type Language = "id" | "en";
export type ThemeMode = "system" | "dark" | "light";
export type TabId = "summary" | "storage" | "cache" | "health" | "update";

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
