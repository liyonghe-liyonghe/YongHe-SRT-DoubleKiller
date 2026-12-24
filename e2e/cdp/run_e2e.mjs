#!/usr/bin/env node
// Windows WebView2 CDP 端到端走查（阶段四入库；零外部依赖，Node 22 内置 WebSocket）。
//
// 前置（由 CI 或本地脚本完成）：
//   1) 构建并启动应用，且设置环境变量 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
//   2) 通过 app_config_dir/config.json 预置至少一个含字幕样本的目录（dirs 字段），或由人工在界面添加；
//      环境变量 E2E_EXPECT_DIR 可指定应出现的目录名片段；E2E_VERSION 可指定期望版本号（默认读 package.json）。
//   3) 等待 http://127.0.0.1:<CDP_PORT>/json/list 出现页面目标。
//
// 流程：启动确认 → 目录就绪 → 扫描并分析 → 选中全部 → 批量另存副本 → 撤销/重做快捷健健康检查
//       → 帮助中心（含场景预设内容）→ 内置自检（Ctrl+Shift+T）。
// 用法：node e2e/cdp/run_e2e.mjs     （或设 CDP_PORT / E2E_EXPECT_DIR / E2E_VERSION）
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, "..", "..");
const CDP_PORT = process.env.CDP_PORT || "9222";
const EXPECT_DIR = process.env.E2E_EXPECT_DIR || "";
let EXPECT_VERSION = process.env.E2E_VERSION || "";
if (!EXPECT_VERSION) {
  try {
    EXPECT_VERSION = JSON.parse(fs.readFileSync(path.join(REPO, "package.json"), "utf8")).version;
  } catch {
    EXPECT_VERSION = "";
  }
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function fetchTarget(timeoutMs = 45000) {
  const start = Date.now();
  let lastErr = "";
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch(`http://127.0.0.1:${CDP_PORT}/json/list`);
      const list = await res.json();
      const page = list.find((t) => (t.type === "page" || t.type === "webview") && t.webSocketDebuggerUrl);
      if (page) return page;
      lastErr = "no page target yet";
    } catch (e) {
      lastErr = String(e);
    }
    await sleep(500);
  }
  throw new Error(`CDP 目标未出现（端口 ${CDP_PORT}）：${lastErr}`);
}

class Cdp {
  constructor(wsUrl) {
    this.wsUrl = wsUrl;
    this.id = 0;
    this.pending = new Map();
  }
  async connect() {
    this.ws = new WebSocket(this.wsUrl);
    await new Promise((resolve, reject) => {
      this.ws.addEventListener("open", () => resolve(), { once: true });
      this.ws.addEventListener("error", (e) => reject(new Error(`WebSocket 错误: ${e.message || e.type}`)), { once: true });
    });
    this.ws.addEventListener("message", (ev) => {
      try {
        const m = JSON.parse(ev.data);
        if (m.id && this.pending.has(m.id)) {
          const { resolve, reject } = this.pending.get(m.id);
          this.pending.delete(m.id);
          if (m.error) reject(new Error(JSON.stringify(m.error)));
          else resolve(m.result);
        }
      } catch {
        /* ignore */
      }
    });
    await this.send("Runtime.enable");
    await this.send("Page.enable").catch(() => {});
  }
  send(method, params = {}, timeoutMs = 20000) {
    return new Promise((resolve, reject) => {
      const id = ++this.id;
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP 超时: ${method}`));
      }, timeoutMs);
      this.pending.set(id, {
        resolve: (v) => {
          clearTimeout(timer);
          resolve(v);
        },
        reject: (e) => {
          clearTimeout(timer);
          reject(e);
        },
      });
      this.ws.send(JSON.stringify({ id, method, params }));
    });
  }
  async eval(expression) {
    const r = await this.send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
    if (r.exceptionDetails) {
      const desc = r.exceptionDetails.exception?.description || JSON.stringify(r.exceptionDetails);
      throw new Error(`页面脚本异常: ${desc}`);
    }
    return r.result?.value;
  }
  async waitFor(expression, desc, timeoutMs = 20000, intervalMs = 150) {
    const start = Date.now();
    let last;
    while (Date.now() - start < timeoutMs) {
      try {
        last = await this.eval(expression);
        if (last) return last;
      } catch (e) {
        last = String(e);
      }
      await sleep(intervalMs);
    }
    throw new Error(`等待超时（${desc}）：最后值=${JSON.stringify(last)}`);
  }
  close() {
    try {
      this.ws.close();
    } catch {
      /* ignore */
    }
  }
}

async function main() {
  const steps = [];
  const mark = (name, detail = "") => {
    steps.push({ name, ok: true, detail });
    console.log(`[e2e] PASS ${name}${detail ? " — " + detail : ""}`);
  };
  const target = await fetchTarget();
  const cdp = new Cdp(target.webSocketDebuggerUrl);
  await cdp.connect();
  try {
    // 1) 启动确认
    await cdp.waitFor(`!!document.querySelector('#btnScan') && !!document.querySelector('#fileVList')`, "主界面加载", 30000);
    const title = await cdp.eval(`document.title`);
    if (EXPECT_VERSION && !String(title).includes(`v${EXPECT_VERSION}`)) {
      throw new Error(`标题版本不符：期望 v${EXPECT_VERSION}，实际 ${title}`);
    }
    mark("启动", title);

    // 2) 目录就绪（由预置 config.json dirs 或人工添加；原生对话框不可 CDP 自动化）
    const dirText = await cdp.waitFor(
      `(() => { const t = (document.querySelector('#dirTagContainer')?.textContent || '').trim(); return t.length > 0 ? t : false; })()`,
      "目录标签出现（需预置 config.json dirs）",
      15000,
    );
    if (EXPECT_DIR && !dirText.includes(EXPECT_DIR)) {
      throw new Error(`目录标签不含期望目录 ${EXPECT_DIR}：${dirText}`);
    }
    mark("目录就绪", dirText.replace(/\s+/g, " ").slice(0, 80));

    // 3) 扫描并分析
    await cdp.eval(`document.querySelector('#btnScan').click()`);
    await cdp.waitFor(
      `(() => { const s = (document.querySelector('#statScanned')?.textContent || '').replace(/[^0-9]/g, ''); return s && parseInt(s, 10) > 0; })()`,
      "扫描完成（statScanned > 0）",
      60000,
    );
    await sleep(800);
    const stats = await cdp.eval(
      `({scanned: document.querySelector('#statScanned')?.textContent || '', modified: document.querySelector('#statModified')?.textContent || '', error: document.querySelector('#statError')?.textContent || ''})`,
    );
    mark("扫描分析", JSON.stringify(stats));

    // 4) 选中全部并批量另存副本
    await cdp.eval(`document.querySelector('#btnSelectAll').click()`);
    await cdp.waitFor(
      `(() => { const s = (document.querySelector('#statSelected')?.textContent || '').replace(/[^0-9]/g, ''); return s && parseInt(s, 10) > 0; })()`,
      "全选生效（statSelected > 0）",
      10000,
    );
    await cdp.eval(`document.querySelector('#btnSaveCopy').click()`);
    await cdp.waitFor(
      `(() => { const p = document.querySelector('#batchDetailPanel'); const sum = (document.querySelector('#batchSum')?.textContent || '').trim(); return (p && p.offsetParent !== null && sum.length > 0) || (document.querySelector('#toastMsg')?.textContent || '').includes('完成'); })()`,
      "批量另存完成面板",
      60000,
    );
    await sleep(500);
    const batch = await cdp.eval(
      `({sum: document.querySelector('#batchSum')?.textContent || '', ok: document.querySelector('#bpOk')?.textContent || '', fail: document.querySelector('#bpFail')?.textContent || ''})`,
    );
    await cdp.eval(`document.querySelector('#bpClose')?.click()`);
    mark("批量另存", JSON.stringify(batch));

    // 5) 撤销/重做快捷键健康检查（批量另存不产生撤销栈；验证快捷键路径不报错、不崩溃）
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, bubbles: true }));
                    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'y', ctrlKey: true, bubbles: true }));`);
    await sleep(400);
    const alive = await cdp.eval(`!!document.querySelector('#btnScan')`);
    if (!alive) throw new Error("撤销/重做快捷键后界面不可用");
    mark("撤销/重做快捷键", "Ctrl+Z / Ctrl+Y 无异常");

    // 6) 帮助中心（15 语含“场景预设/Scene presets”内容）
    await cdp.eval(`document.querySelector('#btnHelp').click()`);
    await cdp.waitFor(
      `(() => { const ov = document.querySelector('#helpOverlay'); const body = document.querySelector('#helpBody')?.textContent || ''; return ov && ov.offsetParent !== null && body.length > 200; })()`,
      "帮助中心打开",
      10000,
    );
    const helpHasPreset = await cdp.eval(
      `(() => { const b = document.querySelector('#helpBody')?.textContent || ''; return b.includes('场景预设') || b.includes('Scene presets') || b.includes('preset'); })()`,
    );
    if (!helpHasPreset) throw new Error("帮助中心缺少场景预设内容");
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);
    await sleep(300);
    mark("帮助中心", "含场景预设说明");

    // 7) 内置自检（Ctrl+Shift+T）
    await cdp.eval(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'T', ctrlKey: true, shiftKey: true, bubbles: true }))`);
    await cdp.waitFor(
      `(() => { const ov = document.querySelector('#modalOverlay'); return ov && ov.offsetParent !== null; })()`,
      "自检结果弹窗",
      30000,
    );
    const selftestText = await cdp.eval(`(document.querySelector('#modalTitle')?.textContent || '') + ' ' + (document.querySelector('#modalBody')?.textContent || '')`);
    if (/FAIL|失败/.test(selftestText) && !/0\s*失败|通过/.test(selftestText)) {
      throw new Error(`内置自检存在失败项：${String(selftestText).slice(0, 600)}`);
    }
    mark("内置自检", String(selftestText).replace(/\s+/g, " ").slice(0, 120));

    console.log(`E2E-CDP: PASS（${steps.length} 步）`);
    process.exit(0);
  } catch (e) {
    console.error(`[e2e] FAIL ${e.stack || e}`);
    console.error(`E2E-CDP: FAIL（已完成 ${steps.length} 步）`);
    process.exit(1);
  } finally {
    cdp.close();
  }
}

main();
