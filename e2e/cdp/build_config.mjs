#!/usr/bin/env node
// 生成 E2E 专用 Tauri 配置覆盖文件：在 src-tauri/tauri.conf.json 基础上仅给主窗口追加
// additionalBrowserArgs（--remote-debugging-port），不污染正式 tauri.conf.json。
// 用法：node e2e/cdp/build_config.mjs [outFile]
// 默认输出到 e2e/cdp/.tauri.e2e.gen.json（已在 .gitignore 忽略）。
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const REPO = path.resolve(HERE, "..", "..");
const PORT = process.env.CDP_PORT || "9222";
const outFile = process.argv[2] || path.join(HERE, ".tauri.e2e.gen.json");
const base = JSON.parse(fs.readFileSync(path.join(REPO, "src-tauri", "tauri.conf.json"), "utf8"));
const win = base.app?.windows?.[0];
if (!win) {
  console.error("tauri.conf.json 中缺少 app.windows[0]");
  process.exit(1);
}
const override = {
  app: {
    windows: [
      {
        ...win,
        additionalBrowserArgs: `--remote-debugging-port=${PORT} --remote-allow-origins=*`,
      },
    ],
  },
};
fs.writeFileSync(outFile, JSON.stringify(override, null, 2) + "\n", "utf8");
console.log(`E2E tauri config override -> ${outFile} (port ${PORT})`);
