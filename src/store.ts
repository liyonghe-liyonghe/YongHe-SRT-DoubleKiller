// 全局状态与轻量工具（复刻原版分域门面，单一数据源）
import { api, errMessage, type Config, type FileMeta, type PreviewModel, type SnapshotView } from "./api";
import { t } from "./i18n";

export interface AppState {
  cfg: Config | null;
  dirs: string[];
  symbols: string[];
  files: FileMeta[];
  lastStats: { total: number; modified: number; errors: number };
  hasScanned: boolean;
  selected: Set<number>;
  lastSelected: number;
  kbAnchor: number;
  collapsedGroups: Record<string, boolean>;
  flSearch: string;
  flQuick: string;
  sortKey: string;
  sortDir: number;
  pvModel: PreviewModel | null;
  currentPreviewIdx: number;
  diffCursor: number;
  pvSearchTerm: string;
  pvSearchMarks: HTMLElement[];
  pvSearchCur: number;
  taskId: number;
  taskKind: "" | "scan" | "analyze" | "batch" | "clean";
  taskRunning: boolean;
  taskPaused: boolean;
  silentBatch: boolean;
  undoAvailable: boolean;
  redoAvailable: boolean;
  snapshot: SnapshotView | null;
  debugTrace: { time: string; label: string; error: string }[];
}

export const g: AppState = {
  cfg: null,
  dirs: [],
  symbols: [],
  files: [],
  lastStats: { total: 0, modified: 0, errors: 0 },
  hasScanned: false,
  selected: new Set<number>(),
  lastSelected: -1,
  kbAnchor: -1,
  collapsedGroups: {},
  flSearch: "",
  flQuick: "",
  sortKey: "",
  sortDir: 1,
  pvModel: null,
  currentPreviewIdx: -1,
  diffCursor: -1,
  pvSearchTerm: "",
  pvSearchMarks: [],
  pvSearchCur: -1,
  taskId: 0,
  taskKind: "",
  taskRunning: false,
  taskPaused: false,
  silentBatch: false,
  undoAvailable: false,
  redoAvailable: false,
  snapshot: null,
  debugTrace: [],
};

export function pushDebugTrace(label: string, err: unknown): void {
  try {
    if (g.debugTrace.length >= 200) g.debugTrace.shift();
    g.debugTrace.push({
      time: new Date().toISOString(),
      label,
      error: err instanceof Error ? err.message : String(err),
    });
  } catch {
    /* 末级防线 */
  }
}

export function silentCatch<T>(fn: () => T, label: string): T | undefined {
  try {
    return fn();
  } catch (e) {
    pushDebugTrace(label, e);
    return undefined;
  }
}

export function dumpDebugTrace(): string {
  return g.debugTrace.map((d) => `[${d.time}] ${d.label}: ${d.error}`).join("\n");
}

export async function jsLog(level: string, msg: string): Promise<void> {
  try {
    await api.jsLog(level, msg);
  } catch (e) {
    pushDebugTrace("jsLog", e);
  }
}

export async function saveConfig(quiet = true): Promise<Config | null> {
  if (!g.cfg) return null;
  try {
    const saved = await api.configSave(g.cfg, quiet);
    g.cfg = saved;
    return saved;
  } catch (e) {
    await jsLog("ERROR", t("log.configSaveFail", { msg: errMessage(e) }));
    return null;
  }
}

export function statusGroupKey(status: string): string {
  if (status === "scanned_modified") return "modified";
  if (status === "scanned_clean") return "clean";
  if (status === "error") return "error";
  if (status === "processed") return "processed";
  return "pending";
}

export const STATUS_GROUP_ORDER = ["pending", "modified", "clean", "error", "processed"];

export function getStatusIcon(status: string): string {
  switch (status) {
    case "pending":
      return "⏳";
    case "scanned_clean":
      return "✅";
    case "scanned_modified":
      return "🔄";
    case "processed":
      return "✔️";
    case "error":
      return "❌";
    default:
      return "⚪";
  }
}

export function formatFileSize(bytes: number): string {
  if (bytes < 1024) return bytes + "B";
  if (bytes < 1048576) return Math.round(bytes / 1024) + "KB";
  return (bytes / 1048576).toFixed(1) + "MB";
}

function pad2(n: number): string {
  return n < 10 ? "0" + n : "" + n;
}

export function formatMtime(ms: number): string {
  try {
    const d = new Date(ms);
    if (isNaN(d.getTime())) return "-";
    return (
      d.getFullYear() + "-" + pad2(d.getMonth() + 1) + "-" + pad2(d.getDate()) + " " + pad2(d.getHours()) + ":" + pad2(d.getMinutes())
    );
  } catch {
    return "-";
  }
}

export function formatDuration(ms: number): string {
  const totalSec = Math.max(0, Math.round(ms / 1000));
  if (totalSec < 60) return t("unit.sec", { n: totalSec });
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  if (min < 60) return t("unit.minSec", { m: min, s: sec });
  const h = Math.floor(min / 60);
  return t("unit.hourMin", { h, m: min % 60 });
}

export function getSelectedIdxs(): number[] {
  return Array.from(g.selected).sort((a, b) => a - b);
}

export function findFileByIdx(idx: number): FileMeta | undefined {
  return g.files.find((f) => f.idx === idx);
}
