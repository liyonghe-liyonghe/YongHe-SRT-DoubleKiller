// 主题与缩放：双 style 块 + disabled 切换（O(1)）；STYLE_CONFIG 构建期展开色板占位符
import { STYLE_CONFIG, THEME_PALETTE } from "./generated/theme_config";
import { t } from "./i18n";
import { g } from "./store";

export function buildThemeCss(theme: "dark" | "light"): string {
  const parts: string[] = [];
  for (const sel of Object.keys(STYLE_CONFIG)) {
    const rule = STYLE_CONFIG[sel];
    const css = rule[theme] || rule.dark || "";
    if (!css) continue;
    if (sel === "") parts.push("body{" + css + "}");
    else parts.push(sel + "{" + css + "}");
  }
  let out = parts.join("\n");
  const palette = THEME_PALETTE[theme] || {};
  for (const tk of Object.keys(palette)) {
    out = out.split("{" + tk + "}").join(palette[tk]);
  }
  return out;
}

let themeStylesInited = false;

export function initThemeStyles(): void {
  if (themeStylesInited) return;
  themeStylesInited = true;
  const darkCss = buildThemeCss("dark");
  const lightCss = buildThemeCss("light");
  const ds = document.createElement("style");
  ds.id = "theme-dark-style";
  ds.appendChild(document.createTextNode(darkCss));
  document.head.appendChild(ds);
  const ls = document.createElement("style");
  ls.id = "theme-light-style";
  ls.appendChild(document.createTextNode(lightCss));
  document.head.appendChild(ls);
}

export function layoutTop(): void {
  const tb = document.getElementById("topbar");
  const sb = document.getElementById("settingsbar");
  const mb = document.getElementById("mainbody");
  if (!tb || !sb || !mb) return;
  mb.style.top = tb.offsetHeight + sb.offsetHeight + "px";
}

export function applyTheme(): void {
  const theme = g.cfg?.theme === "light" ? "light" : "dark";
  const isLight = theme === "light";
  document.body.classList.toggle("theme-light", isLight);
  const btn = document.getElementById("btnTheme");
  if (btn) btn.textContent = isLight ? t("theme.light") : t("theme.dark");
  initThemeStyles();
  const darkEl = document.getElementById("theme-dark-style") as HTMLStyleElement | null;
  const lightEl = document.getElementById("theme-light-style") as HTMLStyleElement | null;
  if (darkEl) darkEl.disabled = isLight;
  if (lightEl) lightEl.disabled = !isLight;
  layoutTop();
}

export function updateDynamicScale(): void {
  const s = g.cfg?.ui_scale || 1;
  const r = (n: number) => Math.max(1, Math.round(n * s));
  let css = "";
  const fonts: Record<string, number> = {
    ".pane-body": r(11),
    ".pane-title": r(11),
    ".pane-btn": r(11),
    ".pane-sub .ts": r(9),
    ".vlist-item": r(11),
    ".vlist-item .fdir, .vlist-item .fsize, .vlist-item .fmtime": r(10),
    ".sym-chip": r(14),
    ".sym-char": r(16),
    ".sym-add-row input": r(13),
    ".sym-add-row button": r(12),
    ".dir-tag": r(12),
    "#settingsbar label, #settingsbar button, #settingsbar .sep": r(11),
    "#settingsbar select": r(11),
    ".top-font, .top-font select": r(11),
    "#topbar button, #topbar .title": r(13),
    ".panel-header-bar, .middle-toolbar": r(13),
    ".log-body": r(11),
    ".help-body": r(13),
  };
  for (const k of Object.keys(fonts)) css += k + "{font-size:" + fonts[k] + "px !important;}\n";
  let st = document.getElementById("dynScaleStyle") as HTMLStyleElement | null;
  if (!st) {
    st = document.createElement("style");
    st.id = "dynScaleStyle";
    document.head.appendChild(st);
  }
  st.textContent = css;
}

export function applyUIScale(): void {
  const s = g.cfg?.ui_scale || 1;
  const b = document.body;
  b.classList.remove("ui-scale-100", "ui-scale-120", "ui-scale-150", "ui-scale-180", "ui-scale-200");
  if (s >= 1.9) b.classList.add("ui-scale-200");
  else if (s >= 1.7) b.classList.add("ui-scale-180");
  else if (s >= 1.4) b.classList.add("ui-scale-150");
  else if (s >= 1.15) b.classList.add("ui-scale-120");
  else b.classList.add("ui-scale-100");
  updateDynamicScale();
  applyColWidths();
  layoutTop();
}

// ============================== 列宽 / 换行 / 目录项 ==============================

export const COL_KEYS = ["chk", "status", "name", "dir", "size", "mtime"] as const;
export const WRAP_COL_KEYS = ["status", "name", "dir", "size", "mtime"] as const;
export const COL_DEFAULTS: Record<string, number> = { chk: 16, status: 18, name: 60, dir: 150, size: 60, mtime: 120 };
export const COL_MIN: Record<string, number> = { chk: 12, status: 12, name: 30, dir: 30, size: 24, mtime: 40 };
export const DIR_ITEM_DEFAULT_WIDTH = 210;

export function getColWidth(key: string): number {
  const cw = g.cfg?.col_widths || {};
  if (cw[key] !== undefined && isFinite(cw[key]) && cw[key] > 0) return cw[key];
  const base = COL_DEFAULTS[key] || 60;
  return Math.round(base * (g.cfg?.ui_scale || 1));
}

export function getColWrap(key: string): boolean {
  // 未显式配置时默认开启自动换行（列设置勾选项默认勾选）
  const v = g.cfg?.col_wrap?.[key];
  return v === undefined ? true : !!v;
}

export function getDirItemWidth(): number {
  const w = g.cfg?.dir_item_width;
  if (w && isFinite(w) && w > 0) return Math.round(w);
  return DIR_ITEM_DEFAULT_WIDTH;
}

export function getDirItemWrap(): boolean {
  return !!g.cfg?.dir_item_wrap;
}

export function getRowLineMetrics(): { fontSize: number; subFontSize: number; lineH: number; baseH: number; vpad: number } {
  const s = g.cfg?.ui_scale || 1;
  const r = (n: number) => Math.max(1, Math.round(n * s));
  const fontSize = r(11);
  return {
    fontSize,
    subFontSize: r(10),
    lineH: Math.max(fontSize, Math.round(fontSize * 1.45)),
    baseH: Math.round(28 * s),
    vpad: Math.max(4, Math.round(8 * s)),
  };
}

/// 表头与行层随列宽/容器宽度同步宽度（内容超宽时启用横向滚动，表头由调用方同步位移）
export function syncListGeometry(): void {
  const container = document.getElementById("fileVList");
  if (!container) return;
  let total = 16;
  for (const k of COL_KEYS) total += getColWidth(k);
  const avail = container.clientWidth || 0;
  const layerW = Math.max(total, avail);
  const layer = document.getElementById("fileVListLayer");
  if (layer) {
    layer.style.width = layerW + "px";
    layer.style.right = "auto";
  }
  const spacer = document.getElementById("fileVListSpacer");
  if (spacer) spacer.style.width = layerW + "px";
  const inner = document.getElementById("flColHeaderInner");
  if (inner) {
    inner.style.width = layerW + "px";
    inner.style.transform = "translateX(" + -(container.scrollLeft || 0) + "px)";
  }
}

export function applyColWidths(): void {
  let css = "";
  const map: Record<string, string> = {
    chk: ".chk",
    status: ".fstatus",
    dir: ".fdir",
    size: ".fsize",
    mtime: ".fmtime",
  };
  for (const k of Object.keys(map)) {
    const w = getColWidth(k);
    css +=
      ".vlist-item " +
      map[k] +
      ", .fl-colheader " +
      map[k] +
      "{width:" +
      w +
      "px;min-width:" +
      w +
      "px;max-width:" +
      w +
      "px;flex:0 0 " +
      w +
      "px;}\n";
  }
  const nw = getColWidth("name");
  const nameExplicit = g.cfg?.col_widths?.name !== undefined && isFinite(g.cfg.col_widths.name) && g.cfg.col_widths.name > 0;
  if (nameExplicit) {
    // 已单独设置列宽：固定宽度，不随剩余空间伸缩（右侧留白或启用横向滚动）
    css +=
      ".vlist-item .fname, .fl-colheader .fname{width:" +
      nw +
      "px;min-width:" +
      nw +
      "px;max-width:" +
      nw +
      "px;flex:0 0 " +
      nw +
      "px;}\n";
  } else {
    // 未设置时保持原行为：自动占满剩余空间（最小为默认宽度）
    css +=
      ".vlist-item .fname, .fl-colheader .fname{width:" +
      nw +
      "px;min-width:" +
      nw +
      "px;max-width:none;flex:1 0 " +
      nw +
      "px;}\n";
  }
  const lm = getRowLineMetrics();
  const wrapMap: Record<string, string> = { name: ".fname", dir: ".fdir", size: ".fsize", mtime: ".fmtime" };
  for (const k of Object.keys(wrapMap)) {
    if (getColWrap(k)) {
      css +=
        ".vlist-item " +
        wrapMap[k] +
        "{white-space:normal;word-break:break-all;overflow-wrap:anywhere;text-overflow:clip;overflow:hidden;line-height:" +
        lm.lineH +
        "px;}\n";
    }
  }
  // 左栏目录胶囊：目录项宽度 + 自动换行
  css += ".dir-tag{max-width:" + getDirItemWidth() + "px;}\n";
  if (getDirItemWrap()) {
    css += ".dir-tag{white-space:normal;word-break:break-all;overflow-wrap:anywhere;text-overflow:clip;line-height:1.45;vertical-align:top;}\n";
  }
  let st = document.getElementById("colWidthStyle") as HTMLStyleElement | null;
  if (!st) {
    st = document.createElement("style");
    st.id = "colWidthStyle";
    document.head.appendChild(st);
  }
  st.textContent = css;
  syncListGeometry();
}
