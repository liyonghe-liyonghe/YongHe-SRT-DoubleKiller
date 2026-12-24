// 主入口：初始化、事件绑定、后端事件订阅、任务编排
import "./generated/legacy_base.css";
import "./styles/main.css";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  api,
  errCode,
  errMessage,
  type AnalyzeDone,
  type AnalyzeProgress,
  type BatchDone,
  type BatchItemEvent,
  type BatchProgress,
  type CleanDone,
  type Config,
  type FileMeta,
  type FilesChanged,
  type LogEntry,
  type ScanProgress,
  type SnapshotView,
  type TaskProgress,
  type TaskStatePayload,
} from "./api";
import { escapeHtml, normalizeFormat } from "./ass_render";
import { localizeBackendText } from "./backend_i18n";
import { copyText } from "./clipboard";
import {
  bindFileListControls,
  bindFileListKeyboard,
  clearSelect,
  invertSelect,
  onFileListScroll,
  renderFileList,
  resetColWidths,
  selectAll,
  selectCopy,
  selectOriginal,
  setFileListHost,
  setGroupStrategy,
  updateGroupToggleUI,
  updateStatus,
} from "./file_list";
import { bindHelpEvents, hideHelp, isHelpOpen, renderHelp, showHelp } from "./help";
import { applyI18n, detectSystemLang, I18N, LANGS, setLang, t, type Lang } from "./i18n";
import {
  applyRulesToConfig,
  buildExportPreset,
  DEFAULT_CLEAN_RULES,
  getPreset,
  presetDescription,
  presetName,
  rulesDiff,
} from "./presets";
import { appendLogEntry, bindLogPanel, hydrateLogHistory, syncLogToggleIcon } from "./logs";
import {
  applyPreviewModel,
  bindPreviewEvents,
  clearPreview,
  loadPreview,
  refreshPreview,
  setDiffOnly,
  setRenderAss,
  setSyncScroll,
} from "./preview";
import {
  dumpDebugTrace,
  findFileByIdx,
  getSelectedIdxs,
  g,
  jsLog,
  pushDebugTrace,
  saveConfig,
  silentCatch,
} from "./store";
import {
  applyColWidths,
  applyTheme,
  applyUIScale,
  buildThemeCss,
  layoutTop,
  updateDynamicScale,
} from "./theme";
import {
  etaStart,
  etaStop,
  hideBatchDetailPanel,
  hideCtxMenu,
  hideModal,
  hideProgress,
  isCtxMenuOpen,
  promptModal,
  setProgressTitle,
  showBatchDetailPanel,
  showCtxMenu,
  showModal,
  showProgress,
  showToast,
  updateBatchFileStatus,
  updateProgress,
} from "./ui";

function $id<T extends HTMLElement = HTMLElement>(id: string): T {
  return document.getElementById(id) as T;
}

const UNICODE_BLOCKS_UI: { key: string; from: number; to: number }[] = [
  { key: "blk.arrows", from: 0x2190, to: 0x21ff },
  { key: "blk.math", from: 0x2200, to: 0x22ff },
  { key: "blk.box", from: 0x2500, to: 0x257f },
  { key: "blk.blocks", from: 0x2580, to: 0x259f },
  { key: "blk.geometric", from: 0x25a0, to: 0x25ff },
  { key: "blk.misc", from: 0x2600, to: 0x26ff },
  { key: "blk.dingbats", from: 0x2700, to: 0x27bf },
  { key: "blk.cjksym", from: 0x3000, to: 0x303f },
];

// ============================== 文件列表刷新 ==============================

let refreshTimer: number | null = null;

async function refreshFilesFromBackend(): Promise<void> {
  try {
    const res = await api.filesList({
      keyword: g.flSearch,
      quick: g.flQuick,
      fmtFilters: g.cfg?.fmt_filters,
      sortKey: g.sortKey || undefined,
      sortDir: g.sortDir,
    });
    g.files = res.files;
    g.lastStats = { total: res.total, modified: res.modified, errors: res.errors };
    if (res.total > 0) g.hasScanned = true;
    const present = new Set(res.files.map((f) => f.idx));
    for (const s of Array.from(g.selected)) {
      if (!present.has(s)) g.selected.delete(s);
    }
    if (g.lastSelected >= 0 && !present.has(g.lastSelected)) {
      g.lastSelected = -1;
    }
    renderFileList();
    updateStatus();
  } catch (e) {
    pushDebugTrace("refreshFilesFromBackend", e);
  }
}

function scheduleRefreshFiles(): void {
  if (refreshTimer !== null) return;
  refreshTimer = window.setTimeout(() => {
    refreshTimer = null;
    void refreshFilesFromBackend();
  }, 120);
}

// ============================== 配置与界面同步 ==============================

function syncControls(): void {
  const c = g.cfg;
  if (!c) return;
  $id<HTMLInputElement>("chkExact").checked = c.exact;
  $id<HTMLInputElement>("chkTimeOverlap").checked = c.time_overlap;
  $id<HTMLInputElement>("chkConsecutive").checked = c.consecutive;
  $id<HTMLInputElement>("chkCharRepeat").checked = c.char_repeat;
  $id<HTMLSelectElement>("selKeepRepeats").value = String(c.keep_repeats);
  $id<HTMLInputElement>("chkRemoveSymbols").checked = c.symbols_enabled;
  $id<HTMLSelectElement>("selFontSize").value = String(c.ui_scale);
  $id<HTMLSelectElement>("selDiffStrategy").value = c.diff_strategy;
  $id<HTMLSelectElement>("selTargetEnc").value = c.target_encoding;
  $id<HTMLInputElement>("numConcurrency").value = String(c.analysis_concurrency);
  $id<HTMLInputElement>("numAnalyzeLimit").value = String(c.analyze_limit);
  $id<HTMLInputElement>("chkKeepBOM").checked = c.keep_bom;
  $id<HTMLInputElement>("chkForceUtf8").checked = c.force_utf8_no_bom;
  $id<HTMLInputElement>("chkAppendSpaces").checked = c.append_spaces;
  $id<HTMLInputElement>("chkRecursive").checked = c.recursive;
  $id<HTMLInputElement>("chkRenderASS").checked = c.render_ass;
  $id<HTMLInputElement>("chkDiffOnly").checked = c.show_diff_only;
  $id<HTMLInputElement>("chkSyncScroll").checked = c.sync_scroll;
  refreshPresetDesc();
  const fmtWrap = $id("flFmtFilters");
  fmtWrap.querySelectorAll<HTMLInputElement>("input[data-fmt]").forEach((box) => {
    const fmt = box.getAttribute("data-fmt")!;
    box.checked = c.fmt_filters?.[fmt] !== false;
  });
}

function updateLangButton(): void {
  const sel = $id<HTMLSelectElement>("selLang");
  if (sel) sel.value = I18N.lang;
}

// ============================== 场景预设 / 规则包 ==============================

function refreshPresetDesc(): void {
  const c = g.cfg;
  if (!c) return;
  const p = getPreset(c.active_preset);
  const sel = document.getElementById("selPreset") as HTMLSelectElement | null;
  if (sel) sel.value = p ? p.id : "";
  const el = document.getElementById("presetDesc");
  if (el) el.textContent = p ? `${presetName(p)}：${presetDescription(p)}` : t("preset.customDesc");
}

/** 手动改动任一清理规则后回到“自定义”（active_preset 清空）。 */
function markCustomPreset(): void {
  if (!g.cfg) return;
  if (g.cfg.active_preset) {
    g.cfg.active_preset = "";
    refreshPresetDesc();
  }
}

function setAdvCollapsed(collapsed: boolean, persist = true): void {
  if (g.cfg) g.cfg.adv_collapsed = !!collapsed;
  const box = $id("advSettings");
  const btn = $id("btnAdvToggle");
  box.style.display = collapsed ? "none" : "";
  btn.innerHTML = (collapsed ? "▶" : "▼") + " " + t("adv.toggle");
  layoutTop();
  if (persist) void saveConfig(true);
}

function setPvSetCollapsed(collapsed: boolean, persist = true): void {
  if (g.cfg) g.cfg.pv_set_collapsed = !!collapsed;
  const box = $id("pvSettings");
  const btn = $id("btnPvSetToggle");
  box.style.display = collapsed ? "none" : "";
  btn.innerHTML = (collapsed ? "▶" : "▼") + " " + t("pv.settings");
  if (persist) void saveConfig(true);
}

function setSymCollapsed(collapsed: boolean): void {
  const panel = $id("symPanel");
  const icon = $id("symToggleIcon");
  if (collapsed) {
    panel.style.height = "";
    panel.style.maxHeight = "";
    panel.classList.add("collapsed");
    icon.textContent = "▶";
  } else {
    panel.classList.remove("collapsed");
    icon.textContent = "▼";
  }
}

function setUiMode(mode: string, fromConfig = false): void {
  if (!g.cfg) return;
  const m = mode === "simple" || mode === "advanced" ? mode : "normal";
  g.cfg.ui_mode = m;
  for (const b of document.querySelectorAll<HTMLButtonElement>("#modeBar .mode-btn")) {
    b.classList.toggle("active", b.getAttribute("data-mode") === m);
  }
  const settingsbar = $id("settingsbar");
  const collapsed = m === "simple";
  settingsbar.classList.toggle("collapsed", collapsed);
  document.body.classList.toggle("settings-collapsed", collapsed);
  if (m === "simple") {
    setAdvCollapsed(true, false);
    setPvSetCollapsed(true, false);
    setSymCollapsed(true);
  } else if (m === "normal") {
    setAdvCollapsed(true, false);
    setPvSetCollapsed(false, false);
    setSymCollapsed(true);
  } else {
    setAdvCollapsed(false, false);
    setPvSetCollapsed(false, false);
    setSymCollapsed(false);
  }
  layoutTop();
  if (!fromConfig) void saveConfig(true);
}

function applyConfigToState(cfg: Config): void {
  g.cfg = cfg;
  g.dirs = cfg.dirs || [];
  g.symbols = cfg.symbols || [];
  g.collapsedGroups = {};
  setLang(cfg.lang);
  syncControls();
  applyI18n();
  updateLangButton();
  applyTheme();
  applyUIScale();
  updateGroupToggleUI();
  setUiMode(cfg.ui_mode, true);
  setAdvCollapsed(cfg.adv_collapsed, false);
  setPvSetCollapsed(cfg.pv_set_collapsed, false);
  renderDirTags();
  renderSymbolList();
  applySplit();
  applyColWidths();
  layoutTop();
  updateColHeaderTexts();
  updateStatus();
}

// 列头排序语言适配：未激活排序时按当前语言显示
function updateColHeaderTexts(): void {
  const header = $id("flColHeader");
  const spans = header.getElementsByTagName("span");
  const keyMap: Record<string, string> = { status: "col.status", name: "col.name", dir: "col.dir", size: "col.size", mtime: "col.mtime" };
  for (let i = 0; i < spans.length; i++) {
    const sp = spans[i];
    const key = sp.getAttribute("data-key");
    if (!key || !sp.className || sp.className.indexOf("col-sort") < 0) continue;
    const label = t(keyMap[key] || "");
    sp.setAttribute("data-label", label);
    const cls = (sp.className || "").replace(/\s*active/g, "").replace(/\s+/g, " ").trim();
    if (g.sortKey === key) {
      sp.className = cls + " active";
      sp.textContent = label + (g.sortDir === 1 ? " ▲" : " ▼");
    } else {
      sp.className = cls;
      sp.textContent = label;
    }
  }
}

// ============================== 目录 ==============================

function renderDirTags(): void {
  const container = $id("dirTagContainer");
  container.innerHTML = "";
  if (g.dirs.length === 0) {
    const hint = document.createElement("div");
    hint.className = "empty-hint";
    hint.style.cssText = "font-size:11px;padding:10px;text-align:center;";
    hint.textContent = t("dir.empty");
    container.appendChild(hint);
    return;
  }
  g.dirs.forEach((dir, idx) => {
    const tag = document.createElement("span");
    tag.className = "dir-tag";
    tag.title = dir;
    tag.appendChild(document.createTextNode(dir));
    const x = document.createElement("span");
    x.className = "close-x";
    x.textContent = "×";
    x.title = t("dir.removeTitle");
    x.addEventListener("click", async (e) => {
      e.stopPropagation();
      try {
        const dirs = await api.dirsRemove(idx);
        g.dirs = dirs;
        if (g.cfg) g.cfg.dirs = dirs;
        renderDirTags();
      } catch (err) {
        showToast(t("dir.removeFail", { msg: errMessage(err) }));
      }
    });
    tag.appendChild(x);
    container.appendChild(tag);
  });
}

async function browseForFolders(): Promise<void> {
  try {
    const picked = await openDialog({ directory: true, multiple: true, title: t("dir.pickTitle") });
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    if (paths.length === 0) return;
    const res = await api.dirsAdd(paths);
    g.dirs = res.dirs;
    if (g.cfg) g.cfg.dirs = res.dirs;
    renderDirTags();
    let msg = "";
    if (res.added > 0) msg = t("drop.added", { n: res.added });
    if (res.skipped > 0) msg += t("drop.skipped", { n: res.skipped });
    if (res.errors > 0) msg += t("drop.errors", { n: res.errors });
    if (msg) showToast(msg);
  } catch (e) {
    showToast(t("dir.addFail", { msg: errMessage(e) }));
  }
}

// ============================== 拖拽添加目录 ==============================

let dropDepth = 0;
function showDropOverlay(): void {
  const ov = $id("dropOverlay");
  ov.style.display = "block";
  ov.style.opacity = "1";
  $id("leftpanel").classList.add("drag-over");
}
function hideDropOverlay(): void {
  const ov = $id("dropOverlay");
  ov.style.opacity = "0";
  window.setTimeout(() => {
    ov.style.display = "none";
  }, 200);
  $id("leftpanel").classList.remove("drag-over");
}

async function processDropPaths(paths: string[]): Promise<void> {
  if (!paths || paths.length === 0) {
    showToast(t("drop.noValidPath"));
    return;
  }
  const SUPPORTED = ["srt", "ass", "ssa", "vtt", "lrc"];
  const candidates: string[] = [];
  for (const p of paths) {
    const norm = p.replace(/[\\/]+$/, "");
    const base = norm.split(/[\\/]/).pop() || "";
    const dot = base.lastIndexOf(".");
    const ext = dot > 0 ? base.slice(dot + 1).toLowerCase() : "";
    if (SUPPORTED.includes(ext)) {
      const parent = norm.slice(0, norm.length - base.length).replace(/[\\/]+$/, "");
      if (parent) candidates.push(parent);
    } else {
      candidates.push(norm);
    }
  }
  try {
    const res = await api.dirsAdd(candidates);
    g.dirs = res.dirs;
    if (g.cfg) g.cfg.dirs = res.dirs;
    renderDirTags();
    let msg = "";
    if (res.added > 0) msg += t("drop.added", { n: res.added });
    if (res.skipped > 0) msg += t("drop.skipped", { n: res.skipped });
    if (res.errors > 0) msg += t("drop.errors", { n: res.errors });
    if (!msg) msg = t("drop.noValidPath");
    showToast(t("drop.done", { msg }));
  } catch (e) {
    showToast(t("drop.notRecognized") + ": " + errMessage(e));
  }
}

async function setupDragDrop(): Promise<void> {
  try {
    const webview = getCurrentWebview();
    await webview.onDragDropEvent((event) => {
      const payload = event.payload as { type: string; paths?: string[] };
      if (payload.type === "enter" || payload.type === "over") {
        dropDepth++;
        showDropOverlay();
      } else if (payload.type === "leave") {
        dropDepth = 0;
        hideDropOverlay();
      } else if (payload.type === "drop") {
        dropDepth = 0;
        hideDropOverlay();
        void processDropPaths(payload.paths || []);
      }
    });
  } catch (e) {
    pushDebugTrace("setupDragDrop", e);
  }
}

// ============================== 特定字符/串 ==============================

function syncSymbolsToConfig(): void {
  if (g.cfg) g.cfg.symbols = g.symbols.slice();
}

function renderSymbolList(): void {
  const container = $id("symList");
  container.innerHTML = "";
  if (g.symbols.length === 0) {
    const span = document.createElement("span");
    span.style.cssText = "color:#666;font-size:10px;padding:4px;";
    span.textContent = t("sym.empty");
    container.appendChild(span);
  } else {
    g.symbols.forEach((sym, i) => {
      const chip = document.createElement("span");
      chip.className = "sym-chip";
      chip.title = t("sym.removeTip");
      const ch = document.createElement("span");
      ch.className = "sym-char";
      ch.textContent = sym;
      const rm = document.createElement("span");
      rm.className = "sym-remove";
      rm.textContent = "×";
      rm.addEventListener("click", () => removeSymbol(i));
      chip.appendChild(ch);
      chip.appendChild(rm);
      container.appendChild(chip);
    });
  }
  $id("symCount").textContent = t("sym.count", { n: g.symbols.length });
}

async function addSymbol(raw: string): Promise<boolean> {
  const sym = String(raw || "").trim();
  if (!sym) return false;
  if (g.symbols.includes(sym)) {
    showToast(t("sym.exists"));
    return false;
  }
  g.symbols.push(sym);
  syncSymbolsToConfig();
  await jsLog("INFO", t("sym.addedLog", { sym }));
  renderSymbolList();
  void saveConfig(true);
  return true;
}

async function removeSymbol(idx: number): Promise<void> {
  if (idx < 0 || idx >= g.symbols.length) return;
  const removed = g.symbols.splice(idx, 1)[0];
  syncSymbolsToConfig();
  await jsLog("INFO", t("sym.removedLog", { sym: removed }));
  renderSymbolList();
  void saveConfig(true);
}

async function resetSymbols(): Promise<void> {
  g.symbols = [];
  syncSymbolsToConfig();
  await jsLog("INFO", t("sym.clearedLog"));
  renderSymbolList();
  showToast(t("sym.clearedToast"));
  void saveConfig(true);
}

function openUnicodeBlockDialog(): void {
  let body = '<div style="max-height:320px;overflow:auto;font-size:12px;">';
  body += `<div style="color:#aaa;margin-bottom:6px;">${escapeHtml(t("sym.blocksDialogHint"))}</div>`;
  UNICODE_BLOCKS_UI.forEach((bk, i) => {
    const cnt = bk.to - bk.from + 1;
    body +=
      `<label style="display:block;padding:3px 0;"><input type="checkbox" id="ubk_${i}"> ` +
      `${escapeHtml(t(bk.key))} <span style="color:#888;">(${escapeHtml(
        t("sym.blocksRange", {
          from: bk.from.toString(16).toUpperCase(),
          to: bk.to.toString(16).toUpperCase(),
          n: cnt,
        })
      )})</span></label>`;
  });
  body += "</div>";
  showModal(t("sym.blocksDialogTitle"), body, [
    { text: t("common.cancel") },
    {
      text: t("sym.blocksAddBtn"),
      primary: true,
      callback: () => void importUnicodeBlocks(),
    },
  ]);
}

async function importUnicodeBlocks(): Promise<void> {
  const ids: number[] = [];
  for (let i = 0; i < UNICODE_BLOCKS_UI.length; i++) {
    const cb = document.getElementById("ubk_" + i) as HTMLInputElement | null;
    if (cb && cb.checked) ids.push(i);
  }
  if (ids.length === 0) {
    showToast(t("sym.blocksNone"));
    return;
  }
  try {
    const res = await api.symbolsAddBlock(ids);
    g.symbols = res.symbols;
    syncSymbolsToConfig();
    renderSymbolList();
    showToast(t("sym.blocksAdded", { n: res.added }));
    void saveConfig(true);
  } catch (e) {
    showToast(t("sym.blocksFail", { msg: errMessage(e) }));
  }
}

async function importSymbols(): Promise<void> {
  try {
    const picked = await openDialog({ multiple: false, filters: [{ name: t("file.textFilter"), extensions: ["txt"] }] });
    if (!picked || Array.isArray(picked)) return;
    const res = await api.symbolsImport(picked);
    g.symbols = res.symbols;
    syncSymbolsToConfig();
    renderSymbolList();
    showToast(t("sym.importOk", { added: res.added, dup: res.dup }));
    void saveConfig(true);
  } catch (e) {
    showToast(t("sym.importFail", { msg: errMessage(e) }));
  }
}

async function exportSymbols(): Promise<void> {
  try {
    const path = await saveDialog({
      defaultPath: t("sym.exportDefaultName"),
      filters: [{ name: t("file.textFilter"), extensions: ["txt"] }],
    });
    if (!path) return;
    await api.symbolsExport(path);
    showToast(t("sym.exportOk", { n: g.symbols.length }));
  } catch (e) {
    showToast(t("toast.exportFail", { msg: errMessage(e) }));
  }
}

function bindSymbolPanel(): void {
  const panel = $id("symPanel");
  const toggle = $id("symToggle");
  const resizer = $id("symResizer");
  const input = $id<HTMLInputElement>("symInput");
  toggle.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target && target.tagName === "BUTTON") return;
    setSymCollapsed(!panel.classList.contains("collapsed"));
  });
  resizer.addEventListener("mousedown", (e) => {
    if (panel.classList.contains("collapsed")) return;
    e.preventDefault();
    const startY = e.clientY;
    const startH = panel.offsetHeight;
    function onMove(ev: MouseEvent) {
      let nh = startH + (startY - ev.clientY);
      if (nh < 130) nh = 130;
      const lp = $id("leftpanel");
      const maxH = lp ? lp.offsetHeight - 70 : 800;
      if (nh > maxH) nh = maxH;
      panel.style.height = nh + "px";
      panel.style.maxHeight = "none";
    }
    function onUp() {
      document.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseup", onUp);
    }
    document.addEventListener("mousemove", onMove);
    document.addEventListener("mouseup", onUp);
  });
  $id("btnSymAdd").addEventListener("click", () => input.focus());
  $id("btnSymAddConfirm").addEventListener("click", async () => {
    if (await addSymbol(input.value)) input.value = "";
  });
  input.addEventListener("keydown", async (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (await addSymbol(input.value)) input.value = "";
    }
  });
  $id("btnSymReset").addEventListener("click", () => {
    showModal(t("sym.resetTitle"), t("sym.resetBody"), [
      { text: t("common.cancel") },
      { text: t("sym.resetConfirm"), callback: () => void resetSymbols() },
    ]);
  });
  $id("btnSymExport").addEventListener("click", () => void exportSymbols());
  $id("btnSymImport").addEventListener("click", () => void importSymbols());
  $id("btnSymBlocks").addEventListener("click", openUnicodeBlockDialog);
  $id<HTMLInputElement>("chkRemoveSymbols").addEventListener("change", async (e) => {
    if (!g.cfg) return;
    g.cfg.symbols_enabled = (e.target as HTMLInputElement).checked;
    markCustomPreset();
    const stateTxt = g.cfg.symbols_enabled ? t("sym.stateOn") : t("sym.stateOff");
    await jsLog("INFO", t("sym.enabledLog", { state: g.cfg.symbols_enabled ? t("common.on") : t("common.off") }));
    showToast(t("sym.enabledToast", { state: stateTxt }));
    void saveConfig(true);
    void refreshFilesFromBackend();
  });
  $id<HTMLInputElement>("chkAppendSpaces").addEventListener("change", async (e) => {
    if (!g.cfg) return;
    g.cfg.append_spaces = (e.target as HTMLInputElement).checked;
    markCustomPreset();
    await jsLog("INFO", t("log.appendSpacesLog", { state: g.cfg.append_spaces ? t("common.on") : t("common.off") }));
    void saveConfig(true);
  });
}

// ============================== 场景预设 / 规则包 UI 绑定 ==============================

function bindPresetUi(): void {
  $id<HTMLSelectElement>("selPreset").addEventListener("change", (e) => {
    if (!g.cfg) return;
    const id = (e.target as HTMLSelectElement).value;
    if (!id) {
      g.cfg.active_preset = "";
      refreshPresetDesc();
      void saveConfig(true);
      return;
    }
    const p = getPreset(id);
    if (!p) return;
    applyRulesToConfig(g.cfg, p.rules);
    g.cfg.active_preset = p.id;
    syncControls();
    refreshPresetDesc();
    showToast(t("preset.appliedToast", { name: presetName(p) }));
    void saveConfig(true);
  });
  $id("btnPresetPanel").addEventListener("click", () => {
    const panel = $id("presetPanel");
    panel.style.display = panel.style.display === "none" ? "" : "none";
    refreshPresetDesc();
  });
  $id("btnPresetRestore").addEventListener("click", () => {
    if (!g.cfg) return;
    applyRulesToConfig(g.cfg, DEFAULT_CLEAN_RULES);
    g.cfg.active_preset = "";
    syncControls();
    refreshPresetDesc();
    showToast(t("preset.restoredToast"));
    void saveConfig(true);
  });
  $id("btnPresetDiff").addEventListener("click", () => {
    if (!g.cfg) return;
    const p = getPreset(g.cfg.active_preset);
    const base = p ? p.rules : DEFAULT_CLEAN_RULES;
    const rows = rulesDiff(base, g.cfg);
    $id("presetDiffOut").textContent = rows.length
      ? rows.map((r) => `${r.field}: ${r.preset} → ${r.current}`).join("; ")
      : t("preset.noDiff");
  });
  $id("btnPresetValidate").addEventListener("click", () => {
    void (async () => {
      try {
        const picked = await openDialog({ multiple: false, filters: [{ name: t("preset.validate"), extensions: ["json"] }] });
        if (!picked || Array.isArray(picked)) return;
        const res = await api.presetValidateFile(picked);
        if (res.ok && res.preset) {
          showToast(t("preset.validateOk", { name: presetName(res.preset), version: res.preset.version }));
        } else {
          const e = res.error;
          showToast(t("preset.validateFail", { msg: e ? `${e.field}: ${e.message}` : "unknown" }));
        }
      } catch (e) {
        showToast(t("preset.validateFail", { msg: errMessage(e) }));
      }
    })();
  });
  $id("btnPresetImport").addEventListener("click", () => {
    void (async () => {
      try {
        const picked = await openDialog({ multiple: false, filters: [{ name: t("preset.import"), extensions: ["json"] }] });
        if (!picked || Array.isArray(picked) || !g.cfg) return;
        const res = await api.presetValidateFile(picked);
        if (!res.ok || !res.preset) {
          const e = res.error;
          showToast(t("preset.importFail", { msg: e ? `${e.field}: ${e.message}` : "unknown" }));
          return;
        }
        applyRulesToConfig(g.cfg, res.preset.rules);
        g.cfg.active_preset = getPreset(res.preset.id) ? res.preset.id : "";
        syncControls();
        refreshPresetDesc();
        showToast(t("preset.importedToast", { name: presetName(res.preset) }));
        void saveConfig(true);
      } catch (e) {
        showToast(t("preset.importFail", { msg: errMessage(e) }));
      }
    })();
  });
  $id("btnPresetExport").addEventListener("click", () => {
    void (async () => {
      try {
        if (!g.cfg) return;
        const path = await saveDialog({
          defaultPath: `custom_${stampNow()}.srtpreset.json`,
          filters: [{ name: t("preset.export"), extensions: ["json"] }],
        });
        if (!path) return;
        const preset = buildExportPreset(g.cfg);
        await api.presetSaveFile(path, JSON.stringify(preset, null, 2));
        showToast(t("preset.exportedToast"));
      } catch (e) {
        showToast(t("preset.exportFail", { msg: errMessage(e) }));
      }
    })();
  });
}

// ============================== 顶部操作 / 任务 UI ==============================

function updateTaskButtons(): void {
  const running = g.taskRunning;
  for (const id of ["btnScan", "btnSaveCopy", "btnOverwrite", "btnCleanBak", "btnAnalyze", "btnRefreshList"]) {
    const b = document.getElementById(id) as HTMLButtonElement | null;
    if (b) b.disabled = running;
  }
  const stop = $id<HTMLButtonElement>("btnStop");
  stop.disabled = !running;
  stop.style.display = running ? "" : "none";
  const pause = $id<HTMLButtonElement>("btnPause");
  const showPause = running && (g.taskKind === "batch" || g.taskKind === "analyze");
  pause.style.display = showPause ? "" : "none";
  pause.disabled = !showPause;
  pause.textContent = t(g.taskPaused ? "action.resume" : "action.pause");
  pause.title = g.taskPaused ? t("action.resume.title") : t("action.pause.title");
}

async function handleTaskState(p: TaskStatePayload): Promise<void> {
  if (p.state === "running") {
    g.taskId = p.task_id;
    g.taskRunning = true;
    g.taskPaused = false;
    updateTaskButtons();
  } else if (p.state === "paused") {
    g.taskPaused = true;
    updateTaskButtons();
  } else if (p.state === "stopped" || p.state === "idle") {
    if (p.state === "stopped" && (g.taskKind === "scan" || g.taskKind === "analyze")) {
      showToast(t("toast.stopped"));
    }
    if (p.state === "stopped" && g.taskKind === "clean") {
      etaStop();
      hideProgress();
    }
    g.taskRunning = false;
    g.taskPaused = false;
    g.taskId = 0;
    etaStop();
    if (p.state === "idle") {
      hideProgress();
      hideBatchDetailPanel();
    }
    g.taskKind = "";
    updateTaskButtons();
  }
}

async function doScan(): Promise<void> {
  if (g.dirs.length === 0) {
    showToast(t("toast.needDir"));
    return;
  }
  if (g.taskRunning) return;
  g.taskKind = "scan";
  // 先进入运行态再 await：若任务极快完成，idle 事件可能先于 IPC 返回，避免返回后把 taskRunning 再次置 true 卡死按钮
  g.taskRunning = true;
  g.taskPaused = false;
  showProgress(t("progress.scanning"));
  etaStart();
  updateTaskButtons();
  try {
    const id = await api.scanStart();
    if (g.taskRunning) g.taskId = id;
    updateTaskButtons();
  } catch (e) {
    g.taskRunning = false;
    g.taskId = 0;
    hideProgress();
    etaStop();
    g.taskKind = "";
    updateTaskButtons();
    showToast(errMessage(e));
  }
}

async function doAnalyze(): Promise<void> {
  if (g.taskRunning) return;
  if (g.lastStats.total === 0) {
    showToast(t("toast.noAnalyzable"));
    return;
  }
  g.taskKind = "analyze";
  g.taskRunning = true;
  g.taskPaused = false;
  showProgress(t("progress.analyzing"));
  etaStart();
  updateTaskButtons();
  try {
    const cfg = g.cfg!;
    const id = await api.analyzeStart(cfg.analysis_concurrency, cfg.analyze_limit);
    if (g.taskRunning) g.taskId = id;
    updateTaskButtons();
  } catch (e) {
    g.taskRunning = false;
    g.taskId = 0;
    hideProgress();
    etaStop();
    g.taskKind = "";
    updateTaskButtons();
    showToast(errMessage(e));
  }
}

async function doStop(): Promise<void> {
  if (!g.taskId) return;
  try {
    await api.taskStop(g.taskId);
  } catch (e) {
    pushDebugTrace("taskStop", e);
  }
}

async function doPauseToggle(): Promise<void> {
  if (!g.taskId) return;
  try {
    if (g.taskPaused) await api.taskResume(g.taskId);
    else await api.taskPause(g.taskId);
  } catch (e) {
    showToast(errMessage(e));
  }
}

// ============================== 批量操作 ==============================

function computeBatchSummary(sel: number[]): { total: number; dup: number; clean: number; processed: number } {
  let total = 0;
  let dup = 0;
  let clean = 0;
  let processed = 0;
  for (const idx of sel) {
    const f = findFileByIdx(idx);
    if (!f || f.isCopy) continue;
    if (f.status === "scanned_modified") {
      dup++;
      total++;
    } else if (f.status === "scanned_clean") {
      clean++;
      total++;
    } else if (f.status === "processed") {
      processed++;
      total++;
    }
  }
  return { total, dup, clean, processed };
}

function confirmBatch(op: "copy" | "overwrite"): void {
  const sel = getSelectedIdxs();
  if (sel.length === 0) {
    showToast(t("toast.needSelect"));
    return;
  }
  const s = computeBatchSummary(sel);
  const intro = t("batch.summaryIntro", { n: s.total });
  const skipClean = t("batch.summarySkipClean", { n: s.clean });
  const processed = t("batch.summaryProcessed", { n: s.processed });
  if (op === "copy") {
    const body = intro + t("batch.summaryWillCopy", { n: s.dup }) + skipClean + processed;
    showModal(t("batch.summaryTitleCopy"), body, [
      { text: t("common.cancel") },
      { text: t("batch.confirmRun"), primary: true, callback: () => void startBatch("copy", sel) },
    ]);
  } else {
    const body = intro + t("batch.summaryWillOverwrite", { n: s.dup }) + skipClean + processed + "<br><br>" + t("batch.overwriteWarn");
    showModal(t("batch.summaryTitleOverwrite"), body, [
      { text: t("common.cancel") },
      { text: t("batch.confirmOverwrite"), danger: true, callback: () => void startBatch("overwrite", sel) },
    ]);
  }
}

async function startBatch(op: "copy" | "overwrite", sel: number[]): Promise<void> {
  g.taskKind = "batch";
  g.silentBatch = false;
  g.taskRunning = true;
  g.taskPaused = false;
  const title = op === "copy" ? t("action.saveCopy") : t("action.overwrite");
  showProgress(op === "copy" ? t("progress.batchCopy") : t("progress.batchOverwrite"));
  showBatchDetailPanel(title, sel.length);
  etaStart();
  updateTaskButtons();
  try {
    const id = op === "copy" ? await api.batchSaveCopy(sel) : await api.batchOverwrite(sel);
    if (g.taskRunning) g.taskId = id;
    updateTaskButtons();
  } catch (e) {
    g.taskRunning = false;
    g.taskId = 0;
    hideProgress();
    hideBatchDetailPanel();
    etaStop();
    g.taskKind = "";
    updateTaskButtons();
    showToast(errMessage(e));
  }
}

function stampNow(): string {
  const d = new Date();
  const p2 = (n: number) => (n < 10 ? "0" + n : "" + n);
  return d.getFullYear() + p2(d.getMonth() + 1) + p2(d.getDate()) + "_" + p2(d.getHours()) + p2(d.getMinutes()) + p2(d.getSeconds());
}

function showBatchReport(done: BatchDone): void {
  let body =
    t("batch.resultOk", { n: done.ok }) + t("batch.resultFail", { n: done.fail }) + t("batch.resultSkip", { n: done.skip });
  if (done.fail > 0 && done.failures.length > 0) {
    body += `<br><br><b>${escapeHtml(t("batch.failuresTitle"))}</b><br>`;
    for (const f of done.failures) {
      const reason = localizeBackendText(f.reason || t("batch.unknownReason"));
      body += `<span style="color:#ff6b6b">${escapeHtml(f.path)} - ${escapeHtml(reason)}</span><br>`;
    }
  }
  const opTitle = localizeBackendText(done.title);
  showModal(t("batch.resultTitle", { op: opTitle }), body, [
    { text: t("batch.closeBtn") },
    { text: t("batch.exportCsv"), primary: true, callback: () => void exportBatchReportCSV() },
  ]);
}

async function exportBatchReportCSV(): Promise<void> {
  try {
    const dir = g.dirs.length > 0 ? g.dirs[0] : "";
    const filename = `YongHe-SRT-DoubleKiller_${t("batch.reportFilename").replace(/\s+/g, "_")}_${stampNow()}.csv`;
    const sep = dir.includes("\\") ? "\\" : "/";
    const defaultPath = dir ? `${dir.replace(/[\\/]+$/, "")}${sep}${filename}` : filename;
    const path = await saveDialog({ defaultPath, filters: [{ name: t("file.csvFilter"), extensions: ["csv"] }] });
    if (!path) return;
    await api.batchReportExport(path);
    await jsLog("SUCCESS", t("batch.reportExportedLog", { path }));
    showToast(t("batch.reportExportedToast", { path }));
  } catch (e) {
    await jsLog("ERROR", t("batch.reportExportFailLog", { msg: errMessage(e) }));
    showToast(t("toast.exportFail", { msg: errMessage(e) }));
  }
}

function showRecoveryModal(snap: SnapshotView): void {
  const pct = snap.total > 0 ? Math.round((snap.done / snap.total) * 100) : 0;
  const remaining = snap.total - snap.done;
  const hashInfo = snap.selHash ? t("batch.recoveryFingerprint", { hash: snap.selHash }) : "";
  let body =
    `<p>${t("batch.recoveryDetected", { op: escapeHtml(localizeBackendText(snap.op)) })}</p>` +
    `<p>${t("batch.recoveryProgress", { pct, done: snap.done, total: snap.total })}</p>` +
    `<p>${t("batch.recoveryRemaining", { n: remaining })}</p>` +
    `<p style="font-size:12px;color:#888;">${t("batch.recoveryCheckpoint", {
      current: escapeHtml(snap.current || t("batch.recoveryNone")),
      time: escapeHtml(snap.time || t("batch.recoveryUnknownTime")),
    })}</p>` +
    hashInfo;
  if (snap.valid) {
    body += `<p style="color:#ff6b6b;">${t("batch.recoveryHint")}</p>`;
    showModal(t("batch.recoveryTitle"), body, [
      {
        text: t("batch.recoveryDiscard"),
        callback: () => {
          void api.snapshotDiscard().then(() => showToast(t("batch.recoveryDiscarded")));
        },
      },
      { text: t("batch.recoveryResume"), primary: true, callback: () => void doResumeBatch() },
    ]);
  } else {
    body += `<p>${t("batch.listChangedBody")}</p>`;
    if (snap.invalidReason) {
      body += `<p style="color:#ff6b6b;font-size:12px;">${t("batch.reasonLine", {
        reason: escapeHtml(localizeBackendText(snap.invalidReason)),
      })}</p>`;
    }
    body += `<p>${t("batch.completedCount", { done: snap.done, total: snap.total || "?" })}</p>`;
    showModal(t("batch.listChangedTitle"), body, [
      {
        text: t("batch.discardResume"),
        callback: () => {
          void api.snapshotDiscard().then(() => showToast(t("batch.recoveryDiscarded")));
        },
      },
    ]);
  }
}

async function doResumeBatch(): Promise<void> {
  g.taskKind = "batch";
  g.taskRunning = true;
  g.taskPaused = false;
  const isOverwrite = g.snapshot?.op === "批量覆盖原文件" || g.snapshot?.op === "overwrite";
  const title = isOverwrite ? t("action.overwrite") : t("action.saveCopy");
  const total = g.snapshot?.total || 0;
  showProgress(isOverwrite ? t("progress.batchOverwrite") : t("progress.batchCopy"));
  showBatchDetailPanel(title, total);
  etaStart();
  updateTaskButtons();
  try {
    const id = await api.batchResume();
    if (g.taskRunning) g.taskId = id;
    updateTaskButtons();
  } catch (e) {
    g.taskRunning = false;
    g.taskId = 0;
    hideProgress();
    hideBatchDetailPanel();
    etaStop();
    g.taskKind = "";
    updateTaskButtons();
    const msg = errMessage(e);
    if (errCode(e) === "E_SNAP_MISMATCH") {
      showModal(
        t("batch.listChangedTitle"),
        `<p>${t("batch.listChangedBody")}</p><p style="color:#ff6b6b;font-size:12px;">${t("batch.reasonLine", {
          reason: escapeHtml(msg),
        })}</p><p>${t("batch.completedCount", { done: g.snapshot?.done || 0, total: g.snapshot?.total || "?" })}</p>`,
        [{ text: t("batch.discardResume"), callback: () => void api.snapshotDiscard().then(() => showToast(t("batch.recoveryDiscarded"))) }]
      );
    } else {
      showToast(msg);
    }
  }
}

// ============================== 删除 / 重命名 / 撤销重做 ==============================

function updateUndoFlags(ua: boolean, ra: boolean): void {
  g.undoAvailable = ua;
  g.redoAvailable = ra;
}

async function doDelete(idxs: number[]): Promise<void> {
  if (idxs.length === 0) return;
  try {
    const outcome = await api.fileDelete(idxs);
    updateUndoFlags(outcome.undoAvailable, outcome.redoAvailable);
    const removedSet = new Set(idxs);
    if (removedSet.has(g.currentPreviewIdx)) clearPreview();
    g.selected.clear();
    g.lastSelected = -1;
    g.kbAnchor = -1;
    await refreshFilesFromBackend();
    if (outcome.toast) showToast(outcome.toast);
  } catch (e) {
    showToast(t("toast.deleteFail", { msg: errMessage(e) }));
  }
}

function confirmDeleteSelected(): void {
  const sel = getSelectedIdxs();
  if (sel.length === 0) {
    showToast(t("toast.needSelect"));
    return;
  }
  showModal(t("delete.confirmTitle"), t("delete.confirmBody", { n: sel.length }), [
    { text: t("common.cancel") },
    { text: t("delete.confirmBtn"), danger: true, callback: () => void doDelete(sel) },
  ]);
}

function doRename(fidx: number): void {
  if (g.selected.size !== 1) {
    showToast(t("toast.needSingle"));
    return;
  }
  const f = findFileByIdx(fidx);
  if (!f) return;
  promptModal(t("rename.title"), t("rename.label"), f.name, async (val) => {
    if (!val || val === f.name) return;
    try {
      const out = await api.fileRename(fidx, val);
      updateUndoFlags(out.undoAvailable, out.redoAvailable);
      await refreshFilesFromBackend();
      if (out.toast) showToast(out.toast);
      if (g.currentPreviewIdx === fidx) await refreshPreview();
      if (!out.toast) showToast(t("toast.renamed"));
    } catch (e) {
      showToast(errMessage(e));
    }
  });
}

async function doUndo(conflict?: string | null): Promise<void> {
  try {
    const res = await api.undo(conflict ?? null);
    updateUndoFlags(res.undoAvailable, res.redoAvailable);
    if (res.conflict) {
      const op = escapeHtml(res.conflict.origPath);
      showModal(t("undo.conflictTitle"), t("undo.conflictBody", { path: op }), [
        { text: t("undo.skip"), callback: () => void doUndo("skip") },
        { text: t("undo.overwrite"), callback: () => void doUndo("overwrite") },
        { text: t("undo.rename"), callback: () => void doUndo("rename") },
      ]);
      return;
    }
    await refreshFilesFromBackend();
    if (res.toast) showToast(res.toast);
    if (g.currentPreviewIdx >= 0) await refreshPreview();
  } catch (e) {
    showToast(t("toast.undoFail", { msg: errMessage(e) }));
  }
}

async function doRedo(): Promise<void> {
  try {
    const res = await api.redo();
    updateUndoFlags(res.undoAvailable, res.redoAvailable);
    await refreshFilesFromBackend();
    if (res.toast) showToast(res.toast);
    if (g.currentPreviewIdx >= 0) await refreshPreview();
  } catch (e) {
    showToast(t("toast.redoFail", { msg: errMessage(e) }));
  }
}

async function copySelectedPaths(): Promise<void> {
  const sel = getSelectedIdxs();
  if (sel.length === 0) {
    showToast(t("toast.needSelect"));
    return;
  }
  const paths = sel.map((i) => findFileByIdx(i)?.path).filter((p): p is string => !!p);
  const ok = await copyText(paths.join("\r\n"));
  if (ok) {
    await jsLog("SUCCESS", t("toast.copiedPaths", { n: paths.length }));
    showToast(t("toast.copiedPaths", { n: paths.length }));
  } else {
    showToast(t("common.copyFailed"));
  }
}

async function openFilesByIdx(idxs: number[]): Promise<void> {
  for (const idx of idxs) {
    const f = findFileByIdx(idx);
    if (!f) continue;
    try {
      await api.openFile(f.path);
    } catch (e) {
      await jsLog("ERROR", t("open.failLog", { path: f.path, msg: errMessage(e) }));
    }
  }
}

async function doManualRefresh(): Promise<void> {
  if (g.dirs.length === 0) {
    showToast(t("toast.needDir"));
    return;
  }
  if (g.taskRunning) return;
  const selPaths = new Set<string>();
  for (const idx of getSelectedIdxs()) {
    const f = findFileByIdx(idx);
    if (f) selPaths.add(f.path);
  }
  showToast(t("toast.refreshing"));
  try {
    await api.filesRefresh();
    await refreshFilesFromBackend();
    g.selected.clear();
    for (const f of g.files) {
      if (selPaths.has(f.path)) g.selected.add(f.idx);
    }
    renderFileList();
    updateStatus();
    await doAnalyze();
  } catch (e) {
    showToast(errMessage(e));
  }
}

// ============================== 配置按钮 ==============================

async function doSaveConfig(): Promise<void> {
  const saved = await saveConfig(false);
  if (saved) showToast(t("cfg.savedToast"));
  else showToast(t("cfg.saveFailToast"));
}

async function doExportConfig(): Promise<void> {
  try {
    const path = await saveDialog({
      defaultPath: `YongHe-SRT-DoubleKiller_${stampNow()}.config`,
      filters: [{ name: t("file.configFilter"), extensions: ["config", "json"] }],
    });
    if (!path || !g.cfg) return;
    await api.configExport(path, g.cfg);
    showToast(t("cfg.exportedToast"));
  } catch (e) {
    showToast(t("toast.exportFail", { msg: errMessage(e) }));
  }
}

async function doImportConfig(): Promise<void> {
  try {
    const picked = await openDialog({ multiple: false, filters: [{ name: t("file.configFilter"), extensions: ["config", "json"] }] });
    if (!picked || Array.isArray(picked)) return;
    const cfg = await api.configImport(picked);
    applyConfigToState(cfg);
    await refreshFilesFromBackend();
    showToast(t("cfg.importedToast"));
  } catch (e) {
    showToast(t("toast.importFail", { msg: errMessage(e) }));
  }
}

async function doRestoreConfig(): Promise<void> {
  try {
    const info = await api.configBackupInfo();
    if (!info) {
      showToast(t("cfg.noBackup"));
      return;
    }
    showModal(t("cfg.restoreTitle"), t("cfg.restoreBody", { info: escapeHtml(info) }), [
      { text: t("common.cancel") },
      {
        text: t("cfg.restoreBtn"),
        callback: () => {
          void (async () => {
            try {
              const cfg = await api.configRestore();
              applyConfigToState(cfg);
              await refreshFilesFromBackend();
              showToast(t("cfg.restoredToast"));
            } catch (e) {
              showToast(t("cfg.restoreFail", { msg: errMessage(e) }));
            }
          })();
        },
      },
    ]);
  } catch (e) {
    showToast(t("cfg.restoreFail", { msg: errMessage(e) }));
  }
}

function doResetConfig(): void {
  showModal(t("cfg.resetTitle"), t("cfg.resetBody"), [
    { text: t("common.cancel") },
    {
      text: t("cfg.resetConfirmBtn"),
      danger: true,
      callback: () => {
        void (async () => {
          try {
            const cfg = await api.configReset();
            applyConfigToState(cfg);
            await refreshFilesFromBackend();
            showToast(t("cfg.resetDoneToast"));
          } catch (e) {
            showToast(t("cfg.resetFail", { msg: errMessage(e) }));
          }
        })();
      },
    },
  ]);
}

async function doCleanBackups(): Promise<void> {
  try {
    const scan = await api.backupsScan();
    if (scan.dirs.length === 0) {
      showToast(t("cfg.backupsNoDir"));
      return;
    }
    let body = t("cfg.backupsFound", { n: scan.dirs.length, size: escapeHtml(formatFileSize(scan.totalSize)) });
    for (const d of scan.dirs.slice(0, 8)) {
      body += `${escapeHtml(d.path)} (${escapeHtml(formatFileSize(d.size))})<br>`;
    }
    if (scan.dirs.length > 8) body += "……<br>";
    body += t("cfg.backupsWarn");
    showModal(t("adv.cleanBak"), body, [
      { text: t("common.cancel") },
      {
        text: t("cfg.cleanConfirmBtn"),
        danger: true,
        callback: () => {
          void (async () => {
            try {
              g.taskKind = "clean";
              g.taskRunning = true;
              g.taskPaused = false;
              etaStart();
              showProgress(t("progress.cleaning"));
              updateTaskButtons();
              const id = await api.backupsClean();
              g.taskId = id;
              updateTaskButtons();
            } catch (e) {
              hideProgress();
              etaStop();
              g.taskRunning = false;
              g.taskKind = "";
              updateTaskButtons();
              showToast(errMessage(e));
            }
          })();
        },
      },
    ]);
  } catch (e) {
    showToast(t("cfg.backupScanFail", { msg: errMessage(e) }));
  }
}

function formatFileSize(bytes: number): string {
  if (bytes < 1024) return bytes + "B";
  if (bytes < 1048576) return Math.round(bytes / 1024) + "KB";
  return (bytes / 1048576).toFixed(1) + "MB";
}

// ============================== 缩放 / 分栏 ==============================

async function setUIScale(v: number, doLog: boolean): Promise<void> {
  if (!g.cfg) return;
  if (!v || v < 1) v = 1;
  if (v > 2) v = 2;
  v = Math.round(v * 100) / 100;
  g.cfg.ui_scale = v;
  const sel = $id<HTMLSelectElement>("selFontSize");
  sel.value = String(v);
  applyUIScale();
  renderFileList();
  void saveConfig(true);
  if (doLog) await jsLog("INFO", t("log.uiScale", { pct: Math.round(v * 100) }));
}

function zoom(delta: number): void {
  const cur = g.cfg?.ui_scale || 1;
  void setUIScale(Math.round((cur + delta) * 10) / 10, true);
}

function applySplit(): void {
  const lp = $id("leftpanel");
  const rp = $id("rightpanel");
  const mb = $id("mainbody");
  if (!lp || !rp || !mb || !g.cfg) return;
  const mbW = mb.offsetWidth || document.body.clientWidth;
  if (g.cfg.split_left_pct > 0) lp.style.width = Math.round(mbW * g.cfg.split_left_pct) + "px";
  if (g.cfg.split_right_pct > 0) rp.style.width = Math.round(mbW * g.cfg.split_right_pct) + "px";
}

function setupSplitters(): void {
  const mb = $id("mainbody");
  const lp = $id("leftpanel");
  const rp = $id("rightpanel");
  function attach(which: "left" | "right", handle: HTMLElement) {
    handle.addEventListener("mousedown", (e) => {
      e.preventDefault();
      const startX = e.clientX;
      const lpW = lp.offsetWidth;
      const rpW = rp.offsetWidth;
      const mbW = mb.offsetWidth;
      function onMove(ev: MouseEvent) {
        const dx = ev.clientX - startX;
        if (which === "left") {
          const nw = Math.max(160, Math.min(520, lpW + dx));
          lp.style.width = nw + "px";
          if (g.cfg && mbW > 0) g.cfg.split_left_pct = nw / mbW;
        } else {
          const nw2 = Math.max(300, Math.min(Math.round(mbW * 0.6), rpW - dx));
          rp.style.width = nw2 + "px";
          if (g.cfg && mbW > 0) g.cfg.split_right_pct = nw2 / mbW;
        }
      }
      function onUp() {
        document.removeEventListener("mousemove", onMove);
        document.removeEventListener("mouseup", onUp);
        document.body.style.cursor = "";
        document.body.style.userSelect = "";
        renderFileList();
        void saveConfig(true);
      }
      document.addEventListener("mousemove", onMove);
      document.addEventListener("mouseup", onUp);
      document.body.style.cursor = "col-resize";
      document.body.style.userSelect = "none";
    });
  }
  attach("left", $id("splitLeft"));
  attach("right", $id("splitRight"));
}

// ============================== 自检 ==============================

async function runSelfTests(): Promise<void> {
  let passed = 0;
  let failed = 0;
  const results: string[] = [];
  function tcase(name: string, fn: () => void): void {
    try {
      fn();
      passed++;
      results.push("[PASS] " + name);
    } catch (e) {
      failed++;
      results.push("[FAIL] " + name + " → " + (e instanceof Error ? e.message : String(e)));
    }
  }
  function assert(cond: boolean, message: string): void {
    if (!cond) throw new Error(t("selftest.assertFail", { msg: message }));
  }
  await jsLog("INFO", t("selftest.start"));
  // 后端自检
  try {
    const rep = await api.selftestRun();
    passed += rep.passed;
    failed += rep.failed;
    results.push(...rep.results);
  } catch (e) {
    failed++;
    results.push(t("selftest.backendFail", { msg: errMessage(e) }));
  }
  // 前端自检：i18n / 主题 / DOM / store
  tcase(t("selftest.case.placeholder"), () => {
    const bak = I18N.dict[I18N.lang]["__selftest"];
    I18N.dict[I18N.lang]["__selftest"] = "{n} + {n} = {m}";
    const r = t("__selftest", { n: 1, m: 2 });
    if (bak === undefined) delete I18N.dict[I18N.lang]["__selftest"];
    else I18N.dict[I18N.lang]["__selftest"] = bak;
    assert(r === "1 + 1 = 2", t("selftest.msg.actual", { v: r }));
    assert(t("__missing_key__") === "__missing_key__", t("selftest.msg.missingKey"));
  });
  tcase(t("selftest.case.fallback"), () => {
    const bakLang = I18N.lang;
    setLang("en-US");
    const rEn = t("stat.scanned", { n: 5 });
    const rMiss = t("__zh_only_key__");
    setLang(bakLang);
    assert(rEn === "Scanned: 5", t("selftest.msg.actual", { v: rEn }));
    assert(rMiss === "__zh_only_key__", t("selftest.msg.missingKey"));
  });
  tcase(t("selftest.case.themeTokens"), () => {
    const dark = buildThemeCss("dark");
    const light = buildThemeCss("light");
    assert(dark.length > 0 && light.length > 0, t("selftest.msg.nonEmptyThemes"));
    assert(dark.indexOf("{accent}") === -1 && dark.indexOf("{fgMain}") === -1, t("selftest.msg.darkToken"));
    assert(light.indexOf("{accent}") === -1 && light.indexOf("{border}") === -1, t("selftest.msg.lightToken"));
    assert(dark.indexOf("#4a90d9") >= 0, t("selftest.msg.accent"));
    assert(light.indexOf("#F7F3E9") >= 0, t("selftest.msg.bg"));
  });
  tcase(t("selftest.case.dom"), () => {
    for (const id of ["topbar", "settingsbar", "mainbody", "fileVList", "previewOriginal", "previewProcessed", "bottombar", "logpanel", "modalOverlay", "helpOverlay"]) {
      assert(!!document.getElementById(id), t("selftest.msg.missingEl", { id }));
    }
  });
  tcase(t("selftest.case.store"), () => {
    assert(g.lastStats.total >= 0, t("selftest.msg.badStats"));
    assert(typeof g.selected.size === "number", t("selftest.msg.badSelected"));
  });
  for (const line of results) {
    await jsLog(line.indexOf("[FAIL]") === 0 ? "ERROR" : "INFO", line);
  }
  const summary = t("selftest.summary", { passed, failed });
  await jsLog(failed ? "ERROR" : "SUCCESS", summary);
  showToast(summary);
}

// ============================== 快捷键 ==============================

function isTypingTarget(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el) return false;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
}

function setupGlobalShortcuts(): void {
  window.addEventListener("keydown", (e) => {
    // Alt+S 扫描并分析（全局）
    if (e.altKey && (e.key === "s" || e.key === "S")) {
      e.preventDefault();
      void doScan();
      return;
    }
    if (e.key === "Escape") {
      if (isCtxMenuOpen()) hideCtxMenu();
      if (isHelpOpen()) hideHelp();
      return;
    }
    if (e.ctrlKey && e.shiftKey) {
      if (e.key === "T" || e.key === "t") {
        e.preventDefault();
        void runSelfTests();
        return;
      }
      if (e.key === "D" || e.key === "d") {
        e.preventDefault();
        const dump = dumpDebugTrace();
        if (!dump) {
          void jsLog("INFO", t("selftest.bufferEmpty"));
        } else {
          void jsLog("WARN", t("selftest.bufferDetail", { detail: dump }));
        }
        return;
      }
    }
    if (isTypingTarget(e.target)) return;
    if (e.ctrlKey && (e.key === "z" || e.key === "Z")) {
      e.preventDefault();
      void doUndo();
    } else if (e.ctrlKey && (e.key === "y" || e.key === "Y")) {
      e.preventDefault();
      void doRedo();
    } else if (e.ctrlKey && (e.key === "+" || e.key === "=")) {
      e.preventDefault();
      zoom(0.1);
    } else if (e.ctrlKey && e.key === "-") {
      e.preventDefault();
      zoom(-0.1);
    } else if (e.ctrlKey && e.key === "0") {
      e.preventDefault();
      void setUIScale(1, true);
    }
  });
  window.addEventListener(
    "wheel",
    (e) => {
      if (e.ctrlKey) {
        e.preventDefault();
        zoom(e.deltaY < 0 ? 0.1 : -0.1);
      }
    },
    { passive: false }
  );
}

// ============================== 事件订阅 ==============================

let fileRenderThrottle: number | null = null;
function throttleRenderFileList(): void {
  if (fileRenderThrottle !== null) return;
  fileRenderThrottle = window.setTimeout(() => {
    fileRenderThrottle = null;
    renderFileList();
    updateStatus();
  }, 200);
}

async function registerBackendEvents(): Promise<void> {
  const { onEvent } = await import("./api");
  await onEvent<LogEntry>("log://entry", (p) => appendLogEntry(p));
  await onEvent<ScanProgress>("scan://progress", (p) => {
    setProgressTitle(t("progress.scanning"));
    updateProgress(p.done_dirs, p.total_dirs);
  });
  await onEvent<{ count: number }>("scan://done", async (p) => {
    g.hasScanned = true;
    await refreshFilesFromBackend();
    showToast(t("toast.scanDone", { n: p.count }));
    if (p.count > 0) {
      setProgressTitle(t("progress.analyzing"));
      etaStart();
    } else {
      hideProgress();
      etaStop();
    }
  });
  await onEvent<AnalyzeProgress>("analyze://progress", (p) => {
    const title = $id("progTitle");
    if (title.textContent !== t("progress.analyzing")) {
      setProgressTitle(t("progress.analyzing"));
    }
    updateProgress(p.done, p.total);
  });
  await onEvent<FileMeta[]>("analyze://file_status", (metas) => {
    for (const meta of metas) {
      const li = g.files.findIndex((f) => f.idx === meta.idx);
      if (li >= 0) g.files[li] = meta;
    }
    throttleRenderFileList();
  });
  await onEvent<AnalyzeDone>("analyze://done", async (p) => {
    etaStop();
    hideProgress();
    await refreshFilesFromBackend();
    showToast(t("log.analyzeToast", { n: p.modified }));
  });
  await onEvent<BatchProgress>("batch://progress", (p) => {
    updateProgress(p.done, p.total);
  });
  await onEvent<BatchItemEvent>("batch://item", (p) => {
    if (g.silentBatch) return;
    updateBatchFileStatus(p.name, p.status, p.elapsed_ms);
  });
  await onEvent<BatchDone>("batch://done", async (p) => {
    etaStop();
    hideProgress();
    hideBatchDetailPanel();
    await refreshFilesFromBackend();
    if (p.stopped) {
      if (g.silentBatch) {
        g.silentBatch = false;
      } else {
        const isOverwrite = p.title === "批量覆盖原文件" || p.action === "overwrite" || p.title === localizeBackendText("批量覆盖原文件");
        showToast(isOverwrite ? t("batch.stoppedOverwrite") : t("batch.stoppedCopy"));
      }
      return;
    }
    if (g.silentBatch) {
      g.silentBatch = false;
      showToast(t("batch.doneToast"));
      return;
    }
    showBatchReport(p);
  });
  await onEvent<TaskStatePayload>("task://state", (p) => void handleTaskState(p));
  await onEvent<TaskProgress>("task://progress", (p) => {
    setProgressTitle(g.taskKind === "clean" ? t("progress.cleaning") : localizeBackendText(p.title));
    updateProgress(p.done, p.total);
  });
  await onEvent<CleanDone>("clean://done", async (p) => {
    etaStop();
    hideProgress();
    await refreshFilesFromBackend();
    if (p.stopped) {
      showToast(t("toast.cleanStopped"));
    } else {
      let msg = t("toast.cleanDone", { ok: p.ok });
      if (p.fail > 0) msg += t("toast.cleanDoneFail", { fail: p.fail });
      showToast(msg);
    }
  });
  await onEvent<FilesChanged>("files://changed", () => {
    scheduleRefreshFiles();
  });
}

// ============================== 其余事件绑定 ==============================

function bindTopbarAndSettings(): void {
  for (const id of ["modeSimple", "modeNormal", "modeAdvanced"]) {
    $id(id).addEventListener("click", () => {
      const mode = $id(id).getAttribute("data-mode") || "normal";
      setUiMode(mode);
      void jsLog("INFO", t("log.mode", { mode: t("mode." + (mode === "simple" ? "simple" : mode === "normal" ? "normal" : "advanced")) }));
    });
  }
  $id("btnScan").addEventListener("click", () => void doScan());
  $id("btnPause").addEventListener("click", () => void doPauseToggle());
  $id("btnStop").addEventListener("click", () => void doStop());
  $id("btnSaveCopy").addEventListener("click", () => confirmBatch("copy"));
  $id("btnOverwrite").addEventListener("click", () => confirmBatch("overwrite"));
  $id("btnHelp").addEventListener("click", () => showHelp());
  $id("btnTheme").addEventListener("click", async () => {
    if (!g.cfg) return;
    g.cfg.theme = g.cfg.theme === "light" ? "dark" : "light";
    applyTheme();
    const name = t(g.cfg.theme === "light" ? "theme.name.light" : "theme.name.dark");
    await jsLog("INFO", t("theme.switched", { name }));
    showToast(t("theme.toast", { name }));
    void saveConfig(true);
  });
  $id<HTMLSelectElement>("selLang").addEventListener("change", async (e) => {
    if (!g.cfg) return;
    const next = (e.target as HTMLSelectElement).value as Lang;
    g.cfg.lang = next;
    setLang(next);
    applyI18n();
    updateLangButton();
    applyTheme();
    updateColHeaderTexts();
    setAdvCollapsed(!!g.cfg.adv_collapsed, false);
    setPvSetCollapsed(!!g.cfg.pv_set_collapsed, false);
    renderDirTags();
    renderSymbolList();
    renderFileList();
    updateStatus();
    updateTaskButtons();
    syncLogToggleIcon();
    if (g.pvModel) applyPreviewModel(g.pvModel);
    if (isHelpOpen()) renderHelp();
    void saveConfig(true);
    const label = LANGS.find((l) => l.code === next)?.label || next;
    await jsLog("INFO", t("log.lang", { label }));
  });
  $id("btnAdvToggle").addEventListener("click", () => {
    if (!g.cfg) return;
    setAdvCollapsed(!g.cfg.adv_collapsed);
  });
  $id("btnPvSetToggle").addEventListener("click", () => {
    if (!g.cfg) return;
    setPvSetCollapsed(!g.cfg.pv_set_collapsed);
  });
  // 设置项
  const bindCheck = (id: string, key: keyof Config) => {
    $id<HTMLInputElement>(id).addEventListener("change", (e) => {
      if (!g.cfg) return;
      (g.cfg as unknown as Record<string, unknown>)[key as string] = (e.target as HTMLInputElement).checked;
      if (key !== "ui_scale" && (key as string) !== "lang") markCustomPreset();
      void saveConfig(true);
    });
  };
  bindCheck("chkExact", "exact");
  bindCheck("chkTimeOverlap", "time_overlap");
  bindCheck("chkConsecutive", "consecutive");
  bindCheck("chkCharRepeat", "char_repeat");
  bindCheck("chkKeepBOM", "keep_bom");
  bindCheck("chkForceUtf8", "force_utf8_no_bom");
  bindCheck("chkRecursive", "recursive");
  $id<HTMLSelectElement>("selKeepRepeats").addEventListener("change", (e) => {
    if (!g.cfg) return;
    g.cfg.keep_repeats = parseInt((e.target as HTMLSelectElement).value, 10) || 0;
    markCustomPreset();
    void saveConfig(true);
  });
  $id<HTMLSelectElement>("selFontSize").addEventListener("change", (e) => {
    const v = parseFloat((e.target as HTMLSelectElement).value);
    void setUIScale(v || 1, true);
  });
  $id<HTMLSelectElement>("selDiffStrategy").addEventListener("change", async (e) => {
    if (!g.cfg) return;
    g.cfg.diff_strategy = (e.target as HTMLSelectElement).value;
    void saveConfig(true);
    await refreshPreview();
  });
  $id<HTMLSelectElement>("selTargetEnc").addEventListener("change", (e) => {
    if (!g.cfg) return;
    g.cfg.target_encoding = (e.target as HTMLSelectElement).value;
    markCustomPreset();
    void saveConfig(true);
  });
  $id<HTMLInputElement>("numConcurrency").addEventListener("change", (e) => {
    if (!g.cfg) return;
    let v = parseInt((e.target as HTMLInputElement).value, 10);
    if (!v || v < 1) v = 1;
    if (v > 8) v = 8;
    (e.target as HTMLInputElement).value = String(v);
    g.cfg.analysis_concurrency = v;
    void saveConfig(true);
  });
  $id<HTMLInputElement>("numAnalyzeLimit").addEventListener("change", (e) => {
    if (!g.cfg) return;
    let v = parseInt((e.target as HTMLInputElement).value, 10);
    if (!v || v < 0) v = 0;
    (e.target as HTMLInputElement).value = String(v);
    g.cfg.analyze_limit = v;
    void saveConfig(true);
  });
  $id<HTMLInputElement>("chkRenderASS").addEventListener("change", (e) => {
    void setRenderAss((e.target as HTMLInputElement).checked);
  });
  $id<HTMLInputElement>("chkDiffOnly").addEventListener("change", (e) => {
    void setDiffOnly((e.target as HTMLInputElement).checked);
  });
  $id<HTMLInputElement>("chkSyncScroll").addEventListener("change", (e) => {
    void setSyncScroll((e.target as HTMLInputElement).checked);
  });
  $id("btnClearConfig").addEventListener("click", doResetConfig);
  $id("btnCleanBak").addEventListener("click", () => void doCleanBackups());
  $id("btnSaveConfig").addEventListener("click", () => void doSaveConfig());
  $id("btnExportConfig").addEventListener("click", () => void doExportConfig());
  $id("btnImportConfig").addEventListener("click", () => void doImportConfig());
  $id("btnRestoreConfig").addEventListener("click", () => void doRestoreConfig());
  // 目录
  $id("btnBrowseDir").addEventListener("click", () => void browseForFolders());
  $id("btnClearDirs").addEventListener("click", async () => {
    if (g.dirs.length === 0) return;
    try {
      await api.dirsClear();
      g.dirs = [];
      if (g.cfg) g.cfg.dirs = [];
      renderDirTags();
    } catch (e) {
      showToast(errMessage(e));
    }
  });
  // 文件列表工具条
  $id("btnGroupDir").addEventListener("click", async () => {
    setGroupStrategy("dir");
    await jsLog("INFO", t("log.groupDir"));
  });
  $id("btnGroupStatus").addEventListener("click", async () => {
    setGroupStrategy("status");
    await jsLog("INFO", t("log.groupStatus"));
  });
  $id("btnRefreshList").addEventListener("click", () => void doManualRefresh());
  $id("btnSelectAll").addEventListener("click", () => selectAll());
  $id("btnSelectOriginal").addEventListener("click", () => selectOriginal());
  $id("btnSelectCopy").addEventListener("click", () => selectCopy());
  $id("btnInvertSelect").addEventListener("click", () => invertSelect());
  $id("btnClearSelect").addEventListener("click", () => clearSelect());
  $id("bpClose").addEventListener("click", () => hideBatchDetailPanel());
}

// ============================== 启动 ==============================

async function init(): Promise<void> {
  bindHelpEvents();
  bindLogPanel();
  bindFileListControls();
  bindFileListKeyboard();
  bindPreviewEvents();
  bindTopbarAndSettings();
  bindPresetUi();
  bindSymbolPanel();
  setupSplitters();
  setupGlobalShortcuts();

  setFileListHost({
    reloadFiles: () => void refreshFilesFromBackend(),
    onSelectChanged: (fidx) => void loadPreview(fidx),
    onOpenFile: (fidx) => void openFilesByIdx([fidx]),
    onOpenSelected: () => void openFilesByIdx(getSelectedIdxs()),
    onDeleteSelected: () => confirmDeleteSelected(),
    onDeleteSingle: (fidx) => void doDelete([fidx]),
    onRename: (fidx) => doRename(fidx),
    onCopyPaths: () => void copySelectedPaths(),
    onReveal: (fidx) => {
      const f = findFileByIdx(fidx);
      if (!f) return;
      api.revealInFolder(f.path).catch((e) => showToast(t("toast.openFolderFail", { msg: errMessage(e) })));
    },
    onProcessSingle: (fidx) => {
      const f = findFileByIdx(fidx);
      if (!f || f.isCopy) {
        showToast(t("toast.copyNotNeeded"));
        return;
      }
      void (async () => {
        g.taskKind = "batch";
        g.silentBatch = true;
        g.taskRunning = true;
        g.taskPaused = false;
        etaStart();
        showProgress(t("progress.batchCopy"));
        updateTaskButtons();
        try {
          const id = await api.batchSaveCopy([fidx]);
          if (g.taskRunning) g.taskId = id;
          updateTaskButtons();
        } catch (e) {
          g.silentBatch = false;
          g.taskRunning = false;
          g.taskId = 0;
          hideProgress();
          etaStop();
          g.taskKind = "";
          updateTaskButtons();
          showToast(errMessage(e));
        }
      })();
    },
    onProcessSelected: () => {
      const list = getSelectedIdxs().filter((i) => {
        const f = findFileByIdx(i);
        return f && !f.isCopy;
      });
      if (list.length === 0) {
        showToast(t("toast.needSelect"));
        return;
      }
      void (async () => {
        g.taskKind = "batch";
        g.silentBatch = true;
        g.taskRunning = true;
        g.taskPaused = false;
        etaStart();
        showProgress(t("progress.batchCopy"));
        updateTaskButtons();
        try {
          const id = await api.batchSaveCopy(list);
          if (g.taskRunning) g.taskId = id;
          updateTaskButtons();
        } catch (e) {
          g.silentBatch = false;
          g.taskRunning = false;
          g.taskId = 0;
          hideProgress();
          etaStop();
          g.taskKind = "";
          updateTaskButtons();
          showToast(errMessage(e));
        }
      })();
    },
    onRefresh: () => void doManualRefresh(),
    onResetColWidths: async () => {
      resetColWidths();
      showToast(t("toast.colWidthsReset"));
      await jsLog("INFO", t("log.colWidthsReset"));
    },
    onUndo: () => void doUndo(),
  });

  await registerBackendEvents();

  // 载入配置：首次启动（尚无配置文件）按系统区域与语言设置自动选择界面语言
  try {
    const cfg = await api.configGet();
    let firstRun = false;
    let systemLocale = "";
    try {
      const info = await api.appInfo();
      firstRun = !!info.firstRun;
      systemLocale = info.systemLocale || "";
    } catch (e) {
      pushDebugTrace("appInfo", e);
    }
    if (firstRun) {
      cfg.lang = detectSystemLang(systemLocale);
    }
    applyConfigToState(cfg);
    if (firstRun) {
      await saveConfig(true);
      await jsLog(
        "INFO",
        t("log.firstRun", { locale: systemLocale || t("common.unknown"), lang: cfg.lang })
      );
    }
  } catch (e) {
    showToast(t("toast.configLoadFail", { msg: errMessage(e) }));
  }

  // 历史日志回填
  await hydrateLogHistory();

  // 初始文件列表 + 崩溃恢复检测
  await refreshFilesFromBackend();
  try {
    const snap = await api.snapshotCheck();
    if (snap) {
      g.snapshot = snap;
      await refreshFilesFromBackend();
      window.setTimeout(() => showRecoveryModal(snap), 500);
    }
  } catch (e) {
    pushDebugTrace("snapshotCheck", e);
  }

  // 拖拽监听（Tauri webview 事件）
  void setupDragDrop();

  // 关闭上下文菜单（点击空白）
  document.addEventListener("click", (e) => {
    if (isCtxMenuOpen()) {
      const menu = document.getElementById("ctxmenu");
      if (menu && !menu.contains(e.target as Node)) hideCtxMenu();
    }
  });

  let resizeListTimer: number | null = null;
  window.addEventListener("resize", () => {
    layoutTop();
    applySplit();
    if (resizeListTimer !== null) window.clearTimeout(resizeListTimer);
    resizeListTimer = window.setTimeout(() => {
      resizeListTimer = null;
      renderFileList();
    }, 120);
  });

  // 确保布局与主题完成初始化
  layoutTop();
  applySplit();
  applyTheme();
  updateDynamicScale();
  updateTaskButtons();
  silentCatch(() => updateGroupToggleUI(), "init");
}

window.addEventListener("DOMContentLoaded", () => {
  void init().catch((e) => {
    pushDebugTrace("init", e);
    const body = document.getElementById("modalBody");
    if (body) body.textContent = t("error.initFail", { msg: errMessage(e) });
  });
});

// 防止未使用告警（保留工具引用）
void onFileListScroll;
void updateStatus;
void hideModal;
void updateColHeaderTexts;
void normalizeFormat;
void showCtxMenu;
