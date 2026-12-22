import {
  CheckCircle2,
  Download,
  ExternalLink,
  History,
  MemoryStick,
  RefreshCw,
  Thermometer,
  AlertTriangle,
} from "lucide-react";
import { api } from "../api";
import type { ActionLogEntry, Language, MemoryReport, SensorReport } from "../types";
import { formatBytes } from "../i18n";

interface SystemTabProps {
  lang: Language;
  sensors: SensorReport | null;
  memory: MemoryReport | null;
  actionLog: ActionLogEntry[];
  loading: boolean;
  onRefresh: () => void;
  onNotify: (msg: string) => void;
}

export function SystemTab({
  lang,
  sensors,
  memory,
  actionLog,
  loading,
  onRefresh,
  onNotify,
}: SystemTabProps) {
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">
            {lang === "id" ? "Sensor, Memori RAM & Inventaris" : "Sensors, Memory & Inventory"}
          </h1>
          <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
            {lang === "id"
              ? "Pemantauan suhu ringkas, diagnostik RAM bawaan Windows (mdsched), dan log aksi lokal."
              : "Compact temperature monitoring, built-in Windows Memory Diagnostic (mdsched), and local audit log."}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={async () => {
              try {
                const p = await api.exportInventoryDialog();
                if (p) onNotify(`Saved: ${p}`);
              } catch (e) {
                onNotify(String(e));
              }
            }}
            className="btn-secondary text-xs"
          >
            <Download className="h-3.5 w-3.5" />
            {lang === "id" ? "Ekspor Inventaris JSON" : "Export Inventory JSON"}
          </button>
          <button onClick={onRefresh} disabled={loading} className="btn-primary">
            <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
            {lang === "id" ? "Baca Sensor & RAM" : "Refresh Sensors & RAM"}
          </button>
        </div>
      </div>

      {/* F12 Sensors */}
      <div className="panel-card p-5 space-y-3">
        <h2 className="text-base font-semibold flex items-center gap-2">
          <Thermometer className="h-4 w-4 text-orange-500" />
          {lang === "id" ? "Sensor Suhu & Kipas (F12)" : "Temperatures & Fans (F12)"}
        </h2>

        {sensors && (
          <p className="text-xs text-slate-500">
            {lang === "id" ? sensors.lhm_note_id : sensors.lhm_note_en}
          </p>
        )}

        {!sensors ? (
          <p className="text-xs text-slate-500">
            {lang === "id"
              ? "Klik 'Baca Sensor & RAM' untuk melihat suhu disk SMART dan zona termal sistem."
              : "Click 'Refresh Sensors & RAM' to inspect SMART disk temperatures and ACPI thermal zones."}
          </p>
        ) : sensors.readings.length === 0 ? (
          <p className="text-xs text-slate-500">
            {lang === "id"
              ? "Tidak ada sensor suhu valid yang dapat dibaca pada hak akses saat ini (coba Mode Admin)."
              : "No valid temperature sensors exposed at current privilege level (try Admin Mode)."}
          </p>
        ) : (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {sensors.readings.map((r) => (
              <div key={r.id} className="rounded-xl border border-slate-200 p-3.5 dark:border-slate-800">
                <div className="flex items-center justify-between text-xs text-slate-500">
                  <span className="truncate font-medium">{r.label}</span>
                  <span className="rounded bg-slate-100 px-1.5 py-0.5 text-[10px] dark:bg-slate-800">
                    {r.source}
                  </span>
                </div>
                <div
                  className={`mt-1 text-2xl font-bold tabular-nums ${
                    r.status === "hot"
                      ? "text-rose-500"
                      : r.status === "warm"
                      ? "text-amber-500"
                      : "text-emerald-500"
                  }`}
                >
                  {r.value} {r.unit}
                </div>
                <div className="mt-1 flex justify-between text-[11px] text-slate-500 tabular-nums">
                  <span>
                    {lang === "id" ? "Puncak sesi:" : "Session peak:"} {r.peak_session} {r.unit}
                  </span>
                  {r.threshold_warn && <span>Warn ≥ {r.threshold_warn}{r.unit}</span>}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* F13 Memory Diagnostics */}
      <div className="panel-card p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-base font-semibold flex items-center gap-2">
            <MemoryStick className="h-4 w-4 text-indigo-500" />
            {lang === "id" ? "Diagnostik Memori RAM (F13)" : "RAM Memory Diagnostics (F13)"}
          </h2>
          <div className="flex gap-2">
            <button
              onClick={() => api.openExternal(memory?.memtest86_url ?? "https://www.memtest86.com/")}
              className="btn-secondary text-xs py-1.5"
            >
              MemTest86
              <ExternalLink className="h-3.5 w-3.5" />
            </button>
            <button
              onClick={async () => {
                const ok = window.confirm(
                  lang === "id"
                    ? "Buka Windows Memory Diagnostic (mdsched.exe)?\n\nMenjalankan pengujian RAM membutuhkan restart komputer. Simpan seluruh pekerjaan Anda terlebih dahulu."
                    : "Launch Windows Memory Diagnostic (mdsched.exe)?\n\nRunning the RAM test requires a restart. Please save all open work first."
                );
                if (!ok) return;
                try {
                  await api.launchMemoryDiagnostic();
                  onNotify(lang === "id" ? "Windows Memory Diagnostic dibuka." : "Windows Memory Diagnostic opened.");
                } catch (e) {
                  onNotify(String(e));
                }
              }}
              className="btn-primary text-xs py-1.5"
            >
              {lang === "id" ? "Jalankan mdsched.exe" : "Schedule RAM Test (mdsched)"}
            </button>
          </div>
        </div>

        {memory && (
          <>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 text-xs">
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800">
                <div className="text-slate-500">{lang === "id" ? "Total RAM" : "Total RAM"}</div>
                <div className="text-lg font-bold tabular-nums">{formatBytes(memory.total_ram_bytes)}</div>
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800">
                <div className="text-slate-500">{lang === "id" ? "Tersedia Saat Ini" : "Available Now"}</div>
                <div className="text-lg font-bold tabular-nums">{formatBytes(memory.available_ram_bytes)}</div>
              </div>
            </div>

            <div
              className={`flex items-start gap-2 rounded-lg p-3 text-xs ${
                memory.recommended
                  ? "bg-amber-50 text-amber-900 dark:bg-amber-950/40 dark:text-amber-200"
                  : "bg-emerald-50 text-emerald-900 dark:bg-emerald-950/40 dark:text-emerald-200"
              }`}
            >
              {memory.recommended ? (
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
              ) : (
                <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
              )}
              <span>
                {lang === "id" ? memory.recommendation_reason_id : memory.recommendation_reason_en}
              </span>
            </div>

            {memory.last_results.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-xs font-semibold text-slate-500">
                  {lang === "id" ? "Riwayat Hasil MemoryDiagnostics-Results:" : "Recent MemoryDiagnostics-Results:"}
                </div>
                {memory.last_results.map((res, i) => (
                  <div key={i} className="rounded-lg border border-slate-200 p-2.5 text-xs dark:border-slate-800">
                    <div className="flex justify-between font-semibold">
                      <span className={res.status === "failed" ? "text-rose-500" : "text-emerald-500"}>
                        {lang === "id" ? res.summary_id : res.summary_en}
                      </span>
                      <span className="text-slate-400">{res.timestamp_utc.slice(0, 10)}</span>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
      </div>

      {/* Local Action Audit Log */}
      <div className="panel-card p-5 space-y-2.5">
        <h2 className="text-base font-semibold flex items-center gap-2">
          <History className="h-4 w-4 text-slate-500" />
          {lang === "id" ? "Log Aksi Lokal (Audit Trail)" : "Local Action Audit Log"}
        </h2>
        {actionLog.length === 0 ? (
          <p className="text-xs text-slate-500">
            {lang === "id" ? "Belum ada aksi perbaikan atau driver tercatat." : "No repair or driver actions recorded yet."}
          </p>
        ) : (
          <div className="max-h-56 overflow-auto divide-y divide-slate-200 text-xs dark:divide-slate-800">
            {actionLog.map((e, i) => (
              <div key={i} className="py-2 flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <div className="font-mono font-semibold truncate">
                    [{e.category}] {e.command}
                  </div>
                  <div className="text-slate-500">{e.details}</div>
                </div>
                <div className="shrink-0 text-right">
                  <div
                    className={`text-[10px] font-bold uppercase ${
                      e.result === "blocked" || e.result === "error"
                        ? "text-rose-500"
                        : e.result === "scheduled"
                        ? "text-amber-500"
                        : "text-emerald-500"
                    }`}
                  >
                    {e.result}
                  </div>
                  <div className="text-[10px] text-slate-400">{e.timestamp_local}</div>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
