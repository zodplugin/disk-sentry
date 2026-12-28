import { useEffect, useState } from "react";
import {
  Clock,
  Copy,
  FileText,
  FolderOpen,
  GitCompare,
  Layers,
  LayoutGrid,
  Loader2,
  Play,
  Search,
  Trash2,
  User,
} from "lucide-react";
import { api } from "../api";
import type {
  DriveAnalysis,
  DriveInfo,
  DuplicateGroup,
  FileSizeItem,
  Language,
  ScanProgress,
  SearchResponse,
  SnapshotDiffResult,
  SnapshotMeta,
  TreemapNode,
} from "../types";
import { T, formatBytes, formatDate } from "../i18n";
import { TreemapChart } from "./TreemapChart";
import { GlossaryTip } from "./GlossaryTip";

type SubView = "treemap" | "folders" | "files" | "extensions" | "profile" | "search" | "duplicates" | "stale" | "diff";

interface StorageTabProps {
  lang: Language;
  drives: DriveInfo[];
  analysis: DriveAnalysis | null;
  snapshots: SnapshotMeta[];
  staleDaysDefault: number;
  scanProgress: ScanProgress | null;
  onScanDrive: (drive: string) => void;
  onLoadSnapshot: (id: number) => void;
  onAnalysisUpdate: (next: DriveAnalysis) => void;
  onNotify: (msg: string) => void;
}

export function StorageTab({
  lang,
  drives,
  analysis,
  snapshots,
  staleDaysDefault,
  scanProgress,
  onScanDrive,
  onLoadSnapshot,
  onAnalysisUpdate,
  onNotify,
}: StorageTabProps) {
  const s = T[lang].storage;
  const [subView, setSubView] = useState<SubView>("treemap");
  const [activeDrive, setActiveDrive] = useState(drives[0]?.letter ?? "C:");
  const [treemapRoot, setTreemapRoot] = useState<TreemapNode | null>(analysis?.treemap ?? null);
  const [breadcrumbs, setBreadcrumbs] = useState<{ name: string; path: string }[]>([]);

  // Instant search state
  const [queryText, setQueryText] = useState("");
  const [extFilter, setExtFilter] = useState("");
  const [minMb, setMinMb] = useState("");
  const [searchRes, setSearchRes] = useState<SearchResponse | null>(null);

  // Duplicates
  const [dups, setDups] = useState<DuplicateGroup[]>([]);
  const [dupLoading, setDupLoading] = useState(false);
  const [dupMinMb, setDupMinMb] = useState(5);

  // Stale files
  const [staleDays, setStaleDays] = useState(staleDaysDefault);
  const [staleItems, setStaleItems] = useState<FileSizeItem[]>([]);

  // Diff
  const [diffOld, setDiffOld] = useState<number>(snapshots[1]?.id ?? snapshots[0]?.id ?? 0);
  const [diffNew, setDiffNew] = useState<number>(snapshots[0]?.id ?? 0);
  const [diffRes, setDiffRes] = useState<SnapshotDiffResult | null>(null);
  const [deletingPath, setDeletingPath] = useState<string | null>(null);

  useEffect(() => {
    if (analysis) {
      setActiveDrive(analysis.snapshot.drive);
      setTreemapRoot(analysis.treemap);
      setBreadcrumbs([{ name: analysis.snapshot.drive, path: analysis.treemap.path }]);
    }
  }, [analysis]);

  useEffect(() => {
    if (snapshots.length >= 2) {
      setDiffNew(snapshots[0].id);
      setDiffOld(snapshots[1].id);
    }
  }, [snapshots]);

  // Live instant search (< 50 ms target)
  useEffect(() => {
    if (subView !== "search") return;
    let cancelled = false;
    api
      .searchFiles({
        text: queryText,
        drive: null,
        extension: extFilter || null,
        min_size: minMb ? Number(minMb) * 1024 * 1024 : null,
        max_size: null,
        folder_prefix: null,
        modified_after: null,
        modified_before: null,
        dirs_only: false,
        limit: 150,
      })
      .then((res) => {
        if (!cancelled) setSearchRes(res);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [subView, queryText, extFilter, minMb, analysis]);

  const handleZoom = async (path: string, name: string) => {
    if (!analysis) return;
    try {
      const node = await api.getTreemapSubtree(analysis.snapshot.drive, path);
      setTreemapRoot(node);
      setBreadcrumbs((prev) => {
        const existingIdx = prev.findIndex((b) => b.path === path);
        if (existingIdx >= 0) return prev.slice(0, existingIdx + 1);
        return [...prev, { name, path }];
      });
    } catch (e) {
      onNotify(String(e));
    }
  };

  const handleBreadcrumb = async (idx: number) => {
    const target = breadcrumbs[idx];
    if (!target || !analysis) return;
    if (idx === 0) {
      setTreemapRoot(analysis.treemap);
      setBreadcrumbs([breadcrumbs[0]]);
    } else {
      await handleZoom(target.path, target.name);
      setBreadcrumbs((prev) => prev.slice(0, idx + 1));
    }
  };

  const handleDeleteTrash = async (path: string) => {
    const ok = window.confirm(
      lang === "id"
        ? `Pindahkan ke Recycle Bin?\n\n${path}`
        : `Move to Recycle Bin?\n\n${path}`
    );
    if (!ok) return;
    setDeletingPath(path);
    try {
      const updated = await api.deleteFileToTrash(path);
      const targetNorm = path.replace(/[\\/]+$/, "").toLowerCase();
      const matchesDeleted = (p: string) => {
        const pn = p.replace(/[\\/]+$/, "").toLowerCase();
        return pn === targetNorm || pn.startsWith(targetNorm + "\\") || pn.startsWith(targetNorm + "/");
      };

      // Immediately remove from instant search results
      setSearchRes((prev) => {
        if (!prev) return prev;
        const nextItems = prev.items.filter((it) => !matchesDeleted(it.path));
        const removed = prev.items.length - nextItems.length;
        return {
          ...prev,
          items: nextItems,
          total_matches: Math.max(0, prev.total_matches - removed),
          indexed_entries: Math.max(0, prev.indexed_entries - removed),
        };
      });

      // Immediately remove from stale & duplicate lists
      setStaleItems((prev) => prev.filter((it) => !matchesDeleted(it.path)));
      setDups((prev) =>
        prev
          .map((g) => {
            const nextFiles = g.files.filter((p) => !matchesDeleted(p));
            return {
              ...g,
              files: nextFiles,
              wasted_bytes: nextFiles.length >= 2 ? g.file_size * (nextFiles.length - 1) : 0,
            };
          })
          .filter((g) => g.files.length >= 2)
      );

      // Update active analysis (Top 50 Files, Top 50 Folders, Extensions, Treemap, counts)
      if (updated) {
        onAnalysisUpdate(updated);
      } else if (analysis) {
        onAnalysisUpdate({
          ...analysis,
          top_files: analysis.top_files.filter((f) => !matchesDeleted(f.path)),
          top_folders: analysis.top_folders.filter((f) => !matchesDeleted(f.path)),
        });
      }

      onNotify(
        lang === "id"
          ? "Dipindahkan ke Recycle Bin dan dihapus dari daftar."
          : "Moved to Recycle Bin and removed from list."
      );
    } catch (e) {
      onNotify(String(e));
    } finally {
      setDeletingPath(null);
    }
  };

  const subTabs: { id: SubView; label: string; icon: typeof LayoutGrid }[] = [
    { id: "treemap", label: s.treemap, icon: LayoutGrid },
    { id: "folders", label: s.topFolders, icon: FolderOpen },
    { id: "files", label: s.topFiles, icon: FileText },
    { id: "extensions", label: s.extensions, icon: Layers },
    { id: "profile", label: s.profile, icon: User },
    { id: "search", label: s.search, icon: Search },
    { id: "duplicates", label: s.duplicates, icon: Copy },
    { id: "stale", label: s.stale, icon: Clock },
    { id: "diff", label: s.diff, icon: GitCompare },
  ];

  return (
    <div className="space-y-4">
      {/* Header + Drive & Snapshot Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">{s.title}</h1>
          <p className="mt-0.5 text-xs text-slate-600 dark:text-slate-400">
            <GlossaryTip term="Treemap" lang={lang} /> · <GlossaryTip term="Snapshot" lang={lang} />{" "}
            {analysis &&
              `— ${analysis.snapshot.drive} · ${analysis.snapshot.method.toUpperCase()} · ${formatBytes(analysis.snapshot.total_logical_bytes)} (${analysis.snapshot.total_files.toLocaleString()} ${lang === "id" ? "berkas" : "files"}, ${(analysis.snapshot.duration_ms / 1000).toFixed(2)}s)`}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <select
            value={activeDrive}
            onChange={(e) => setActiveDrive(e.target.value)}
            className="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-sm dark:border-slate-700 dark:bg-slate-800"
          >
            {drives.map((d) => (
              <option key={d.letter} value={d.letter}>
                {d.letter} {d.label} ({d.filesystem})
              </option>
            ))}
          </select>

          <button
            onClick={() => onScanDrive(activeDrive)}
            disabled={Boolean(scanProgress?.is_running)}
            className="btn-primary py-1.5"
          >
            <Play className="h-3.5 w-3.5" />
            {T[lang].scanNow}
          </button>

          {snapshots.length > 0 && (
            <select
              value={analysis?.snapshot.id ?? ""}
              onChange={(e) => {
                const id = Number(e.target.value);
                if (id) onLoadSnapshot(id);
              }}
              className="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800"
            >
              {snapshots.map((sn) => (
                <option key={sn.id} value={sn.id}>
                  {sn.drive} · {sn.created_local} ({formatBytes(sn.total_logical_bytes)})
                </option>
              ))}
            </select>
          )}
        </div>
      </div>

      {/* Sub-navigation bar */}
      <div className="flex flex-wrap gap-1.5 border-b border-slate-200 pb-2 dark:border-slate-800">
        {subTabs.map((t) => {
          const Icon = t.icon;
          const active = subView === t.id;
          return (
            <button
              key={t.id}
              onClick={() => setSubView(t.id)}
              className={`inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium transition ${
                active
                  ? "bg-blue-600 text-white shadow-sm"
                  : "text-slate-600 hover:bg-slate-200/70 dark:text-slate-300 dark:hover:bg-slate-800"
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {!analysis && subView !== "search" && subView !== "diff" ? (
        <div className="panel-card p-10 text-center text-sm text-slate-500 dark:text-slate-400">
          {s.emptySnapshot}
        </div>
      ) : null}

      {/* Treemap */}
      {subView === "treemap" && analysis && treemapRoot && (
        <div className="panel-card p-4">
          <TreemapChart
            lang={lang}
            root={treemapRoot}
            breadcrumbs={breadcrumbs}
            onZoom={handleZoom}
            onBreadcrumb={handleBreadcrumb}
            onReveal={(p) => api.revealPath(p).catch((e) => onNotify(String(e)))}
          />
          {analysis.snapshot.notice && (
            <p className="mt-2 text-xs text-slate-500 dark:text-slate-400">{analysis.snapshot.notice}</p>
          )}
        </div>
      )}

      {/* Top 50 Folders */}
      {subView === "folders" && analysis && (
        <div className="panel-card overflow-hidden">
          <div className="max-h-[470px] overflow-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                <tr>
                  <th className="px-3 py-2.5 font-semibold">#</th>
                  <th className="px-3 py-2.5 font-semibold">Folder</th>
                  <th className="px-3 py-2.5 font-semibold text-right">Logical</th>
                  <th className="px-3 py-2.5 font-semibold text-right">Allocated</th>
                  <th className="px-3 py-2.5 font-semibold text-right">%</th>
                  <th className="px-3 py-2.5 font-semibold text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {analysis.top_folders.map((f, i) => (
                  <tr key={f.path} className="hover:bg-slate-50 dark:hover:bg-slate-800/40">
                    <td className="px-3 py-2 text-slate-400 tabular-nums">{i + 1}</td>
                    <td className="px-3 py-2 font-mono max-w-[440px] truncate" title={f.path}>
                      {f.path}
                    </td>
                    <td className="px-3 py-2 text-right font-semibold tabular-nums">{formatBytes(f.size_logical)}</td>
                    <td className="px-3 py-2 text-right text-slate-500 tabular-nums">{formatBytes(f.size_allocated)}</td>
                    <td className="px-3 py-2 text-right tabular-nums">{f.percent_of_drive.toFixed(1)}%</td>
                    <td className="px-3 py-2 text-right">
                      <button
                        onClick={() => api.revealPath(f.path)}
                        className="rounded px-2 py-1 text-blue-600 hover:bg-blue-50 dark:text-blue-400 dark:hover:bg-blue-950/40"
                        title={s.openExplorer}
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Top 50 Files */}
      {subView === "files" && analysis && (
        <div className="panel-card overflow-hidden">
          <div className="max-h-[470px] overflow-auto">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                <tr>
                  <th className="px-3 py-2.5 font-semibold">#</th>
                  <th className="px-3 py-2.5 font-semibold">File</th>
                  <th className="px-3 py-2.5 font-semibold text-right">Size</th>
                  <th className="px-3 py-2.5 font-semibold text-right">Modified</th>
                  <th className="px-3 py-2.5 font-semibold text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {analysis.top_files.map((f, i) => (
                  <tr key={f.path} className="hover:bg-slate-50 dark:hover:bg-slate-800/40">
                    <td className="px-3 py-2 text-slate-400 tabular-nums">{i + 1}</td>
                    <td className="px-3 py-2 font-mono max-w-[460px] truncate" title={f.path}>
                      {f.path}
                    </td>
                    <td className="px-3 py-2 text-right font-semibold tabular-nums">{formatBytes(f.size_logical)}</td>
                    <td className="px-3 py-2 text-right text-slate-500">{formatDate(f.modified_utc, lang)}</td>
                    <td className="px-3 py-2 text-right space-x-1">
                      <button
                        onClick={() => api.revealPath(f.path)}
                        className="rounded p-1 text-blue-600 hover:bg-blue-50 dark:text-blue-400"
                        title={s.openExplorer}
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => handleDeleteTrash(f.path)}
                        disabled={deletingPath === f.path}
                        className="rounded p-1 text-rose-600 hover:bg-rose-50 disabled:opacity-50 dark:text-rose-400"
                        title={s.deleteTrash}
                      >
                        {deletingPath === f.path ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <Trash2 className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Extensions */}
      {subView === "extensions" && analysis && (
        <div className="panel-card p-4 space-y-2.5">
          {analysis.extensions.map((ext) => (
            <div key={ext.extension} className="space-y-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-mono font-semibold">{ext.extension}</span>
                <span className="tabular-nums text-slate-600 dark:text-slate-300">
                  {formatBytes(ext.total_bytes)} · {ext.file_count.toLocaleString()} {lang === "id" ? "berkas" : "files"} ({ext.percent.toFixed(1)}%)
                </span>
              </div>
              <div className="h-2 overflow-hidden rounded-full bg-slate-200 dark:bg-slate-800">
                <div
                  className="h-full rounded-full bg-indigo-500"
                  style={{ width: `${Math.max(1.5, Math.min(100, ext.percent))}%` }}
                />
              </div>
            </div>
          ))}
        </div>
      )}

      {/* User profile breakdown */}
      {subView === "profile" && analysis && (
        <div className="panel-card p-4 space-y-2.5">
          {analysis.profile_breakdown.length === 0 ? (
            <p className="text-xs text-slate-500">
              {lang === "id"
                ? "Tidak ada folder profil pengguna di drive ini."
                : "No user profile folders detected on this drive."}
            </p>
          ) : (
            analysis.profile_breakdown.map((p) => (
              <div key={p.path} className="flex items-center justify-between border-b border-slate-100 pb-2 text-xs last:border-0 dark:border-slate-800">
                <div>
                  <div className="font-semibold">{p.name}</div>
                  <div className="font-mono text-[11px] text-slate-500">{p.path}</div>
                </div>
                <div className="flex items-center gap-3">
                  <span className="font-bold tabular-nums">{formatBytes(p.size_logical)}</span>
                  <button
                    onClick={() => api.revealPath(p.path)}
                    className="btn-secondary py-1 px-2 text-xs"
                  >
                    <FolderOpen className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            ))
          )}
        </div>
      )}

      {/* Instant Search (F4) */}
      {subView === "search" && (
        <div className="panel-card p-4 space-y-3">
          <div className="flex flex-wrap gap-2">
            <div className="relative flex-1 min-w-[240px]">
              <Search className="pointer-events-none absolute left-3 top-2.5 h-4 w-4 text-slate-400" />
              <input
                type="text"
                value={queryText}
                onChange={(e) => setQueryText(e.target.value)}
                placeholder={s.searchPlaceholder}
                className="w-full rounded-lg border border-slate-300 bg-white py-2 pl-9 pr-3 text-sm outline-none focus:border-blue-500 dark:border-slate-700 dark:bg-slate-800"
              />
            </div>
            <input
              type="text"
              value={extFilter}
              onChange={(e) => setExtFilter(e.target.value)}
              placeholder="ext (mp4, iso)"
              className="w-32 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-800"
            />
            <input
              type="number"
              min={0}
              value={minMb}
              onChange={(e) => setMinMb(e.target.value)}
              placeholder="Min MB"
              className="w-28 rounded-lg border border-slate-300 bg-white px-3 py-2 text-sm dark:border-slate-700 dark:bg-slate-800"
            />
          </div>

          <div className="text-xs text-slate-500 tabular-nums">
            {searchRes
              ? lang === "id"
                ? `${searchRes.total_matches.toLocaleString()} hasil dari ${searchRes.indexed_entries.toLocaleString()} entri · ${(searchRes.elapsed_us / 1000).toFixed(2)} ms`
                : `${searchRes.total_matches.toLocaleString()} matches from ${searchRes.indexed_entries.toLocaleString()} entries · ${(searchRes.elapsed_us / 1000).toFixed(2)} ms`
              : lang === "id"
              ? "Ketik untuk mencari..."
              : "Type to search..."}
          </div>

          <div className="max-h-[400px] overflow-auto rounded-lg border border-slate-200 dark:border-slate-800">
            <table className="w-full text-left text-xs">
              <thead className="sticky top-0 bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                <tr>
                  <th className="px-3 py-2">Name</th>
                  <th className="px-3 py-2">Path</th>
                  <th className="px-3 py-2 text-right">Size</th>
                  <th className="px-3 py-2 text-right">Action</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {searchRes?.items.map((item) => (
                  <tr key={item.path} className="hover:bg-slate-50 dark:hover:bg-slate-800/40">
                    <td className="px-3 py-1.5 font-medium max-w-[200px] truncate">{item.name}</td>
                    <td className="px-3 py-1.5 font-mono text-slate-500 max-w-[360px] truncate" title={item.path}>
                      {item.path}
                    </td>
                    <td className="px-3 py-1.5 text-right tabular-nums">{formatBytes(item.size_logical)}</td>
                    <td className="px-3 py-1.5 text-right space-x-1">
                      <button
                        onClick={() => api.revealPath(item.path)}
                        className="rounded p-1 text-blue-600 hover:bg-blue-50 dark:text-blue-400"
                        title={s.openExplorer}
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => {
                          navigator.clipboard.writeText(item.path);
                          onNotify(T[lang].copied);
                        }}
                        className="rounded p-1 text-slate-600 hover:bg-slate-200 dark:text-slate-300"
                        title={s.copyPath}
                      >
                        <Copy className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={() => handleDeleteTrash(item.path)}
                        disabled={deletingPath === item.path}
                        className="rounded p-1 text-rose-600 hover:bg-rose-50 disabled:opacity-50 dark:text-rose-400"
                        title={s.deleteTrash}
                      >
                        {deletingPath === item.path ? (
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                        ) : (
                          <Trash2 className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Duplicates */}
      {subView === "duplicates" && analysis && (
        <div className="panel-card p-4 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <label className="text-xs text-slate-600 dark:text-slate-300">Min MB:</label>
            <input
              type="number"
              min={1}
              value={dupMinMb}
              onChange={(e) => setDupMinMb(Number(e.target.value) || 1)}
              className="w-20 rounded-lg border border-slate-300 bg-white px-2 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800"
            />
            <button
              disabled={dupLoading}
              onClick={async () => {
                setDupLoading(true);
                try {
                  const res = await api.findDuplicates(analysis.snapshot.drive, null, dupMinMb);
                  setDups(res);
                } catch (e) {
                  onNotify(String(e));
                } finally {
                  setDupLoading(false);
                }
              }}
              className="btn-primary py-1.5 text-xs"
            >
              {dupLoading ? "Hashing BLAKE3..." : s.findDuplicates}
            </button>
          </div>
          <div className="max-h-[380px] overflow-auto space-y-2">
            {dups.map((g) => (
              <div key={g.hash} className="rounded-lg border border-slate-200 p-3 dark:border-slate-800">
                <div className="flex items-center justify-between text-xs font-semibold">
                  <span>
                    {g.files.length}× {formatBytes(g.file_size)}
                  </span>
                  <span className="text-amber-600 dark:text-amber-400">
                    {lang === "id" ? "Potensi hemat: " : "Reclaimable: "}
                    {formatBytes(g.wasted_bytes)}
                  </span>
                </div>
                <ul className="mt-1.5 space-y-1 font-mono text-[11px] text-slate-500">
                  {g.files.map((p) => (
                    <li key={p} className="flex items-center justify-between gap-2">
                      <span className="truncate">{p}</span>
                      <button
                        onClick={() => api.revealPath(p)}
                        className="shrink-0 text-blue-500 hover:underline"
                      >
                        {lang === "id" ? "Buka" : "Reveal"}
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Stale files */}
      {subView === "stale" && analysis && (
        <div className="panel-card p-4 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <label className="text-xs text-slate-600 dark:text-slate-300">
              {lang === "id" ? "Tidak diakses ≥ hari:" : "Not accessed ≥ days:"}
            </label>
            <input
              type="number"
              min={7}
              value={staleDays}
              onChange={(e) => setStaleDays(Number(e.target.value) || 180)}
              className="w-24 rounded-lg border border-slate-300 bg-white px-2 py-1.5 text-xs dark:border-slate-700 dark:bg-slate-800"
            />
            <button
              onClick={async () => {
                try {
                  const res = await api.findStaleFiles(analysis.snapshot.drive, staleDays);
                  setStaleItems(res);
                } catch (e) {
                  onNotify(String(e));
                }
              }}
              className="btn-primary py-1.5 text-xs"
            >
              {s.findStale}
            </button>
          </div>
          <div className="max-h-[380px] overflow-auto">
            <table className="w-full text-left text-xs">
              <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                {staleItems.map((f) => (
                  <tr key={f.path}>
                    <td className="py-1.5 font-mono truncate max-w-[440px]" title={f.path}>
                      {f.path}
                    </td>
                    <td className="py-1.5 text-right tabular-nums font-semibold">{formatBytes(f.size_logical)}</td>
                    <td className="py-1.5 text-right text-slate-500">{formatDate(f.accessed_utc || f.modified_utc, lang)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* Snapshot Diff */}
      {subView === "diff" && (
        <div className="panel-card p-4 space-y-3">
          {snapshots.length < 2 ? (
            <p className="text-xs text-slate-500">
              {lang === "id"
                ? "Butuh minimal 2 snapshot untuk membandingkan pertumbuhan storage."
                : "At least 2 snapshots are required to compare storage growth."}
            </p>
          ) : (
            <>
              <div className="flex flex-wrap items-center gap-2 text-xs">
                <select
                  value={diffOld}
                  onChange={(e) => setDiffOld(Number(e.target.value))}
                  className="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-700 dark:bg-slate-800"
                >
                  {snapshots.map((sn) => (
                    <option key={sn.id} value={sn.id}>
                      {lang === "id" ? "Lama: " : "Old: "}
                      {sn.drive} · {sn.created_local}
                    </option>
                  ))}
                </select>
                <span>→</span>
                <select
                  value={diffNew}
                  onChange={(e) => setDiffNew(Number(e.target.value))}
                  className="rounded-lg border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-700 dark:bg-slate-800"
                >
                  {snapshots.map((sn) => (
                    <option key={sn.id} value={sn.id}>
                      {lang === "id" ? "Baru: " : "New: "}
                      {sn.drive} · {sn.created_local}
                    </option>
                  ))}
                </select>
                <button
                  onClick={async () => {
                    try {
                      const res = await api.compareSnapshots(diffOld, diffNew);
                      setDiffRes(res);
                    } catch (e) {
                      onNotify(String(e));
                    }
                  }}
                  className="btn-primary py-1.5 text-xs"
                >
                  {s.compare}
                </button>
              </div>
              {diffRes && (
                <div className="space-y-2">
                  <div className="text-xs font-semibold">
                    Total delta:{" "}
                    <span className={diffRes.delta_total_bytes >= 0 ? "text-amber-500" : "text-emerald-500"}>
                      {diffRes.delta_total_bytes >= 0 ? "+" : "-"}
                      {formatBytes(Math.abs(diffRes.delta_total_bytes))}
                    </span>
                  </div>
                  <div className="max-h-[360px] overflow-auto">
                    <table className="w-full text-left text-xs">
                      <tbody className="divide-y divide-slate-200 dark:divide-slate-800">
                        {diffRes.items.map((it) => (
                          <tr key={it.path}>
                            <td className="py-1.5 pr-2">
                              <span
                                className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${
                                  it.status === "grown" || it.status === "new"
                                    ? "bg-amber-100 text-amber-800 dark:bg-amber-950 dark:text-amber-300"
                                    : "bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-300"
                                }`}
                              >
                                {it.status}
                              </span>
                            </td>
                            <td className="py-1.5 font-mono truncate max-w-[420px]">{it.path}</td>
                            <td className="py-1.5 text-right tabular-nums font-semibold">
                              {it.delta_bytes >= 0 ? "+" : "-"}
                              {formatBytes(Math.abs(it.delta_bytes))}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      )}
    </div>
  );
}
