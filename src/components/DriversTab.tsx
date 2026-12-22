import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  Download,
  ExternalLink,
  HardDriveDownload,
  ListOrdered,
  Power,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import { api } from "../api";
import type { DriverCenterReport, Language } from "../types";
import { GlossaryTip } from "./GlossaryTip";

interface DriversTabProps {
  lang: Language;
  report: DriverCenterReport | null;
  loading: boolean;
  isAdmin: boolean;
  onScan: () => void;
  onToggleComplete: (instanceId: string, completed: boolean) => void;
  onNotify: (msg: string) => void;
}

const CAT_LABELS: Record<string, { en: string; id: string }> = {
  chipset: { en: "1. Chipset", id: "1. Chipset" },
  gpu: { en: "2. GPU / Graphics", id: "2. GPU / Grafis" },
  wifi: { en: "3. Wi-Fi / Wireless", id: "3. Wi-Fi / Nirkabel" },
  ethernet: { en: "4. Ethernet LAN", id: "4. LAN Kabel" },
  bluetooth: { en: "5. Bluetooth", id: "5. Bluetooth" },
  audio: { en: "6. Audio", id: "6. Audio" },
  camera: { en: "7. Camera", id: "7. Kamera" },
  biometric: { en: "8. Biometric / Sensors", id: "8. Biometrik & Sensor" },
  card_reader: { en: "9. Card Reader", id: "9. Pembaca Kartu" },
  other: { en: "10. Other / Unknown", id: "10. Lainnya / Tidak Dikenal" },
};

export function DriversTab({
  lang,
  report,
  loading,
  isAdmin,
  onScan,
  onToggleComplete,
  onNotify,
}: DriversTabProps) {
  const [filter, setFilter] = useState<"all" | "issues">("all");
  const [showOrderGuide, setShowOrderGuide] = useState(false);
  const [showAllowlist, setShowAllowlist] = useState(false);
  const [busySafety, setBusySafety] = useState(false);

  const devices =
    report?.devices.filter((d) =>
      filter === "issues" ? d.problem_code !== 0 && d.problem_code !== 45 || d.status === "unsigned" : true
    ) ?? [];
  const completedCount = report?.devices.filter((d) => d.is_completed).length ?? 0;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Driver Center</h1>
          <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
            {lang === "id"
              ? "Rekomendasi driver hanya dari domain resmi (allowlist)."
              : "Official-source driver assistant — allowlisted domains only."}{" "}
            <GlossaryTip term="CM_PROB" lang={lang} /> · <GlossaryTip term="HWID" lang={lang} /> ·{" "}
            <GlossaryTip term="WHQL" lang={lang} />
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button onClick={() => setShowOrderGuide((v) => !v)} className="btn-secondary text-xs">
            <ListOrdered className="h-3.5 w-3.5" />
            {lang === "id" ? "Urutan Install" : "Install Order"}
          </button>
          <button onClick={onScan} disabled={loading} className="btn-primary">
            <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
            {lang === "id" ? "Pindai Perangkat" : "Scan Devices"}
          </button>
        </div>
      </div>

      {showOrderGuide && (
        <div className="panel-card p-4 text-xs space-y-1.5 border-blue-300/70 dark:border-blue-800">
          <div className="font-semibold text-blue-700 dark:text-blue-300">
            {lang === "id"
              ? "Urutan Instalasi Driver yang Direkomendasikan:"
              : "Recommended Driver Installation Order:"}
          </div>
          <p className="text-slate-600 dark:text-slate-300">
            {lang === "id"
              ? "1. Chipset lebih dulu (agar perangkat lain dikenali dengan benar) → 2. GPU → 3. Wi-Fi / LAN → 4. Bluetooth → 5. Audio (utamakan OEM) → 6. Kamera, Biometrik, Card Reader → 7. Perangkat lain via Microsoft Update Catalog."
              : "1. Chipset first (so all dependent buses initialize cleanly) → 2. GPU → 3. Wi-Fi / LAN → 4. Bluetooth → 5. Audio (prefer OEM) → 6. Camera, Biometric, Card Reader → 7. Unknown devices via Microsoft Update Catalog."}
          </p>
        </div>
      )}

      {/* Safety Prerequisites (Restore Point + Driver Backup) */}
      <div className="panel-card p-4 flex flex-wrap items-center justify-between gap-3">
        <div className="space-y-1">
          <div className="text-sm font-semibold flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-emerald-500" />
            {lang === "id" ? "Langkah Keselamatan Sebelum Ubah Driver" : "Safety Prerequisites Before Driver Changes"}
          </div>
          <p className="text-xs text-slate-600 dark:text-slate-400">
            <GlossaryTip term="Restore point" lang={lang} /> &amp;{" "}
            <code>pnputil /export-driver</code>{" "}
            {lang === "id"
              ? "— DiskSentry tidak pernah menginstal driver secara senyap."
              : "— DiskSentry never installs drivers silently."}
          </p>
          {report && (
            <div className="text-[11px] text-slate-500">
              {report.backup_folder && (
                <span className="mr-3">Backup: <code className="font-mono">{report.backup_folder}</code></span>
              )}
              {report.restore_point_created_utc && (
                <span>
                  Restore point:{" "}
                  {new Date(report.restore_point_created_utc * 1000).toLocaleDateString()}
                </span>
              )}
            </div>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            disabled={busySafety || !isAdmin}
            onClick={async () => {
              setBusySafety(true);
              try {
                const res = await api.backupDriversDialog();
                if (res !== null) {
                  onNotify(lang === "id" ? "Cadangan driver selesai diekspor." : "Driver backup exported.");
                  onScan();
                }
              } catch (e) {
                onNotify(String(e));
              } finally {
                setBusySafety(false);
              }
            }}
            className="btn-secondary text-xs py-1.5"
            title={!isAdmin ? "Requires Admin Mode" : ""}
          >
            <HardDriveDownload className="h-3.5 w-3.5" />
            {lang === "id" ? "Cadangkan Driver" : "Backup Drivers"}
          </button>
          <button
            disabled={busySafety || !isAdmin}
            onClick={async () => {
              setBusySafety(true);
              try {
                const msg = await api.createRestorePoint();
                onNotify(msg);
                onScan();
              } catch (e) {
                onNotify(String(e));
              } finally {
                setBusySafety(false);
              }
            }}
            className="btn-secondary text-xs py-1.5"
            title={!isAdmin ? "Requires Admin Mode" : ""}
          >
            <ShieldCheck className="h-3.5 w-3.5" />
            {lang === "id" ? "Buat Restore Point" : "Create Restore Point"}
          </button>
        </div>
      </div>

      {report && (
        <>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-4">
            <div className="panel-card p-3.5">
              <div className="text-xs text-slate-500">
                <GlossaryTip term="OEM" lang={lang} label={lang === "id" ? "Model OEM" : "OEM Model"} />
              </div>
              <div className="mt-1 text-sm font-bold truncate" title={`${report.oem_manufacturer} ${report.system_model}`}>
                {report.oem_manufacturer || "-"} {report.system_model}
              </div>
              {report.oem_support_url && (
                <button
                  onClick={() => api.openExternal(report.oem_support_url!)}
                  className="mt-1 inline-flex items-center gap-1 text-[11px] font-medium text-blue-600 hover:underline dark:text-blue-400"
                >
                  {lang === "id" ? "Halaman Resmi OEM" : "OEM Support Page"}
                  <ExternalLink className="h-3 w-3" />
                </button>
              )}
            </div>
            <div className="panel-card p-3.5">
              <div className="text-xs text-slate-500">{lang === "id" ? "Perangkat Bermasalah" : "Problem Devices"}</div>
              <div className={`mt-1 text-xl font-bold tabular-nums ${report.issue_count > 0 ? "text-amber-500" : "text-emerald-500"}`}>
                {report.issue_count}
              </div>
            </div>
            <div className="panel-card p-3.5">
              <div className="text-xs text-slate-500">{lang === "id" ? "Tidak Bertanda Tangan" : "Unsigned Drivers"}</div>
              <div className={`mt-1 text-xl font-bold tabular-nums ${report.unsigned_count > 0 ? "text-rose-500" : "text-emerald-500"}`}>
                {report.unsigned_count}
              </div>
            </div>
            <div className="panel-card p-3.5">
              <div className="text-xs text-slate-500">{lang === "id" ? "Progres Checklist" : "Checklist Progress"}</div>
              <div className="mt-1 text-xl font-bold tabular-nums">
                {completedCount}/{report.total_devices}
              </div>
              <div className="text-[11px] text-slate-500">{(report.duration_ms / 1000).toFixed(2)}s</div>
            </div>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex gap-1.5">
              <button
                onClick={() => setFilter("all")}
                className={`rounded-lg px-3 py-1 text-xs font-medium ${
                  filter === "all" ? "bg-blue-600 text-white" : "bg-slate-200/70 dark:bg-slate-800"
                }`}
              >
                {lang === "id" ? "Semua" : "All"} ({report.devices.length})
              </button>
              <button
                onClick={() => setFilter("issues")}
                className={`rounded-lg px-3 py-1 text-xs font-medium ${
                  filter === "issues" ? "bg-blue-600 text-white" : "bg-slate-200/70 dark:bg-slate-800"
                }`}
              >
                {lang === "id" ? "Bermasalah Saja" : "Issues Only"} ({report.issue_count + report.unsigned_count})
              </button>
            </div>
            <button
              onClick={() => setShowAllowlist((v) => !v)}
              className="text-xs text-slate-500 hover:underline"
            >
              {lang === "id" ? "Lihat Allowlist Domain Resmi" : "View Official Domain Allowlist"} ({report.allowlist.length})
            </button>
          </div>

          {showAllowlist && (
            <div className="panel-card p-3 text-[11px] font-mono text-slate-600 dark:text-slate-300 flex flex-wrap gap-1.5">
              {report.allowlist.map((d) => (
                <span key={d} className="rounded bg-slate-100 px-2 py-0.5 dark:bg-slate-800">
                  {d}
                </span>
              ))}
            </div>
          )}

          {report.note && (
            <div className="rounded-lg border border-slate-300 bg-slate-100 p-3 text-xs dark:border-slate-700 dark:bg-slate-800">
              {report.note}
            </div>
          )}

          <div className="space-y-2.5 max-h-[430px] overflow-auto pr-1">
            {devices.map((dv) => {
              const catLbl = CAT_LABELS[dv.category]?.[lang] ?? dv.category;
              const isIssue = dv.problem_code !== 0 && dv.problem_code !== 45;
              return (
                <div
                  key={dv.instance_id}
                  className={`panel-card p-4 flex flex-wrap items-start justify-between gap-4 ${
                    dv.is_completed ? "opacity-65" : ""
                  }`}
                >
                  <div className="min-w-0 flex-1 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <input
                        type="checkbox"
                        checked={dv.is_completed}
                        onChange={(e) => onToggleComplete(dv.instance_id, e.target.checked)}
                        className="h-4 w-4 accent-blue-600 cursor-pointer"
                        title={lang === "id" ? "Tandai selesai" : "Mark completed"}
                      />
                      <Cpu className="h-3.5 w-3.5 text-slate-400" />
                      <span className="text-sm font-semibold">{dv.friendly_name}</span>
                      <span className="rounded bg-slate-100 px-2 py-0.5 text-[10px] font-medium dark:bg-slate-800">
                        {catLbl}
                      </span>
                      {isIssue ? (
                        <span className="inline-flex items-center gap-1 rounded-full bg-amber-100 px-2 py-0.5 text-[10px] font-semibold text-amber-800 dark:bg-amber-950 dark:text-amber-300">
                          <AlertTriangle className="h-3 w-3" />
                          Code {dv.problem_code}
                        </span>
                      ) : dv.status === "unsigned" ? (
                        <span className="rounded-full bg-rose-100 px-2 py-0.5 text-[10px] font-semibold text-rose-800 dark:bg-rose-950 dark:text-rose-300">
                          Unsigned
                        </span>
                      ) : (
                        <span className="inline-flex items-center gap-1 rounded-full bg-emerald-100 px-2 py-0.5 text-[10px] font-semibold text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300">
                          <CheckCircle2 className="h-3 w-3" />
                          OK
                        </span>
                      )}
                    </div>
                    <div className="text-xs text-slate-600 dark:text-slate-400">
                      {lang === "id" ? dv.problem_label_id : dv.problem_label_en} —{" "}
                      {lang === "id" ? dv.action_hint_id : dv.action_hint_en}
                    </div>
                    <div className="flex flex-wrap gap-3 text-[11px] font-mono text-slate-500">
                      {dv.primary_hwid && <span>HWID: {dv.primary_hwid}</span>}
                      {dv.driver_version && <span>v{dv.driver_version}</span>}
                      {dv.driver_date && <span>{dv.driver_date}</span>}
                      {dv.is_signed === true && <span className="text-emerald-600 dark:text-emerald-400">Signed</span>}
                    </div>
                  </div>

                  <div className="flex shrink-0 flex-wrap items-center gap-2">
                    {dv.problem_code === 22 && isAdmin && (
                      <button
                        onClick={async () => {
                          try {
                            await api.enableDevice(dv.instance_id);
                            onNotify(lang === "id" ? "Perangkat berhasil diaktifkan." : "Device enabled.");
                            onScan();
                          } catch (e) {
                            onNotify(String(e));
                          }
                        }}
                        className="btn-secondary py-1.5 px-2.5 text-xs"
                      >
                        <Power className="h-3.5 w-3.5" />
                        Enable
                      </button>
                    )}
                    {dv.suggested_url && (
                      <button
                        onClick={() => api.openExternal(dv.suggested_url!)}
                        className="btn-primary py-1.5 px-2.5 text-xs"
                      >
                        <Download className="h-3.5 w-3.5" />
                        {dv.suggested_source_label}
                      </button>
                    )}
                    {dv.catalog_url && dv.catalog_url !== dv.suggested_url && (
                      <button
                        onClick={() => api.openExternal(dv.catalog_url!)}
                        className="btn-secondary py-1.5 px-2.5 text-xs"
                      >
                        <ExternalLink className="h-3.5 w-3.5" />
                        MS Catalog
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </>
      )}

      {!report && (
        <div className="panel-card p-10 text-center text-sm text-slate-500">
          {lang === "id"
            ? "Klik 'Pindai Perangkat' untuk memeriksa driver dan melihat tautan sumber resmi."
            : "Click 'Scan Devices' to inspect drivers and get verified official-source download links."}
        </div>
      )}
    </div>
  );
}
