import { useState } from "react";
import { AlertTriangle, CheckCircle2, Copy, RefreshCw, ShieldAlert, Trash2 } from "lucide-react";
import type { CacheAuditItem, CacheAuditReport, Language } from "../types";
import { T, formatBytes } from "../i18n";
import { GlossaryTip } from "./GlossaryTip";

interface CacheTabProps {
  lang: Language;
  report: CacheAuditReport | null;
  loading: boolean;
  onAudit: () => void;
  onPreviewClean: (item: CacheAuditItem) => void;
  onNotify: (msg: string) => void;
}

export function CacheTab({
  lang,
  report,
  loading,
  onAudit,
  onPreviewClean,
  onNotify,
}: CacheTabProps) {
  const s = T[lang].cache;
  const [filter, setFilter] = useState<"all" | "safe" | "caution" | "never">("all");

  const items =
    report?.items.filter((it) => filter === "all" || it.rule.safety === filter) ?? [];

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{s.title}</h1>
          <p className="mt-1 text-xs text-slate-600 dark:text-slate-400">
            {s.subtitle} <GlossaryTip term="Dry-run" lang={lang} /> ·{" "}
            <GlossaryTip term="WinSxS" lang={lang} />
          </p>
        </div>
        <button onClick={onAudit} disabled={loading} className="btn-primary">
          <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
          {s.auditNow}
        </button>
      </div>

      {report && (
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="panel-card p-4">
            <div className="text-xs text-emerald-600 dark:text-emerald-400 font-semibold flex items-center gap-1.5">
              <CheckCircle2 className="h-4 w-4" />
              {s.safe}
            </div>
            <div className="mt-1 text-xl font-bold tabular-nums">{formatBytes(report.total_safe_bytes)}</div>
          </div>
          <div className="panel-card p-4">
            <div className="text-xs text-amber-600 dark:text-amber-400 font-semibold flex items-center gap-1.5">
              <AlertTriangle className="h-4 w-4" />
              {s.caution}
            </div>
            <div className="mt-1 text-xl font-bold tabular-nums">{formatBytes(report.total_caution_bytes)}</div>
          </div>
          <div className="panel-card p-4">
            <div className="text-xs text-rose-600 dark:text-rose-400 font-semibold flex items-center gap-1.5">
              <ShieldAlert className="h-4 w-4" />
              {s.never}
            </div>
            <div className="mt-1 text-xl font-bold tabular-nums">{formatBytes(report.total_never_bytes)}</div>
          </div>
        </div>
      )}

      {report && (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex gap-1.5">
            {(["all", "safe", "caution", "never"] as const).map((k) => (
              <button
                key={k}
                onClick={() => setFilter(k)}
                className={`rounded-lg px-3 py-1 text-xs font-medium transition ${
                  filter === k
                    ? "bg-blue-600 text-white"
                    : "bg-slate-200/70 text-slate-700 hover:bg-slate-300/70 dark:bg-slate-800 dark:text-slate-300"
                }`}
              >
                {k === "all" ? s.all : k === "safe" ? s.safe : k === "caution" ? s.caution : s.never}
              </button>
            ))}
          </div>
          <span className="text-xs text-slate-500">
            {s.rulesSource}: <code className="font-mono">rules.json</code> ({report.rules_source}) ·{" "}
            {report.items.length} {lang === "id" ? "kategori" : "categories"}
          </span>
        </div>
      )}

      {!report ? (
        <div className="panel-card p-10 text-center text-sm text-slate-500 dark:text-slate-400">
          {lang === "id"
            ? "Tekan 'Audit Cache Sekarang' untuk memindai 28 lokasi cache Windows secara aman."
            : "Click 'Audit Caches Now' to safely scan 28 Windows cache locations."}
        </div>
      ) : (
        <div className="space-y-2.5 max-h-[460px] overflow-auto pr-1">
          {items.map((item) => {
            const safetyCls =
              item.rule.safety === "safe"
                ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950/60 dark:text-emerald-300"
                : item.rule.safety === "caution"
                ? "bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300"
                : "bg-rose-100 text-rose-800 dark:bg-rose-950/60 dark:text-rose-300";
            const safetyLabel =
              item.rule.safety === "safe"
                ? s.safe
                : item.rule.safety === "caution"
                ? s.caution
                : s.never;
            const canClean =
              item.rule.safety !== "never" &&
              item.rule.method !== "dism" &&
              item.rule.method !== "info_official" &&
              item.size_bytes > 0;

            return (
              <div key={item.rule.id} className="panel-card p-4 flex flex-wrap items-center justify-between gap-4">
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="text-sm font-semibold">
                      {lang === "id" ? item.rule.name_id : item.rule.name}
                    </span>
                    <span className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${safetyCls}`}>
                      {safetyLabel}
                    </span>
                    {item.locked_process && (
                      <span className="rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-700 dark:text-amber-300">
                        {s.lockedWarning} {item.locked_process}
                      </span>
                    )}
                  </div>
                  <p className="text-xs text-slate-600 dark:text-slate-400">
                    {lang === "id" ? item.rule.description_id : item.rule.description_en}
                  </p>
                  <p className="text-[11px] text-slate-500">
                    {lang === "id" ? item.rule.note_id : item.rule.note_en}
                  </p>
                  {item.rule.official_command && (
                    <code className="inline-block rounded bg-slate-100 px-2 py-0.5 font-mono text-[11px] text-slate-700 dark:bg-slate-800 dark:text-slate-300">
                      {item.rule.official_command}
                    </code>
                  )}
                </div>

                <div className="flex shrink-0 items-center gap-3">
                  <div className="text-right">
                    <div className="text-sm font-bold tabular-nums">{formatBytes(item.size_bytes)}</div>
                    <div className="text-[11px] text-slate-500 tabular-nums">
                      {item.exists
                        ? `${item.file_count.toLocaleString()} ${lang === "id" ? "berkas" : "files"}`
                        : lang === "id"
                        ? "tidak ada"
                        : "not found"}
                    </div>
                  </div>
                  {canClean ? (
                    <button
                      onClick={() => onPreviewClean(item)}
                      disabled={Boolean(item.locked_process)}
                      className={
                        item.rule.safety === "safe"
                          ? "btn-primary py-1.5 px-3 text-xs"
                          : "btn-secondary py-1.5 px-3 text-xs"
                      }
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                      {s.previewClean}
                    </button>
                  ) : item.rule.official_command ? (
                    <button
                      onClick={() => {
                        navigator.clipboard.writeText(item.rule.official_command!);
                        onNotify(T[lang].copied);
                      }}
                      className="btn-secondary py-1.5 px-3 text-xs"
                    >
                      <Copy className="h-3.5 w-3.5" />
                      {s.copyCmd}
                    </button>
                  ) : (
                    <span className="text-[11px] text-slate-400">{s.officialOnly}</span>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
