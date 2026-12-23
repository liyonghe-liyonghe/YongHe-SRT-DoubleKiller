// 通用 UI：Toast / 模态框 / 进度条(ETA) / 批量详情面板 / 右键菜单
import { escapeHtml } from "./ass_render";
import { t } from "./i18n";

let toastTimer: number | null = null;

export function showToast(msg: string): void {
  const el = document.getElementById("toastMsg");
  if (!el) return;
  el.textContent = msg;
  (el as HTMLElement).style.opacity = "1";
  if (toastTimer) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    (el as HTMLElement).style.opacity = "0";
  }, 3000);
}

// ============================== 模态框 ==============================

export interface ModalButton {
  text: string;
  primary?: boolean;
  danger?: boolean;
  id?: string;
  disabled?: boolean;
  callback?: () => void;
}

export function showModal(title: string, bodyHtml: string, buttons: ModalButton[]): void {
  const overlay = document.getElementById("modalOverlay");
  const titleEl = document.getElementById("modalTitle");
  const body = document.getElementById("modalBody");
  const footer = document.getElementById("modalFooter");
  if (!overlay || !titleEl || !body || !footer) return;
  titleEl.textContent = title || t("modal.defaultTitle");
  body.innerHTML = bodyHtml || "";
  footer.innerHTML = "";
  const list = buttons && buttons.length > 0 ? buttons : [{ text: t("common.ok") }];
  for (const btn of list) {
    const b = document.createElement("button");
    b.type = "button";
    b.textContent = btn.text || t("common.ok");
    if (btn.primary) b.className = "primary";
    if (btn.danger) b.className = "danger";
    if (btn.id) b.id = btn.id;
    if (btn.disabled) b.disabled = true;
    b.addEventListener("click", () => {
      if (btn.disabled) return;
      hideModal();
      if (btn.callback) btn.callback();
    });
    footer.appendChild(b);
  }
  (overlay as HTMLElement).style.display = "block";
  overlay.className = "active";
}

export function hideModal(): void {
  const overlay = document.getElementById("modalOverlay");
  if (!overlay) return;
  (overlay as HTMLElement).style.display = "none";
  overlay.className = "";
}

export function isModalOpen(): boolean {
  const overlay = document.getElementById("modalOverlay");
  return !!overlay && overlay.classList.contains("active");
}

/// 输入型模态框（替代 window.prompt，用于重命名）
export function promptModal(title: string, label: string, defaultValue: string, onOk: (val: string) => void): void {
  const body =
    `<div style="margin-bottom:8px;">${escapeHtml(label)}</div>` +
    `<input type="text" id="modalPromptInput" value="${escapeHtml(defaultValue)}" ` +
    `style="width:100%;padding:4px 6px;font-size:12px;" />`;
  showModal(title, body, [
    { text: t("common.cancel") },
    {
      text: t("common.ok"),
      primary: true,
      callback: () => {
        const inp = document.getElementById("modalPromptInput") as HTMLInputElement | null;
        onOk(inp ? inp.value : "");
      },
    },
  ]);
  const inp = document.getElementById("modalPromptInput") as HTMLInputElement | null;
  if (inp) {
    inp.focus();
    const dot = defaultValue.lastIndexOf(".");
    inp.setSelectionRange(0, dot > 0 ? dot : defaultValue.length);
    inp.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        const val = inp.value;
        hideModal();
        onOk(val);
      } else if (e.key === "Escape") {
        e.preventDefault();
        hideModal();
      }
    });
  }
}

// ============================== 进度条 / ETA ==============================

const etaState = { start: 0, active: false };

export function etaStart(): void {
  etaState.start = Date.now();
  etaState.active = true;
}

export function etaStop(): void {
  etaState.active = false;
}

function etaRemainingMs(cur: number, total: number): number {
  if (!etaState.active || cur <= 0 || total <= 0) return -1;
  const elapsed = Math.max(0, Date.now() - etaState.start);
  const avg = elapsed / cur;
  return Math.max(0, avg * (total - cur));
}

export function fmtDuration(ms: number): string {
  if (ms <= 0) return t("unit.sec", { n: 0 });
  const sec = Math.round(ms / 1000);
  if (sec < 60) return t("unit.sec", { n: sec });
  const m = Math.floor(sec / 60);
  const s = sec % 60;
  if (m < 60) return t("unit.minSec", { m, s });
  const h = Math.floor(m / 60);
  return t("unit.hourMin", { h, m: m % 60 });
}

export function showProgress(title: string): void {
  const c = document.getElementById("progressContainer");
  const tEl = document.getElementById("progTitle");
  if (c) (c as HTMLElement).style.display = "block";
  if (tEl) tEl.textContent = title || t("progress.processing");
  updateProgress(0, 0);
}

export function setProgressTitle(title: string): void {
  const tEl = document.getElementById("progTitle");
  if (tEl) tEl.textContent = title;
}

export function updateProgress(cur: number, total: number): void {
  const pct = total > 0 ? Math.round((cur / total) * 100) : 0;
  const fill = document.getElementById("progFill");
  if (fill) fill.style.width = pct + "%";
  const etaEl = document.getElementById("progEta");
  if (etaEl) {
    const rm = etaRemainingMs(cur, total);
    etaEl.textContent = rm >= 0 ? t("progress.eta", { t: fmtDuration(rm) }) : "";
  }
  const info = document.getElementById("progInfo");
  if (info) info.textContent = cur + " / " + total + " (" + pct + "%)";
}

export function hideProgress(): void {
  const c = document.getElementById("progressContainer");
  if (c) (c as HTMLElement).style.display = "none";
}

// ============================== 批量详情面板 ==============================

const batchDetailStats = { ok: 0, fail: 0, skip: 0, total: 0 };

export function showBatchDetailPanel(title: string, total: number): void {
  const panel = document.getElementById("batchDetailPanel");
  if (!panel) return;
  batchDetailStats.ok = 0;
  batchDetailStats.fail = 0;
  batchDetailStats.skip = 0;
  batchDetailStats.total = total;
  const t = document.getElementById("bpTitle");
  const c = document.getElementById("bpCount");
  const files = document.getElementById("batchFiles");
  const ok = document.getElementById("bpOk");
  const fail = document.getElementById("bpFail");
  const skip = document.getElementById("bpSkip");
  if (t) t.textContent = title;
  if (c) c.textContent = "0/" + total;
  if (files) files.innerHTML = "";
  if (ok) ok.textContent = "0";
  if (fail) fail.textContent = "0";
  if (skip) skip.textContent = "0";
  panel.className = "show";
}

export function hideBatchDetailPanel(): void {
  const panel = document.getElementById("batchDetailPanel");
  if (panel) panel.className = "";
}

export function updateBatchFileStatus(fileName: string, status: string, elapsedMs: number | null): void {
  const container = document.getElementById("batchFiles");
  if (!container) return;
  const icons: Record<string, string> = { ok: "✓", fail: "✗", skip: "⏭", proc: "…" };
  const icon = icons[status] || "?";
  const item = document.createElement("div");
  item.className = "batch-item " + status;
  item.innerHTML =
    '<span class="bi-icon ' +
    status +
    '">' +
    icon +
    '</span><span class="bi-name" title="' +
    escapeHtml(fileName) +
    '">' +
    escapeHtml(fileName) +
    '</span><span class="bi-time">' +
    (elapsedMs != null ? elapsedMs + "ms" : "") +
    "</span>";
  container.appendChild(item);
  // 限制 DOM 数（大量文件时只保留最近 1000 行）
  while (container.childElementCount > 1000) container.removeChild(container.firstChild!);
  container.scrollTop = Math.max(0, container.scrollHeight - container.clientHeight);
  if (status === "ok") batchDetailStats.ok++;
  else if (status === "fail") batchDetailStats.fail++;
  else if (status === "skip") batchDetailStats.skip++;
  const ok = document.getElementById("bpOk");
  const fail = document.getElementById("bpFail");
  const skip = document.getElementById("bpSkip");
  if (ok) ok.textContent = String(batchDetailStats.ok);
  if (fail) fail.textContent = String(batchDetailStats.fail);
  if (skip) skip.textContent = String(batchDetailStats.skip);
  const done = batchDetailStats.ok + batchDetailStats.fail + batchDetailStats.skip;
  const cnt = document.getElementById("bpCount");
  if (cnt) cnt.textContent = done + "/" + batchDetailStats.total;
}

// ============================== 右键菜单 ==============================

export interface CtxItem {
  label?: string;
  sep?: boolean;
  disabled?: boolean;
  onClick?: () => void;
}

export function showCtxMenu(x: number, y: number, items: CtxItem[]): void {
  const menu = document.getElementById("ctxmenu");
  if (!menu) return;
  menu.innerHTML = "";
  for (const it of items) {
    if (it.sep) {
      const sep = document.createElement("div");
      sep.className = "ctx-sep";
      menu.appendChild(sep);
      continue;
    }
    const div = document.createElement("div");
    div.className = "ctx-item" + (it.disabled ? " disabled" : "");
    div.textContent = it.label || "";
    div.addEventListener("click", (e) => {
      e.stopPropagation();
      if (it.disabled) return;
      hideCtxMenu();
      it.onClick?.();
    });
    menu.appendChild(div);
  }
  (menu as HTMLElement).style.display = "block";
  (menu as HTMLElement).style.top = "0px";
  (menu as HTMLElement).style.left = "0px";
  const actualH = (menu as HTMLElement).offsetHeight || 200;
  const actualW = (menu as HTMLElement).offsetWidth || 180;
  (menu as HTMLElement).style.left = Math.max(0, Math.min(x, document.body.clientWidth - actualW)) + "px";
  (menu as HTMLElement).style.top = Math.max(0, Math.min(y, document.body.clientHeight - actualH - 10)) + "px";
}

export function hideCtxMenu(): void {
  const menu = document.getElementById("ctxmenu");
  if (menu) (menu as HTMLElement).style.display = "none";
}

export function isCtxMenuOpen(): boolean {
  const menu = document.getElementById("ctxmenu");
  return !!menu && (menu as HTMLElement).style.display === "block";
}
