// 文件列表（中栏）：虚拟滚动 DOM 回收池、分组、排序、筛选、列宽拖拽、键盘导航、右键菜单
import type { FileMeta } from "./api";
import { escapeHtml } from "./ass_render";
import { localizeBackendText } from "./backend_i18n";
import { t } from "./i18n";
import {
  STATUS_GROUP_ORDER,
  formatFileSize,
  formatMtime,
  g,
  getStatusIcon,
  saveConfig,
  statusGroupKey,
} from "./store";
import {
  COL_MIN,
  WRAP_COL_KEYS,
  applyColWidths,
  getColWidth,
  getColWrap,
  getRowLineMetrics,
  syncListGeometry,
} from "./theme";
import { showCtxMenu, showToast, type CtxItem } from "./ui";

export interface FileListHost {
  reloadFiles(): void;
  onSelectChanged(fidx: number): void;
  onOpenFile(fidx: number): void;
  onOpenSelected(): void;
  onDeleteSelected(): void;
  onDeleteSingle(fidx: number): void;
  onRename(fidx: number): void;
  onCopyPaths(): void;
  onReveal(fidx: number): void;
  onProcessSingle(fidx: number): void;
  onProcessSelected(): void;
  onRefresh(): void;
  onResetColWidths(): void;
  onUndo(): void;
}

let host: FileListHost | null = null;
export function setFileListHost(h: FileListHost): void {
  host = h;
}

interface FlatItem {
  type: "header" | "item";
  top: number;
  h: number;
  key?: string;
  label?: string;
  count?: number;
  li?: number;
  fidx?: number;
}

interface VItemChild {
  chk: HTMLSpanElement;
  fstatus: HTMLSpanElement;
  fname: HTMLSpanElement;
  fdir: HTMLSpanElement;
  fsize: HTMLSpanElement;
  fmtime: HTMLSpanElement;
}

interface VItemEl extends HTMLDivElement {
  _inUse?: boolean;
  _child?: VItemChild;
}

interface VHeaderEl extends HTMLDivElement {
  _inUse?: boolean;
}

interface LayerEl extends HTMLDivElement {
  _pool?: { items: VItemEl[]; headers: VHeaderEl[] };
}

type VListContainer = HTMLDivElement & {
  _flatItems?: FlatItem[] | null;
  _itemH?: number;
  _grpH?: number;
  _buffer?: number;
};

const VLIST_ITEM_POOL = 50;
const VLIST_HEADER_POOL = 10;
const BUFFER_ROWS = 10;

interface EncWarnState {
  enc: string;
  lowConf: boolean;
  symbolRisk: boolean;
}

function encWarnState(f: FileMeta): EncWarnState | null {
  if (!f || f.isCopy) return null;
  const enc = f.encoding || "";
  const conf = f.encConfidence === null || f.encConfidence === undefined ? 1 : f.encConfidence;
  const lowConf = conf < 0.9;
  const nonUtf8 = ["GB18030", "GB2312", "ANSI", "UTF-16LE", "UTF-16BE"].includes(enc);
  const symbolRisk = nonUtf8 && !!g.cfg?.symbols_enabled;
  if (!lowConf && !symbolRisk) return null;
  return { enc, lowConf, symbolRisk };
}

function encWarnBadge(f: FileMeta): HTMLSpanElement | null {
  const st = encWarnState(f);
  if (!st) return null;
  let tip = t("enc.tipPrefix", { enc: st.enc || t("common.unknown") });
  if (st.lowConf) tip += t("enc.lowConf");
  if (st.symbolRisk) tip += t("enc.symbolRisk");
  const span = document.createElement("span");
  span.className = "enc-warn";
  span.title = tip;
  span.textContent = "⚠";
  return span;
}

// ============================== 行高计算（逐列自动换行） ==============================

interface RowLayout {
  baseH: number;
  lineH: number;
  vpad: number;
  wrap: { status: boolean; name: boolean; dir: boolean; size: boolean; mtime: boolean };
  availName: number;
  availDir: number;
  availSize: number;
  availMtime: number;
  fontMain: string;
  fontSub: string;
  containerW: number;
  sig: string;
}

let measureCtx: CanvasRenderingContext2D | null | undefined;
const glyphWidthCache = new Map<string, number>();

function glyphWidth(ch: string, font: string): number {
  const key = font + "\u0001" + ch;
  const hit = glyphWidthCache.get(key);
  if (hit !== undefined) return hit;
  let w: number;
  if (measureCtx === undefined) {
    try {
      measureCtx = document.createElement("canvas").getContext("2d");
    } catch {
      measureCtx = null;
    }
  }
  if (measureCtx) {
    measureCtx.font = font;
    w = measureCtx.measureText(ch).width;
  } else {
    const m = /([\d.]+)px/.exec(font);
    const fs = m ? parseFloat(m[1]) : 11;
    w = (ch.codePointAt(0) || 0) > 0x2e80 ? fs : fs * 0.6;
  }
  if (glyphWidthCache.size > 8000) glyphWidthCache.clear();
  glyphWidthCache.set(key, w);
  return w;
}

function countWrappedLines(text: string, maxWidth: number, font: string): number {
  if (!text) return 1;
  let lines = 1;
  let cur = 0;
  for (const ch of text) {
    if (ch === "\n") {
      lines++;
      cur = 0;
      continue;
    }
    const w = glyphWidth(ch, font);
    if (cur > 0 && cur + w > maxWidth) {
      lines++;
      cur = w;
    } else {
      cur += w;
    }
  }
  return lines;
}

function buildRowLayout(container: HTMLElement): RowLayout {
  const lm = getRowLineMetrics();
  const fontMain =
    'normal ' + lm.fontSize + 'px "Microsoft YaHei", "SimHei", "Noto Sans CJK SC", "Noto Sans SC", "WenQuanYi Micro Hei", sans-serif';
  const fontSub =
    'normal ' + lm.subFontSize + 'px "Microsoft YaHei", "SimHei", "Noto Sans CJK SC", "Noto Sans SC", "WenQuanYi Micro Hei", sans-serif';
  const wrap = {
    status: getColWrap("status"),
    name: getColWrap("name"),
    dir: getColWrap("dir"),
    size: getColWrap("size"),
    mtime: getColWrap("mtime"),
  };
  const chk = getColWidth("chk");
  const status = getColWidth("status");
  const nameW = getColWidth("name");
  const dirW = getColWidth("dir");
  const sizeW = getColWidth("size");
  const mtimeW = getColWidth("mtime");
  const total = 16 + chk + status + nameW + dirW + sizeW + mtimeW;
  const containerW = container.clientWidth || 0;
  const layerW = Math.max(total, containerW);
  const nameExplicit = g.cfg?.col_widths?.name !== undefined && isFinite(g.cfg.col_widths.name) && g.cfg.col_widths.name > 0;
  const effName = nameExplicit ? nameW : Math.max(nameW, layerW - 16 - chk - status - dirW - sizeW - mtimeW);
  const availName = Math.max(8, effName - 4);
  const availDir = Math.max(8, dirW - 4);
  const availSize = Math.max(8, sizeW - 8 - 4);
  const availMtime = Math.max(8, mtimeW - 4 - 4);
  const sig = [lm.baseH, lm.lineH, lm.fontSize, lm.subFontSize, wrap.name ? 1 : 0, wrap.dir ? 1 : 0, wrap.size ? 1 : 0, wrap.mtime ? 1 : 0, availName, availDir, availSize, availMtime].join("|");
  return {
    baseH: lm.baseH,
    lineH: lm.lineH,
    vpad: lm.vpad,
    wrap,
    availName,
    availDir,
    availSize,
    availMtime,
    fontMain,
    fontSub,
    containerW,
    sig,
  };
}

const rowHeightCache = new Map<number, { key: string; h: number }>();

function computeRowHeight(f: FileMeta, lay: RowLayout): number {
  if (!lay.wrap.name && !lay.wrap.dir && !lay.wrap.size && !lay.wrap.mtime) return lay.baseH;
  const warn = encWarnState(f);
  const key = lay.sig + "|" + f.name + "|" + f.dir + "|" + f.size + "|" + f.mtimeMs + "|" + (f.isCopy ? 1 : 0) + "|" + (warn ? 1 : 0);
  const hit = rowHeightCache.get(f.idx);
  if (hit && hit.key === key) return hit.h;
  let lines = 1;
  if (lay.wrap.name) {
    let text = (f.isCopy ? "📄 " : "") + f.name;
    let aw = lay.availName;
    if (warn) {
      text = "⚠ " + text;
      aw = Math.max(8, aw - 8);
    }
    lines = Math.max(lines, countWrappedLines(text, aw, lay.fontMain));
  }
  if (lay.wrap.dir) lines = Math.max(lines, countWrappedLines(f.dir || "", lay.availDir, lay.fontSub));
  if (lay.wrap.size) lines = Math.max(lines, countWrappedLines(formatFileSize(f.size), lay.availSize, lay.fontSub));
  if (lay.wrap.mtime) lines = Math.max(lines, countWrappedLines(formatMtime(f.mtimeMs), lay.availMtime, lay.fontSub));
  const h = lines <= 1 ? lay.baseH : Math.max(lay.baseH, Math.round(lines * lay.lineH + lay.vpad));
  if (rowHeightCache.size > 50000) rowHeightCache.clear();
  rowHeightCache.set(f.idx, { key, h });
  return h;
}

function statusText(status: string): string {
  switch (status) {
    case "pending":
      return t("status.pending");
    case "scanned_clean":
      return t("status.scanned_clean");
    case "scanned_modified":
      return t("status.scanned_modified");
    case "processed":
      return t("status.processed");
    case "error":
      return t("status.error");
    default:
      return t("status.unknown");
  }
}

export function updateStatus(): void {
  const set = (id: string, txt: string) => {
    const el = document.getElementById(id);
    if (el) el.textContent = txt;
  };
  set("statScanned", t("stat.scanned", { n: g.lastStats.total }));
  set("statModified", t("stat.modified", { n: g.lastStats.modified }));
  set("statError", t("stat.error", { n: g.lastStats.errors }));
  set("statSelected", t("stat.selected", { n: g.selected.size }));
}

export function updateGroupToggleUI(): void {
  const bd = document.getElementById("btnGroupDir");
  const bs = document.getElementById("btnGroupStatus");
  const isStatus = g.cfg?.group_strategy === "status";
  if (bd) bd.className = "grp-toggle" + (isStatus ? "" : " active");
  if (bs) bs.className = "grp-toggle" + (isStatus ? " active" : "");
}

function createItemChildren(): VItemChild {
  const mk = (cls: string) => {
    const s = document.createElement("span");
    s.className = cls;
    return s;
  };
  return { chk: mk("chk"), fstatus: mk("fstatus"), fname: mk("fname"), fdir: mk("fdir"), fsize: mk("fsize"), fmtime: mk("fmtime") };
}

function buildItemChildren(el: VItemEl): void {
  if (!el._child) el._child = createItemChildren();
  const c = el._child;
  el.appendChild(c.chk);
  el.appendChild(c.fstatus);
  el.appendChild(c.fname);
  el.appendChild(c.fdir);
  el.appendChild(c.fsize);
  el.appendChild(c.fmtime);
}

function ensurePool(layer: LayerEl): { items: VItemEl[]; headers: VHeaderEl[] } {
  if (layer._pool) return layer._pool;
  const pool: { items: VItemEl[]; headers: VHeaderEl[] } = { items: [], headers: [] };
  for (let i = 0; i < VLIST_ITEM_POOL; i++) {
    const el = document.createElement("div") as VItemEl;
    el.className = "vlist-item";
    el.style.position = "absolute";
    el.style.left = "0";
    el.style.right = "0";
    el.style.display = "none";
    buildItemChildren(el);
    layer.appendChild(el);
    pool.items.push(el);
  }
  for (let h = 0; h < VLIST_HEADER_POOL; h++) {
    const he = document.createElement("div") as VHeaderEl;
    he.className = "group-header";
    he.style.position = "absolute";
    he.style.left = "0";
    he.style.right = "0";
    he.style.display = "none";
    layer.appendChild(he);
    pool.headers.push(he);
  }
  layer._pool = pool;
  return pool;
}

function acquireNode(layer: LayerEl, pool: { items: VItemEl[]; headers: VHeaderEl[] }, type: "header" | "item"): VItemEl | VHeaderEl {
  const arr = (type === "header" ? pool.headers : pool.items) as (VItemEl | VHeaderEl)[];
  for (const n of arr) {
    if (!n._inUse) return n;
  }
  if (type === "header") {
    const el = document.createElement("div") as VHeaderEl;
    el.className = "group-header";
    el.style.position = "absolute";
    el.style.left = "0";
    el.style.right = "0";
    pool.headers.push(el);
    layer.appendChild(el);
    return el;
  }
  const el = document.createElement("div") as VItemEl;
  el.className = "vlist-item";
  el.style.position = "absolute";
  el.style.left = "0";
  el.style.right = "0";
  buildItemChildren(el);
  pool.items.push(el);
  layer.appendChild(el);
  return el;
}

function updateItemNode(el: VItemEl, f: FileMeta, selected: boolean, itemH: number, top: number): void {
  el._inUse = true;
  el.style.display = "";
  el.className = "vlist-item" + (selected ? " selected" : "") + (f.idx === g.lastSelected ? " kb-cursor" : "");
  el.style.top = top + "px";
  el.style.height = itemH + "px";
  el.setAttribute("data-fidx", String(f.idx));
  const c = el._child!;
  c.chk.textContent = selected ? "☑" : "☐";
  c.fstatus.textContent = getStatusIcon(f.status);
  c.fstatus.title = f.statusDetail ? localizeBackendText(f.statusDetail) : statusText(f.status);
  c.fname.textContent = "";
  const badge = encWarnBadge(f);
  if (badge) c.fname.appendChild(badge);
  c.fname.appendChild(document.createTextNode((f.isCopy ? "📄 " : "") + f.name));
  c.fname.title = f.name;
  c.fdir.textContent = f.dir;
  c.fdir.title = f.dir;
  c.fsize.textContent = formatFileSize(f.size);
  c.fmtime.textContent = formatMtime(f.mtimeMs);
}

function updateHeaderNode(el: VHeaderEl, item: FlatItem): void {
  el._inUse = true;
  el.style.display = "";
  el.className = "group-header";
  el.style.top = item.top + "px";
  el.style.height = (item.h || 22) + "px";
  const grpIcon = g.cfg?.group_strategy === "status" ? "🏷️" : "📁";
  const collapsed = item.key ? g.collapsedGroups[item.key] : false;
  el.textContent = (collapsed ? "▶" : "▼") + " " + grpIcon + " " + (item.label || item.key || "") + " (" + (item.count || 0) + ")";
  el.title = item.label || item.key || "";
  el.setAttribute("data-key", item.key || "");
}

function renderLayer(layer: LayerEl, flatItems: FlatItem[], itemH: number, startY: number, endY: number): void {
  const pool = ensurePool(layer);
  for (const it of pool.items) {
    it._inUse = false;
    it.style.display = "none";
  }
  for (const h of pool.headers) {
    h._inUse = false;
    h.style.display = "none";
  }
  for (const item of flatItems) {
    const hgt = item.h || itemH;
    if (item.top + hgt < startY) continue;
    if (item.top > endY) break;
    if (item.type === "header") {
      const hel = acquireNode(layer, pool, "header") as VHeaderEl;
      updateHeaderNode(hel, item);
    } else {
      const li = item.li ?? -1;
      const f = li >= 0 ? g.files[li] : undefined;
      if (!f) continue;
      const el = acquireNode(layer, pool, "item") as VItemEl;
      updateItemNode(el, f, g.selected.has(f.idx), hgt, item.top);
    }
  }
}

function findVListTarget(evt: Event): HTMLElement | null {
  let el = evt.target as HTMLElement | null;
  while (el) {
    const cn = " " + (el.className || "") + " ";
    if (cn.indexOf(" vlist-item ") >= 0 || cn.indexOf(" group-header ") >= 0) return el;
    if (el.id === "fileVListLayer" || el.id === "fileVList") return null;
    el = el.parentElement;
  }
  return null;
}

export function handleItemClick(fidx: number, evt: MouseEvent | KeyboardEvent): void {
  const isShift = evt.shiftKey;
  const isCtrl = evt.ctrlKey || evt.metaKey;
  const li = g.files.findIndex((f) => f.idx === fidx);
  if (isShift && g.lastSelected >= 0 && li >= 0) {
    const anchorLi = g.files.findIndex((f) => f.idx === g.lastSelected);
    if (anchorLi >= 0) {
      const start = Math.min(anchorLi, li);
      const end = Math.max(anchorLi, li);
      for (let i = start; i <= end; i++) g.selected.add(g.files[i].idx);
    }
  } else if (isCtrl) {
    if (g.selected.has(fidx)) g.selected.delete(fidx);
    else g.selected.add(fidx);
  } else {
    g.selected.clear();
    g.selected.add(fidx);
  }
  if (!isShift) g.kbAnchor = fidx;
  g.lastSelected = fidx;
  renderFileList();
  updateStatus();
  host?.onSelectChanged(fidx);
}

function handleRightClick(fidx: number, evt: MouseEvent): void {
  evt.preventDefault();
  handleItemClick(fidx, evt);
  showContextMenu(evt.clientX || 100, evt.clientY || 100);
}

function showContextMenu(x: number, y: number): void {
  const sel = Array.from(g.selected);
  const items: CtxItem[] = [{ label: t("ctx.refresh"), onClick: () => host?.onRefresh() }, { sep: true }];
  if (sel.length === 1) {
    items.push(
      { label: t("ctx.open"), onClick: () => host?.onOpenSelected() },
      { label: t("ctx.rename"), onClick: () => host?.onRename(sel[0]) },
      { label: t("ctx.copyPath"), onClick: () => host?.onCopyPaths() },
      { label: t("ctx.reveal"), onClick: () => host?.onReveal(sel[0]) },
      { sep: true },
      { label: t("ctx.processOne"), onClick: () => host?.onProcessSingle(sel[0]) },
      { sep: true },
      { label: t("ctx.delete"), onClick: () => host?.onDeleteSingle(sel[0]) },
      { label: t("ctx.undo"), disabled: !g.undoAvailable, onClick: () => host?.onUndo() }
    );
  } else if (sel.length >= 2) {
    items.push(
      { label: t("ctx.batchOpen", { n: sel.length }), onClick: () => host?.onOpenSelected() },
      { label: t("ctx.batchDelete", { n: sel.length }), onClick: () => host?.onDeleteSelected() },
      { label: t("ctx.batchCopyPath", { n: sel.length }), onClick: () => host?.onCopyPaths() },
      { sep: true },
      { label: t("ctx.batchProcess", { n: sel.length }), onClick: () => host?.onProcessSelected() },
      { sep: true },
      { label: t("ctx.undo"), disabled: !g.undoAvailable, onClick: () => host?.onUndo() }
    );
  }
  items.push({ sep: true }, { label: t("ctx.resetColWidths"), onClick: () => host?.onResetColWidths() });
  showCtxMenu(x, y, items);
}

function buildGroups(): { order: string[]; groups: Map<string, { label: string; items: { li: number; meta: FileMeta }[] }> } {
  const strategy = g.cfg?.group_strategy === "status" ? "status" : "dir";
  const groups = new Map<string, { label: string; items: { li: number; meta: FileMeta }[] }>();
  for (let li = 0; li < g.files.length; li++) {
    const meta = g.files[li];
    let key: string;
    let label: string;
    if (strategy === "status") {
      const sk = statusGroupKey(meta.status);
      key = "status:" + sk;
      label = t("group." + sk);
    } else {
      key = meta.dir || t("common.unknown");
      label = meta.dir || t("common.unknown");
    }
    let grp = groups.get(key);
    if (!grp) {
      grp = { label, items: [] };
      groups.set(key, grp);
    }
    grp.items.push({ li, meta });
  }
  let order: string[];
  if (strategy === "status") {
    order = STATUS_GROUP_ORDER.map((k) => "status:" + k).filter((k) => groups.has(k));
  } else {
    order = Array.from(groups.keys());
    if (g.sortKey === "dir") order.sort((a, b) => a.localeCompare(b) * (g.sortDir || 1));
  }
  return { order, groups };
}

function buildFlatEntries(
  order: string[],
  groups: Map<string, { label: string; items: { li: number; meta: FileMeta }[] }>,
  layout: RowLayout,
  grpH: number
): { flat: FlatItem[]; totalH: number } {
  let totalH = 0;
  const flat: FlatItem[] = [];
  for (const key of order) {
    const grp = groups.get(key)!;
    flat.push({ type: "header", top: totalH, h: grpH, key, label: grp.label, count: grp.items.length });
    totalH += grpH;
    if (!g.collapsedGroups[key]) {
      for (const it of grp.items) {
        const rowH = computeRowHeight(it.meta, layout);
        flat.push({ type: "item", top: totalH, h: rowH, li: it.li, fidx: it.meta.idx });
        totalH += rowH;
      }
    }
  }
  return { flat, totalH };
}

export function renderFileList(): void {
  const container = document.getElementById("fileVList") as VListContainer | null;
  if (!container) return;
  const prevScrollLeft = container.scrollLeft || 0;
  const prevScrollTop = container.scrollTop || 0;
  container.innerHTML = "";
  container._flatItems = null;
  if (g.lastStats.total === 0 && g.files.length === 0) {
    const msg = g.dirs.length === 0 ? t("list.emptyInitial") : t("list.emptyNoFiles");
    const div = document.createElement("div");
    div.className = "empty-hint";
    div.style.cssText = "padding:40px;text-align:center;font-size:13px;";
    div.textContent = msg;
    container.appendChild(div);
    return;
  }
  if (g.files.length === 0) {
    const ff = g.cfg?.fmt_filters || {};
    const isFiltered = !!(g.flSearch || g.flQuick || Object.values(ff).some((v) => v === false));
    const msg = isFiltered ? t("list.emptyNoMatch") : t("list.emptyNoFiles");
    const div = document.createElement("div");
    div.className = "empty-hint";
    div.style.cssText = "padding:40px;text-align:center;font-size:13px;color:#888;";
    div.textContent = msg;
    container.appendChild(div);
    return;
  }
  const { order, groups } = buildGroups();
  const scale = g.cfg?.ui_scale || 1;
  let layout = buildRowLayout(container);
  const itemH = layout.baseH;
  const grpH = Math.round(22 * scale);
  let built = buildFlatEntries(order, groups, layout, grpH);
  if (built.flat.length === 0) {
    const div = document.createElement("div");
    div.className = "empty-hint";
    div.style.cssText = "padding:40px;text-align:center;font-size:13px;color:#888;";
    div.textContent = t("list.emptyNoFiles");
    container.appendChild(div);
    return;
  }
  container.style.position = "relative";
  let spacer = document.getElementById("fileVListSpacer");
  if (!spacer) {
    spacer = document.createElement("div");
    spacer.id = "fileVListSpacer";
    container.appendChild(spacer);
  }
  spacer.style.display = "block";
  spacer.style.height = built.totalH + "px";
  spacer.style.width = "100%";
  spacer.style.visibility = "hidden";
  // 占位高度落定后再取容器宽度：纵向滚动条出现会收窄可用宽度，需按真实宽度重算换行行高
  void container.offsetHeight;
  if ((container.clientWidth || 0) !== layout.containerW) {
    layout = buildRowLayout(container);
    built = buildFlatEntries(order, groups, layout, grpH);
    spacer.style.height = built.totalH + "px";
    void container.offsetHeight;
  }
  const flat = built.flat;
  const totalH = built.totalH;
  let layer = document.getElementById("fileVListLayer") as LayerEl | null;
  if (!layer) {
    layer = document.createElement("div") as LayerEl;
    layer.id = "fileVListLayer";
    layer.style.position = "absolute";
    layer.style.top = "0";
    layer.style.left = "0";
    layer.style.right = "0";
    container.appendChild(layer);
    layer.addEventListener("click", (evt) => {
      const el = findVListTarget(evt);
      if (!el) return;
      const cn = " " + (el.className || "") + " ";
      if (cn.indexOf(" group-header ") >= 0) {
        const key = el.getAttribute("data-key");
        if (key !== null) {
          g.collapsedGroups[key] = !g.collapsedGroups[key];
          renderFileList();
        }
      } else {
        const fidx = parseInt(el.getAttribute("data-fidx") || "", 10);
        if (!isNaN(fidx)) handleItemClick(fidx, evt);
      }
    });
    layer.addEventListener("dblclick", (evt) => {
      const el = findVListTarget(evt);
      if (!el) return;
      const fidx = parseInt(el.getAttribute("data-fidx") || "", 10);
      if (!isNaN(fidx)) host?.onOpenFile(fidx);
    });
    layer.addEventListener("contextmenu", (evt) => {
      const el = findVListTarget(evt);
      if (!el) return;
      const fidx = parseInt(el.getAttribute("data-fidx") || "", 10);
      if (!isNaN(fidx)) handleRightClick(fidx, evt);
    });
  }
  syncListGeometry();
  container.scrollLeft = prevScrollLeft;
  container.scrollTop = prevScrollTop;
  syncListGeometry();
  void container.offsetHeight;
  const scrollTop = container.scrollTop || 0;
  const viewportH = container.clientHeight || 400;
  let startY = scrollTop - BUFFER_ROWS * itemH;
  const endY = scrollTop + viewportH + BUFFER_ROWS * itemH;
  if (startY < 0) startY = 0;
  renderLayer(layer, flat, itemH, startY, endY);
  container._flatItems = flat;
  container._itemH = itemH;
  container._grpH = grpH;
  container._buffer = BUFFER_ROWS;
  updateColHeader();
}

let scrollTimer: number | null = null;
let lastScrollFire = 0;

export function onFileListScroll(): void {
  const container = document.getElementById("fileVList") as VListContainer | null;
  if (!container) return;
  const headerInner = document.getElementById("flColHeaderInner");
  if (headerInner) headerInner.style.transform = "translateX(" + -(container.scrollLeft || 0) + "px)";
  if (!container._flatItems) return;
  const now = Date.now();
  if (now - lastScrollFire < 16) return;
  lastScrollFire = now;
  if (scrollTimer) window.clearTimeout(scrollTimer);
  scrollTimer = window.setTimeout(() => {
    if (!container._flatItems) return;
    const itemH = container._itemH || 28;
    const buffer = container._buffer || BUFFER_ROWS;
    const scrollTop = container.scrollTop || 0;
    const viewportH = container.clientHeight || 400;
    let startY = scrollTop - buffer * itemH;
    const endY = scrollTop + viewportH + buffer * itemH;
    if (startY < 0) startY = 0;
    const layer = document.getElementById("fileVListLayer") as LayerEl | null;
    if (layer) renderLayer(layer, container._flatItems, itemH, startY, endY);
  }, 30);
}

export function updateColHeader(): void {
  const header = document.getElementById("flColHeader");
  if (!header) return;
  const spans = header.getElementsByTagName("span");
  for (let i = 0; i < spans.length; i++) {
    const sp = spans[i];
    const key = sp.getAttribute("data-key");
    if (!key) continue;
    if (!sp.className || sp.className.indexOf("col-sort") < 0) continue;
    const base = sp.getAttribute("data-label") || sp.textContent || "";
    const cls = (sp.className || "").replace(/\s*active/g, "").replace(/\s+/g, " ").trim();
    if (g.sortKey === key) {
      sp.className = cls + " active";
      sp.textContent = base + (g.sortDir === 1 ? " ▲" : " ▼");
    } else {
      sp.className = cls;
      sp.textContent = base;
    }
  }
}

function visibleItemRows(flat: FlatItem[]): FlatItem[] {
  return flat.filter((i) => i.type === "item");
}

function findPosByFidx(rows: FlatItem[], fidx: number): number {
  return rows.findIndex((r) => r.fidx === fidx);
}

function scrollToItemRow(vc: VListContainer, item: FlatItem): void {
  try {
    const h = item.h || vc._itemH || 28;
    const gh = vc._grpH || 22;
    if (item.top < vc.scrollTop + gh) vc.scrollTop = Math.max(0, item.top - gh);
    else if (item.top + h > vc.scrollTop + vc.clientHeight) vc.scrollTop = item.top + h - vc.clientHeight;
  } catch {
    /* ignore */
  }
}

function kbNavigate(target: number | "home" | "end" | "pageup" | "pagedown", extend: boolean): void {
  const vc = document.getElementById("fileVList") as VListContainer | null;
  if (!vc || !vc._flatItems) return;
  const rows = visibleItemRows(vc._flatItems);
  if (rows.length === 0) return;
  let curPos = g.lastSelected >= 0 ? findPosByFidx(rows, g.lastSelected) : -1;
  let nextPos: number;
  if (target === "home") nextPos = 0;
  else if (target === "end") nextPos = rows.length - 1;
  else if (target === "pageup" || target === "pagedown") {
    if (curPos < 0) curPos = target === "pageup" ? rows.length - 1 : 0;
    const pageRows = Math.max(1, Math.floor(vc.clientHeight / (vc._itemH || 28)));
    if (target === "pageup") nextPos = Math.max(0, curPos - pageRows);
    else nextPos = Math.min(rows.length - 1, curPos + pageRows);
  } else if (curPos < 0) {
    nextPos = target > 0 ? 0 : rows.length - 1;
  } else {
    nextPos = curPos + target;
    if (nextPos < 0) nextPos = 0;
    if (nextPos > rows.length - 1) nextPos = rows.length - 1;
  }
  const fidx = rows[nextPos].fidx!;
  if (extend) {
    let aPos = g.kbAnchor >= 0 ? findPosByFidx(rows, g.kbAnchor) : -1;
    if (aPos < 0 && curPos >= 0) {
      g.kbAnchor = rows[curPos].fidx!;
      aPos = curPos;
    }
    if (aPos < 0) {
      g.kbAnchor = fidx;
      aPos = nextPos;
    }
    g.selected.clear();
    const lo = Math.min(aPos, nextPos);
    const hi = Math.max(aPos, nextPos);
    for (let i = lo; i <= hi; i++) g.selected.add(rows[i].fidx!);
  } else {
    g.selected.clear();
    g.selected.add(fidx);
    g.kbAnchor = fidx;
  }
  g.lastSelected = fidx;
  scrollToItemRow(vc, rows[nextPos]);
  renderFileList();
  updateStatus();
  host?.onSelectChanged(fidx);
}

export function bindFileListKeyboard(): void {
  const vc = document.getElementById("fileVList") as VListContainer | null;
  if (!vc) return;
  vc.tabIndex = 0;
  vc.addEventListener("mousedown", () => {
    try {
      vc.focus();
    } catch {
      /* ignore */
    }
  });
  vc.addEventListener("keydown", (e) => {
    let handled = true;
    if (e.key === "ArrowUp" || e.key === "ArrowDown") {
      kbNavigate(e.key === "ArrowDown" ? 1 : -1, e.shiftKey);
    } else if (e.key === "Home" || e.key === "End") {
      kbNavigate(e.key === "Home" ? "home" : "end", e.shiftKey);
    } else if (e.key === "PageUp" || e.key === "PageDown") {
      kbNavigate(e.key === "PageUp" ? "pageup" : "pagedown", e.shiftKey);
    } else if (e.key === " ") {
      if (g.lastSelected >= 0) {
        if (g.selected.has(g.lastSelected)) g.selected.delete(g.lastSelected);
        else g.selected.add(g.lastSelected);
        renderFileList();
        updateStatus();
      }
    } else if (e.key === "Enter") {
      if (g.lastSelected >= 0) host?.onOpenSelected();
    } else if (e.key === "Delete") {
      host?.onDeleteSelected();
    } else if (e.key === "F2") {
      if (g.lastSelected >= 0) host?.onRename(g.lastSelected);
    } else if ((e.key === "a" || e.key === "A") && e.ctrlKey) {
      if (g.files.length > 0 && g.files.length <= 5000) {
        g.selected.clear();
        for (const f of g.files) g.selected.add(f.idx);
        g.lastSelected = g.files[g.files.length - 1].idx;
        g.kbAnchor = g.files[0].idx;
        renderFileList();
        updateStatus();
      }
    } else if ((e.key === "c" || e.key === "C") && e.ctrlKey) {
      host?.onCopyPaths();
    } else {
      handled = false;
    }
    if (handled) {
      e.preventDefault();
      e.stopPropagation();
    }
  });
}

/// 拖动分隔线时保持其可见：末列右边界超出列头可视区时横向滚动跟随
function keepResizerVisible(sp: HTMLElement): void {
  const container = document.getElementById("fileVList");
  const header = document.getElementById("flColHeader");
  if (!container || !header) return;
  const limit = header.getBoundingClientRect().right - 4;
  const rb = sp.getBoundingClientRect();
  if (rb.left <= limit) return;
  const maxScroll = Math.max(0, container.scrollWidth - container.clientWidth);
  const next = Math.min(maxScroll, container.scrollLeft + (rb.left - limit));
  if (next > container.scrollLeft) {
    container.scrollLeft = next;
    const inner = document.getElementById("flColHeaderInner");
    if (inner) inner.style.transform = "translateX(" + -next + "px)";
  }
}

export function bindFileListControls(): void {
  const header = document.getElementById("flColHeader");
  if (header) {
    const spans = header.getElementsByTagName("span");
    for (let i = 0; i < spans.length; i++) {
      const sp = spans[i];
      const keyAttr = sp.getAttribute("data-key");
      if (!keyAttr) continue;
      const key: string = keyAttr;
      if (sp.className && sp.className.indexOf("col-sort") >= 0) {
        sp.addEventListener("click", () => {
          if (g.sortKey === key) g.sortDir = g.sortDir === 1 ? -1 : 1;
          else {
            g.sortKey = key;
            g.sortDir = 1;
          }
          updateColHeader();
          host?.reloadFiles();
        });
        sp.addEventListener("contextmenu", (e) => {
          e.preventDefault();
          const items: CtxItem[] = [];
          if ((WRAP_COL_KEYS as readonly string[]).includes(key)) {
            const colLabel = t("col." + key);
            items.push({
              label: (getColWrap(key) ? "✔ " : "") + t("colset.wrapToggle", { col: colLabel }),
              onClick: () => toggleColumnWrap(key),
            });
            items.push({ label: t("colset.resetCol"), onClick: () => resetSingleColWidth(key) });
          }
          showCtxMenu(e.clientX, e.clientY, items);
        });
      }
      if (sp.className && sp.className.indexOf("col-resizer") >= 0) {
        sp.addEventListener("mousedown", (e) => {
          e.preventDefault();
          const ev = e as MouseEvent;
          const startX = ev.clientX;
          const prev = sp.previousElementSibling as HTMLElement | null;
          const startW = prev ? Math.round(prev.getBoundingClientRect().width) : getColWidth(key);
          const minW = COL_MIN[key] || 20;
          function onMove(mv: MouseEvent) {
            const nw = Math.max(minW, Math.round(startW + (mv.clientX - startX)));
            if (g.cfg) {
              if (!g.cfg.col_widths) g.cfg.col_widths = {};
              g.cfg.col_widths[key] = nw;
            }
            applyColWidths();
            keepResizerVisible(sp);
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
    }
  }
  const search = document.getElementById("flSearch") as HTMLInputElement | null;
  search?.addEventListener("input", () => {
    g.flSearch = search.value || "";
    host?.reloadFiles();
  });
  function bindFilter(btnId: string, key: string) {
    const b = document.getElementById(btnId);
    if (!b) return;
    b.addEventListener("click", () => {
      const all = ["btnFlModified", "btnFlError", "btnFlCopy"];
      if (g.flQuick === key) {
        g.flQuick = "";
        b.className = "fl-btn";
      } else {
        g.flQuick = key;
        for (const x of all) {
          const bb = document.getElementById(x);
          if (bb && bb !== b) bb.className = "fl-btn";
        }
        b.className = "fl-btn active";
      }
      host?.reloadFiles();
    });
  }
  bindFilter("btnFlModified", "modified");
  bindFilter("btnFlError", "error");
  bindFilter("btnFlCopy", "copy");
  document.getElementById("btnFlClear")?.addEventListener("click", () => {
    g.flQuick = "";
    g.flSearch = "";
    if (search) search.value = "";
    for (const x of ["btnFlModified", "btnFlError", "btnFlCopy"]) {
      const bb = document.getElementById(x);
      if (bb) bb.className = "fl-btn";
    }
    host?.reloadFiles();
  });
  const fmtWrap = document.getElementById("flFmtFilters");
  if (fmtWrap) {
    const boxes = fmtWrap.getElementsByTagName("input");
    for (let i = 0; i < boxes.length; i++) {
      const box = boxes[i];
      const fmt = box.getAttribute("data-fmt");
      if (!fmt) continue;
      const fmtKey: string = fmt;
      box.checked = g.cfg?.fmt_filters?.[fmtKey] !== false;
      box.addEventListener("change", () => {
        if (!g.cfg) return;
        if (!g.cfg.fmt_filters) g.cfg.fmt_filters = {};
        g.cfg.fmt_filters[fmtKey] = box.checked;
        void saveConfig(true);
        host?.reloadFiles();
      });
    }
  }
  document.getElementById("fileVList")?.addEventListener("scroll", onFileListScroll);
  // 延迟一次布局同步（目录/符号标签自动刷新对齐）
  updateStatusBarNow();
}

function updateStatusBarNow(): void {
  updateStatus();
}

export function selectAll(): void {
  if (g.files.length === 0) return;
  if (g.files.length > 5000) {
    // 与原版一致：全选按钮不受 5000 限制（键盘 Ctrl+A 才限制）
  }
  g.selected.clear();
  for (const f of g.files) g.selected.add(f.idx);
  g.lastSelected = g.files[g.files.length - 1].idx;
  g.kbAnchor = g.files[0].idx;
  renderFileList();
  updateStatus();
}

export function selectOriginal(): void {
  g.selected.clear();
  for (const f of g.files) if (!f.isCopy) g.selected.add(f.idx);
  renderFileList();
  updateStatus();
}

export function selectCopy(): void {
  g.selected.clear();
  for (const f of g.files) if (f.isCopy) g.selected.add(f.idx);
  renderFileList();
  updateStatus();
}

export function invertSelect(): void {
  const next = new Set<number>();
  for (const f of g.files) if (!g.selected.has(f.idx)) next.add(f.idx);
  g.selected = next;
  renderFileList();
  updateStatus();
}

export function clearSelect(): void {
  g.selected.clear();
  g.lastSelected = -1;
  g.kbAnchor = -1;
  renderFileList();
  updateStatus();
}

export function resetColWidths(): void {
  if (g.cfg) g.cfg.col_widths = {};
  applyColWidths();
  renderFileList();
  void saveConfig(true);
}

// ============================== 列自动换行与单列重置 ==============================

export function toggleColumnWrap(key: string): void {
  if (!g.cfg) return;
  if (!g.cfg.col_wrap) g.cfg.col_wrap = {};
  g.cfg.col_wrap[key] = !getColWrap(key);
  applyColWidths();
  renderFileList();
  void saveConfig(true);
}

export function resetSingleColWidth(key: string): void {
  if (!g.cfg) return;
  if (g.cfg.col_widths) delete g.cfg.col_widths[key];
  applyColWidths();
  renderFileList();
  void saveConfig(true);
}

// 供主模块设置分组策略
export function setGroupStrategy(strategy: string): void {
  if (!g.cfg) return;
  g.cfg.group_strategy = strategy === "status" ? "status" : "dir";
  g.collapsedGroups = {};
  updateGroupToggleUI();
  renderFileList();
  void saveConfig(true);
}

// 引用 escapeHtml 以避免未使用告警（列表渲染使用 textContent 节点 + title）
void escapeHtml;
