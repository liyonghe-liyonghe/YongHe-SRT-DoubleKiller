#!/usr/bin/env node
// 阶段五 README 截图重拍脚本：启动带 CDP 远程调试的 v0.14.0 应用，按中/英界面驱动到
// 主页、批量结果、帮助中心、浅色主题 + ASS 渲染四个状态，并用窗口级截屏输出 8 张 PNG 到 README-resource/。
//
// 前置：
//   1) node scripts/make_demo_fixtures.mjs <演示目录>（脚本也会在每个语种前自动重置演示目录）
//   2) npm run build && node e2e/cdp/build_config.mjs && npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json
// 用法：
//   node scripts/capture_screenshots.mjs [--fixtures D:\YongHe-SRT-Demo] [--app target/debug/yonghe-srt-doublekiller.exe]
//                                        [--out README-resource] [--port 9222] [--http-port 1420]
import fs from "node:fs";
import path from "node:path";
import http from "node:http";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
function argVal(name, def) {
  const i = args.indexOf(`--${name}`);
  return i >= 0 && args[i + 1] ? args[i + 1] : def;
}
const FIXTURES = path.resolve(argVal("fixtures", process.platform === "win32" ? "D:\\YongHe-SRT-Demo" : path.join(ROOT, "YongHe-SRT-Demo")));
const APP_EXE = path.resolve(ROOT, argVal("app", path.join("target", "debug", "yonghe-srt-doublekiller.exe")));
const OUT_DIR = path.resolve(ROOT, argVal("out", "README-resource"));
const CDP_PORT = argVal("port", "9222");
const HTTP_PORT = Number(argVal("http-port", "1420"));
const DIST = path.join(ROOT, "dist");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function log(msg) {
  console.log(`[shots] ${msg}`);
}

// ---------- 静态服务器（dev 构建加载 http://127.0.0.1:1420） ----------
function startStaticServer() {
  const MIME = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".mjs": "text/javascript; charset=utf-8",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json; charset=utf-8",
    ".png": "image/png",
    ".svg": "image/svg+xml",
    ".ico": "image/x-icon",
    ".woff2": "font/woff2",
    ".woff": "font/woff",
    ".ttf": "font/ttf",
  };
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      try {
        let rel = decodeURIComponent((req.url || "/").split("?")[0]);
        if (rel === "/") rel = "/index.html";
        const file = path.normalize(path.join(DIST, rel));
        if (!file.startsWith(DIST + path.sep) && file !== path.join(DIST, "index.html")) {
          res.writeHead(403);
          res.end("forbidden");
          return;
        }
        if (!fs.existsSync(file) || !fs.statSync(file).isFile()) {
          res.writeHead(404);
          res.end("not found");
          return;
        }
        res.writeHead(200, { "Content-Type": MIME[path.extname(file).toLowerCase()] || "application/octet-stream" });
        fs.createReadStream(file).pipe(res);
      } catch (e) {
        res.writeHead(500);
        res.end(String(e));
      }
    });
    server.on("error", reject);
    server.listen(HTTP_PORT, "127.0.0.1", () => resolve(server));
  });
}

// ---------- CDP ----------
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

const keyEvent = (key) => `window.dispatchEvent(new KeyboardEvent('keydown', { key: ${JSON.stringify(key)}, bubbles: true }))`;
const ROW_COUNT = `Array.from(document.querySelectorAll('#fileVList .vlist-item')).filter((e) => e.style.display !== 'none' && e.getAttribute('data-fidx')).length`;
const STAT_NUM = (id) => `(() => { const s = (document.querySelector('${id}')?.textContent || '').replace(/[^0-9]/g, ''); return s ? parseInt(s, 10) : 0; })()`;

// ---------- 截图 / 关闭窗口（PowerShell 窗口级截屏） ----------
function captureWindow(pid, outFile) {
  const r = spawnSync(
    "pwsh",
    ["-NoProfile", "-File", path.join(ROOT, "scripts", "capture_window.ps1"), "-ProcessId", String(pid), "-OutFile", outFile],
    { encoding: "utf8" },
  );
  if (r.status !== 0) {
    throw new Error(`capture_window 失败（${outFile}）：\n${r.stdout}\n${r.stderr}`);
  }
  const line = (r.stdout || "").trim().split(/\r?\n/).pop();
  log(line || `captured ${outFile}`);
}

function removeDirSafe(dir) {
  if (!fs.existsSync(dir)) return;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) removeDirSafe(p);
    else fs.unlinkSync(p);
  }
  fs.rmdirSync(dir);
}

function closeApp(pid) {
  spawnSync(
    "pwsh",
    [
      "-NoProfile",
      "-Command",
      `$p = Get-Process -Id ${Number(pid)} -ErrorAction SilentlyContinue; if ($p) { $null = $p.CloseMainWindow(); if (-not $p.WaitForExit(6000)) { Stop-Process -Id ${Number(pid)} -Force -ErrorAction SilentlyContinue } }`,
    ],
    { encoding: "utf8" },
  );
}

// ---------- 配置与演示素材 ----------
const cfgDir = process.env.APPDATA ? path.join(process.env.APPDATA, "com.srtcleaner.tauri") : "";
const backupDir = cfgDir ? `${cfgDir}.shot_bak_${Date.now()}` : "";
let backedUp = false;

function resetFixtures() {
  const r = spawnSync(process.execPath, [path.join(ROOT, "scripts", "make_demo_fixtures.mjs"), FIXTURES], {
    cwd: ROOT,
    encoding: "utf8",
  });
  if (r.status !== 0) throw new Error(`make_demo_fixtures 失败：${r.stdout}\n${r.stderr}`);
  log((r.stdout || "").trim());
}

function writeConfig(lang) {
  fs.mkdirSync(cfgDir, { recursive: true });
  const cfg = {
    schema_version: "3.0.0",
    dirs: [FIXTURES],
    lang,
    theme: "dark",
    ui_mode: "advanced",
    adv_collapsed: false,
    pv_set_collapsed: false,
    render_ass: true,
    diff_strategy: "char",
    show_diff_only: true,
    sync_scroll: true,
    ui_scale: 1.0,
    group_strategy: "dir",
    // 截图用列宽：单行显示（关闭自动换行），避免文件名/目录折成多行影响 README 观感
    col_widths: { chk: 16, status: 24, name: 138, dir: 80, size: 44, mtime: 74 },
    col_wrap: { status: false, name: false, dir: false, size: false, mtime: false },
  };
  fs.writeFileSync(path.join(cfgDir, "config.json"), JSON.stringify(cfg, null, 2), "utf8");
}

const SHOTS = {
  "zh-CN": {
    main: "程序主页.png",
    batch: "批量处理.png",
    help: "帮助中心.png",
    light: "浅色主题与ASS样式渲染.png",
  },
  "en-US": {
    main: "main-window.png",
    batch: "batch-processing.png",
    help: "help-center.png",
    light: "light-theme-ass-rendering.png",
  },
};

async function clickFile(cdp, namePart) {
  const expr = `(() => { const items = Array.from(document.querySelectorAll('#fileVList .vlist-item')); const el = items.find((e) => ((e.querySelector('.fname')?.textContent) || '').includes(${JSON.stringify(namePart)})); if (!el) return false; el.click(); return true; })()`;
  await cdp.waitFor(expr, `文件行可点击：${namePart}`, 15000);
  await sleep(250);
}

async function runLocale(lang) {
  const shots = SHOTS[lang];
  resetFixtures();
  writeConfig(lang);
  log(`启动应用（${lang}）...`);
  const app = spawn(APP_EXE, [], { cwd: ROOT, stdio: "ignore", windowsHide: false });
  let cdp = null;
  try {
    const target = await fetchTarget();
    cdp = new Cdp(target.webSocketDebuggerUrl);
    await cdp.connect();
    await cdp.waitFor(`!!document.querySelector('#btnScan') && !!document.querySelector('#fileVList')`, "主界面加载", 30000);
    await cdp.waitFor(`!!document.querySelector('#dirTagContainer .dir-tag')`, "目录标签就绪", 20000);
    await sleep(700);

    // 扫描并分析（9 个演示文件）
    await cdp.eval(`document.querySelector('#btnScan').click()`);
    await cdp.waitFor(`${STAT_NUM("#statScanned")} >= 9`, "扫描完成（9 文件）", 60000);
    await cdp.waitFor(`${ROW_COUNT} >= 8`, "文件列表行渲染", 20000);
    await sleep(900);

    // 1) 主界面：选中 第01集-重复片段.srt，等待左右对照预览
    await clickFile(cdp, "重复片段");
    await cdp.waitFor(
      `(() => { const o = document.querySelector('#previewOriginal')?.textContent || ''; const p = document.querySelector('#previewProcessed')?.textContent || ''; const s = (document.querySelector('#previewSummary')?.textContent || '').trim(); return o.includes('他说') && p.length > 0 && s.length > 0; })()`,
      "主界面预览加载（重复片段）",
      20000,
    );
    await sleep(900);
    captureWindow(app.pid, path.join(OUT_DIR, shots.main));

    // 2) 批量处理：全选 → 批量另存副本 → 结果模态框
    await cdp.eval(`document.querySelector('#btnSelectAll').click()`);
    await cdp.waitFor(`${STAT_NUM("#statSelected")} >= 9`, "全选生效（9 文件）", 10000);
    await cdp.eval(`document.querySelector('#btnSaveCopy').click()`);
    await cdp.waitFor(`document.querySelector('#modalOverlay')?.classList.contains('active') === true`, "批量确认模态框", 10000);
    await cdp.eval(`document.querySelector('#modalFooter button.primary').click()`);
    await cdp.waitFor(
      `(() => { const ov = document.querySelector('#modalOverlay'); if (!ov || !ov.classList.contains('active')) return false; const t = document.querySelector('#modalTitle')?.textContent || ''; const b = document.querySelector('#modalBody')?.textContent || ''; const m = /(?:成功|Succeeded)[：:]\\s*(\\d+)/.exec(b); return /结果|Results/.test(t) && m && parseInt(m[1], 10) >= 9; })()`,
      "批量另存结果模态框（成功 9 个）",
      60000,
    );
    await sleep(900);
    captureWindow(app.pid, path.join(OUT_DIR, shots.batch));
    await cdp.eval(`document.querySelector('#modalFooter button').click()`);
    await cdp.waitFor(`document.querySelector('#modalOverlay')?.classList.contains('active') !== true`, "关闭批量结果模态框", 8000);
    await sleep(800);
    await cdp.eval(`document.querySelector('#btnRefreshList')?.click()`);
    try {
      await cdp.waitFor(`${STAT_NUM("#statScanned")} >= 18`, "手动刷新完成（18 文件）", 12000);
    } catch {
      await sleep(1500);
    }
    await sleep(600);

    // 3) 帮助中心（底部含 GitHub 主页按钮）
    await cdp.eval(`document.querySelector('#btnHelp').click()`);
    await cdp.waitFor(
      `(() => { const ov = document.querySelector('#helpOverlay'); const b = document.querySelector('#helpBody')?.textContent || ''; const g = document.querySelector('#btnHelpGithub'); return !!ov && ov.classList.contains('active') && b.length > 200 && !!g; })()`,
      "帮助中心打开（含 GitHub 主页按钮）",
      15000,
    );
    await sleep(700);
    captureWindow(app.pid, path.join(OUT_DIR, shots.help));
    await cdp.eval(keyEvent("Escape"));
    await cdp.waitFor(`document.querySelector('#helpOverlay')?.classList.contains('active') !== true`, "帮助中心关闭", 8000);
    await sleep(500);

    // 4) 浅色主题 + ASS 样式渲染：切换浅色 → 选中 样式渲染.ass
    await cdp.eval(`document.querySelector('#btnTheme').click()`);
    await cdp.waitFor(`document.body.classList.contains('theme-light')`, "切换浅色主题", 8000);
    await sleep(700);
    await clickFile(cdp, "样式渲染");
    await cdp.waitFor(
      `(() => { const p = document.querySelector('#previewProcessed')?.textContent || ''; const o = document.querySelector('#previewOriginal')?.textContent || ''; return o.includes('重复内容测试') && p.includes('重复内容测试') && p.length > 10; })()`,
      "ASS 预览加载（样式渲染）",
      20000,
    );
    await sleep(1000);
    captureWindow(app.pid, path.join(OUT_DIR, shots.light));
    cdp.close();
  } finally {
    if (cdp) {
      try {
        cdp.close();
      } catch {
        /* ignore */
      }
    }
    closeApp(app.pid);
    await sleep(800);
  }
}

async function main() {
  if (!fs.existsSync(APP_EXE)) throw new Error(`找不到应用可执行文件：${APP_EXE}（请先构建 debug 应用）`);
  if (!fs.existsSync(DIST)) throw new Error(`找不到前端构建产物：${DIST}`);
  if (!process.env.APPDATA) throw new Error("缺少 APPDATA 环境变量");
  fs.mkdirSync(OUT_DIR, { recursive: true });

  // 备份现有用户配置目录，结束后原样恢复
  if (fs.existsSync(cfgDir)) {
    fs.renameSync(cfgDir, backupDir);
    backedUp = true;
  }
  let server = null;
  try {
    server = await startStaticServer();
    log(`静态服务器已启动：http://127.0.0.1:${HTTP_PORT} -> ${DIST}`);
    for (const lang of ["zh-CN", "en-US"]) {
      log(`===== ${lang} =====`);
      await runLocale(lang);
    }
  } finally {
    if (server) server.close();
    if (backedUp) {
      try {
        if (fs.existsSync(cfgDir) && path.basename(cfgDir) === "com.srtcleaner.tauri") {
          removeDirSafe(cfgDir);
        }
        fs.renameSync(backupDir, cfgDir);
        log("已恢复原有应用配置目录");
      } catch (e) {
        log(`恢复配置目录失败（备份保留于 ${backupDir}）：${e}`);
      }
    }
  }

  // 结果核对
  const expect = Object.values(SHOTS).flatMap((s) => Object.values(s));
  let ok = true;
  for (const name of expect) {
    const p = path.join(OUT_DIR, name);
    if (!fs.existsSync(p)) {
      console.error(`[shots] MISSING ${name}`);
      ok = false;
      continue;
    }
    const size = fs.statSync(p).size;
    const buf = fs.readFileSync(p);
    const png = buf[0] === 0x89 && buf[1] === 0x50 && buf[2] === 0x4e && buf[3] === 0x47;
    log(`${name}: ${size}B png=${png}`);
    if (!png || size < 30000) ok = false;
  }
  if (!ok) {
    console.error("SCREENSHOTS: FAIL");
    process.exit(1);
  }
  console.log(`SCREENSHOTS: PASS（8 张 -> ${OUT_DIR}）`);
}

main().catch((e) => {
  console.error(`[shots] FAIL ${e.stack || e}`);
  if (backedUp && fs.existsSync(backupDir) && !fs.existsSync(cfgDir)) {
    try {
      fs.renameSync(backupDir, cfgDir);
    } catch {
      /* ignore */
    }
  }
  process.exit(1);
});
