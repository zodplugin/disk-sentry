import {
  Activity,
  AlertTriangle,
  BatteryCharging,
  CheckCircle2,
  Cpu,
  HardDrive,
  RefreshCw,
} from "lucide-react";
import type { BatteryHistoryPoint, BatteryReport, HardwareReport, Language } from "../types";
import { T, formatBytes, formatUptime } from "../i18n";
import { GlossaryTip } from "./GlossaryTip";

interface HealthTabProps {
  lang: Language;
  battery: BatteryReport | null;
  hardware: HardwareReport | null;
  loading: boolean;
  onRefresh: () => void;
}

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

export function HealthTab({ lang, battery, hardware, loading, onRefresh }: HealthTabProps) {
  const s = T[lang].health;
  const trendData =
    battery && battery.history.length >= 2
      ? battery.history
      : battery?.tracked_history ?? [];

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{s.title}</h1>
          <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
            <GlossaryTip term="SMART" lang={lang} /> · powercfg /batteryreport · Windows Event Log
          </p>
        </div>
        <button onClick={onRefresh} disabled={loading} className="btn-primary">
          <RefreshCw className={`h-4 w-4 ${loading ? "animate-spin" : ""}`} />
          {s.checkAll}
        </button>
      </div>

      {/* Battery section (F5) */}
      <div className="panel-card p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold flex items-center gap-2">
            <BatteryCharging className="h-4 w-4 text-emerald-500" />
            {s.batteryTitle}
          </h2>
          {battery?.has_battery && (
            <span
              className={`rounded-full px-3 py-0.5 text-xs font-semibold ${
                battery.status_tier === "healthy"
                  ? "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300"
                  : battery.status_tier === "aging"
                  ? "bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300"
                  : "bg-rose-100 text-rose-800 dark:bg-rose-950 dark:text-rose-300"
              }`}
            >
              {lang === "id" ? battery.status_label_id : battery.status_label_en}
            </span>
          )}
        </div>

        {!battery ? (
          <p className="text-xs text-slate-500">
            {lang === "id"
              ? "Tekan 'Periksa Sekarang' untuk menghasilkan laporan baterai resmi Windows."
              : "Click 'Run Health Check' to generate the official Windows battery report."}
          </p>
        ) : !battery.has_battery ? (
          <div className="rounded-lg bg-slate-100 p-4 text-sm text-slate-600 dark:bg-slate-800/70 dark:text-slate-300">
            {lang === "id" ? battery.advice_id : battery.advice_en}
            {battery.note && <div className="mt-1 text-xs text-slate-500">{battery.note}</div>}
          </div>
        ) : (
          <>
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{lang === "id" ? "Kesehatan Baterai" : "Battery Health"}</div>
                <div className="mt-1 text-2xl font-bold tabular-nums">{battery.health_percent.toFixed(1)}%</div>
                {battery.charge_percent !== null && (
                  <div className="text-[11px] text-slate-500">
                    {Math.round(battery.charge_percent)}%{" "}
                    {battery.is_charging ? (lang === "id" ? "(mengisi)" : "(charging)") : ""}
                  </div>
                )}
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{s.fullCap}</div>
                <div className="mt-1 text-xl font-bold tabular-nums">
                  {battery.full_charge_capacity_mwh.toLocaleString()} mWh
                </div>
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{s.designCap}</div>
                <div className="mt-1 text-xl font-bold tabular-nums">
                  {battery.design_capacity_mwh.toLocaleString()} mWh
                </div>
              </div>
              <div className="rounded-lg bg-slate-100 p-3 dark:bg-slate-800/70">
                <div className="text-xs text-slate-500">{s.cycles}</div>
                <div className="mt-1 text-xl font-bold tabular-nums">
                  {battery.cycle_count ?? "N/A"}
                </div>
                <div className="text-[11px] text-slate-500 truncate">
                  {battery.manufacturer} {battery.chemistry}
                </div>
              </div>
            </div>
            <p className="text-xs text-slate-600 dark:text-slate-300">
              {lang === "id" ? battery.advice_id : battery.advice_en}
            </p>
            <div>
              <div className="mb-1 text-xs font-medium text-slate-500">{s.trend}</div>
              <BatteryTrendChart points={trendData} lang={lang} />
            </div>
          </>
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
                      {d.power_on_hours !== null ? `${d.power_on_hours.toLocaleString()} j` : "N/A"}
                    </div>
                  </div>
                </div>
                {d.uncorrectable_errors !== null && d.uncorrectable_errors > 0 && (
                  <div className="text-xs text-rose-500 font-medium">
                    Uncorrectable errors: {d.uncorrectable_errors}
                  </div>
                )}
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
