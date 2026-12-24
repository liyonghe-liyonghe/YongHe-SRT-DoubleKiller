#!/usr/bin/env node
// Windows WebView2 CDP 端到端走查（阶段四实跑版；零外部依赖，Node 22 内置 WebSocket）。
//
// 前置（由 CI 或本地脚本完成）：
//   1) 构建带远程调试参数的 debug 应用：
//        node e2e/cdp/build_config.mjs
//        npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json
//   2) 预置 app_config_dir/config.json 的 dirs（至少一个含字幕样本的目录），或由人工界面添加；
//      环境变量 E2E_EXPECT_DIR 可指定目录标签应包含的片段；E2E_VERSION 默认读 package.json。
//   3) 启动应用并等待 http://127.0.0.1:<CDP_PORT>/json/list 出现页面目标。
//
// 流程：启动确认 → 目录就绪 → 扫描并分析 → 全选 → 批量另存副本（确认模态框 + 详情面板）
//       → 删除并撤销/重做（Ctrl+Z / Ctrl+Y，借助真实文件操作与隐藏回收目录）
//       → 帮助中心（含场景预设内容）→ 内置自检（Ctrl+Shift+T，断言失败数 = 0）。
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

const keyEvent = (key, opts = {}) =>
  `window.dispatchEvent(new KeyboardEvent('keydown', Object.assign({ key: ${JSON.stringify(key)}, bubbles: true }, ${JSON.stringify(opts)})))`;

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

    // 2) 目录就绪（等待真实目录标签 .dir-tag 渲染，不能把空列表占位文字当成已就绪）
    const dirText = await cdp.waitFor(
      `(() => { const tags = Array.from(document.querySelectorAll('#dirTagContainer .dir-tag')); if (tags.length === 0) return false; return tags.map((e) => e.textContent || '').join(' ').trim(); })()`,
      "目录标签出现（需预置 config.json dirs）",
      30000,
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
    await sleep(900);
    const stats = await cdp.eval(
      `({scanned: document.querySelector('#statScanned')?.textContent || '', modified: document.querySelector('#statModified')?.textContent || '', error: document.querySelector('#statError')?.textContent || '', rows: Array.from(document.querySelectorAll('#fileVList .vlist-item')).filter((e) => e.style.display !== 'none' && e.getAttribute('data-fidx')).length})`,
    );
    if (stats.rows < 1) throw new Error(`文件列表无可见行：${JSON.stringify(stats)}`);
    mark("扫描分析", JSON.stringify(stats));

    // 4) 全选 → 批量另存副本（确认模态框 → 详情面板完成）
    await cdp.eval(`document.querySelector('#btnSelectAll').click()`);
    await cdp.waitFor(
      `(() => { const s = (document.querySelector('#statSelected')?.textContent || '').replace(/[^0-9]/g, ''); return s && parseInt(s, 10) > 0; })()`,
      "全选生效（statSelected > 0）",
      10000,
    );
    // 扫描/分析任务刚结束时 taskRunning 可能尚未清空，批量按钮短暂 disabled；必须等按钮可用再点击
    await cdp.waitFor(
      `(() => { const b = document.querySelector('#btnSaveCopy'); return !!b && !b.disabled; })()`,
      "批量另存按钮就绪",
      20000,
    );
    await cdp.eval(`document.querySelector('#btnSaveCopy').click()`);
    await cdp.waitFor(`document.querySelector('#modalOverlay')?.classList.contains('active') === true`, "批量确认模态框", 10000);
    await cdp.eval(`document.querySelector('#modalFooter button.primary').click()`);
    // batch://done 后会先隐藏详情面板，再弹出结果模态框（batch.resultOk/resultFail/resultSkip）
    await cdp.waitFor(
      `(() => {
        const ov = document.querySelector('#modalOverlay');
        if (!ov || !ov.classList.contains('active')) return false;
        const t = document.querySelector('#modalTitle')?.textContent || '';
        const b = document.querySelector('#modalBody')?.textContent || '';
        return /结果|Results/.test(t) && /(成功|Succeeded)/.test(b);
      })()`,
      "批量另存结果模态框",
      60000,
    );
    const batch = await cdp.eval(
      `({title: document.querySelector('#modalTitle')?.textContent || '', body: (document.querySelector('#modalBody')?.textContent || '').replace(/\\s+/g, ' ').trim(), buttons: Array.from(document.querySelectorAll('#modalFooter button')).map((b) => b.textContent)})`,
    );
    await cdp.eval(`document.querySelector('#modalFooter button').click()`);
    await cdp.waitFor(`document.querySelector('#modalOverlay')?.classList.contains('active') !== true`, "关闭批量结果模态框", 8000);
    const okMatch = /成功[：:]\s*(\d+)|Succeeded[：:]\s*(\d+)/.exec(batch.body);
    const failMatch = /失败[：:]\s*(\d+)|Failed[：:]\s*(\d+)/.exec(batch.body);
    const okCount = okMatch ? parseInt(okMatch[1] ?? okMatch[2], 10) : 0;
    const failCount = failMatch ? parseInt(failMatch[1] ?? failMatch[2], 10) : 0;
    if (okCount < 1 || failCount !== 0) throw new Error(`批量另存结果异常：${JSON.stringify(batch)}`);
    mark("批量另存", `成功=${okCount} 失败=${failCount}`);

    // 5) 刷新列表 → 全选 → Delete 删除 → 撤销(Ctrl+Z) → 重做(Ctrl+Y) → 撤销恢复
    await cdp.waitFor(
      `(() => { const b = document.querySelector('#btnRefreshList'); return !!b && !b.disabled; })()`,
      "刷新按钮就绪",
      10000,
    ).catch(() => {});
    await cdp.eval(`document.querySelector('#btnRefreshList')?.click()`);
    await cdp.waitFor(`document.querySelectorAll('#fileVList .vlist-item').length > 0`, "刷新后文件列表非空", 15000);
    await sleep(500);
    await cdp.eval(`document.querySelector('#btnSelectAll').click()`);
    await cdp.waitFor(
      `(() => { const s = (document.querySelector('#statSelected')?.textContent || '').replace(/[^0-9]/g, ''); return s && parseInt(s, 10) > 0; })()`,
      "删除前全选",
      10000,
    );
    const visibleNamesExpr = `Array.from(document.querySelectorAll('#fileVList .vlist-item')).filter((e) => e.style.display !== 'none' && e.getAttribute('data-fidx')).map((e) => e.textContent || '').join('|')`;
    const beforeDelete = await cdp.eval(`${visibleNamesExpr}.includes('demo')`);
    if (!beforeDelete) throw new Error("删除前列表未见样本文件名 demo");
    const visibleCountExpr = `Array.from(document.querySelectorAll('#fileVList .vlist-item')).filter((e) => e.style.display !== 'none' && e.getAttribute('data-fidx')).length`;
    await cdp.eval(
      `(() => { const el = document.querySelector('#fileVList'); el.focus(); el.dispatchEvent(new KeyboardEvent('keydown', { key: 'Delete', bubbles: true })); })()`,
    );
    await cdp.waitFor(`document.querySelector('#modalOverlay')?.classList.contains('active') === true`, "删除确认模态框", 10000);
    await cdp.eval(`document.querySelector('#modalFooter button.danger').click()`);
    await cdp.waitFor(
      `(() => { const ov = document.querySelector('#modalOverlay'); const hidden = !ov || !ov.classList.contains('active'); return hidden && (${visibleCountExpr}) === 0; })()`,
      "删除完成（可见行 0）",
      20000,
    );
    await sleep(700);
    await cdp.eval(keyEvent("z", { ctrlKey: true }));
    await cdp.waitFor(`(${visibleNamesExpr}).includes('demo')`, "撤销后文件恢复", 20000);
    const toastAfterUndo = await cdp.eval(`(document.querySelector('#toastMsg')?.textContent || '').trim()`);
    await sleep(500);
    await cdp.eval(keyEvent("y", { ctrlKey: true }));
    await sleep(600);
    // 文件监听刷新与 doRedo 内部刷新可能竞态，这里显式刷新一次以同步列表状态
    await cdp.eval(`document.querySelector('#btnRefreshList')?.click()`);
    let redoOk = false;
    try {
      await cdp.waitFor(`(() => { const ov = document.querySelector('#modalOverlay'); const hidden = !ov || !ov.classList.contains('active'); return hidden && (${visibleCountExpr}) === 0; })()`, "重做后再次删除生效", 12000);
      redoOk = true;
    } catch {
      redoOk = false;
    }
    const toastAfterRedo = await cdp.eval(`(document.querySelector('#toastMsg')?.textContent || '').trim()`);
    const namesAfterRedo = await cdp.eval(`(${visibleNamesExpr})`);
    if (!redoOk) {
      throw new Error(`重做未生效：toastUndo=${toastAfterUndo} toastRedo=${toastAfterRedo} names=${namesAfterRedo}`);
    }
    await sleep(500);
    await cdp.eval(keyEvent("z", { ctrlKey: true }));
    await sleep(700);
    await cdp.eval(`document.querySelector('#btnRefreshList')?.click()`);
    await cdp.waitFor(`(${visibleNamesExpr}).includes('demo')`, "再次撤销恢复现场", 20000);
    mark("撤销/重做", "删除 → Ctrl+Z 恢复 → Ctrl+Y 重删 → Ctrl+Z 恢复");

    // 6) 帮助中心（15 语含“场景预设/Scene presets”内容）
    await cdp.eval(`document.querySelector('#btnHelp').click()`);
    await cdp.waitFor(
      `(() => { const ov = document.querySelector('#helpOverlay'); const body = document.querySelector('#helpBody')?.textContent || ''; return ov && ov.classList.contains('active') && body.length > 200; })()`,
      "帮助中心打开",
      10000,
    );
    const helpHasPreset = await cdp.eval(
      `(() => { const b = document.querySelector('#helpBody')?.textContent || ''; return b.includes('场景预设') || b.includes('Scene presets'); })()`,
    );
    if (!helpHasPreset) throw new Error("帮助中心缺少场景预设内容");
    await cdp.eval(keyEvent("Escape"));
    await cdp.waitFor(`document.querySelector('#helpOverlay')?.classList.contains('active') !== true`, "帮助中心关闭", 8000);
    mark("帮助中心", "含场景预设说明");

    // 7) 内置自检（Ctrl+Shift+T）：等待 toast 汇总并断言失败数 = 0
    await cdp.eval(keyEvent("T", { ctrlKey: true, shiftKey: true }));
    const summary = await cdp.waitFor(
      `(() => { const t = (document.querySelector('#toastMsg')?.textContent || '').trim(); return /(自检完成|Self-test finished)/.test(t) ? t : false; })()`,
      "内置自检汇总 toast",
      30000,
    );
    const mZh = /失败\s*(\d+)/.exec(summary);
    const mEn = /(\d+)\s*failed/.exec(summary);
    const failed = mZh ? parseInt(mZh[1], 10) : mEn ? parseInt(mEn[1], 10) : -1;
    if (failed !== 0) throw new Error(`内置自检存在失败项或无法解析：${summary}`);
    const logTail = await cdp.eval(`(document.querySelector('#logBody')?.textContent || '').slice(-400)`);
    if (logTail.includes("[FAIL]")) throw new Error(`内置自检日志出现 [FAIL]：${logTail.slice(-200)}`);
    mark("内置自检", summary);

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
