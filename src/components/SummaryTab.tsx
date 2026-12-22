import {
  Activity,
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  HardDrive,
  Play,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import type {
  CacheAuditReport,
  DriveAnalysis,
  DriveInfo,
  HardwareReport,
  HealthScoreSummary,
  Language,
  ScanProgress,
  TabId,
  UpdateImpactReport,
} from "../types";
import { T, formatBytes } from "../i18n";
import { GlossaryTip } from "./GlossaryTip";

interface SummaryTabProps {
  lang: Language;
  drives: DriveInfo[];
  selectedDrives: string[];
  onToggleDrive: (letter: string) => void;
  onScanSelected: () => void;
  onRunAllChecks: () => void;
  scanProgress: ScanProgress | null;
  analysis: DriveAnalysis | null;
  cache: CacheAuditReport | null;
  hardware: HardwareReport | null;
  updates: UpdateImpactReport | null;
  score: HealthScoreSummary | null;
  isAdmin: boolean;
  onNavigate: (tab: TabId) => void;
  onElevate: () => void;
}

export function SummaryTab({
  lang,
  drives,
  selectedDrives,
  onToggleDrive,
  onScanSelected,
  onRunAllChecks,
  scanProgress,
  analysis,
  cache,
  hardware,
  updates,
  score,
  isAdmin,
  onNavigate,
  onElevate,
}: SummaryTabProps) {
  const s = T[lang].summary;
  const primaryDrive = drives.find((d) => d.letter.toUpperCase() === "C:") ?? drives[0];
  const anomalyCount =
    (hardware?.events.filter((e) => e.severity !== "info").length ?? 0) +
    (hardware?.disks.filter((d) => d.status_tier === "bad" || d.status_tier === "caution").length ?? 0);

  const criticalItems = [
    ...(hardware?.disks
      .filter((d) => d.status_tier === "bad" || d.status_tier === "caution")
      .map((d) => ({
        severity: d.status_tier === "bad" ? "critical" : "warning",
        title: `SMART ${d.model} (${d.status_tier.toUpperCase()})`,
        detail: d.note ?? (lang === "id" ? "Periksa kesehatan disk dan segera backup data penting." : "Check disk health and back up important data."),
        tab: "health" as TabId,
      })) ?? []),
    ...(hardware?.events
      .filter((e) => e.severity === "critical" || e.severity === "warning")
      .slice(0, 4)
      .map((e) => ({
        severity: e.severity,
        title: `${e.source} #${e.event_id} (×${e.count})`,
        detail: lang === "id" ? e.meaning_id : e.meaning_en,
        tab: "health" as TabId,
      })) ?? []),
  ];

  const primaryUsedPct = primaryDrive
    ? Math.round((primaryDrive.used_bytes / Math.max(1, primaryDrive.total_bytes)) * 100)
    : 0;

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{s.title}</h1>
          <p className="mt-1 text-sm text-slate-600 dark:text-slate-400">{s.subtitle}</p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {score && (
            <div className="flex items-center gap-2 rounded-xl border border-emerald-200 bg-emerald-50 px-3 py-1.5 text-sm font-semibold text-emerald-800 dark:border-emerald-900/60 dark:bg-emerald-950/50 dark:text-emerald-300">
              <ShieldCheck className="h-4 w-4" />
              <span>
                {s.healthScore}: <span className="tabular-nums">{score.overall}/100</span>
              </span>
            </div>
          )}
          <button onClick={onRunAllChecks} className="btn-secondary">
            <Activity className="h-4 w-4" />
            {s.runFullCheck}
          </button>
        </div>
      </div>

      {/* 4 Core KPI Cards per PRD §9 */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <button
          onClick={() => onNavigate("storage")}
          className="panel-card p-4 text-left transition hover:border-blue-400/70"
        >
          <div className="flex items-center justify-between text-xs font-medium text-slate-500 dark:text-slate-400">
            <span>{s.cardStorage}</span>
            <HardDrive className="h-4 w-4 text-blue-500" />
          </div>
          <div className="mt-2 text-2xl font-bold tabular-nums">
            {primaryDrive ? `${primaryUsedPct}%` : "-"}
          </div>
          <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
            {primaryDrive
              ? `${primaryDrive.letter} ${formatBytes(primaryDrive.used_bytes)} / ${formatBytes(primaryDrive.total_bytes)} (${formatBytes(primaryDrive.free_bytes)} ${lang === "id" ? "tersisa" : "free"})`
              : s.noScanYet}
          </p>
        </button>

        <button
          onClick={() => onNavigate("health")}
          className="panel-card p-4 text-left transition hover:border-blue-400/70"
        >
          <div className="flex items-center justify-between text-xs font-medium text-slate-500 dark:text-slate-400">
            <span>{s.cardAnomalies}</span>
            <AlertTriangle
              className={`h-4 w-4 ${
                anomalyCount > 0 ? "text-amber-500" : "text-emerald-500"
              }`}
            />
          </div>
          <div className="mt-2 text-2xl font-bold tabular-nums">
            {hardware ? anomalyCount : "-"}
          </div>
          <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
            {hardware
              ? anomalyCount > 0
                ? lang === "id"
                  ? "Ada temuan event log atau disk perlu dicek."
                  : "Hardware or event log findings need attention."
                : s.allGood
              : s.notScanned}
          </p>
        </button>

        <button
          onClick={() => onNavigate("cache")}
          className="panel-card p-4 text-left transition hover:border-blue-400/70"
        >
          <div className="flex items-center justify-between text-xs font-medium text-slate-500 dark:text-slate-400">
            <span>{s.cardCache}</span>
            <Trash2 className="h-4 w-4 text-teal-500" />
          </div>
          <div className="mt-2 text-2xl font-bold tabular-nums">
            {cache ? formatBytes(cache.total_safe_bytes) : "-"}
          </div>
          <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
            {cache
              ? lang === "id"
                ? `Aman dibersihkan (+ ${formatBytes(cache.total_caution_bytes)} hati-hati)`
                : `Safe to clean (+ ${formatBytes(cache.total_caution_bytes)} caution)`
              : s.notScanned}
          </p>
        </button>

        <button
          onClick={() => onNavigate("update")}
          className="panel-card p-4 text-left transition hover:border-blue-400/70"
        >
          <div className="flex items-center justify-between text-xs font-medium text-slate-500 dark:text-slate-400">
            <span>{s.cardUpdate}</span>
            <RefreshCw className="h-4 w-4 text-indigo-500" />
          </div>
          <div className="mt-2 text-2xl font-bold">
            {updates
              ? updates.pending_reboot
                ? s.rebootPending
                : s.upToDate
              : "-"}
          </div>
          <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
            {updates
              ? `${formatBytes(updates.software_distribution_bytes)} cache unduhan · ${updates.history_90d.length} KB`
              : s.notScanned}
          </p>
        </button>
      </div>

      {/* Quick Scan Card */}
      <div className="panel-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold flex items-center gap-2">
              <Sparkles className="h-4 w-4 text-blue-500" />
              {s.quickScanTitle}
            </h2>
            <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
              {s.quickScanDesc} <GlossaryTip term="MFT" lang={lang} />
            </p>
          </div>
          {!isAdmin && (
            <button onClick={onElevate} className="btn-secondary text-xs">
              <GlossaryTip term="UAC" lang={lang} label={T[lang].elevateBtn} />
            </button>
          )}
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
          {drives.map((d) => {
            const pct = Math.round((d.used_bytes / Math.max(1, d.total_bytes)) * 100);
            const checked = selectedDrives.includes(d.letter);
            return (
              <label
                key={d.letter}
                className={`flex cursor-pointer flex-col gap-2 rounded-xl border p-3.5 transition ${
                  checked
                    ? "border-blue-500 bg-blue-50/60 dark:border-blue-500/70 dark:bg-blue-950/30"
                    : "border-slate-200 hover:border-slate-300 dark:border-slate-800 dark:hover:border-slate-700"
                }`}
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2.5">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => onToggleDrive(d.letter)}
                      className="h-4 w-4 rounded accent-blue-600"
                    />
                    <div>
                      <div className="text-sm font-semibold">
                        {d.letter} {d.label}
                      </div>
                      <div className="text-[11px] text-slate-500 dark:text-slate-400">
                        {d.filesystem || "Unknown"} · {formatBytes(d.total_bytes)}
                      </div>
                    </div>
                  </div>
                  <span
                    className={`text-xs font-bold tabular-nums ${
                      pct >= 90
                        ? "text-rose-600 dark:text-rose-400"
                        : pct >= 78
                        ? "text-amber-600 dark:text-amber-400"
                        : "text-emerald-600 dark:text-emerald-400"
                    }`}
                  >
                    {pct}%
                  </span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
                  <div
                    className={`h-full rounded-full transition-all ${
                      pct >= 90
                        ? "bg-rose-500"
                        : pct >= 78
                        ? "bg-amber-500"
                        : "bg-blue-600"
                    }`}
                    style={{ width: `${Math.min(100, pct)}%` }}
                  />
                </div>
                <div className="flex justify-between text-[11px] text-slate-500 dark:text-slate-400 tabular-nums">
                  <span>{formatBytes(d.used_bytes)} used</span>
                  <span>{formatBytes(d.free_bytes)} free</span>
                </div>
              </label>
            );
          })}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
          <button
            onClick={onScanSelected}
            disabled={Boolean(scanProgress?.is_running) || selectedDrives.length === 0}
            className="btn-primary"
          >
            <Play className="h-4 w-4" />
            {scanProgress?.is_running ? T[lang].scanning : T[lang].scanNow}
          </button>

          {analysis && (
            <button
              onClick={() => onNavigate("storage")}
              className="inline-flex items-center gap-1 text-xs font-medium text-blue-600 hover:underline dark:text-blue-400"
            >
              {lang === "id"
                ? `Snapshot terakhir: ${analysis.snapshot.drive} (${formatBytes(analysis.snapshot.total_logical_bytes)}, ${(analysis.snapshot.duration_ms / 1000).toFixed(1)}s)`
                : `Last snapshot: ${analysis.snapshot.drive} (${formatBytes(analysis.snapshot.total_logical_bytes)}, ${(analysis.snapshot.duration_ms / 1000).toFixed(1)}s)`}
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
      </div>

      {/* Findings & Top Causes preview */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="panel-card p-5">
          <h3 className="text-sm font-semibold mb-3">{s.criticalAlerts}</h3>
          {criticalItems.length === 0 ? (
            <div className="flex items-center gap-2.5 rounded-lg bg-emerald-50 p-3 text-sm text-emerald-800 dark:bg-emerald-950/40 dark:text-emerald-300">
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              <span>{hardware ? s.allGood : lang === "id" ? "Klik 'Pindai Semua Modul' untuk memeriksa SMART dan Event Log." : "Click 'Check All Modules' to inspect SMART and Event Log."}</span>
            </div>
          ) : (
            <div className="space-y-2">
              {criticalItems.map((item, i) => (
                <button
                  key={i}
                  onClick={() => onNavigate(item.tab)}
                  className="flex w-full items-start gap-2.5 rounded-lg border border-slate-200 p-3 text-left hover:bg-slate-50 dark:border-slate-800 dark:hover:bg-slate-800/60"
                >
                  <AlertTriangle
                    className={`mt-0.5 h-4 w-4 shrink-0 ${
                      item.severity === "critical" ? "text-rose-500" : "text-amber-500"
                    }`}
                  />
                  <div>
                    <div className="text-xs font-semibold">{item.title}</div>
                    <div className="text-xs text-slate-600 dark:text-slate-400">{item.detail}</div>
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="panel-card p-5">
          <h3 className="text-sm font-semibold mb-3">
            {lang === "id" ? "Folder Terbesar (Biang Kerok)" : "Largest Folders"}
          </h3>
          {analysis && analysis.top_folders.length > 0 ? (
            <div className="space-y-2">
              {analysis.top_folders.slice(0, 5).map((f) => (
                <div key={f.path} className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span className="truncate font-medium max-w-[70%]" title={f.path}>
                      {f.path}
                    </span>
                    <span className="tabular-nums font-semibold">{formatBytes(f.size_logical)}</span>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
                    <div
                      className="h-full rounded-full bg-blue-600"
                      style={{ width: `${Math.min(100, Math.max(2, f.percent_of_drive))}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
          ) : (
            <p className="text-xs text-slate-500 dark:text-slate-400">{s.noScanYet}</p>
          )}
        </div>
      </div>
    </div>
  );
}
