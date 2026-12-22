import { AlertTriangle, ShieldAlert, Trash2, X } from "lucide-react";
import type { CacheAuditItem, CleanPreview, Language } from "../types";
import { formatBytes } from "../i18n";

interface ConfirmCleanModalProps {
  lang: Language;
  item: CacheAuditItem;
  preview: CleanPreview;
  cleaning: boolean;
  onConfirm: () => void;
  onClose: () => void;
}

export function ConfirmCleanModal({
  lang,
  item,
  preview,
  cleaning,
  onConfirm,
  onClose,
}: ConfirmCleanModalProps) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/70 p-4 backdrop-blur-sm">
      <div className="w-full max-w-2xl rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 className="text-lg font-semibold flex items-center gap-2">
              <ShieldAlert className="h-5 w-5 text-amber-500" />
              {lang === "id" ? "Pratinjau Pembersihan (Dry-run)" : "Cleanup Preview (Dry-run)"}
            </h2>
            <p className="mt-0.5 text-xs text-slate-500">
              {lang === "id" ? item.rule.name_id : item.rule.name}
            </p>
          </div>
          <button onClick={onClose} className="rounded-lg p-1 hover:bg-slate-100 dark:hover:bg-slate-800">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 grid grid-cols-2 gap-3 text-sm">
          <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800">
            <div className="text-xs text-slate-500">{lang === "id" ? "Jumlah berkas" : "Total files"}</div>
            <div className="text-lg font-bold tabular-nums">{preview.total_files.toLocaleString()}</div>
          </div>
          <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800">
            <div className="text-xs text-slate-500">{lang === "id" ? "Total ukuran" : "Total size"}</div>
            <div className="text-lg font-bold tabular-nums">{formatBytes(preview.total_bytes)}</div>
          </div>
        </div>

        {preview.warnings.length > 0 && (
          <div className="mt-3 space-y-1.5 rounded-lg border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900 dark:border-amber-800 dark:bg-amber-950/40 dark:text-amber-200">
            {preview.warnings.map((w, i) => (
              <div key={i} className="flex items-start gap-2">
                <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
                <span>{w}</span>
              </div>
            ))}
          </div>
        )}

        <div className="mt-3">
          <div className="mb-1 text-xs font-medium text-slate-500">
            {lang === "id" ? "Daftar berkas yang akan dipindahkan ke Recycle Bin:" : "Files to be moved to Recycle Bin:"}
          </div>
          <div className="max-h-52 overflow-auto rounded-lg border border-slate-200 bg-slate-50 p-2 font-mono text-[11px] dark:border-slate-800 dark:bg-slate-950">
            {preview.sample_files.map((f) => (
              <div key={f.path} className="flex items-center justify-between gap-2 py-0.5">
                <span className="truncate">{f.path}</span>
                <span className="shrink-0 text-slate-400 tabular-nums">{formatBytes(f.size_bytes)}</span>
              </div>
            ))}
            {preview.truncated && (
              <div className="pt-1 text-center text-slate-400">
                ... ({preview.total_files - preview.sample_files.length}{" "}
                {lang === "id" ? "berkas lainnya" : "more files"})
              </div>
            )}
          </div>
        </div>

        <div className="mt-5 flex justify-end gap-2">
          <button onClick={onClose} disabled={cleaning} className="btn-secondary">
            {lang === "id" ? "Batal" : "Cancel"}
          </button>
          <button
            onClick={onConfirm}
            disabled={cleaning || Boolean(preview.locked_process) || preview.total_files === 0}
            className="btn-danger"
          >
            <Trash2 className="h-4 w-4" />
            {cleaning
              ? lang === "id"
                ? "Membersihkan..."
                : "Cleaning..."
              : lang === "id"
              ? "Konfirmasi & Bersihkan"
              : "Confirm & Clean"}
          </button>
        </div>
      </div>
    </div>
  );
}
