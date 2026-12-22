import { useMemo, useState } from "react";
import { ChevronRight, Home } from "lucide-react";
import type { Language, TreemapNode } from "../types";
import { formatBytes } from "../i18n";

interface RectItem {
  node: TreemapNode;
  x: number;
  y: number;
  w: number;
  h: number;
  depth: number;
}

const PALETTE = [
  "#2563eb",
  "#0284c7",
  "#0d9488",
  "#059669",
  "#7c3aed",
  "#9333ea",
  "#d97706",
  "#ea580c",
  "#db2777",
  "#4f46e5",
];

function layoutSliceAndDice(
  nodes: TreemapNode[],
  x: number,
  y: number,
  w: number,
  h: number,
  depth: number,
  out: RectItem[]
) {
  const valid = nodes.filter((n) => n.size > 0);
  const total = valid.reduce((s, n) => s + n.size, 0);
  if (!total || w < 8 || h < 8) return;

  let curX = x;
  let curY = y;
  const horizontal = w >= h;

  for (let i = 0; i < valid.length; i++) {
    const n = valid[i];
    const ratio = n.size / total;
    const isLast = i === valid.length - 1;
    const rw = horizontal ? (isLast ? x + w - curX : Math.max(2, w * ratio)) : w;
    const rh = horizontal ? h : isLast ? y + h - curY : Math.max(2, h * ratio);

    out.push({ node: n, x: curX, y: curY, w: rw, h: rh, depth });

    if (depth < 1 && n.is_dir && n.children.length > 0 && rw > 42 && rh > 34) {
      const pad = 2;
      layoutSliceAndDice(
        n.children.slice(0, 12),
        curX + pad,
        curY + pad + 14,
        rw - pad * 2,
        rh - pad * 2 - 14,
        depth + 1,
        out
      );
    }

    if (horizontal) curX += rw;
    else curY += rh;
  }
}

interface TreemapChartProps {
  lang: Language;
  root: TreemapNode;
  breadcrumbs: { name: string; path: string }[];
  onZoom: (path: string, name: string) => void;
  onBreadcrumb: (index: number) => void;
  onReveal: (path: string) => void;
}

export function TreemapChart({
  lang,
  root,
  breadcrumbs,
  onZoom,
  onBreadcrumb,
  onReveal,
}: TreemapChartProps) {
  const [hovered, setHovered] = useState<TreemapNode | null>(null);
  const width = 1000;
  const height = 390;

  const rects = useMemo(() => {
    const out: RectItem[] = [];
    const kids = root.children && root.children.length > 0 ? root.children : [root];
    layoutSliceAndDice(kids, 2, 2, width - 4, height - 4, 0, out);
    return out;
  }, [root]);

  return (
    <div className="space-y-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
        <div className="flex flex-wrap items-center gap-1 text-slate-600 dark:text-slate-300">
          {breadcrumbs.map((b, idx) => (
            <button
              key={b.path + idx}
              onClick={() => onBreadcrumb(idx)}
              className="inline-flex items-center gap-1 rounded px-1.5 py-0.5 hover:bg-slate-200/70 dark:hover:bg-slate-800"
            >
              {idx === 0 && <Home className="h-3.5 w-3.5" />}
              <span className="max-w-[160px] truncate font-medium">{b.name}</span>
              {idx < breadcrumbs.length - 1 && <ChevronRight className="h-3.5 w-3.5 text-slate-400" />}
            </button>
          ))}
        </div>
        <div className="truncate font-mono text-slate-500 dark:text-slate-400">
          {hovered ? (
            <span>
              <strong className="text-slate-900 dark:text-slate-100">{hovered.name}</strong> —{" "}
              {formatBytes(hovered.size)} · {hovered.path}
            </span>
          ) : (
            lang === "id"
              ? "Klik folder untuk memperbesar (zoom) · klik kanan untuk buka di Explorer"
              : "Click a folder to zoom in · right-click to reveal in Explorer"
          )}
        </div>
      </div>

      <div className="overflow-hidden rounded-xl border border-slate-200 bg-slate-950/90 dark:border-slate-800">
        <svg viewBox={`0 0 ${width} ${height}`} className="h-[360px] w-full block">
          {rects.map((r, idx) => {
            const color = PALETTE[idx % PALETTE.length];
            const isLeaf = r.depth > 0 || !r.node.is_dir || r.node.children.length === 0;
            const opacity = r.depth === 0 ? (isLeaf ? 0.88 : 0.34) : 0.82;
            const showLabel = r.w > 64 && r.h > 22;
            return (
              <g
                key={`${r.node.path}-${r.depth}-${idx}`}
                className="cursor-pointer transition-opacity hover:opacity-100"
                onMouseEnter={() => setHovered(r.node)}
                onMouseLeave={() => setHovered(null)}
                onClick={(e) => {
                  e.stopPropagation();
                  if (r.node.is_dir && r.node.name !== "(lainnya)") {
                    onZoom(r.node.path, r.node.name);
                  } else {
                    onReveal(r.node.path);
                  }
                }}
                onContextMenu={(e) => {
                  e.preventDefault();
                  onReveal(r.node.path);
                }}
              >
                <rect
                  x={r.x}
                  y={r.y}
                  width={Math.max(1, r.w - 1)}
                  height={Math.max(1, r.h - 1)}
                  rx={3}
                  fill={color}
                  fillOpacity={opacity}
                  stroke={hovered?.path === r.node.path ? "#f8fafc" : "#0f172a"}
                  strokeWidth={hovered?.path === r.node.path ? 2 : 0.8}
                />
                {showLabel && (
                  <text
                    x={r.x + 5}
                    y={r.y + 13}
                    fill="#f8fafc"
                    fontSize={r.depth === 0 ? 11 : 10}
                    fontWeight={r.depth === 0 ? 600 : 500}
                    className="pointer-events-none"
                  >
                    {r.node.name.slice(0, Math.max(4, Math.floor((r.w - 10) / 6.8)))}
                    {r.w > 125 ? ` (${formatBytes(r.node.size)})` : ""}
                  </text>
                )}
              </g>
            );
          })}
        </svg>
      </div>
    </div>
  );
}
