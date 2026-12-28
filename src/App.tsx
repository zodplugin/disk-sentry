import { useEffect, useState } from "react";
import {
  Activity,
  Copy,
  Cpu,
  Download,
  HardDrive,
  LayoutDashboard,
  Pause,
  Play,
  RefreshCw,
  Settings,
  Shield,
  ShieldCheck,
  Sparkles,
  Square,
  Thermometer,
  Trash2,
} from "lucide-react";
import { api } from "./api";
import type {
  ActionLogEntry,
  AppInfo,
  AppSettings,
  BatteryCareReport,
  BatteryReport,
  CacheAuditItem,
  CacheAuditReport,
  CleanPreview,
  DiskRepairOverview,
  DriveAnalysis,
  DriveInfo,
  DriverCenterReport,
  HardwareReport,
  HealthScoreSummary,
  MemoryReport,
  ScanProgress,
  SensorReport,
  SnapshotMeta,
  TabId,
  UpdateImpactReport,
} from "./types";
import { T, formatBytes } from "./i18n";
import { SummaryTab } from "./components/SummaryTab";
import { StorageTab } from "./components/StorageTab";
import { CacheTab } from "./components/CacheTab";
import { HealthTab } from "./components/HealthTab";
import { DriversTab } from "./components/DriversTab";
import { SystemTab } from "./components/SystemTab";
import { UpdateTab } from "./components/UpdateTab";
import { ConfirmCleanModal } from "./components/ConfirmCleanModal";
import { SettingsModal } from "./components/SettingsModal";

const DEFAULT_SETTINGS: AppSettings = {
  language: "en",
  theme: "system",
  battery_healthy_min: 90,
  battery_aging_min: 80,
  stale_days: 180,
  max_snapshots: 5,
  max_index_mb: 100,
  traceless_mode: false,
  default_drives: ["C:", "D:"],
  portable_mode: true,
};

export default function App() {
  const [tab, setTab] = useState<TabId>("summary");
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [appInfo, setAppInfo] = useState<AppInfo | null>(null);
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [selectedDrives, setSelectedDrives] = useState<string[]>([]);
  const [snapshots, setSnapshots] = useState<SnapshotMeta[]>([]);
  const [analysis, setAnalysis] = useState<DriveAnalysis | null>(null);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);

  const [cache, setCache] = useState<CacheAuditReport | null>(null);
  const [cacheLoading, setCacheLoading] = useState(false);

  const [battery, setBattery] = useState<BatteryReport | null>(null);
  const [batteryCare, setBatteryCare] = useState<BatteryCareReport | null>(null);
  const [hardware, setHardware] = useState<HardwareReport | null>(null);
  const [diskRepair, setDiskRepair] = useState<DiskRepairOverview | null>(null);
  const [healthLoading, setHealthLoading] = useState(false);

  const [drivers, setDrivers] = useState<DriverCenterReport | null>(null);
  const [driversLoading, setDriversLoading] = useState(false);

  const [sensors, setSensors] = useState<SensorReport | null>(null);
  const [memory, setMemory] = useState<MemoryReport | null>(null);
  const [actionLog, setActionLog] = useState<ActionLogEntry[]>([]);
  const [systemLoading, setSystemLoading] = useState(false);

  const [updates, setUpdates] = useState<UpdateImpactReport | null>(null);
  const [updateLoading, setUpdateLoading] = useState(false);

  const [score, setScore] = useState<HealthScoreSummary | null>(null);

  // Modals & toast
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [cleanModal, setCleanModal] = useState<{
    item: CacheAuditItem;
    preview: CleanPreview;
  } | null>(null);
  const [cleaning, setCleaning] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const lang = settings.language;

  const notify = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3800);
  };

  // Apply light/dark theme following Windows/OS preference when theme === "system"
  useEffect(() => {
    const apply = () => {
      const root = document.documentElement;
      const dark =
        settings.theme === "dark" ||
        (settings.theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches);
      root.classList.toggle("dark", dark);
    };
    apply();
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    mq.addEventListener("change", apply);
    return () => mq.removeEventListener("change", apply);
  }, [settings.theme]);

  // Initial load: settings, drives, app info, and last saved snapshot (< 2s instant reopen!)
  useEffect(() => {
    (async () => {
      try {
        const [st, info, drv, snaps] = await Promise.all([
          api.getSettings(),
          api.getAppInfo(),
          api.listDrives(),
          api.listSnapshots(),
        ]);
        setSettings(st);
        setAppInfo(info);
        setDrives(drv);
        setSelectedDrives(
          drv.filter((d) => st.default_drives.includes(d.letter)).map((d) => d.letter)
        );
        if (drv.length > 0 && st.default_drives.every((dl) => !drv.some((d) => d.letter === dl))) {
          setSelectedDrives([drv[0].letter]);
        }
        setSnapshots(snaps);
        if (snaps.length > 0) {
          const loaded = await api.loadSnapshot(snaps[0].id);
          setAnalysis(loaded);
        }
        const sc = await api.getHealthScore();
        setScore(sc);
      } catch (e) {
        notify(String(e));
      }
    })();
  }, []);

  // Poll scan progress while scanning
  useEffect(() => {
    if (!scanProgress?.is_running) return;
    const id = setInterval(async () => {
      try {
        const p = await api.getScanProgress();
        setScanProgress(p);
      } catch {
        // ignore poll error
      }
    }, 220);
    return () => clearInterval(id);
  }, [scanProgress?.is_running]);

  const refreshScore = async () => {
    try {
      setScore(await api.getHealthScore());
    } catch {
      // ignore
    }
  };

  const handleScanSingle = async (drive: string) => {
    setScanProgress({
      drive,
      method: "mft",
      entries_scanned: 0,
      bytes_scanned: 0,
      elapsed_ms: 0,
      is_running: true,
      is_paused: false,
      is_cancelled: false,
      current_path: drive,
      notice: null,
    });
    try {
      const res = await api.scanDrive(drive);
      setAnalysis(res);
      const snaps = await api.listSnapshots();
      setSnapshots(snaps);
      setTab("storage");
      notify(
        lang === "id"
          ? `Selesai memindai ${drive} dalam ${(res.snapshot.duration_ms / 1000).toFixed(2)} detik.`
          : `Finished scanning ${drive} in ${(res.snapshot.duration_ms / 1000).toFixed(2)}s.`
      );
      await refreshScore();
    } catch (e) {
      notify(String(e));
    } finally {
      setScanProgress((p) => (p ? { ...p, is_running: false } : null));
      setAppInfo(await api.getAppInfo().catch(() => appInfo));
    }
  };

  const handleScanSelected = async () => {
    for (const d of selectedDrives) {
      await handleScanSingle(d);
    }
  };

  const handleAuditCache = async () => {
    setCacheLoading(true);
    try {
      const rep = await api.auditCaches();
      setCache(rep);
    } catch (e) {
      notify(String(e));
    } finally {
      setCacheLoading(false);
    }
  };

  const handleCheckHealth = async () => {
    setHealthLoading(true);
    try {
      const [bc, h, dr, log] = await Promise.all([
        api.getBatteryCare(),
        api.probeHardware(),
        api.getDiskRepairOverview(),
        api.getActionLog(),
      ]);
      setBatteryCare(bc);
      setBattery(bc.report);
      setHardware(h);
      setDiskRepair(dr);
      setActionLog(log);
      await refreshScore();
    } catch (e) {
      notify(String(e));
    } finally {
      setHealthLoading(false);
    }
  };

  const handleScanDrivers = async () => {
    setDriversLoading(true);
    try {
      const [rep, log] = await Promise.all([api.scanDriverCenter(), api.getActionLog()]);
      setDrivers(rep);
      setActionLog(log);
    } catch (e) {
      notify(String(e));
    } finally {
      setDriversLoading(false);
    }
  };

  const handleRefreshSystem = async () => {
    setSystemLoading(true);
    try {
      const [sn, mem, log] = await Promise.all([
        api.readSensors(),
        api.getMemoryReport(),
        api.getActionLog(),
      ]);
      setSensors(sn);
      setMemory(mem);
      setActionLog(log);
    } catch (e) {
      notify(String(e));
    } finally {
      setSystemLoading(false);
    }
  };

  const handleCheckUpdates = async (runDism: boolean) => {
    setUpdateLoading(true);
    try {
      const u = await api.probeUpdates(runDism);
      setUpdates(u);
      await refreshScore();
    } catch (e) {
      notify(String(e));
    } finally {
      setUpdateLoading(false);
    }
  };

  const handleRunAllChecks = async () => {
    notify(lang === "id" ? "Memeriksa semua modul v2.0..." : "Running full v2.0 health check...");
    await Promise.allSettled([
      handleAuditCache(),
      handleCheckHealth(),
      handleScanDrivers(),
      handleRefreshSystem(),
      handleCheckUpdates(false),
    ]);
    notify(lang === "id" ? "Pemeriksaan kesehatan lengkap selesai." : "Full health check completed.");
  };

  const handlePreviewClean = async (item: CacheAuditItem) => {
    try {
      const preview = await api.previewClean(item.rule.id);
      setCleanModal({ item, preview });
    } catch (e) {
      notify(String(e));
    }
  };

  const handleConfirmClean = async () => {
    if (!cleanModal) return;
    setCleaning(true);
    try {
      const res = await api.executeClean(cleanModal.item.rule.id);
      setCleanModal(null);
      notify(
        lang === "id"
          ? `Dibersihkan ${res.deleted_count} berkas (${formatBytes(res.freed_bytes)}), dilewati ${res.skipped_count}.`
          : `Cleaned ${res.deleted_count} files (${formatBytes(res.freed_bytes)}), skipped ${res.skipped_count}.`
      );
      await handleAuditCache();
    } catch (e) {
      notify(String(e));
    } finally {
      setCleaning(false);
    }
  };

  const handleCopySummary = async () => {
    try {
      const txt = await api.getTextSummary();
      await navigator.clipboard.writeText(txt);
      notify(T[lang].copied);
    } catch (e) {
      notify(String(e));
    }
  };

  const handleRunDismCleanup = async () => {
    const ok = window.confirm(
      lang === "id"
        ? "Jalankan perintah resmi Microsoft:\n\nDISM /Online /Cleanup-Image /StartComponentCleanup\n\nProses ini dapat memakan beberapa menit."
        : "Run official Microsoft command:\n\nDISM /Online /Cleanup-Image /StartComponentCleanup\n\nThis may take several minutes."
    );
    if (!ok) return;
    setUpdateLoading(true);
    try {
      await api.runDismCleanup();
      notify(lang === "id" ? "DISM StartComponentCleanup selesai." : "DISM StartComponentCleanup completed.");
      await handleCheckUpdates(true);
    } catch (e) {
      notify(String(e));
    } finally {
      setUpdateLoading(false);
    }
  };

  const navItems: { id: TabId; label: string; icon: typeof LayoutDashboard }[] = [
    { id: "summary", label: T[lang].tabs.summary, icon: LayoutDashboard },
    { id: "storage", label: T[lang].tabs.storage, icon: HardDrive },
    { id: "cache", label: T[lang].tabs.cache, icon: Trash2 },
    { id: "health", label: T[lang].tabs.health, icon: Activity },
    { id: "drivers", label: T[lang].tabs.drivers, icon: Cpu },
    { id: "system", label: T[lang].tabs.system, icon: Thermometer },
    { id: "update", label: T[lang].tabs.update, icon: RefreshCw },
  ];

  return (
    <div className="flex h-full w-full bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
      {/* Sidebar */}
      <aside className="flex w-60 shrink-0 flex-col border-r border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900">
        <div className="flex items-center gap-3 border-b border-slate-200 px-4 py-4 dark:border-slate-800">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-blue-600 to-emerald-500 text-white shadow">
            <Shield className="h-5 w-5" />
          </div>
          <div>
            <div className="text-sm font-bold tracking-tight">DiskSentry</div>
            <div className="text-[11px] text-slate-500 dark:text-slate-400">v{appInfo?.version ?? "2.0.0"}</div>
          </div>
        </div>

        <nav className="flex-1 space-y-1 p-3">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setTab(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm font-medium transition ${
                  active
                    ? "bg-blue-600 text-white shadow-sm"
                    : "text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
                }`}
              >
                <Icon className="h-4 w-4" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        <div className="border-t border-slate-200 p-3 space-y-2 dark:border-slate-800">
          <button
            onClick={handleCopySummary}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            <Copy className="h-3.5 w-3.5" />
            {T[lang].copyReport}
          </button>
          <button
            onClick={async () => {
              try {
                const p = await api.exportHtmlDialog();
                if (p) notify(`Saved: ${p}`);
              } catch (e) {
                notify(String(e));
              }
            }}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            <Download className="h-3.5 w-3.5" />
            {T[lang].exportHtml}
          </button>
          <button
            onClick={async () => {
              try {
                const p = await api.exportCsvDialog();
                if (p) notify(`Saved: ${p}`);
              } catch (e) {
                notify(String(e));
              }
            }}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            <Download className="h-3.5 w-3.5" />
            {T[lang].exportCsv}
          </button>
          <button
            onClick={() => setSettingsOpen(true)}
            className="flex w-full items-center gap-2 rounded-lg px-3 py-1.5 text-xs font-medium text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800"
          >
            <Settings className="h-3.5 w-3.5" />
            {T[lang].settings}
          </button>

          <div className="pt-2 border-t border-slate-200 dark:border-slate-800 space-y-1 text-[10px] text-slate-500">
            <div className="flex items-center gap-1.5">
              <ShieldCheck
                className={`h-3.5 w-3.5 ${appInfo?.is_admin ? "text-emerald-500" : "text-amber-500"}`}
              />
              <span className="font-medium">
                {appInfo?.is_admin ? T[lang].adminActive : T[lang].standardMode}
              </span>
            </div>
            <div className="flex items-center gap-1">
              <Sparkles className="h-3 w-3 text-blue-400" />
              <span>{T[lang].offlineBadge}</span>
            </div>
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 flex flex-col min-w-0 overflow-hidden">
        {/* Live Scan Progress Bar */}
        {scanProgress?.is_running && (
          <div className="flex items-center justify-between gap-4 border-b border-blue-200 bg-blue-50 px-5 py-2 text-xs text-blue-900 dark:border-blue-900 dark:bg-blue-950/60 dark:text-blue-200">
            <div className="min-w-0 flex-1">
              <div className="font-semibold tabular-nums">
                {T[lang].scanning} {scanProgress.drive} ({scanProgress.method.toUpperCase()}) ·{" "}
                {scanProgress.entries_scanned.toLocaleString()} {lang === "id" ? "entri" : "entries"} ·{" "}
                {formatBytes(scanProgress.bytes_scanned)} ·{" "}
                {(scanProgress.elapsed_ms / 1000).toFixed(1)}s
              </div>
              <div className="truncate font-mono text-[11px] opacity-80">
                {scanProgress.current_path}
              </div>
            </div>
            <div className="flex shrink-0 gap-1.5">
              <button
                onClick={() => api.togglePauseScan()}
                className="inline-flex items-center gap-1 rounded bg-white px-2 py-1 font-medium text-blue-700 shadow-sm dark:bg-slate-800 dark:text-blue-300"
              >
                {scanProgress.is_paused ? <Play className="h-3 w-3" /> : <Pause className="h-3 w-3" />}
                {scanProgress.is_paused ? T[lang].resume : T[lang].pause}
              </button>
              <button
                onClick={() => api.cancelScan()}
                className="inline-flex items-center gap-1 rounded bg-rose-600 px-2 py-1 font-medium text-white shadow-sm"
              >
                <Square className="h-3 w-3" />
                {T[lang].cancel}
              </button>
            </div>
          </div>
        )}

        <div className="flex-1 overflow-y-auto p-6">
          {tab === "summary" && (
            <SummaryTab
              lang={lang}
              drives={drives}
              selectedDrives={selectedDrives}
              onToggleDrive={(letter) =>
                setSelectedDrives((prev) =>
                  prev.includes(letter) ? prev.filter((x) => x !== letter) : [...prev, letter]
                )
              }
              onScanSelected={handleScanSelected}
              onRunAllChecks={handleRunAllChecks}
              scanProgress={scanProgress}
              analysis={analysis}
              cache={cache}
              hardware={hardware}
              updates={updates}
              score={score}
              isAdmin={Boolean(appInfo?.is_admin)}
              onNavigate={setTab}
              onElevate={() => api.relaunchAdmin().catch((e) => notify(String(e)))}
            />
          )}

          {tab === "storage" && (
            <StorageTab
              lang={lang}
              drives={drives}
              analysis={analysis}
              snapshots={snapshots}
              staleDaysDefault={settings.stale_days}
              scanProgress={scanProgress}
              onScanDrive={handleScanSingle}
              onLoadSnapshot={async (id) => {
                try {
                  const loaded = await api.loadSnapshot(id);
                  setAnalysis(loaded);
                } catch (e) {
                  notify(String(e));
                }
              }}
              onAnalysisUpdate={setAnalysis}
              onNotify={notify}
            />
          )}

          {tab === "cache" && (
            <CacheTab
              lang={lang}
              report={cache}
              loading={cacheLoading}
              onAudit={handleAuditCache}
              onPreviewClean={handlePreviewClean}
              onNotify={notify}
            />
          )}

          {tab === "health" && (
            <HealthTab
              lang={lang}
              battery={battery}
              batteryCare={batteryCare}
              hardware={hardware}
              diskRepair={diskRepair}
              loading={healthLoading}
              isAdmin={Boolean(appInfo?.is_admin)}
              onRefresh={handleCheckHealth}
              onCalibrationChange={(next) =>
                setBatteryCare((prev) => (prev ? { ...prev, calibration: next } : prev))
              }
              onRefreshRepair={async () => {
                try {
                  const [dr, log] = await Promise.all([
                    api.getDiskRepairOverview(),
                    api.getActionLog(),
                  ]);
                  setDiskRepair(dr);
                  setActionLog(log);
                } catch {
                  // ignore
                }
              }}
              onNotify={notify}
            />
          )}

          {tab === "drivers" && (
            <DriversTab
              lang={lang}
              report={drivers}
              loading={driversLoading}
              isAdmin={Boolean(appInfo?.is_admin)}
              onScan={handleScanDrivers}
              onToggleComplete={async (instanceId, completed) => {
                try {
                  await api.toggleDriverCompleted(instanceId, completed);
                  setDrivers((prev) =>
                    prev
                      ? {
                          ...prev,
                          devices: prev.devices.map((d) =>
                            d.instance_id === instanceId ? { ...d, is_completed: completed } : d
                          ),
                        }
                      : prev
                  );
                } catch (e) {
                  notify(String(e));
                }
              }}
              onNotify={notify}
            />
          )}

          {tab === "system" && (
            <SystemTab
              lang={lang}
              sensors={sensors}
              memory={memory}
              actionLog={actionLog}
              loading={systemLoading}
              onRefresh={handleRefreshSystem}
              onNotify={notify}
            />
          )}

          {tab === "update" && (
            <UpdateTab
              lang={lang}
              report={updates}
              loading={updateLoading}
              isAdmin={Boolean(appInfo?.is_admin)}
              onScan={handleCheckUpdates}
              onRunDismCleanup={handleRunDismCleanup}
              onNotify={notify}
            />
          )}
        </div>
      </main>

      {/* Modals */}
      {cleanModal && (
        <ConfirmCleanModal
          lang={lang}
          item={cleanModal.item}
          preview={cleanModal.preview}
          cleaning={cleaning}
          onConfirm={handleConfirmClean}
          onClose={() => setCleanModal(null)}
        />
      )}

      {settingsOpen && (
        <SettingsModal
          settings={settings}
          appInfo={appInfo}
          onSave={async (next) => {
            try {
              await api.updateSettings(next);
              setSettings(next);
              setSettingsOpen(false);
              notify(lang === "id" ? "Pengaturan disimpan ke settings.json." : "Settings saved to settings.json.");
            } catch (e) {
              notify(String(e));
            }
          }}
          onClose={() => setSettingsOpen(false)}
        />
      )}

      {/* Toast Notification */}
      {toast && (
        <div className="fixed bottom-4 right-4 z-50 rounded-xl border border-slate-700 bg-slate-900 px-4 py-2.5 text-xs font-medium text-white shadow-xl">
          {toast}
        </div>
      )}
    </div>
  );
}
