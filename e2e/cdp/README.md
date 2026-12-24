# Windows WebView2 CDP 端到端走查（e2e/cdp）

零外部依赖（Node 22 内置 `fetch` 与全局 `WebSocket`），通过 WebView2 远程调试协议（CDP）驱动已构建的 Tauri 应用：
启动确认 → 目录就绪 → 扫描并分析 → 选中全部 → 批量另存副本 → 撤销/重做快捷键健康检查 → 帮助中心（含场景预设）→ 内置自检（Ctrl+Shift+T）。

## 本地运行（Windows 桌面会话）

```powershell
# 1) 准备字幕样本目录（至少一个 .srt）
$subs = Join-Path $env:TEMP "e2e_subs"; New-Item -ItemType Directory -Force $subs | Out-Null
Set-Content -Path (Join-Path $subs "demo.srt") -Encoding UTF8 -Value "1`n00:00:01,000 --> 00:00:02,000`n他说：好的好的好的好的！`n"

# 2) 构建并准备应用配置（dirs 预置；原生目录对话框无法由 CDP 自动操作）
npm ci; npm run build
cargo build -p yonghe-srt-doublekiller --bin yonghe-srt-doublekiller
# 将 $subs 写入 app_config_dir\config.json 的 dirs 数组（Windows 默认 %APPDATA%\<identifier>\config.json，
# identifier=com.srtcleaner.tauri；也可先手动启动一次应用、添加目录并保存配置后再执行 E2E）。

# 3) 以远程调试端口启动应用
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9222"
Start-Process "target\debug\yonghe-srt-doublekiller.exe"

# 4) 执行走查
$env:E2E_EXPECT_DIR = "e2e_subs"
node e2e\cdp\run_e2e.mjs
# 预期输出：E2E-CDP: PASS（7 步）
```

环境变量：`CDP_PORT`（默认 9222）、`E2E_EXPECT_DIR`（目录标签应包含的片段）、`E2E_VERSION`（默认读 `package.json` 版本）。

## CI（`.github/workflows/ci.yml` 的 `e2e-windows` 作业）

- 运行器：`windows-latest`；步骤：Node 22 + Rust stable → `npm ci && npm run build` → `cargo build -p yonghe-srt-doublekiller --bin yonghe-srt-doublekiller` → 生成样本与预置 `config.json` → 带 `--remote-debugging-port=9222` 启动应用 → `node e2e/cdp/run_e2e.mjs` → 失败时上传应用日志目录作为工件。
- Linux 侧以 CLI/核心测试为主（`cargo test --workspace`、`CLI-GOLDEN`）；GUI 可选 `tauri-driver` + `xvfb`（当前未纳入必过作业）。

## 状态说明

- 本目录脚本在阶段四入库；**本机未启动桌面窗口实跑**（开发环境为无桌面交互会话），首次 CI/本机实跑后请把结果与预置 `config.json` 的平台路径差异回填 `docs/RELEASING.md`。
- 若原生对话框步骤需要自动化，请在 Issue 中提议新增无对话框的目录注入测试命令，而不是在 E2E 中硬编码本机路径。
