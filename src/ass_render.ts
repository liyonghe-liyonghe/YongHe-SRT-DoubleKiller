// ASS/SSA 样式白名单渲染：仅支持 \b0/1 \i0/1 \u0/1 \c&Hxxxxxx&/\1c \fs<n> \r；
// 纯文本段先转义再拼接，未知/定位标签静默丢弃，样式栈保证标签成对闭合。

export function escapeHtml(s: string): string {
  return String(s)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

export function normalizeFormat(fmt: string): string {
  if (!fmt) return "srt";
  const f = String(fmt).toLowerCase().replace(/^\./, "");
  if (f === "srt" || f === "ass" || f === "ssa" || f === "vtt" || f === "lrc") return f;
  return "srt";
}

export function isAssFormat(fmt: string): boolean {
  const f = normalizeFormat(fmt);
  return f === "ass" || f === "ssa";
}

// ASS 颜色为 BGR 顺序（如 &H00FF00& 表示 R=00 G=FF B=00），转成 RGB
function assBgrToRgb(hex: string): string {
  const b = hex.substr(0, 2);
  const g = hex.substr(2, 2);
  const r = hex.substr(4, 2);
  return "#" + (r + g + b).toUpperCase();
}

export function renderASSLine(raw: string): string {
  return renderASSLineRanges(raw, [], "");
}

/// 带差异高亮区间的 ASS 单行渲染：跨片段保持样式状态（range 为 raw 文本 UTF-16 下标区间）
export function renderASSLineRanges(raw: string, ranges: [number, number][], hlClass: string): string {
  const text = String(raw == null ? "" : raw);
  const state: { b: boolean; i: boolean; u: boolean; c: string | null; fs: number | null } = {
    b: false,
    i: false,
    u: false,
    c: null,
    fs: null,
  };
  const openStack: string[] = [];
  let out = "";
  let dirty = false;
  let last = 0;

  function emitSlice(rawSlice: string, baseOffset: number): void {
    if (!hlClass || ranges.length === 0) {
      out += escapeHtml(rawSlice);
      return;
    }
    const end = baseOffset + rawSlice.length;
    let pos = 0;
    for (const [rs, re] of ranges) {
      const s = Math.max(rs, baseOffset);
      const e = Math.min(re, end);
      if (e <= s) continue;
      if (s > baseOffset + pos) out += escapeHtml(rawSlice.slice(pos, s - baseOffset));
      out += '<span class="' + hlClass + '">' + escapeHtml(rawSlice.slice(s - baseOffset, e - baseOffset)) + "</span>";
      pos = e - baseOffset;
    }
    if (pos < rawSlice.length) out += escapeHtml(rawSlice.slice(pos));
  }

  function syncOpen(): void {
    while (openStack.length) out += "</" + openStack.pop() + ">";
    if (state.b) {
      out += "<strong>";
      openStack.push("strong");
    }
    if (state.i) {
      out += "<em>";
      openStack.push("em");
    }
    if (state.u) {
      out += "<u>";
      openStack.push("u");
    }
    if (state.c) {
      out += '<span style="color:' + state.c + '">';
      openStack.push("span");
    }
    if (state.fs) {
      out += '<span style="font-size:' + state.fs + 'px">';
      openStack.push("span");
    }
  }

  function processOverride(inner: string): void {
    const parts = inner.split("\\");
    for (const p of parts) {
      if (p === "") continue;
      if (p === "r" || p === "reset") {
        state.b = false;
        state.i = false;
        state.u = false;
        state.c = null;
        state.fs = null;
        continue;
      }
      if (p === "b0") {
        state.b = false;
        continue;
      }
      if (p === "b1" || p === "b2" || p === "b3") {
        state.b = true;
        continue;
      }
      if (p === "i0") {
        state.i = false;
        continue;
      }
      if (p === "i1") {
        state.i = true;
        continue;
      }
      if (p === "u0") {
        state.u = false;
        continue;
      }
      if (p === "u1") {
        state.u = true;
        continue;
      }
      let mc = /^c&H([0-9A-Fa-f]{6})&$/.exec(p) || /^1c&H([0-9A-Fa-f]{6})&$/.exec(p);
      if (mc) {
        state.c = assBgrToRgb(mc[1]);
        continue;
      }
      const mf = /^fs(\d+)$/.exec(p);
      if (mf) {
        state.fs = parseInt(mf[1], 10);
        continue;
      }
      // 其余标签（\pos \org \move \fade \an \p 等）忽略，仅保留文本
    }
  }

  const re = /\{([^{}]*)\}/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    if (dirty) {
      syncOpen();
      dirty = false;
    }
    emitSlice(text.substring(last, m.index), last);
    last = m.index + m[0].length;
    processOverride(m[1]);
    dirty = true;
  }
  if (dirty) {
    syncOpen();
  }
  emitSlice(text.substring(last), last);
  while (openStack.length) out += "</" + openStack.pop() + ">";
  return out;
}

// 统一入口：开关开启且为 ASS/SSA 时渲染样式，否则纯文本转义
export function escapeAss(raw: string, format: string, renderAssEnabled: boolean): string {
  if (renderAssEnabled && isAssFormat(format)) return renderASSLine(raw);
  return escapeHtml(raw);
}
