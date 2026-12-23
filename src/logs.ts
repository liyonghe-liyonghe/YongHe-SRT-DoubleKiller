// 运行日志面板：内存环形 2000 条，勾选复制 / 全复制 / 清空 / 导出
import { api, errMessage, type LogEntry } from "./api";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { localizeBackendText } from "./backend_i18n";
import { copyText } from "./clipboard";
import { t } from "./i18n";
import { showToast } from "./ui";
import { escapeHtml } from "./ass_render";

interface LogItem {
  id: number;
  level: string;
  line: string;
  dom: HTMLDivElement;
}

const MAX_ENTRIES = 2000;
let logEntries: LogItem[] = [];
let logNextId = 0;
const logSelected = new Set<number>();

function levelClass(level: string): string {
  switch (level) {
    case "WARN":
      return "log-warn";
    case "ERROR":
      return "log-error";
    case "SUCCESS":
      return "log-success";
    case "DEBUG":
      return "log-debug";
    default:
      return "log-info";
  }
}

function updateLogSelCount(): void {
  const el = document.getElementById("logSelCount");
  if (el) el.textContent = logSelected.size > 0 ? t("log.selectedCount", { n: logSelected.size }) : "";
}

// 日志折叠区展开/折叠文字随界面语言刷新
export function syncLogToggleIcon(): void {
  const icon = document.getElementById("logToggleIcon");
  const panel = document.getElementById("logpanel");
  if (!icon || !panel) return;
  icon.textContent = panel.classList.contains("collapsed") ? t("log.expand") : t("log.collapse");
}

function toggleLogSelected(item: LogItem): void {
  if (logSelected.has(item.id)) {
    logSelected.delete(item.id);
    item.dom.classList.remove("selected");
    const chk = item.dom.querySelector(".log-chk");
    if (chk) chk.textContent = "☐";
  } else {
    logSelected.add(item.id);
    item.dom.classList.add("selected");
    const chk = item.dom.querySelector(".log-chk");
    if (chk) chk.textContent = "☑";
  }
  updateLogSelCount();
}

export function appendLogEntry(entry: { level?: string; line?: string; ts?: string }): void {
  const body = document.getElementById("logBody");
  if (!body) return;
  const level = (entry.level || "INFO").toUpperCase();
  const line = localizeBackendText(entry.line || `[${entry.ts || ""}] [${level}] `);
  const id = ++logNextId;
  const div = document.createElement("div");
  div.className = "log-entry " + levelClass(level);
  div.setAttribute("data-logid", String(id));
  const chk = document.createElement("span");
  chk.className = "log-chk";
  chk.textContent = "☐";
  const txt = document.createElement("span");
  txt.className = "log-text";
  txt.textContent = line;
  div.appendChild(chk);
  div.appendChild(txt);
  const item: LogItem = { id, level, line, dom: div };
  div.addEventListener("click", () => toggleLogSelected(item));
  logEntries.push(item);
  while (logEntries.length > MAX_ENTRIES) {
    const removed = logEntries.shift()!;
    logSelected.delete(removed.id);
    removed.dom.remove();
  }
  body.appendChild(div);
  body.scrollTop = body.scrollHeight;
}

export async function hydrateLogHistory(): Promise<void> {
  try {
    const entries = await api.logHistory();
    for (const e of entries) appendLogEntry(e);
    updateLogSelCount();
  } catch (e) {
    appendLogEntry({ level: "WARN", line: t("log.historyFail", { msg: errMessage(e) }) });
  }
}

function getSelectedLogText(): string {
  if (logSelected.size === 0) return logEntries.map((e) => e.line).join("\r\n");
  return logEntries.filter((e) => logSelected.has(e.id)).map((e) => e.line).join("\r\n");
}

function clearLog(): void {
  const body = document.getElementById("logBody");
  if (body) body.innerHTML = "";
  logEntries = [];
  logSelected.clear();
  updateLogSelCount();
}

function stampNow(): string {
  const d = new Date();
  const p2 = (n: number) => (n < 10 ? "0" + n : "" + n);
  return (
    d.getFullYear() + p2(d.getMonth() + 1) + p2(d.getDate()) + "_" + p2(d.getHours()) + p2(d.getMinutes()) + p2(d.getSeconds())
  );
}

export function bindLogPanel(): void {
  const toggle = document.getElementById("logToggle");
  const panel = document.getElementById("logpanel");
  const mainbody = document.getElementById("mainbody");
  toggle?.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target && target.tagName === "BUTTON") return;
    if (!panel) return;
    const collapsed = panel.classList.toggle("collapsed");
    mainbody?.classList.toggle("log-open", !collapsed);
    syncLogToggleIcon();
  });
  syncLogToggleIcon();
  document.getElementById("btnCopyLog")?.addEventListener("click", async () => {
    const text = getSelectedLogText();
    if (!text) {
      showToast(t("log.noCopy"));
      return;
    }
    const ok = await copyText(text);
    showToast(ok ? t("log.copiedN", { n: logSelected.size || logEntries.length }) : t("common.copyFailed"));
  });
  document.getElementById("btnCopyLogAll")?.addEventListener("click", async () => {
    const text = logEntries.map((e) => e.line).join("\r\n");
    if (!text) {
      showToast(t("log.noCopy"));
      return;
    }
    const ok = await copyText(text);
    showToast(ok ? t("log.copiedAll", { n: logEntries.length }) : t("common.copyFailed"));
  });
  document.getElementById("btnClearLog")?.addEventListener("click", () => clearLog());
  document.getElementById("btnExportLog")?.addEventListener("click", async () => {
    try {
      const path = await saveDialog({
        defaultPath: `YongHe-SRT-DoubleKiller_log_${stampNow()}.txt`,
        filters: [{ name: t("file.textFilter"), extensions: ["txt"] }],
      });
      if (!path) return;
      await api.logExport(path);
      showToast(t("log.exportDone", { path }));
    } catch (e) {
      showToast(t("toast.exportFail", { msg: errMessage(e) }));
    }
  });
  // 日志文本渲染转义已由 textContent 保证；保留 escapeHtml 引用避免打包告警
  void escapeHtml;
}
