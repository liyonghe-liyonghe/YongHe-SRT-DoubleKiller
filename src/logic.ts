// 前端纯逻辑（可被 vitest 直接单测，不依赖 DOM / Tauri API）。
// 审阅状态切换、文件筛选与统计计算集中在此，UI 层只做渲染与事件转发。

/** 审阅按钮动作：approve / reject；后端存储态为 approved / rejected（与 preview.ts / Rust Review 对齐）。 */
export function reviewToggleAction(current: string, act: "approve" | "reject"): "approve" | "reject" | "toggle-off" {
  const stored = act === "approve" ? "approved" : "rejected";
  return current === stored ? "toggle-off" : act;
}

export interface FileRowLike {
  path: string;
  entries?: number;
  changed?: number;
  modified?: boolean;
  overlaps?: number;
  consecutives?: number;
  status?: "ok" | "error" | "modified" | string;
}

export interface FilterOptions {
  query?: string;
  onlyChanged?: boolean;
  status?: string;
}

/** 文件列表筛选：关键字（路径不区分大小写子串）+ 仅显示有改动 + 状态过滤（纯函数，不改原数组）。 */
export function filterRows<T extends FileRowLike>(rows: readonly T[], opts: FilterOptions): T[] {
  const q = (opts.query || "").trim().toLowerCase();
  return rows.filter((r) => {
    if (q && !r.path.toLowerCase().includes(q)) return false;
    if (opts.onlyChanged && !(r.modified || (r.changed || 0) > 0)) return false;
    if (opts.status && opts.status !== "all" && (r.status || "") !== opts.status) return false;
    return true;
  });
}

export interface StatsInput {
  entries?: number;
  changed?: number;
  modified?: boolean;
  overlaps?: number;
  consecutives?: number;
  status?: string;
}

export interface FileStats {
  files: number;
  okFiles: number;
  errorFiles: number;
  modifiedFiles: number;
  totalEntries: number;
  changedEntries: number;
  overlaps: number;
  consecutives: number;
  changedRatio: number;
}

/** 统计计算：文件数/成功/失败/改动文件数/条目与改动条目/重叠与连续重复/改动占比（0..1，四舍五入到 4 位）。 */
export function summarize(rows: readonly StatsInput[]): FileStats {
  const stats: FileStats = {
    files: rows.length,
    okFiles: 0,
    errorFiles: 0,
    modifiedFiles: 0,
    totalEntries: 0,
    changedEntries: 0,
    overlaps: 0,
    consecutives: 0,
    changedRatio: 0,
  };
  for (const r of rows) {
    if (r.status === "error") stats.errorFiles++;
    else stats.okFiles++;
    if (r.modified || (r.changed || 0) > 0) stats.modifiedFiles++;
    stats.totalEntries += r.entries || 0;
    stats.changedEntries += r.changed || 0;
    stats.overlaps += r.overlaps || 0;
    stats.consecutives += r.consecutives || 0;
  }
  stats.changedRatio = stats.totalEntries > 0 ? Math.round((stats.changedEntries / stats.totalEntries) * 10000) / 10000 : 0;
  return stats;
}
