// 帮助弹窗：双视图（普通说明 / 详细说明）+ 全文搜索（同时检索两个内容空间，命中带来源标签）
import { HELP_I18N } from "./generated/help_i18n";
import { I18N, t } from "./i18n";
import { escapeHtml } from "./ass_render";
import { copyText } from "./clipboard";
import { openUrl } from "@tauri-apps/plugin-opener";

export const GITHUB_HOMEPAGE_URL = "https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller";

function openExternal(url: string): void {
  if (!/^https?:\/\//i.test(url)) return;
  void openUrl(url).catch(() => {
    try {
      window.open(url, "_blank", "noopener,noreferrer");
    } catch {
      /* ignore */
    }
  });
}

interface HelpSection {
  h3: string;
  items: string[];
  src: "normal" | "detail";
}

let helpDetailMode = false;
let helpSearchTerm = "";
let helpMarks: HTMLElement[] = [];
let helpCurMark = -1;

function getMd(detail: boolean): string {
  const c = HELP_I18N[I18N.lang] || HELP_I18N["en-US"] || HELP_I18N["zh-CN"];
  return detail ? c.detail : c.normal;
}

function isTableLine(line: string): boolean {
  return line.startsWith("|") && line.endsWith("|");
}

function splitTableRow(line: string): string[] {
  return line
    .slice(1, -1)
    .split("|")
    .map((c) => c.trim());
}

function isTableSep(cells: string[]): boolean {
  return cells.length > 0 && cells.every((c) => /^:?-{3,}:?$/.test(c));
}

function renderTable(block: string[]): string {
  const rows = block.map(splitTableRow);
  const sepIdx = rows.findIndex(isTableSep);
  const header = sepIdx > 0 ? rows[sepIdx - 1] : null;
  const body = sepIdx >= 0 ? rows.slice(sepIdx + 1) : rows;
  const thead = header
    ? `<thead><tr>${header.map((c) => `<th>${mdInline(c)}</th>`).join("")}</tr></thead>`
    : "";
  const tbody = `<tbody>${body
    .map((r) => `<tr>${r.map((c) => `<td>${mdInline(c)}</td>`).join("")}</tr>`)
    .join("")}</tbody>`;
  return `<table class="help-table">${thead}${tbody}</table>`;
}

function matchTableBlock(block: string[], q: string): string[] | null {
  const rows = block.map(splitTableRow);
  const sepIdx = rows.findIndex(isTableSep);
  const headerIdx = sepIdx > 0 ? sepIdx - 1 : -1;
  const matched: number[] = [];
  rows.forEach((cells, idx) => {
    if (idx === sepIdx) return;
    if (cells.some((c) => c.toLowerCase().indexOf(q) >= 0)) matched.push(idx);
  });
  if (matched.length === 0) return null;
  if (sepIdx < 0) return matched.map((idx) => block[idx]);
  const out: string[] = [];
  if (headerIdx >= 0) out.push(block[headerIdx], block[sepIdx]);
  matched.forEach((idx) => {
    if (idx !== headerIdx) out.push(block[idx]);
  });
  return out;
}

function parseSections(md: string, src: "normal" | "detail"): HelpSection[] {
  const sections: HelpSection[] = [];
  let cur: HelpSection | null = null;
  for (const raw of md.split("\n")) {
    const line = raw.trim();
    if (!line) continue;
    if (line.startsWith("### ")) {
      cur = { h3: line.slice(4).trim(), items: [], src };
      sections.push(cur);
    } else {
      if (!cur) {
        cur = { h3: "", items: [], src };
        sections.push(cur);
      }
      cur.items.push(line);
    }
  }
  return sections;
}

function mdInline(s: string): string {
  let t = escapeHtml(s);
  // 还原内容中允许的排版标签（kbd / br）
  t = t
    .replace(/&lt;kbd&gt;/g, "<kbd>")
    .replace(/&lt;\/kbd&gt;/g, "</kbd>")
    .replace(/&lt;br\s*\/?&gt;/g, "<br>");
  // Markdown 链接 [文本](https://...) → 可点击链接（点击后经系统默认浏览器打开）
  t = t.replace(
    /\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)/g,
    (_m: string, label: string, url: string) => `<a href="#" class="help-link" data-href="${url}">${label}</a>`
  );
  t = t.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  t = t.replace(/`([^`]+)`/g, "<code>$1</code>");
  return t;
}

function sectionsToHtml(sections: HelpSection[], withSrcTag: boolean): string {
  const parts: string[] = [];
  for (const sec of sections) {
    if (sec.h3) {
      const tag = withSrcTag
        ? `<span class="help-src-tag">${escapeHtml(t(sec.src === "normal" ? "help.srcNormal" : "help.srcDetail"))}</span>`
        : "";
      parts.push(`<h3>${tag}${mdInline(sec.h3)}</h3>`);
    }
    let inList = false;
    for (let i = 0; i < sec.items.length; i++) {
      const item = sec.items[i];
      if (isTableLine(item)) {
        if (inList) {
          parts.push("</ul>");
          inList = false;
        }
        const block: string[] = [];
        while (i < sec.items.length && isTableLine(sec.items[i])) {
          block.push(sec.items[i]);
          i++;
        }
        i--;
        parts.push(renderTable(block));
      } else if (item.startsWith("- ")) {
        if (!inList) {
          parts.push("<ul>");
          inList = true;
        }
        parts.push(`<li>${mdInline(item.slice(2))}</li>`);
      } else {
        if (inList) {
          parts.push("</ul>");
          inList = false;
        }
        parts.push(`<p>${mdInline(item)}</p>`);
      }
    }
    if (inList) parts.push("</ul>");
  }
  return parts.join("");
}

function collectSearchSections(term: string): HelpSection[] {
  const q = term.toLowerCase();
  const result: HelpSection[] = [];
  const spaces: [string, "normal" | "detail"][] = [
    [getMd(false), "normal"],
    [getMd(true), "detail"],
  ];
  for (const [md, src] of spaces) {
    for (const sec of parseSections(md, src)) {
      const titleHit = sec.h3.toLowerCase().indexOf(q) >= 0;
      if (titleHit) {
        result.push({ h3: sec.h3, items: sec.items, src });
        continue;
      }
      const matchedItems: string[] = [];
      for (let i = 0; i < sec.items.length; i++) {
        const it = sec.items[i];
        if (isTableLine(it)) {
          const block: string[] = [];
          while (i < sec.items.length && isTableLine(sec.items[i])) {
            block.push(sec.items[i]);
            i++;
          }
          i--;
          const picked = matchTableBlock(block, q);
          if (picked) matchedItems.push(...picked);
        } else if (it.toLowerCase().indexOf(q) >= 0) {
          matchedItems.push(it);
        }
      }
      if (matchedItems.length > 0) {
        result.push({ h3: sec.h3, items: matchedItems, src });
      }
    }
  }
  return result;
}

function walkTextNodes(root: Node, fn: (node: Text) => void): void {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {
    acceptNode(node: Node) {
      const parent = node.parentElement;
      if (parent && parent.classList.contains("help-src-tag")) return NodeFilter.FILTER_REJECT;
      return NodeFilter.FILTER_ACCEPT;
    },
  });
  const nodes: Text[] = [];
  let n: Node | null;
  while ((n = walker.nextNode())) nodes.push(n as Text);
  nodes.forEach(fn);
}

function highlightHelp(root: HTMLElement, term: string): number {
  helpMarks = [];
  helpCurMark = -1;
  const q = term.toLowerCase();
  if (!q) return 0;
  let count = 0;
  walkTextNodes(root, (node) => {
    const text = node.nodeValue || "";
    const lower = text.toLowerCase();
    if (lower.indexOf(q) < 0) return;
    const frag = document.createDocumentFragment();
    let pos = 0;
    while (true) {
      const idx = lower.indexOf(q, pos);
      if (idx < 0) break;
      if (idx > pos) frag.appendChild(document.createTextNode(text.slice(pos, idx)));
      const mark = document.createElement("mark");
      mark.className = "help-hl";
      mark.textContent = text.slice(idx, idx + q.length);
      frag.appendChild(mark);
      helpMarks.push(mark);
      count++;
      pos = idx + q.length;
    }
    if (pos < text.length) frag.appendChild(document.createTextNode(text.slice(pos)));
    node.parentNode?.replaceChild(frag, node);
  });
  return count;
}

export function renderHelp(): void {
  const body = document.getElementById("helpBody");
  const countEl = document.getElementById("helpSearchCount");
  const detailBtn = document.getElementById("btnHelpDetail");
  if (!body) return;
  if (helpSearchTerm) {
    const secs = collectSearchSections(helpSearchTerm);
    if (secs.length === 0) {
      body.innerHTML = `<div class="empty-hint" style="text-align:center;padding:30px;">${escapeHtml(t("help.hitCount", { n: 0 }))}</div>`;
      if (countEl) countEl.textContent = t("help.hitCount", { n: 0 });
      return;
    }
    body.innerHTML = sectionsToHtml(secs, true);
    const n = highlightHelp(body, helpSearchTerm);
    if (countEl) countEl.textContent = t("help.hitCount", { n });
    helpMarks.forEach((m) => m.classList.remove("help-cur"));
    if (helpMarks.length > 0) {
      helpCurMark = 0;
      helpMarks[0].classList.add("help-cur");
      scrollMarkIntoView(helpMarks[0]);
    }
  } else {
    const sections = parseSections(getMd(helpDetailMode), helpDetailMode ? "detail" : "normal");
    body.innerHTML = sectionsToHtml(sections, false);
    if (countEl) countEl.textContent = "";
  }
  if (detailBtn) {
    detailBtn.textContent = t(helpDetailMode ? "help.normalBtn" : "help.detailBtn");
  }
  const copyBtn = document.getElementById("btnHelpCopy");
  if (copyBtn) copyBtn.textContent = t("help.copy");
  const closeBtn = document.getElementById("btnHelpClose");
  if (closeBtn) closeBtn.textContent = t("help.close");
  const githubBtn = document.getElementById("btnHelpGithub");
  if (githubBtn) githubBtn.textContent = t("help.github") + " ↗";
}

function scrollMarkIntoView(mark: HTMLElement): void {
  try {
    mark.scrollIntoView({ block: "center" });
  } catch {
    /* ignore */
  }
}

function gotoMark(dir: number): void {
  if (helpMarks.length === 0) return;
  if (helpCurMark >= 0 && helpCurMark < helpMarks.length) helpMarks[helpCurMark].classList.remove("help-cur");
  helpCurMark = (helpCurMark + dir + helpMarks.length) % helpMarks.length;
  helpMarks[helpCurMark].classList.add("help-cur");
  scrollMarkIntoView(helpMarks[helpCurMark]);
}

export function showHelp(): void {
  const overlay = document.getElementById("helpOverlay");
  if (!overlay) return;
  overlay.classList.add("active");
  helpSearchTerm = "";
  const inp = document.getElementById("helpSearch") as HTMLInputElement | null;
  if (inp) inp.value = "";
  renderHelp();
  try {
    const modal = document.getElementById("helpModal");
    if (modal) modal.style.width = "";
    if (modal) modal.style.height = "";
  } catch {
    /* ignore */
  }
}

export function hideHelp(): void {
  const overlay = document.getElementById("helpOverlay");
  if (!overlay) return;
  overlay.classList.remove("active");
}

export function isHelpOpen(): boolean {
  const overlay = document.getElementById("helpOverlay");
  return !!overlay && overlay.classList.contains("active");
}

export function toggleHelpDetail(): void {
  helpDetailMode = !helpDetailMode;
  if (helpSearchTerm) {
    // 搜索态下切换视图：清空搜索回到所选视图
    helpSearchTerm = "";
    const inp = document.getElementById("helpSearch") as HTMLInputElement | null;
    if (inp) inp.value = "";
  }
  renderHelp();
}

export function bindHelpEvents(): void {
  const overlay = document.getElementById("helpOverlay");
  const body = document.getElementById("helpBody");
  const detailBtn = document.getElementById("btnHelpDetail");
  const search = document.getElementById("helpSearch") as HTMLInputElement | null;
  const clearBtn = document.getElementById("helpSearchClear");
  const footer = document.getElementById("helpFooter");
  const resizer = document.getElementById("helpResizer");
  const modal = document.getElementById("helpModal");

  detailBtn?.addEventListener("click", toggleHelpDetail);
  clearBtn?.addEventListener("click", () => {
    helpSearchTerm = "";
    if (search) search.value = "";
    renderHelp();
  });
  search?.addEventListener("input", () => {
    helpSearchTerm = (search.value || "").trim();
    renderHelp();
  });
  search?.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (helpSearchTerm) gotoMark(e.shiftKey ? -1 : 1);
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      if (helpSearchTerm) {
        helpSearchTerm = "";
        search.value = "";
        renderHelp();
      } else {
        hideHelp();
      }
    }
  });
  overlay?.addEventListener("mousedown", (e) => {
    if (e.target === overlay) hideHelp();
  });
  // 帮助正文内的链接（如 GitHub 主页）经系统默认浏览器打开
  body?.addEventListener("click", (e) => {
    const target = e.target as HTMLElement | null;
    const link = target ? (target.closest("a.help-link") as HTMLElement | null) : null;
    if (!link) return;
    e.preventDefault();
    openExternal(link.getAttribute("data-href") || "");
  });
  // 底部按钮：GitHub 主页 / 复制到剪贴板 / 关闭
  if (footer && footer.childElementCount === 0) {
    const githubBtn = document.createElement("button");
    githubBtn.type = "button";
    githubBtn.id = "btnHelpGithub";
    githubBtn.className = "help-github-btn";
    githubBtn.textContent = t("help.github") + " ↗";
    githubBtn.title = GITHUB_HOMEPAGE_URL;
    githubBtn.addEventListener("click", () => openExternal(GITHUB_HOMEPAGE_URL));
    const copyBtn = document.createElement("button");
    copyBtn.type = "button";
    copyBtn.id = "btnHelpCopy";
    copyBtn.textContent = t("help.copy");
    copyBtn.addEventListener("click", async () => {
      if (!body) return;
      const ok = await copyText(body.innerText || body.textContent || "");
      if (ok) copyBtn.textContent = t("help.copied");
      setTimeout(() => {
        copyBtn.textContent = t("help.copy");
      }, 1500);
    });
    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.id = "btnHelpClose";
    closeBtn.className = "primary";
    closeBtn.textContent = t("help.close");
    closeBtn.addEventListener("click", hideHelp);
    footer.appendChild(githubBtn);
    footer.appendChild(copyBtn);
    footer.appendChild(closeBtn);
  }
  // 右下角拖拽缩放
  resizer?.addEventListener("mousedown", (e) => {
    if (!modal) return;
    e.preventDefault();
    const startX = e.clientX;
    const startY = e.clientY;
    const startW = modal.offsetWidth;
    const startH = modal.offsetHeight;
    function onMove(ev: MouseEvent) {
      const nw = Math.max(480, startW + (ev.clientX - startX));
      const nh = Math.max(320, startH + (ev.clientY - startY));
      modal!.style.width = nw + "px";
      modal!.style.height = nh + "px";
      modal!.style.maxWidth = "96vw";
      modal!.style.maxHeight = "96vh";
    }
    function onUp() {
      document.removeEventListener("mousemove", onMove);
      document.removeEventListener("mouseup", onUp);
    }
    document.addEventListener("mousemove", onMove);
    document.addEventListener("mouseup", onUp);
  });
}
