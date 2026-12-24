// 预览对比（右栏）：双侧 diff 着色、审阅 ✓/✗、健康边框、同步滚动、差异导航、预览搜索、
// 大文件分块虚拟渲染（可见条目 ≥300 启用，每块 40 条）
import { api, errMessage, type DiffOp, type PreviewEntry, type PreviewLine, type PreviewModel } from "./api";
import { reviewToggleAction } from "./logic";
import { escapeAss, escapeHtml, isAssFormat, renderASSLineRanges } from "./ass_render";
import { copyText } from "./clipboard";
import { t } from "./i18n";
import { g, jsLog, saveConfig } from "./store";
import { showToast } from "./ui";

const PV_VIRTUAL_MIN = 300;
const PV_BLOCK_SIZE = 40;
const PV_LINE_H = 18;

interface PvBlock {
  lo: number;
  hi: number;
  estH: number;
  rendered: boolean;
  node: HTMLDivElement;
}

interface PvState {
  model: PreviewModel;
  showProcessed: boolean;
  blocks: PvBlock[];
  format: string;
}

type PaneEl = HTMLDivElement & {
  _pvState?: PvState | null;
  _subAnchors?: HTMLElement[] | null;
  _subAnchorMap?: Record<string, { node: HTMLElement; idx: number }> | null;
  _pvScrollBound?: boolean;
};

function pane(id: string): PaneEl | null {
  return document.getElementById(id) as PaneEl | null;
}

function getUniqueChar(s: string): string | null {
  if (!s || s.length === 0) return null;
  const c = s.charAt(0);
  for (let i = 1; i < s.length; i++) {
    if (s.charAt(i) !== c) return null;
  }
  return c;
}

function adjustOpsForOrig(ops: DiffOp[]): DiffOp[] {
  const adjusted: DiffOp[] = [];
  for (let i = 0; i < ops.length; i++) {
    if (i + 1 < ops.length && ops[i].t === "del" && ops[i + 1].t === "eq") {
      const dc = getUniqueChar(ops[i].s);
      const ec = getUniqueChar(ops[i + 1].s);
      if (dc && ec && dc === ec) {
        adjusted.push({ t: "eq", s: ops[i + 1].s });
        adjusted.push({ t: "del", s: ops[i].s });
        i++;
        continue;
      }
    }
    adjusted.push(ops[i]);
  }
  return adjusted;
}

/// 从 ops 构造可见侧全文及高亮区间（用于 ASS 跨片段样式状态保持）
function buildVisibleAndRanges(ops: DiffOp[], showProcessed: boolean): { text: string; ranges: [number, number][] } {
  let text = "";
  const ranges: [number, number][] = [];
  for (const op of ops) {
    if (op.t === "eq") {
      text += op.s;
    } else if ((op.t === "add" && showProcessed) || (op.t === "del" && !showProcessed)) {
      const start = text.length;
      text += op.s;
      ranges.push([start, text.length]);
    }
  }
  return { text, ranges };
}

function renderDiffLine(line: PreviewLine, showProcessed: boolean, format: string, renderAss: boolean): string {
  const textSide = showProcessed ? line.proc : line.orig;
  if (!line.changed) return escapeAss(textSide, format, renderAss);
  if (line.fallback || !line.ops) {
    // 超长行 / 行级策略：整行高亮由外层 diff-add / diff-del 提供
    return escapeAss(textSide, format, renderAss);
  }
  const ops = showProcessed ? line.ops : adjustOpsForOrig(line.ops);
  if (renderAss && isAssFormat(format)) {
    // ASS 覆盖标签跨 diff 片段保持样式状态：整行单遍渲染 + 高亮区间包裹
    const { text, ranges } = buildVisibleAndRanges(ops, showProcessed);
    return renderASSLineRanges(text, ranges, showProcessed ? "chadd" : "chdel");
  }
  let html = "";
  for (const op of ops) {
    const seg = escapeAss(op.s, format, renderAss);
    if (op.t === "eq") html += seg;
    else if (op.t === "del" && !showProcessed) html += '<span class="chdel">' + seg + "</span>";
    else if (op.t === "add" && showProcessed) html += '<span class="chadd">' + seg + "</span>";
  }
  return html;
}

function healthClassAndTitle(entry: PreviewEntry): { cls: string; title: string } {
  if (entry.health === "time") return { cls: " health-time", title: t("pv.health.time") };
  if (entry.health === "seq") return { cls: " health-seq", title: t("pv.health.seq") };
  if (entry.health === "empty") return { cls: " health-empty", title: t("pv.health.empty") };
  return { cls: "", title: "" };
}

export function buildEntryHtml(model: PreviewModel, subIdx: number, showProcessed: boolean): string {
  const entry = model.entries[subIdx];
  if (!entry) return "";
  const renderAss = g.cfg?.render_ass !== false;
  const isDiff = entry.isDiff;
  const { cls: hcls, title: htitle } = healthClassAndTitle(entry);
  const headCls = (isDiff ? "sub-line has-diff" : "sub-line") + hcls;
  const titleAttr = htitle ? ' title="' + htitle + '"' : "";
  let revHtml = "";
  // 差异条目展示内联审阅 ✓/✗（已审阅条目保持高亮态，便于再次点击取消）
  if (entry.isDiff || entry.review) {
    revHtml =
      '<span class="sub-review">' +
      '<button type="button" class="rev-btn' +
      (entry.review === "approved" ? " on approve" : "") +
      '" data-rev="approve" data-subidx="' +
      subIdx +
      '" title="' +
      escapeHtml(t("pv.acceptTitle")) +
      '">✓</button>' +
      '<button type="button" class="rev-btn' +
      (entry.review === "rejected" ? " on reject" : "") +
      '" data-rev="reject" data-subidx="' +
      subIdx +
      '" title="' +
      escapeHtml(t("pv.rejectTitle")) +
      '">✗</button></span>';
  }
  const parts: string[] = [];
  parts.push(
    '<div class="' +
      headCls +
      '" data-subidx="' +
      subIdx +
      '"' +
      titleAttr +
      '><span class="idx">' +
      escapeHtml(entry.indexLabel) +
      '</span> <span class="ts">' +
      escapeHtml(entry.timeDisplay) +
      "</span>" +
      revHtml +
      "</div>"
  );
  for (const line of entry.lines) {
    if (!line.changed) {
      const txt = showProcessed ? line.proc : line.orig;
      parts.push('<div class="sub-line">' + escapeAss(txt, model.format, renderAss) + "</div>");
    } else if (showProcessed) {
      parts.push('<div class="sub-line diff-add">' + renderDiffLine(line, true, model.format, renderAss) + "</div>");
    } else {
      parts.push('<div class="sub-line diff-del">' + renderDiffLine(line, false, model.format, renderAss) + "</div>");
    }
  }
  parts.push('<div class="sub-line">&nbsp;</div>');
  return parts.join("");
}

function estimateEntryLines(model: PreviewModel, subIdx: number): number {
  const e = model.entries[subIdx];
  if (!e) return 3;
  return 2 + Math.max(1, e.lines.length);
}

function renderFull(model: PreviewModel, showProcessed: boolean): string {
  const parts: string[] = [];
  for (const subIdx of model.visible) parts.push(buildEntryHtml(model, subIdx, showProcessed));
  if (model.visible.length === 0) {
    return `<div class="empty-hint" style="text-align:center;padding:20px;">${escapeHtml(t("pv.noDiff"))}</div>`;
  }
  return parts.join("");
}

function pvSetupPane(paneEl: PaneEl, model: PreviewModel, showProcessed: boolean): void {
  paneEl._pvState = null;
  paneEl.style.position = "relative";
  const vis = model.visible;
  const blocks: PvBlock[] = [];
  const htmlParts: string[] = [];
  for (let k = 0; k * PV_BLOCK_SIZE < vis.length; k++) {
    const lo = k * PV_BLOCK_SIZE;
    const hi = Math.min(lo + PV_BLOCK_SIZE, vis.length);
    let lines = 0;
    for (let x = lo; x < hi; x++) lines += estimateEntryLines(model, vis[x]);
    const estH = lines * PV_LINE_H;
    htmlParts.push('<div class="pv-block" style="height:' + estH + 'px;overflow:hidden;"></div>');
    blocks.push({ lo, hi, estH, rendered: false, node: null as unknown as HTMLDivElement });
  }
  paneEl.innerHTML = htmlParts.join("");
  const nodes = paneEl.children;
  for (let b = 0; b < blocks.length; b++) blocks[b].node = nodes[b] as HTMLDivElement;
  paneEl._pvState = { model, showProcessed, blocks, format: model.format };
  paneEl._subAnchors = null;
  paneEl._subAnchorMap = null;
  pvBindScroll(paneEl);
  paneEl.scrollTop = 0;
  pvEnsure(paneEl);
}

function pvBindScroll(paneEl: PaneEl): void {
  if (paneEl._pvScrollBound) return;
  paneEl._pvScrollBound = true;
  let timer: number | null = null;
  paneEl.addEventListener(
    "scroll",
    () => {
      if (timer !== null) return;
      timer = window.setTimeout(() => {
        timer = null;
        try {
          if (paneEl._pvState) pvEnsure(paneEl);
        } catch {
          /* ignore */
        }
      }, 50);
    },
    false
  );
}

function pvRenderBlock(paneEl: PaneEl, k: number): HTMLElement | null {
  const st = paneEl._pvState;
  if (!st) return null;
  const b = st.blocks[k];
  if (!b) return null;
  if (b.rendered) return b.node;
  const parts: string[] = [];
  for (let x = b.lo; x < b.hi; x++) parts.push(buildEntryHtml(st.model, st.model.visible[x], st.showProcessed));
  b.node.innerHTML = parts.join("");
  b.node.style.height = "auto";
  b.node.style.overflow = "";
  b.rendered = true;
  paneEl._subAnchors = null;
  paneEl._subAnchorMap = null;
  if (g.pvSearchTerm) {
    try {
      highlightNode(b.node, g.pvSearchTerm);
    } catch {
      /* ignore */
    }
  }
  return b.node;
}

function pvUnrenderBlock(paneEl: PaneEl, k: number): void {
  const st = paneEl._pvState;
  if (!st) return;
  const b = st.blocks[k];
  if (!b || !b.rendered) return;
  const h = b.node.offsetHeight || b.estH;
  b.node.style.height = h + "px";
  b.node.style.overflow = "hidden";
  b.node.innerHTML = "";
  b.rendered = false;
  paneEl._subAnchors = null;
  paneEl._subAnchorMap = null;
}

function pvEnsure(paneEl: PaneEl): void {
  const st = paneEl._pvState;
  if (!st) return;
  const top = paneEl.scrollTop;
  const vh = paneEl.clientHeight || 400;
  const rLo = top - vh;
  const rHi = top + vh * 2;
  const kLo = top - vh * 3;
  const kHi = top + vh * 4;
  for (let k = 0; k < st.blocks.length; k++) {
    const b = st.blocks[k];
    const bt = b.node.offsetTop;
    const bh = b.node.offsetHeight;
    if (bt + bh >= rLo && bt <= rHi) {
      if (!b.rendered) pvRenderBlock(paneEl, k);
    } else if (b.rendered && (bt + bh < kLo || bt > kHi)) {
      pvUnrenderBlock(paneEl, k);
    }
  }
}

function pvEnsureEntryRendered(paneEl: PaneEl, subIdx: number): HTMLElement | null {
  const st = paneEl._pvState;
  if (!st) return null;
  const pos = st.model.visible.indexOf(subIdx);
  if (pos < 0) return null;
  const node = pvRenderBlock(paneEl, Math.floor(pos / PV_BLOCK_SIZE));
  if (!node) return null;
  return node.querySelector<HTMLElement>('.sub-line[data-subidx="' + subIdx + '"]');
}

// ============================== 加载与渲染 ==============================

export async function loadPreview(fidx: number): Promise<void> {
  if (fidx < 0) return;
  g.currentPreviewIdx = fidx;
  g.diffCursor = -1;
  try {
    const model = await api.previewGet(fidx);
    applyPreviewModel(model);
  } catch (e) {
    const po = pane("previewOriginal");
    const pp = pane("previewProcessed");
    if (po) po.innerHTML = `<div style="color:#ff6b6b;">${escapeHtml(t("pv.loadFail", { msg: errMessage(e) }))}</div>`;
    if (pp) pp.innerHTML = `<div style="color:#ff6b6b;">${escapeHtml(t("pv.loadFailShort"))}</div>`;
  }
}

export function applyPreviewModel(model: PreviewModel): void {
  g.pvModel = model;
  const sumEl = document.getElementById("previewSummary");
  if (sumEl) {
    const sm = model.summary;
    if (sm) {
      sumEl.textContent = t("pv.summaryLine", {
        name: model.name,
        total: sm.total,
        changed: sm.changed,
        overlaps: sm.overlaps,
        consecutives: sm.consecutives,
      });
    } else {
      sumEl.textContent = model.name + (model.modified ? t("pv.modifiedHint") : "");
    }
  }
  const po = pane("previewOriginal");
  const pp = pane("previewProcessed");
  if (!po || !pp) return;
  po._pvState = null;
  pp._pvState = null;
  po._subAnchors = null;
  pp._subAnchors = null;
  po._subAnchorMap = null;
  pp._subAnchorMap = null;
  if (model.visible.length >= PV_VIRTUAL_MIN) {
    pvSetupPane(po, model, false);
    pvSetupPane(pp, model, true);
  } else {
    po.style.position = "";
    pp.style.position = "";
    po.scrollTop = 0;
    pp.scrollTop = 0;
    po.innerHTML = renderFull(model, false);
    pp.innerHTML = renderFull(model, true);
  }
  reapplyPreviewSearch();
}

export async function refreshPreview(): Promise<void> {
  if (g.currentPreviewIdx < 0) return;
  const po = pane("previewOriginal");
  const pp = pane("previewProcessed");
  const so = po ? po.scrollTop : 0;
  const sp = pp ? pp.scrollTop : 0;
  try {
    const model = await api.previewGet(g.currentPreviewIdx);
    applyPreviewModel(model);
    if (po) {
      po.scrollTop = so;
      if (po._pvState) pvEnsure(po);
    }
    if (pp) {
      pp.scrollTop = sp;
      if (pp._pvState) pvEnsure(pp);
    }
  } catch (e) {
    showToast(t("pv.refreshFail", { msg: errMessage(e) }));
  }
}

export function clearPreview(): void {
  g.pvModel = null;
  g.currentPreviewIdx = -1;
  g.diffCursor = -1;
  const po = pane("previewOriginal");
  const pp = pane("previewProcessed");
  const hint = `<div class="empty-hint" style="text-align:center;padding:20px;">${escapeHtml(t("pv.pickFile"))}</div>`;
  if (po) po.innerHTML = hint;
  if (pp) pp.innerHTML = hint;
  const sumEl = document.getElementById("previewSummary");
  if (sumEl) sumEl.textContent = "";
}

// ============================== 内联审阅 ==============================

async function handleReviewClick(subIdx: number, act: string): Promise<void> {
  const model = g.pvModel;
  const idx = g.currentPreviewIdx;
  if (!model || idx < 0) return;
  const entry = model.entries[subIdx];
  if (!entry) return;
  const cur = entry.review || "";
  const action = reviewToggleAction(cur, act as "approve" | "reject");
  try {
    const next = await api.reviewSet(idx, subIdx, action);
    const po = pane("previewOriginal");
    const pp = pane("previewProcessed");
    const so = po ? po.scrollTop : 0;
    const sp = pp ? pp.scrollTop : 0;
    applyPreviewModel(next);
    if (po) {
      po.scrollTop = so;
      if (po._pvState) pvEnsure(po);
    }
    if (pp) {
      pp.scrollTop = sp;
      if (pp._pvState) pvEnsure(pp);
    }
  } catch (e) {
    showToast(t("pv.reviewFail", { msg: errMessage(e) }));
  }
}

export function bindPreviewEvents(): void {
  for (const id of ["previewOriginal", "previewProcessed"]) {
    const p = pane(id);
    if (!p) continue;
    p.addEventListener("click", (e) => {
      const target = e.target as HTMLElement;
      const btn = target.closest(".rev-btn") as HTMLElement | null;
      if (!btn) return;
      const subidx = parseInt(btn.getAttribute("data-subidx") || "", 10);
      const act = btn.getAttribute("data-rev");
      if (!isNaN(subidx) && act) void handleReviewClick(subidx, act);
    });
    p.addEventListener("scroll", () => {
      if (id === "previewOriginal") handleSyncScroll(p, pane("previewProcessed"), "orig");
      else handleSyncScroll(p, pane("previewOriginal"), "proc");
    });
  }
  document.getElementById("btnRefreshPreview")?.addEventListener("click", () => void refreshPreview());
  document.getElementById("btnDiffPrev")?.addEventListener("click", () => gotoDiff(-1));
  document.getElementById("btnDiffNext")?.addEventListener("click", () => gotoDiff(1));
  document.getElementById("btnCopySelOriginal")?.addEventListener("click", () => copyPreviewSelection("previewOriginal"));
  document.getElementById("btnCopySelProcessed")?.addEventListener("click", () => copyPreviewSelection("previewProcessed"));
  // 预览搜索
  const search = document.getElementById("pvSearch") as HTMLInputElement | null;
  search?.addEventListener("input", () => {
    g.pvSearchTerm = (search.value || "").trim();
    reapplyPreviewSearch();
  });
  search?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (g.pvSearchTerm) gotoSearchMark(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      g.pvSearchTerm = "";
      search.value = "";
      reapplyPreviewSearch();
    }
  });
}

// ============================== 同步滚动（按字幕序号锚点） ==============================

let syncScrollSource: string | null = null;
let syncScrollTimer: number | null = null;

function collectSubAnchors(p: PaneEl): HTMLElement[] {
  const arr: HTMLElement[] = [];
  // 仅取条目头 div（审阅按钮为 span 且同样带 data-subidx，不属于滚动锚点）
  const nodes = p.querySelectorAll<HTMLElement>("div[data-subidx]");
  nodes.forEach((n) => arr.push(n));
  return arr;
}

function buildSubAnchorMap(p: PaneEl, arr: HTMLElement[]): Record<string, { node: HTMLElement; idx: number }> {
  if (p._subAnchorMap) return p._subAnchorMap;
  const m: Record<string, { node: HTMLElement; idx: number }> = {};
  for (let i = 0; i < arr.length; i++) {
    const key = arr[i].getAttribute("data-subidx");
    if (key !== null) m[key] = { node: arr[i], idx: i };
  }
  p._subAnchorMap = m;
  return m;
}

function handleSyncScroll(src: PaneEl | null, dst: PaneEl | null, which: string): void {
  if (!src || !dst) return;
  if (!(g.cfg?.sync_scroll ?? true)) return;
  if (syncScrollSource && syncScrollSource !== which) return;
  syncScrollSource = which;
  if (syncScrollTimer) window.clearTimeout(syncScrollTimer);
  syncScrollTimer = window.setTimeout(() => {
    syncScrollSource = null;
  }, 150);
  try {
    const sa = src._subAnchors ? src._subAnchors : (src._subAnchors = collectSubAnchors(src));
    const da = dst._subAnchors ? dst._subAnchors : (dst._subAnchors = collectSubAnchors(dst));
    if (sa.length === 0 || da.length === 0) return;
    const sMap = buildSubAnchorMap(src, sa);
    const dMap = buildSubAnchorMap(dst, da);
    const st = src.scrollTop;
    let idx = 0;
    for (let i = 0; i < sa.length; i++) {
      if (sa[i].offsetTop <= st + 0.5) idx = i;
      else break;
    }
    const srcKey = sa[idx].getAttribute("data-subidx") || "";
    const sEntry = sMap[srcKey];
    if (!sEntry) return;
    const sCur = sEntry.node.offsetTop;
    const sNext = sEntry.idx + 1 < sa.length ? sa[sEntry.idx + 1].offsetTop : src.scrollHeight;
    let sH = sNext - sCur;
    if (sH < 1) sH = 1;
    let frac = (st - sCur) / sH;
    if (frac < 0) frac = 0;
    if (frac > 1) frac = 1;
    const dEntry = dMap[srcKey];
    let target: number;
    if (!dEntry) {
      let sMax = src.scrollHeight - src.clientHeight;
      if (sMax < 1) sMax = 1;
      let ratio = st / sMax;
      if (ratio < 0) ratio = 0;
      if (ratio > 1) ratio = 1;
      target = ratio * Math.max(0, dst.scrollHeight - dst.clientHeight);
    } else {
      const dCur = dEntry.node.offsetTop;
      const dNext = dEntry.idx + 1 < da.length ? da[dEntry.idx + 1].offsetTop : dst.scrollHeight;
      let dH = dNext - dCur;
      if (dH < 1) dH = 1;
      target = dCur + frac * dH;
    }
    target = Math.round(target);
    if (Math.abs(dst.scrollTop - target) > 1) dst.scrollTop = target;
  } catch {
    /* ignore */
  }
}

// ============================== 差异导航 ==============================

export function gotoDiff(dir: number): void {
  const model = g.pvModel;
  if (!model) return;
  const diffs = model.diffs;
  if (!diffs || diffs.length === 0) {
    showToast(t("pv.noDiffEntries"));
    return;
  }
  if (g.diffCursor < 0 && dir < 0) g.diffCursor = diffs.length - 1;
  else g.diffCursor = (g.diffCursor + dir + diffs.length) % diffs.length;
  const subIdx = diffs[g.diffCursor];
  clearDiffHighlight();
  const po = pane("previewOriginal");
  const pp = pane("previewProcessed");
  for (const p of [po, pp]) {
    if (!p) continue;
    let el: HTMLElement | null = null;
    if (p._pvState) {
      el = pvEnsureEntryRendered(p, subIdx);
    } else {
      el = p.querySelector<HTMLElement>('.sub-line[data-subidx="' + subIdx + '"]');
    }
    if (el) {
      el.classList.add("diff-current");
      p.scrollTop = Math.max(0, el.offsetTop - Math.round(p.clientHeight / 3));
      if (p._pvState) pvEnsure(p);
    }
  }
}

function clearDiffHighlight(): void {
  document.querySelectorAll(".pane-body .diff-current").forEach((el) => el.classList.remove("diff-current"));
}

// ============================== 仅显示差异 / ASS 渲染开关 ==============================

export async function setDiffOnly(on: boolean): Promise<void> {
  if (!g.cfg) return;
  g.cfg.show_diff_only = on;
  void saveConfig(true);
  if (g.currentPreviewIdx >= 0) await refreshPreview();
}

export async function setRenderAss(on: boolean): Promise<void> {
  if (!g.cfg) return;
  g.cfg.render_ass = on;
  void saveConfig(true);
  await jsLog("INFO", t("log.assRender", { state: on ? t("common.on") : t("common.off") }));
  if (g.currentPreviewIdx >= 0) await refreshPreview();
}

export async function setSyncScroll(on: boolean): Promise<void> {
  if (!g.cfg) return;
  g.cfg.sync_scroll = on;
  void saveConfig(true);
  await jsLog("INFO", t("pv.syncScrollLog", { state: on ? t("common.on") : t("common.off") }));
}

// ============================== 预览搜索 ==============================

function highlightNode(root: Node, term: string): number {
  const q = term.toLowerCase();
  if (!q) return 0;
  let count = 0;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode(node: Node) {
      const parent = node.parentElement;
      if (parent && (parent.tagName === "SCRIPT" || parent.tagName === "STYLE")) return NodeFilter.FILTER_REJECT;
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  const nodes: Text[] = [];
  let n: Node | null;
  while ((n = walker.nextNode())) nodes.push(n as Text);
  for (const node of nodes) {
    const text = node.nodeValue || "";
    const lower = text.toLowerCase();
    if (lower.indexOf(q) < 0) continue;
    const frag = document.createDocumentFragment();
    let pos = 0;
    while (true) {
      const idx = lower.indexOf(q, pos);
      if (idx < 0) break;
      if (idx > pos) frag.appendChild(document.createTextNode(text.slice(pos, idx)));
      const mark = document.createElement("mark");
      mark.className = "pv-search-hl";
      mark.textContent = text.slice(idx, idx + q.length);
      frag.appendChild(mark);
      g.pvSearchMarks.push(mark);
      count++;
      pos = idx + q.length;
    }
    if (pos < text.length) frag.appendChild(document.createTextNode(text.slice(pos)));
    node.parentNode?.replaceChild(frag, node);
  }
  return count;
}

function clearSearchMarks(): void {
  for (const mark of g.pvSearchMarks) {
    const parent = mark.parentNode;
    if (parent) {
      parent.replaceChild(document.createTextNode(mark.textContent || ""), mark);
      parent.normalize();
    }
  }
  g.pvSearchMarks = [];
  g.pvSearchCur = -1;
}

function updateSearchCount(): void {
  const el = document.getElementById("pvSearchCount");
  if (!el) return;
  const total = g.pvSearchMarks.length;
  el.textContent = total > 0 ? `${g.pvSearchCur >= 0 ? g.pvSearchCur + 1 : 1}/${total}` : "0/0";
}

function reapplyPreviewSearch(): void {
  clearSearchMarks();
  if (!g.pvSearchTerm) {
    updateSearchCount();
    return;
  }
  for (const id of ["previewOriginal", "previewProcessed"]) {
    const p = pane(id);
    if (!p) continue;
    highlightNode(p, g.pvSearchTerm);
  }
  if (g.pvSearchMarks.length > 0) {
    g.pvSearchCur = 0;
    g.pvSearchMarks[0].classList.add("pv-search-cur");
    scrollMarkIntoView(g.pvSearchMarks[0]);
  }
  updateSearchCount();
}

function scrollMarkIntoView(mark: HTMLElement): void {
  try {
    mark.scrollIntoView({ block: "center" });
  } catch {
    /* ignore */
  }
}

function gotoSearchMark(dir: number): void {
  const total = g.pvSearchMarks.length;
  if (total === 0) return;
  if (g.pvSearchCur >= 0 && g.pvSearchCur < total) g.pvSearchMarks[g.pvSearchCur].classList.remove("pv-search-cur");
  g.pvSearchCur = (g.pvSearchCur + dir + total) % total;
  const mark = g.pvSearchMarks[g.pvSearchCur];
  mark.classList.add("pv-search-cur");
  scrollMarkIntoView(mark);
  updateSearchCount();
}

// ============================== 复制选中 ==============================

async function copyPreviewSelection(paneId: string): Promise<void> {
  try {
    let text = "";
    const sel = window.getSelection();
    if (sel && sel.toString()) text = sel.toString();
    if (!text) {
      const p = pane(paneId);
      if (p) text = p.innerText || p.textContent || "";
    }
    if (!text) {
      showToast(t("pv.noCopyContent"));
      return;
    }
    const ok = await copyText(text);
    showToast(ok ? t("pv.copiedChars", { n: text.length }) : t("common.copyFailed"));
  } catch {
    showToast(t("common.copyFailed"));
  }
}
