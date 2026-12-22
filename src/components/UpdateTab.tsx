import { ExternalLink, RefreshCw, ShieldCheck, Terminal, AlertCircle } from "lucide-react";
import { api } from "../api";
import type { Language, UpdateImpactReport } from "../types";
import { T, formatBytes } from "../i18n";
import { GlossaryTip } from "./GlossaryTip";

interface UpdateTabProps {
  lang: Language;
  report: UpdateImpactReport | null;
  loading: boolean;
  isAdmin: boolean;
  onScan: (runDism: boolean) => void;
  onRunDismCleanup: () => void;
  onNotify: (msg: string) => void;
}

export function UpdateTab({
  lang,
  report,
  loading,
  isAdmin,
  onScan,
  onRunDismCleanup,
  onNotify,
}: UpdateTabProps) {
  const s = T[lang].update;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{s.title}</h1>
          <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
            <GlossaryTip term="KB" lang={lang} /> · <GlossaryTip term="DISM" lang={lang} /> ·{" "}
            <GlossaryTip term="WinSxS" lang={lang} />
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button onClick={() => onScan(false)} disabled={loading} className="btn-primary">
            <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
            {s.scanUpdate}
          </button>
          <button onClick={() => onScan(true)} disabled={loading} className="btn-secondary">
            <Terminal className="h-4 w-4" />
            {s.analyzeWinsxs}
          </button>
        </div>
      </div>

      {report && (
        <>
          {/* Reboot & Storage impact */}
          <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
            <div className="panel-card p-4">
              <div className="text-xs text-slate-500">{s.sdSize}</div>
              <div className="mt-1 text-xl font-bold tabular-nums">
                {formatBytes(report.software_distribution_bytes)}
              </div>
            </div>
            <div className="panel-card p-4">
              <div className="text-xs text-slate-500">{s.winsxsActual}</div>
              <div className="mt-1 text-xl font-bold tabular-nums">
                {report.winsxs_actual_bytes !== null
                  ? formatBytes(report.winsxs_actual_bytes)
                  : "—"}
              </div>
            </div>
            <div className="panel-card p-4">
              <div className="text-xs text-slate-500">{s.winsxsReclaim}</div>
              <div className="mt-1 text-xl font-bold tabular-nums">
                {report.winsxs_reclaimable_bytes !== null
                  ? formatBytes(report.winsxs_reclaimable_bytes)
                  : "—"}
              </div>
            </div>
          </div>

          <div
            className={`flex flex-wrap items-center justify-between gap-3 rounded-xl border p-3.5 text-xs ${
              report.pending_reboot
                ? "border-amber-300 bg-amber-50 text-amber-900 dark:border-amber-800 dark:bg-amber-950/40 dark:text-amber-200"
                : "border-emerald-200 bg-emerald-50 text-emerald-900 dark:border-emerald-900 dark:bg-emerald-950/40 dark:text-emerald-200"
            }`}
          >
            <div className="flex items-center gap-2 font-medium">
              {report.pending_reboot ? (
                <AlertCircle className="h-4 w-4 shrink-0" />
              ) : (
                <ShieldCheck className="h-4 w-4 shrink-0" />
              )}
              <span>{report.pending_reboot ? s.rebootNeeded : s.noReboot}</span>
            </div>
            <button
              onClick={() => api.openExternal(report.release_health_url)}
              className="inline-flex items-center gap-1 font-semibold underline"
            >
              {s.releaseHealth}
              <ExternalLink className="h-3.5 w-3.5" />
            </button>
          </div>

          {/* Official DISM cleanup guidance */}
          <div className="panel-card p-4 flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1">
              <div className="text-sm font-semibold">
                {lang === "id" ? "Pembersihan WinSxS Resmi (Microsoft)" : "Official WinSxS Cleanup (Microsoft)"}
              </div>
              <div className="text-xs text-slate-600 dark:text-slate-400">
                {report.winsxs_note}
              </div>
              <code className="inline-block rounded bg-slate-100 px-2 py-0.5 font-mono text-[11px] dark:bg-slate-800">
                {report.official_cleanup_command}
              </code>
            </div>
            <div className="flex gap-2">
              <button
                onClick={() => {
                  navigator.clipboard.writeText(report.official_cleanup_command);
                  onNotify(T[lang].copied);
                }}
                className="btn-secondary text-xs py-1.5"
              >
                Copy CMD
              </button>
              <button
                onClick={onRunDismCleanup}
                disabled={loading || !isAdmin}
                className="btn-primary text-xs py-1.5"
                title={!isAdmin ? (lang === "id" ? "Membutuhkan Mode Admin" : "Requires Admin Mode") : ""}
              >
                {s.runDismCleanup}
              </button>
            </div>
          </div>

          {/* Pending updates */}
          {report.pending_updates.length > 0 && (
            <div className="panel-card p-4 space-y-2">
              <h2 className="text-sm font-semibold">{s.pendingTitle}</h2>
              <ul className="space-y-1 text-xs">
                {report.pending_updates.map((u, idx) => (
                  <li key={idx} className="flex items-center justify-between">
                    <span>{u.title}</span>
                    <span className="text-slate-500">{u.is_downloaded ? "Downloaded" : "Pending"}</span>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {/* 90-day history */}
          <div className="panel-card overflow-hidden">
            <div className="border-b border-slate-200 px-4 py-3 text-sm font-semibold dark:border-slate-800">
              {s.historyTitle} ({report.history_90d.length})
            </div>
            <div className="max-h-[340px] overflow-auto">
              <table className="w-full text-left text-xs">
                <thead className="sticky top-0 bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                  <tr>
                    <th className="px-3 py-2">Date</th>
                    <th className="px-3 py-2">KB</th>
                    <th className="px-3 py-2">Type</th>
                    <th className="px-3 py-2">Update</th>
                    <th className="px-3 py-2 text-right">Official Link</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                  {report.history_90d.map((h, i) => (
                    <tr key={`${h.title}-${i}`} className="hover:bg-slate-50 dark:hover:bg-slate-800/40">
                      <td className="px-3 py-2 whitespace-nowrap text-slate-500">{h.date_utc.slice(0, 10)}</td>
                      <td className="px-3 py-2 font-mono font-semibold">{h.kb ?? "-"}</td>
                      <td className="px-3 py-2 capitalize">{h.update_type}</td>
                      <td className="px-3 py-2">
                        <div className="font-medium">{h.title}</div>
                        <div className="text-[11px] text-slate-500">
                          {lang === "id" ? h.summary_id : h.summary_en}
                        </div>
                      </td>
                      <td className="px-3 py-2 text-right">
                        {h.support_url && (
                          <button
                            onClick={() => api.openExternal(h.support_url!)}
                            className="inline-flex items-center gap-1 text-blue-600 hover:underline dark:text-blue-400"
                          >
                            MS
                            <ExternalLink className="h-3 w-3" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>

          {/* Guide & Disclaimer */}
          <div className="panel-card p-4 space-y-1.5 text-xs text-slate-600 dark:text-slate-400">
            <div className="font-semibold text-slate-800 dark:text-slate-200">{s.guideTitle}</div>
            <ul className="list-disc pl-4 space-y-0.5">
              <li>{s.qualityDesc}</li>
              <li>{s.featureDesc}</li>
              <li>{s.driverDesc}</li>
              <li>{s.defDesc}</li>
            </ul>
            <p className="pt-1.5 text-[11px] italic text-slate-500">
              {lang === "id" ? report.disclaimer_id : report.disclaimer_en}
            </p>
          </div>
        </>
      )}
    </div>
  );
}
