import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import type {
  ActionLogEntry,
  AppInfo,
  AppSettings,
  BatteryCareReport,
  BatteryReport,
  CacheAuditReport,
  CalibrationState,
  ChkdskRunResult,
  CleanPreview,
  CleanResult,
  DiskRepairOverview,
  DriveAnalysis,
  DriveInfo,
  DriverCenterReport,
  DriverProgressStore,
  DuplicateGroup,
  FileSizeItem,
  HardwareReport,
  HealthScoreSummary,
  MemoryReport,
  ScanProgress,
  SearchQuery,
  SearchResponse,
  SensorReport,
  SnapshotDiffResult,
  SnapshotMeta,
  TreemapNode,
  UpdateImpactReport,
} from "./types";

export const api = {
  getAppInfo: () => invoke<AppInfo>("get_app_info"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (newSettings: AppSettings) => invoke<void>("update_settings", { newSettings }),
  listDrives: () => invoke<DriveInfo[]>("list_drives"),
  relaunchAdmin: () => invoke<void>("relaunch_admin"),

  getScanProgress: () => invoke<ScanProgress>("get_scan_progress"),
  cancelScan: () => invoke<void>("cancel_scan"),
  togglePauseScan: () => invoke<boolean>("toggle_pause_scan"),
  scanDrive: (drive: string) => invoke<DriveAnalysis>("scan_drive_cmd", { drive }),

  listSnapshots: (drive?: string) => invoke<SnapshotMeta[]>("list_snapshots", { drive: drive ?? null }),
  loadSnapshot: (snapshotId: number) => invoke<DriveAnalysis>("load_snapshot_cmd", { snapshotId }),
  getTreemapSubtree: (drive: string, focusPath: string) =>
    invoke<TreemapNode>("get_treemap_subtree", { drive, focusPath }),

  searchFiles: (query: SearchQuery) => invoke<SearchResponse>("search_files", { query }),
  findDuplicates: (drive: string, folderFilter: string | null, minSizeMb: number) =>
    invoke<DuplicateGroup[]>("find_duplicates_cmd", { drive, folderFilter, minSizeMb }),
  findStaleFiles: (drive: string, days: number) =>
    invoke<FileSizeItem[]>("find_stale_files_cmd", { drive, days }),
  compareSnapshots: (oldId: number, newId: number) =>
    invoke<SnapshotDiffResult>("compare_snapshots_cmd", { oldId, newId }),

  auditCaches: () => invoke<CacheAuditReport>("audit_caches_cmd"),
  previewClean: (ruleId: string) => invoke<CleanPreview>("preview_clean_cmd", { ruleId }),
  executeClean: (ruleId: string) => invoke<CleanResult>("execute_clean_cmd", { ruleId }),

  revealPath: (path: string) => invoke<void>("reveal_path", { path }),
  deleteFileToTrash: (path: string) => invoke<DriveAnalysis | null>("delete_file_to_trash", { path }),

  getBatteryReport: () => invoke<BatteryReport>("get_battery_report_cmd"),
  probeHardware: () => invoke<HardwareReport>("probe_hardware_cmd"),
  probeUpdates: (runDism: boolean) => invoke<UpdateImpactReport>("probe_updates_cmd", { runDism }),
  runDismCleanup: () => invoke<string>("run_dism_cleanup_cmd"),

  getHealthScore: () => invoke<HealthScoreSummary>("get_health_score"),
  getTextSummary: () => invoke<string>("get_text_summary"),

  // v2.0 F9 Battery Care & Calibration
  getBatteryCare: () => invoke<BatteryCareReport>("get_battery_care_cmd"),
  updateCalibration: (action: string, chargeLimitAck?: boolean) =>
    invoke<CalibrationState>("update_calibration_cmd", {
      action,
      chargeLimitAck: chargeLimitAck ?? null,
    }),

  // v2.0 F10 Guided Disk Repair
  getDiskRepairOverview: () => invoke<DiskRepairOverview>("get_disk_repair_overview_cmd"),
  runChkdsk: (drive: string, mode: string, backupConfirmed: boolean) =>
    invoke<ChkdskRunResult>("run_chkdsk_cmd", { drive, mode, backupConfirmed }),

  // v2.0 F11 Official-Source Driver Center
  scanDriverCenter: () => invoke<DriverCenterReport>("scan_driver_center_cmd"),
  toggleDriverCompleted: (instanceId: string, completed: boolean) =>
    invoke<DriverProgressStore>("toggle_driver_completed_cmd", { instanceId, completed }),
  enableDevice: (instanceId: string) => invoke<string>("enable_device_cmd", { instanceId }),
  createRestorePoint: () => invoke<string>("create_restore_point_cmd"),
  async backupDriversDialog() {
    const folder = await open({ directory: true, multiple: false, title: "Select Driver Backup Folder" });
    if (typeof folder === "string" && folder.length > 0) {
      return invoke<string>("backup_drivers_cmd", { destDir: folder });
    }
    return null;
  },

  // v2.0 F12 Sensors
  readSensors: () => invoke<SensorReport>("read_sensors_cmd"),

  // v2.0 F13 Memory Diagnostics & Inventory Export
  getMemoryReport: () => invoke<MemoryReport>("get_memory_report_cmd"),
  launchMemoryDiagnostic: () => invoke<void>("launch_memory_diagnostic_cmd"),
  async exportInventoryDialog() {
    const target = await save({
      defaultPath: `DiskSentry-Inventory-${new Date().toISOString().slice(0, 10)}.json`,
      filters: [{ name: "JSON Inventory", extensions: ["json"] }],
    });
    if (target) {
      await invoke<void>("export_full_inventory_cmd", { path: target });
      return target;
    }
    return null;
  },
  getActionLog: () => invoke<ActionLogEntry[]>("get_action_log_cmd"),

  async exportHtmlDialog() {
    const target = await save({
      defaultPath: `DiskSentry-Report-${new Date().toISOString().slice(0, 10)}.html`,
      filters: [{ name: "HTML Report", extensions: ["html"] }],
    });
    if (target) {
      await invoke<void>("export_report_html", { path: target });
      return target;
    }
    return null;
  },

  async exportCsvDialog() {
    const target = await save({
      defaultPath: `DiskSentry-Storage-${new Date().toISOString().slice(0, 10)}.csv`,
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (target) {
      await invoke<void>("export_report_csv", { path: target });
      return target;
    }
    return null;
  },

  async openExternal(url: string) {
    try {
      await openUrl(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  },
};
