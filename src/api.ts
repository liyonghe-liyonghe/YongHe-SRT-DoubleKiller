// IPC 封装：与 Rust 后端 commands / events 一一对应
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { t } from "./i18n";
import { localizeBackendText } from "./backend_i18n";

export interface Summary {
  total: number;
  changed: number;
  overlaps: number;
  consecutives: number;
}

export interface FileMeta {
  idx: number;
  path: string;
  name: string;
  dir: string;
  size: number;
  mtimeMs: number;
  format: string;
  status: string;
  statusDetail: string | null;
  isCopy: boolean;
  origPath: string | null;
  fingerprint: string;
  encoding: string | null;
  encConfidence: number | null;
  summary: Summary | null;
}

export interface PresetLocalized {
  zh: string;
  en: string;
}

/** 预设只映射 CleanRules 字段（不含界面参数） */
export interface PresetRules {
  exact: boolean;
  time_overlap: boolean;
  consecutive: boolean;
  char_repeat: boolean;
  symbols_enabled: boolean;
  symbols: string[];
  append_spaces: boolean;
  keep_repeats: number;
  keep_bom: boolean;
  force_utf8_no_bom: boolean;
  target_encoding: string;
  recursive: boolean;
}

export interface Preset {
  $schema?: string;
  id: string;
  name: PresetLocalized;
  description: PresetLocalized;
  version: string;
  author: string;
  license: string;
  minAppVersion: string;
  tags: string[];
  rules: PresetRules;
  notes?: string;
}

export interface PresetError {
  field: string;
  message: string;
}

export interface PresetLoadResult {
  ok: boolean;
  preset: Preset | null;
  error: PresetError | null;
}

export interface Config {
  schema_version: string;
  active_preset: string;
  exact: boolean;
  time_overlap: boolean;
  consecutive: boolean;
  char_repeat: boolean;
  symbols_enabled: boolean;
  symbols: string[];
  append_spaces: boolean;
  keep_repeats: number;
  keep_bom: boolean;
  force_utf8_no_bom: boolean;
  target_encoding: string;
  recursive: boolean;
  analysis_concurrency: number;
  analyze_limit: number;
  diff_strategy: string;
  render_ass: boolean;
  sync_scroll: boolean;
  show_diff_only: boolean;
  ui_mode: string;
  group_strategy: string;
  adv_collapsed: boolean;
  pv_set_collapsed: boolean;
  ui_scale: number;
  theme: string;
  lang: string;
  col_widths: Record<string, number>;
  col_wrap: Record<string, boolean>;
  dir_item_width: number;
  dir_item_wrap: boolean;
  split_left_pct: number;
  split_right_pct: number;
  dirs: string[];
  fmt_filters: Record<string, boolean>;
}

export interface DiffOp {
  t: string;
  s: string;
}

export interface PreviewLine {
  orig: string;
  proc: string;
  changed: boolean;
  fallback: boolean;
  ops: DiffOp[] | null;
}

export interface PreviewEntry {
  subIdx: number;
  indexLabel: string;
  timeDisplay: string;
  origText: string;
  procText: string;
  isDiff: boolean;
  health: string | null;
  review: string | null;
  lines: PreviewLine[];
}

export interface PreviewModel {
  idx: number;
  name: string;
  format: string;
  encoding: string | null;
  encConfidence: number | null;
  summary: Summary | null;
  modified: boolean;
  entries: PreviewEntry[];
  visible: number[];
  diffs: number[];
}

export interface DirAddResult {
  dirs: string[];
  added: number;
  skipped: number;
  errors: number;
}

export interface MutationOutcome {
  files: FileMeta[];
  toast: string;
  undoAvailable: boolean;
  redoAvailable: boolean;
}

export interface ConflictInfo {
  origPath: string;
  message: string;
}

export interface UndoResult {
  files: FileMeta[];
  toast: string;
  conflict: ConflictInfo | null;
  undoAvailable: boolean;
  redoAvailable: boolean;
}

export interface SymbolResult {
  symbols: string[];
  added: number;
  dup: number;
}

export interface BackupDir {
  path: string;
  size: number;
}

export interface BackupScan {
  dirs: BackupDir[];
  totalSize: number;
}

export interface SnapshotView {
  op: string;
  time: string;
  done: number;
  total: number;
  current: string;
  version: string;
  selHash: string;
  valid: boolean;
  invalidReason: string | null;
}

export interface LogEntry {
  ts: string;
  level: string;
  line: string;
}

export interface TestReport {
  passed: number;
  failed: number;
  results: string[];
}

export interface AppInfo {
  version: string;
  configDir: string;
  logDir: string;
  sessionLog: string;
  firstRun: boolean;
  systemLocale: string;
}

export interface FilesChanged {
  updated: FileMeta[];
  added: FileMeta[];
  removed_paths: string[];
}

export interface FilesListResult {
  files: FileMeta[];
  total: number;
  modified: number;
  errors: number;
}

export interface BatchDone {
  ok: number;
  fail: number;
  skip: number;
  failures: { path: string; reason: string }[];
  title: string;
  action: string;
  stopped: boolean;
}

export interface BatchProgress {
  done: number;
  total: number;
  eta_ms: number;
  paused: boolean;
}

export interface BatchItemEvent {
  name: string;
  status: string;
  elapsed_ms: number | null;
  reason: string | null;
}

export interface AnalyzeProgress {
  done: number;
  total: number;
  eta_ms: number;
}

export interface AnalyzeDone {
  modified: number;
  errors: number;
  pending: number;
  cache_hits: number;
  cached: number;
  total_entries: number;
  total_changed: number;
  total_overlaps: number;
  total_consecutives: number;
  long_line_skips: number;
}

export interface ScanProgress {
  done_dirs: number;
  total_dirs: number;
  found: number;
}

export interface TaskStatePayload {
  task_id: number;
  state: string;
}

export interface CleanDone {
  ok: number;
  fail: number;
  stopped: boolean;
}

export interface TaskProgress {
  done: number;
  total: number;
  title: string;
}

export interface AppErrorShape {
  code?: string;
  message?: string;
  recoverable?: boolean;
}

export function errMessage(e: unknown): string {
  if (e === null || e === undefined) return t("common.unknownError");
  if (typeof e === "string") return localizeBackendText(e);
  if (typeof e === "object" && e && "message" in e) {
    const m = (e as AppErrorShape).message;
    if (m) return localizeBackendText(m);
  }
  return localizeBackendText(String(e));
}

export function errCode(e: unknown): string {
  if (typeof e === "object" && e && "code" in e) return String((e as AppErrorShape).code || "");
  return "";
}

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args);
}

export const api = {
  // 目录
  dirsAdd: (paths: string[]) => call<DirAddResult>("dirs_add", { paths }),
  dirsRemove: (index: number) => call<string[]>("dirs_remove", { index }),
  dirsClear: () => call<string[]>("dirs_clear"),
  // 扫描 / 分析 / 任务
  scanStart: () => call<number>("scan_start"),
  analyzeStart: (concurrency?: number, limit?: number) =>
    call<number>("analyze_start", { concurrency: concurrency ?? null, limit: limit ?? null }),
  taskPause: (taskId: number) => call<void>("task_pause", { taskId }),
  taskResume: (taskId: number) => call<void>("task_resume", { taskId }),
  taskStop: (taskId: number) => call<void>("task_stop", { taskId }),
  // 文件列表
  filesList: (opts: {
    keyword?: string;
    quick?: string;
    fmtFilters?: Record<string, boolean>;
    sortKey?: string;
    sortDir?: number;
  }) =>
    call<FilesListResult>("files_list", {
      keyword: opts.keyword ?? null,
      quick: opts.quick ?? null,
      fmtFilters: opts.fmtFilters ?? null,
      sortKey: opts.sortKey ?? null,
      sortDir: opts.sortDir ?? null,
    }),
  filesRefresh: () => call<FileMeta[]>("files_refresh"),
  // 预览 / 审阅
  previewGet: (idx: number) => call<PreviewModel>("preview_get", { idx }),
  reviewSet: (idx: number, subIdx: number, action: string) =>
    call<PreviewModel>("review_set", { idx, subIdx, action }),
  // 批量
  batchSaveCopy: (paths: number[], startIndex?: number) =>
    call<number>("batch_save_copy", { paths, startIndex: startIndex ?? null }),
  batchOverwrite: (paths: number[], startIndex?: number) =>
    call<number>("batch_overwrite", { paths, startIndex: startIndex ?? null }),
  batchResume: () => call<number>("batch_resume"),
  snapshotCheck: () => call<SnapshotView | null>("snapshot_check"),
  snapshotDiscard: () => call<void>("snapshot_discard"),
  batchReportExport: (path: string) => call<void>("batch_report_export", { path }),
  // 删除 / 重命名 / 撤销重做
  fileDelete: (idxs: number[]) => call<MutationOutcome>("file_delete", { idxs }),
  fileRename: (idx: number, newName: string) => call<MutationOutcome>("file_rename", { idx, newName }),
  undo: (conflict?: string | null) => call<UndoResult>("undo", { conflict: conflict ?? null }),
  redo: () => call<UndoResult>("redo"),
  // 配置
  configGet: () => call<Config>("config_get"),
  configSave: (cfg: Config, quiet = false) => call<Config>("config_save", { cfg, quiet }),
  configReset: () => call<Config>("config_reset"),
  configRestore: () => call<Config>("config_restore"),
  configBackupInfo: () => call<string | null>("config_backup_info"),
  configExport: (path: string, cfg: Config) => call<void>("config_export", { path, cfg }),
  configImport: (path: string) => call<Config>("config_import", { path }),
  // 场景预设（规则包）
  presetValidateFile: (path: string) => call<PresetLoadResult>("preset_validate_file", { path }),
  presetSaveFile: (path: string, presetJson: string) => call<void>("preset_save_file", { path, presetJson }),
  // 符号
  symbolsImport: (path: string) => call<SymbolResult>("symbols_import", { path }),
  symbolsExport: (path: string) => call<void>("symbols_export", { path }),
  symbolsAddBlock: (blockIds: number[]) => call<SymbolResult>("symbols_add_block", { blockIds }),
  // 备份 / 内存
  backupsScan: () => call<BackupScan>("backups_scan"),
  backupsClean: () => call<number>("backups_clean"),
  // 日志 / 系统
  logHistory: (limit?: number) => call<LogEntry[]>("log_history", { limit: limit ?? null }),
  logExport: (path: string) => call<void>("log_export", { path }),
  jsLog: (level: string, msg: string) => call<void>("js_log", { level, msg }),
  openFile: (path: string) => call<void>("open_file", { path }),
  revealInFolder: (path: string) => call<void>("reveal_in_folder", { path }),
  appInfo: () => call<AppInfo>("app_info"),
  selftestRun: () => call<TestReport>("selftest_run"),
};

export function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(name, (ev) => handler(ev.payload));
}
