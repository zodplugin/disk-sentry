import { useState } from "react";
import { Save, X } from "lucide-react";
import type { AppInfo, AppSettings } from "../types";
import { T, formatBytes } from "../i18n";

interface SettingsModalProps {
  settings: AppSettings;
  appInfo: AppInfo | null;
  onSave: (next: AppSettings) => void;
  onClose: () => void;
}

export function SettingsModal({ settings, appInfo, onSave, onClose }: SettingsModalProps) {
  const [draft, setDraft] = useState<AppSettings>({ ...settings });
  const s = T[draft.language].settingsModal;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/70 p-4 backdrop-blur-sm">
      <div className="w-full max-w-lg rounded-2xl border border-slate-200 bg-white p-5 shadow-2xl dark:border-slate-700 dark:bg-slate-900">
        <div className="flex items-center justify-between">
          <h2 className="text-lg font-semibold">{s.title}</h2>
          <button onClick={onClose} className="rounded-lg p-1 hover:bg-slate-100 dark:hover:bg-slate-800">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 space-y-3 text-sm">
          <div className="grid grid-cols-2 gap-3">
            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.language}</span>
              <select
                value={draft.language}
                onChange={(e) => setDraft({ ...draft, language: e.target.value as "id" | "en" })}
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              >
                <option value="id">Bahasa Indonesia</option>
                <option value="en">English</option>
              </select>
            </label>

            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.theme}</span>
              <select
                value={draft.theme}
                onChange={(e) =>
                  setDraft({ ...draft, theme: e.target.value as "system" | "dark" | "light" })
                }
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              >
                <option value="system">{s.themeSystem}</option>
                <option value="dark">{s.themeDark}</option>
                <option value="light">{s.themeLight}</option>
              </select>
            </label>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.batteryHealthy}</span>
              <input
                type="number"
                min={50}
                max={100}
                value={draft.battery_healthy_min}
                onChange={(e) => setDraft({ ...draft, battery_healthy_min: Number(e.target.value) })}
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              />
            </label>
            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.batteryAging}</span>
              <input
                type="number"
                min={30}
                max={95}
                value={draft.battery_aging_min}
                onChange={(e) => setDraft({ ...draft, battery_aging_min: Number(e.target.value) })}
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              />
            </label>
          </div>

          <div className="grid grid-cols-3 gap-3">
            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.staleDays}</span>
              <input
                type="number"
                min={7}
                value={draft.stale_days}
                onChange={(e) => setDraft({ ...draft, stale_days: Number(e.target.value) })}
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              />
            </label>
            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.maxSnapshots}</span>
              <input
                type="number"
                min={1}
                max={20}
                value={draft.max_snapshots}
                onChange={(e) => setDraft({ ...draft, max_snapshots: Number(e.target.value) })}
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              />
            </label>
            <label className="space-y-1">
              <span className="text-xs text-slate-500">{s.maxIndexMb}</span>
              <input
                type="number"
                min={10}
                max={500}
                value={draft.max_index_mb}
                onChange={(e) => setDraft({ ...draft, max_index_mb: Number(e.target.value) })}
                className="w-full rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
              />
            </label>
          </div>

          <label className="flex items-center gap-2 text-xs pt-1 cursor-pointer">
            <input
              type="checkbox"
              checked={draft.portable_mode}
              onChange={(e) => setDraft({ ...draft, portable_mode: e.target.checked })}
              className="h-4 w-4 accent-blue-600"
            />
            <span>{s.portable}</span>
          </label>

          <label className="flex items-center gap-2 text-xs cursor-pointer">
            <input
              type="checkbox"
              checked={draft.traceless_mode}
              onChange={(e) => setDraft({ ...draft, traceless_mode: e.target.checked })}
              className="h-4 w-4 accent-blue-600"
            />
            <span>{s.traceless}</span>
          </label>

          {appInfo && (
            <div className="rounded-lg bg-slate-100 p-2.5 text-[11px] font-mono text-slate-600 dark:bg-slate-800 dark:text-slate-400 space-y-0.5">
              <div>settings: {appInfo.settings_path}</div>
              <div>index: {appInfo.index_path} ({formatBytes(appInfo.index_size_bytes)})</div>
            </div>
          )}
        </div>

        <div className="mt-5 flex justify-end gap-2">
          <button onClick={onClose} className="btn-secondary">
            {draft.language === "id" ? "Batal" : "Cancel"}
          </button>
          <button onClick={() => onSave(draft)} className="btn-primary">
            <Save className="h-4 w-4" />
            {s.save}
          </button>
        </div>
      </div>
    </div>
  );
}
