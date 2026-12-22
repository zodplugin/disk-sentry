import { useState } from "react";
import {
  Activity,
  AlertTriangle,
  BatteryCharging,
  CheckCircle2,
  Cpu,
  HardDrive,
  RefreshCw,
  ShieldAlert,
  Wrench,
} from "lucide-react";
import { api } from "../api";
import type {
  BatteryCareReport,
  BatteryHistoryPoint,
  BatteryReport,
  CalibrationState,
  DiskRepairOverview,
  HardwareReport,
  Language,
} from "../types";
import { T, formatBytes, formatUptime } from "../i18n";
import { GlossaryTip } from "./GlossaryTip";

interface HealthTabProps {
  lang: Language;
  battery: BatteryReport | null;
  batteryCare: BatteryCareReport | null;
  hardware: HardwareReport | null;
  diskRepair: DiskRepairOverview | null;
  loading: boolean;
  isAdmin: boolean;
  onRefresh: () => void;
  onCalibrationChange: (next: CalibrationState) => void;
  onRefreshRepair: () => void;
  onNotify: (msg: string) => void;
}

const CALIBRATION_STEPS = [
  {
    step: 1,
    en: "Preparation",
    id: "Persiapan",
    descEn: "Confirm charger works, temporarily disable any OEM charge limit (e.g., 80%), and pause big Windows Updates.",
    descId: "Pastikan charger bekerja, matikan sementara charge limit OEM (mis. 80%), dan jeda unduhan Windows Update besar.",
  },
  {
    step: 2,
    en: "Charge to 100%",
    id: "Isi penuh 100%",
    descEn: "Keep plugged in until 100%, then remain connected for 1–2 extra hours without heavy load.",
    descId: "Biarkan tercolok sampai 100%, lalu tahan 1–2 jam tambahan tanpa beban berat.",
  },
  {
    step: 3,
    en: "Discharge until sleep/hibernate",
    id: "Pakai sampai hibernasi",
    descEn: "Use the laptop normally until Windows auto-hibernates at critical battery. Do NOT manually shut down early.",
    descId: "Gunakan laptop normal sampai Windows hibernasi otomatis di batas kritis. Jangan matikan manual lebih dulu.",
  },
  {
    step: 4,
    en: "Rest 3–5 hours",
    id: "Diamkan 3–5 jam",
    descEn: "Leave the laptop powered off/hibernated for 3–5 hours so the battery controller settles.",
    descId: "Biarkan laptop mati atau hibernasi selama 3–5 jam agar controller baterai stabil.",
  },
  {
    step: 5,
    en: "Recharge uninterrupted",
    id: "Isi penuh tanpa interupsi",
    descEn: "Plug in and charge straight to 100% without unplugging or heavy workloads.",
    descId: "Colok charger dan isi sampai 100% tanpa mencabut atau memakai beban berat.",
  },
  {
    step: 6,
    en: "Verify & Compare",
    id: "Verifikasi & Bandingkan",
    descEn: "Read the new Full Charge Capacity, compare before/after, and re-enable your OEM charge limit.",
    descId: "Baca Full Charge Capacity baru, bandingkan sebelum-sesudah, lalu aktifkan kembali charge limit OEM.",
  },
];

function BatteryTrendChart({ points, lang }: { points: BatteryHistoryPoint[]; lang: Language }) {
  if (points.length < 2) {
    return (
      <p className="text-xs text-slate-500">
        {lang === "id"
          ? "Riwayat tren akan tampil setelah minimal 2 titik data tercatat."
          : "Capacity trend chart will appear once at least 2 data points are recorded."}
      </p>
    );
  }
  const w = 640;
  const h = 140;
  const pad = 22;
  const minP = Math.max(0, Math.min(...points.map((p) => p.health_percent)) - 5);
  const maxP = Math.min(105, Math.max(...points.map((p) => p.health_percent)) + 5);
  const range = Math.max(5, maxP - minP);

  const coords = points.map((p, i) => {
    const x = pad + (i / (points.length - 1)) * (w - pad * 2);
    const y = h - pad - ((p.health_percent - minP) / range) * (h - pad * 2);
    return { x, y, p };
  });
  const poly = coords.map((c) => `${c.x},${c.y}`).join(" ");

  return (
    <svg viewBox={`0 0 ${w} ${h}`} className="w-full h-36 block">
      <line x1={pad} y1={pad} x2={pad} y2={h - pad} stroke="#475569" strokeWidth={1} />
      <line x1={pad} y1={h - pad} x2={w - pad} y2={h - pad} stroke="#475569" strokeWidth={1} />
      <polyline fill="none" stroke="#10b981" strokeWidth={2.5} points={poly} />
      {coords.map((c, idx) => (
        <circle key={idx} cx={c.x} cy={c.y} r={3} fill="#10b981">
          <title>
            {c.p.date}: {c.p.health_percent.toFixed(1)}% ({c.p.full_charge_mwh} mWh)
          </title>
        </circle>
      ))}
      <text x={pad + 4} y={pad + 10} fill="#94a3b8" fontSize={10}>
        {maxP.toFixed(0)}%
      </text>
      <text x={pad + 4} y={h - pad - 4} fill="#94a3b8" fontSize={10}>
        {minP.toFixed(0)}%
      </text>
    </svg>
  );
}

export function HealthTab({
  lang,
  battery,
  batteryCare,
  hardware,
  diskRepair,
  loading,
  isAdmin,
  onRefresh,
  onCalibrationChange,
  onRefreshRepair,
  onNotify,
}: HealthTabProps) {
  const s = T[lang].health;
  const [backupConfirmed, setBackupConfirmed] = useState(false);
  const [runningChkdsk, setRunningChkdsk] = useState<string | null>(null);
  const [wizardBusy, setWizardBusy] = useState(false);

  const activeBattery = batteryCare?.report ?? battery;
  const trendData =
    activeBattery && activeBattery.history.length >= 2
      ? activeBattery.history
      : activeBattery?.tracked_history ?? [];
  const cal = batteryCare?.calibration;

  const handleWizard = async (action: string, ack?: boolean) => {
    setWizardBusy(true);
    try {
      const next = await api.updateCalibration(action, ack);
      onCalibrationChange(next);
    } catch (e) {
      onNotify(String(e));
    } finally {
      setWizardBusy(false);
    }
  };

  const handleRunChkdsk = async (drive: string, mode: string, estDuration: string) => {
    if (mode !== "scan" && !backupConfirmed) {
      onNotify(
        lang === "id"
          ? "Centang konfirmasi backup data penting sebelum menjalankan perbaikan."
          : "Check the backup confirmation box before running a repair mode."
      );
      return;
    }
    const ok = window.confirm(
      lang === "id"
        ? `Jalankan: chkdsk ${drive} /${mode}\nEstimasi durasi: ${estDuration}\n\nJangan matikan komputer atau tutup aplikasi saat proses berlangsung.`
        : `Run: chkdsk ${drive} /${mode}\nEstimated duration: ${estDuration}\n\nDo not interrupt or force-close during execution.`
    );
    if (!ok) return;

    setRunningChkdsk(`${drive}:${mode}`);
    try {
      const res = await api.runChkdsk(drive, mode, mode === "scan" ? true : backupConfirmed);
      onNotify(lang === "id" ? res.summary_id : res.summary_en);
      onRefreshRepair();
    } catch (e) {
      onNotify(String(e));
    } finally {
      setRunningChkdsk(null);
    }
  };

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{s.title}</h1>
          <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
            <GlossaryTip term="Fuel gauge" lang={lang} /> ·{" "}
            <GlossaryTip term="Charge limit" lang={lang} /> ·{" "}
            <GlossaryTip term="SMART" lang={lang} /> ·{" "}
            <GlossaryTip term="chkdsk" lang={lang} />
          </p>
        </div>
        <button onClick={onRefresh} disabled={loading} className="btn-primary">
          <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
          {s.checkAll}
        </button>
      </div>

      {/* F9 Battery Care & Guided Calibration Wizard */}
      <div className="panel-card p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold flex items-center gap-2">
            <BatteryCharging className="h-4 w-4 text-emerald-500" />
            {lang === "id" ? "Perawatan & Kalibrasi Baterai (F9)" : "Battery Care & Calibration (F9)"}
          </h2>
          {activeBattery?.has_battery && (
            <span
              className={`rounded-full px-3 py-0.5 text-xs font-semibold ${
                batteryCare?.care_tier === "healthy"
                  ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300"
                  : batteryCare?.care_tier === "aging"
                  ? "bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300"
                  : "bg-rose-100 text-rose-800 dark:bg-rose-950 dark:text-rose-300"
              }`}
            >
              {lang === "id" ? activeBattery.status_label_id : activeBattery.status_label_en}
            </span>
          )}
        </div>

        {!activeBattery ? (
          <p className="text-xs text-slate-500">
            {lang === "id"
              ? "Tekan 'Periksa Sekarang' untuk menghasilkan laporan baterai resmi Windows."
              : "Click 'Run Health Check' to generate the official Windows battery report."}
          </p>
        ) : !activeBattery.has_battery ? (
          <div className="rounded-lg bg-slate-100 p-4 text-sm text-slate-600 dark:bg-slate-800/70 dark:text-slate-300">
            {lang === "id" ? activeBattery.advice_id : activeBattery.advice_en}
            {activeBattery.note && <div className="mt-1 text-xs text-slate-500">{activeBattery.note}</div>}
          </div>
        ) : (
          <>
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{lang === "id" ? "Kesehatan Baterai" : "Battery Health"}</div>
                <div className="mt-1 text-2xl font-bold tabular-nums">{activeBattery.health_percent.toFixed(1)}%</div>
                {activeBattery.charge_percent !== null && (
                  <div className="text-[11px] text-slate-500">
                    {Math.round(activeBattery.charge_percent)}%{" "}
                    {activeBattery.is_charging ? (lang === "id" ? "(mengisi)" : "(charging)") : ""}
                  </div>
                )}
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{s.fullCap}</div>
                <div className="mt-1 text-xl font-bold tabular-nums">
                  {activeBattery.full_charge_capacity_mwh.toLocaleString()} mWh
                </div>
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{s.designCap}</div>
                <div className="mt-1 text-xl font-bold tabular-nums">
                  {activeBattery.design_capacity_mwh.toLocaleString()} mWh
                </div>
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{s.cycles}</div>
                <div className="mt-1 text-xl font-bold tabular-nums">
                  {activeBattery.cycle_count ?? "N/A"}
                </div>
                <div className="text-[11px] text-slate-500 truncate">
                  {activeBattery.manufacturer} {activeBattery.chemistry}
                </div>
              </div>
            </div>

            {batteryCare && (
              <>
                <p className="rounded-lg border border-blue-200 bg-blue-50/70 px-3 py-2 text-xs text-blue-900 dark:border-blue-900 dark:bg-blue-950/30 dark:text-blue-200">
                  {lang === "id" ? batteryCare.honest_note_id : batteryCare.honest_note_en}
                </p>

                {batteryCare.charge_limit_app && (
                  <div className="rounded-lg border border-amber-200 bg-amber-50/60 px-3 py-2 text-xs text-amber-900 dark:border-amber-900 dark:bg-amber-950/30 dark:text-amber-200">
                    <strong>{batteryCare.charge_limit_app}:</strong>{" "}
                    {lang === "id" ? batteryCare.charge_limit_guide_id : batteryCare.charge_limit_guide_en}
                  </div>
                )}

                {batteryCare.findings.length > 0 && (
                  <div className="space-y-1.5">
                    {batteryCare.findings.map((f) => (
                      <div key={f.code} className="rounded-lg border border-slate-200 p-2.5 text-xs dark:border-slate-800">
                        <div className="font-semibold">
                          {lang === "id" ? f.title_id : f.title_en}
                        </div>
                        <div className="text-slate-600 dark:text-slate-400">
                          {lang === "id" ? f.detail_id : f.detail_en}{" "}
                          <span className="font-medium text-blue-600 dark:text-blue-400">
                            {lang === "id" ? f.action_id : f.action_en}
                          </span>
                        </div>
                      </div>
                    ))}
                  </div>
                )}

                {/* 6-Step Persistent Calibration Wizard */}
                <div className="rounded-xl border border-slate-200 p-4 space-y-3 dark:border-slate-800">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="text-sm font-semibold">
                      {lang === "id"
                        ? "Wizard Kalibrasi Baterai (6 Langkah — Tersimpan Lintas Hari)"
                        : "Battery Calibration Wizard (6 Steps — Persists Across Days)"}
                    </div>
                    {!cal?.active ? (
                      <button
                        disabled={wizardBusy}
                        onClick={() => handleWizard("start", false)}
                        className="btn-primary text-xs py-1.5"
                      >
                        {lang === "id" ? "Mulai Wizard Kalibrasi" : "Start Calibration Wizard"}
                      </button>
                    ) : (
                      <button
                        disabled={wizardBusy}
                        onClick={() => handleWizard("reset")}
                        className="btn-secondary text-xs py-1.5"
                      >
                        Reset
                      </button>
                    )}
                  </div>

                  {cal && (cal.active || cal.completed_utc) && (
                    <div className="space-y-2.5">
                      <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-6">
                        {CALIBRATION_STEPS.map((st) => {
                          const done = st.step < cal.step || (!cal.active && cal.completed_utc);
                          const current = cal.active && st.step === cal.step;
                          return (
                            <div
                              key={st.step}
                              className={`rounded-lg px-2 py-1.5 text-[10px] font-semibold text-center ${
                                current
                                  ? "bg-blue-600 text-white"
                                  : done
                                  ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300"
                                  : "bg-slate-100 text-slate-500 dark:bg-slate-800"
                              }`}
                            >
                              {st.step}. {lang === "id" ? st.id : st.en}
                            </div>
                          );
                        })}
                      </div>

                      {cal.active && (
                        <div className="rounded-lg bg-slate-100 p-3 text-xs space-y-2 dark:bg-slate-800">
                          <div className="font-semibold">
                            Step {cal.step}/6:{" "}
                            {lang === "id"
                              ? CALIBRATION_STEPS[cal.step - 1].id
                              : CALIBRATION_STEPS[cal.step - 1].en}
                          </div>
                          <p className="text-slate-600 dark:text-slate-300">
                            {lang === "id"
                              ? CALIBRATION_STEPS[cal.step - 1].descId
                              : CALIBRATION_STEPS[cal.step - 1].descEn}
                          </p>
                          <div className="flex flex-wrap justify-between gap-2 pt-1">
                            <span className="text-[11px] text-slate-500">
                              Baseline: {cal.baseline_health_pct?.toFixed(1)}% ({cal.baseline_full_mwh} mWh)
                            </span>
                            <div className="flex gap-2">
                              {cal.step > 1 && (
                                <button
                                  disabled={wizardBusy}
                                  onClick={() => handleWizard("prev")}
                                  className="btn-secondary text-xs py-1 px-2.5"
                                >
                                  Back
                                </button>
                              )}
                              {cal.step < 6 ? (
                                <button
                                  disabled={wizardBusy}
                                  onClick={() => handleWizard("next")}
                                  className="btn-primary text-xs py-1 px-2.5"
                                >
                                  Next Step
                                </button>
                              ) : (
                                <button
                                  disabled={wizardBusy}
                                  onClick={() => handleWizard("complete")}
                                  className="btn-primary text-xs py-1 px-2.5"
                                >
                                  Finish &amp; Compare
                                </button>
                              )}
                            </div>
                          </div>
                        </div>
                      )}

                      {!cal.active && cal.completed_utc && (
                        <div className="rounded-lg bg-emerald-50 p-3 text-xs text-emerald-900 dark:bg-emerald-950/40 dark:text-emerald-200">
                          <strong>{lang === "id" ? "Kalibrasi Selesai:" : "Calibration Completed:"}</strong>{" "}
                          {cal.baseline_health_pct?.toFixed(1)}% ({cal.baseline_full_mwh} mWh) →{" "}
                          {cal.final_health_pct?.toFixed(1)}% ({cal.final_full_mwh} mWh).
                        </div>
                      )}
                    </div>
                  )}
                </div>
              </>
            )}

            <div>
              <div className="mb-1 text-xs font-medium text-slate-500">{s.trend}</div>
              <BatteryTrendChart points={trendData} lang={lang} />
            </div>
          </>
        )}
      </div>

      {/* F10 Guided Disk Repair (chkdsk) with Mandatory SMART Gate */}
      <div className="panel-card p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-base font-semibold flex items-center gap-2">
            <Wrench className="h-4 w-4 text-teal-500" />
            {lang === "id" ? "Perbaikan Kesalahan Disk Terpandu (F10 — chkdsk)" : "Guided Disk Error Repair (F10 — chkdsk)"}
          </h2>
          <label className="inline-flex items-center gap-2 text-xs cursor-pointer">
            <input
              type="checkbox"
              checked={backupConfirmed}
              onChange={(e) => setBackupConfirmed(e.target.checked)}
              className="h-4 w-4 accent-teal-600"
            />
            <span>
              {lang === "id" ? "Data penting sudah di-backup" : "Important data is backed up"}
            </span>
          </label>
        </div>

        <p className="text-xs text-slate-500">
          <GlossaryTip term="Dirty bit" lang={lang} /> · <GlossaryTip term="SpotFix" lang={lang} />{" "}
          —{" "}
          {lang === "id"
            ? "Gerbang kesehatan SMART wajib dan tidak dapat dilewati. Perbaikan diblokir pada disk berstatus Buruk."
            : "The SMART safety gate is mandatory and non-bypassable. Repairs are blocked on Unhealthy disks."}
        </p>

        {!diskRepair ? (
          <p className="text-xs text-slate-500">
            {lang === "id"
              ? "Klik 'Periksa Sekarang' untuk mengevaluasi gerbang SMART per drive."
              : "Click 'Run Health Check' to evaluate SMART safety gates per drive."}
          </p>
        ) : (
          <div className="space-y-2.5">
            {diskRepair.gates.map((g) => (
              <div key={g.drive} className="rounded-xl border border-slate-200 p-4 space-y-2 dark:border-slate-800">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <span className="text-sm font-bold">{g.drive}</span>{" "}
                    <span className="text-xs text-slate-500">
                      {g.model} · {g.filesystem} · {g.media_type}
                    </span>
                    {g.is_dirty === true && (
                      <span className="ml-2 rounded-full bg-rose-100 px-2 py-0.5 text-[10px] font-bold text-rose-700 dark:bg-rose-950 dark:text-rose-300">
                        DIRTY BIT SET
                      </span>
                    )}
                  </div>
                  <span
                    className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
                      g.smart_tier === "good"
                        ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300"
                        : g.smart_tier === "bad"
                        ? "bg-rose-100 text-rose-800 dark:bg-rose-950 dark:text-rose-300"
                        : "bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300"
                    }`}
                  >
                    {g.health_status}
                  </span>
                </div>

                <div className="flex items-start gap-2 text-xs text-slate-600 dark:text-slate-300">
                  {g.smart_tier === "bad" && <ShieldAlert className="h-4 w-4 text-rose-500 shrink-0" />}
                  <span>{lang === "id" ? g.gate_reason_id : g.gate_reason_en}</span>
                </div>

                <div className="flex flex-wrap gap-2 pt-1">
                  <button
                    disabled={!g.allow_scan || !isAdmin || runningChkdsk !== null}
                    onClick={() => handleRunChkdsk(g.drive, "scan", g.estimated_duration_scan)}
                    className="btn-secondary text-xs py-1 px-2.5"
                    title={!isAdmin ? "Requires Admin Mode" : g.estimated_duration_scan}
                  >
                    /scan ({g.estimated_duration_scan})
                  </button>
                  <button
                    disabled={!g.allow_spotfix || !isAdmin || runningChkdsk !== null}
                    onClick={() => handleRunChkdsk(g.drive, "spotfix", g.estimated_duration_fix)}
                    className="btn-secondary text-xs py-1 px-2.5"
                    title={!g.allow_spotfix ? "Blocked by SMART gate" : ""}
                  >
                    /spotfix
                  </button>
                  <button
                    disabled={!g.allow_offline_fix || !isAdmin || runningChkdsk !== null}
                    onClick={() => handleRunChkdsk(g.drive, "offlinescanandfix", g.estimated_duration_fix)}
                    className="btn-secondary text-xs py-1 px-2.5"
                    title={!g.allow_offline_fix ? "Blocked by SMART gate" : ""}
                  >
                    /offlinescanandfix
                  </button>
                  <button
                    disabled={!g.allow_full_sector_r || !isAdmin || runningChkdsk !== null}
                    onClick={() => handleRunChkdsk(g.drive, "r", g.estimated_duration_r)}
                    className="btn-secondary text-xs py-1 px-2.5"
                    title={!g.allow_full_sector_r ? "Blocked by SMART gate" : g.estimated_duration_r}
                  >
                    /r ({g.estimated_duration_r})
                  </button>
                </div>
              </div>
            ))}

            {diskRepair.history.length > 0 && (
              <div className="pt-2 space-y-1">
                <div className="text-xs font-semibold text-slate-500">
                  {lang === "id" ? "Riwayat Perbaikan chkdsk:" : "chkdsk History:"}
                </div>
                {diskRepair.history.slice(0, 5).map((h) => (
                  <div key={h.id} className="rounded-lg border border-slate-200 p-2.5 text-xs dark:border-slate-800">
                    <div className="flex justify-between font-mono font-semibold">
                      <span>{h.command} (exit {h.exit_code})</span>
                      <span className="text-slate-400">{h.timestamp_local}</span>
                    </div>
                    <div className="text-slate-600 dark:text-slate-300">
                      {lang === "id" ? h.summary_id : h.summary_en}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </div>

      {/* SMART Disk Health (F6) */}
      <div className="panel-card p-5 space-y-3">
        <h2 className="text-base font-semibold flex items-center gap-2">
          <HardDrive className="h-4 w-4 text-blue-500" />
          {s.smartTitle}
        </h2>
        {hardware?.note && (
          <div className="rounded-lg border border-amber-300/70 bg-amber-50 px-3 py-2 text-xs text-amber-800 dark:border-amber-800 dark:bg-amber-950/30 dark:text-amber-200">
            {hardware.note}
          </div>
        )}
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {hardware?.disks.map((d) => {
            const tierLabel =
              d.status_tier === "good"
                ? s.good
                : d.status_tier === "caution"
                ? s.caution
                : d.status_tier === "bad"
                ? s.bad
                : s.unknown;
            const cls =
              d.status_tier === "good"
                ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300"
                : d.status_tier === "caution"
                ? "bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300"
                : d.status_tier === "bad"
                ? "bg-rose-100 text-rose-800 dark:bg-rose-950 dark:text-rose-300"
                : "bg-slate-200 text-slate-700 dark:bg-slate-800 dark:text-slate-300";
            return (
              <div key={d.device_id + d.model} className="rounded-xl border border-slate-200 p-4 dark:border-slate-800 space-y-2">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="text-sm font-semibold">{d.model}</div>
                    <div className="text-xs text-slate-500">
                      {d.media_type} · {d.interface_type} · {formatBytes(d.size_bytes)}
                    </div>
                  </div>
                  <span className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${cls}`}>
                    {tierLabel}
                  </span>
                </div>
                <div className="grid grid-cols-3 gap-2 text-xs pt-1">
                  <div>
                    <div className="text-slate-500">{lang === "id" ? "Suhu" : "Temp"}</div>
                    <div className="font-semibold tabular-nums">
                      {d.temperature_c !== null ? `${d.temperature_c}°C` : "N/A"}
                    </div>
                  </div>
                  <div>
                    <div className="text-slate-500">Wear</div>
                    <div className="font-semibold tabular-nums">
                      {d.wear_percent !== null ? `${d.wear_percent}%` : "N/A"}
                    </div>
                  </div>
                  <div>
                    <div className="text-slate-500">{lang === "id" ? "Jam Pakai" : "Power-On"}</div>
                    <div className="font-semibold tabular-nums">
                      {d.power_on_hours !== null ? `${d.power_on_hours.toLocaleString()} h` : "N/A"}
                    </div>
                  </div>
                </div>
                {d.note && <div className="text-[11px] text-slate-500">{d.note}</div>}
              </div>
            );
          })}
        </div>
      </div>

      {/* Event Log Anomalies */}
      <div className="panel-card p-5 space-y-3">
        <h2 className="text-base font-semibold flex items-center gap-2">
          <Activity className="h-4 w-4 text-amber-500" />
          {s.eventsTitle}
        </h2>
        {!hardware ? (
          <p className="text-xs text-slate-500">-</p>
        ) : hardware.events.length === 0 ? (
          <div className="flex items-center gap-2 rounded-lg bg-emerald-50 p-3 text-xs text-emerald-800 dark:bg-emerald-950/40 dark:text-emerald-300">
            <CheckCircle2 className="h-4 w-4" />
            <span>{s.noEvents}</span>
          </div>
        ) : (
          <div className="space-y-2">
            {hardware.events.map((ev) => (
              <div key={`${ev.source}-${ev.event_id}`} className="rounded-xl border border-slate-200 p-3.5 dark:border-slate-800">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-xs font-semibold">
                    <AlertTriangle
                      className={`h-4 w-4 ${
                        ev.severity === "critical"
                          ? "text-rose-500"
                          : ev.severity === "warning"
                          ? "text-amber-500"
                          : "text-blue-500"
                      }`}
                    />
                    <span>
                      {ev.source} #{ev.event_id}
                    </span>
                    <span className="rounded bg-slate-200 px-1.5 py-0.5 text-[10px] dark:bg-slate-800">
                      ×{ev.count}
                    </span>
                  </div>
                  <span className="text-[11px] text-slate-500">{ev.last_seen_utc.slice(0, 10)}</span>
                </div>
                <p className="mt-1 text-xs font-medium">
                  {lang === "id" ? ev.meaning_id : ev.meaning_en}
                </p>
                <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
                  {lang === "id" ? "Saran: " : "Action: "}
                  {lang === "id" ? ev.action_id : ev.action_en}
                </p>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* System info */}
      {hardware && (
        <div className="panel-card p-5 space-y-2">
          <h2 className="text-base font-semibold flex items-center gap-2">
            <Cpu className="h-4 w-4 text-indigo-500" />
            {s.systemTitle}
          </h2>
          <div className="grid grid-cols-1 gap-2 text-xs sm:grid-cols-2 lg:grid-cols-3">
            <div><span className="text-slate-500">OS:</span> {hardware.system.os_version || hardware.system.os_name}</div>
            <div><span className="text-slate-500">CPU:</span> {hardware.system.cpu_model} ({hardware.system.cpu_cores} core)</div>
            <div><span className="text-slate-500">RAM:</span> {formatBytes(hardware.system.total_ram_bytes)}</div>
            <div><span className="text-slate-500">Board:</span> {hardware.system.motherboard || "-"}</div>
            <div><span className="text-slate-500">BIOS:</span> {hardware.system.bios_version || "-"}</div>
            <div><span className="text-slate-500">Uptime:</span> {formatUptime(hardware.system.uptime_seconds, lang)}</div>
          </div>
        </div>
      )}
    </div>
  );
}
