# Windows WebView2 CDP 端到端走查（e2e/cdp）

零外部依赖（Node 22 内置 `fetch` 与全局 `WebSocket`），通过 WebView2 远程调试协议（CDP）驱动真实的 Tauri 应用窗口：
启动确认 → 目录就绪 → 扫描并分析 → 全选 → 批量另存副本（确认模态框 + 结果汇总）
→ 刷新列表 → Delete 删除 → Ctrl+Z 撤销（恢复）→ Ctrl+Y 重做（再次删除）→ Ctrl+Z 再次撤销（恢复现场）
→ 帮助中心（含场景预设说明）→ 内置自检（Ctrl+Shift+T，解析汇总并断言失败数 = 0）。

## 为什么需要 config 覆盖文件

Tauri v2 的 WebView2 远程调试端口不是通过环境变量开启的，而是窗口配置 `additionalBrowserArgs`。
`e2e/cdp/build_config.mjs` 会读取 `src-tauri/tauri.conf.json`，仅给主窗口追加
`--remote-debugging-port=<CDP_PORT> --remote-allow-origins=*` 并输出到 `e2e/cdp/.tauri.e2e.gen.json`（已在 `.gitignore` 忽略），
**不修改正式 `tauri.conf.json`**，避免发布产物带调试端口。

## 本地运行（Windows 桌面会话）

```powershell
# 1) 准备字幕样本目录（至少一个 .srt）
$subs = Join-Path $env:TEMP "e2e_subs"; New-Item -ItemType Directory -Force $subs | Out-Null
Set-Content -Path (Join-Path $subs "demo.srt") -Encoding UTF8 -Value "1`r`n00:00:01,000 --> 00:00:02,000`r`n他说：好的好的好的好的！`r`n`r`n2`r`n00:00:03,000 --> 00:00:05,000`r`n普通字幕。`r`n"

# 2) 预置 app_config_dir/config.json 的 dirs（原生目录对话框无法由 CDP 自动操作）
$cfgDir = Join-Path $env:APPDATA "com.srtcleaner.tauri"
New-Item -ItemType Directory -Force $cfgDir | Out-Null
@{ schema_version = "3.0.0"; dirs = @($subs); lang = "zh-CN" } | ConvertTo-Json | Set-Content "$cfgDir\config.json" -Encoding UTF8

# 3) 构建带远程调试参数的 debug 应用（不污染正式配置）
npm ci
node e2e/cdp/build_config.mjs
npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json

# 4) 启动应用并执行走查（应用进程需与走查并发存在；测试结束后可关闭）
$p = Start-Process "target\debug\yonghe-srt-doublekiller.exe" -PassThru
Start-Sleep -Seconds 6
$env:E2E_EXPECT_DIR = "e2e_subs"     # 可选：断言目录标签包含片段
$env:CDP_PORT = "9222"               # 可选：默认 9222
node e2e/cdp/run_e2e.mjs
Stop-Process -Id $p.Id -Force
```

预期输出（v0.13.0 实测）：

```
[e2e] PASS 启动 — 泳和字幕内容重复清理（YongHe-SRT-DoubleKiller） v0.13.0
[e2e] PASS 目录就绪 — ...\e2e_subs×
[e2e] PASS 扫描分析 — {"scanned":"已扫描: 1","modified":"已修改: 1","error":"异常: 0","rows":1}
[e2e] PASS 批量另存 — 成功=1 失败=0
[e2e] PASS 撤销/重做 — 删除 → Ctrl+Z 恢复 → Ctrl+Y 重删 → Ctrl+Z 恢复
[e2e] PASS 帮助中心 — 含场景预设说明
[e2e] PASS 内置自检 — 自检完成: 通过 24 / 失败 0
E2E-CDP: PASS（7 步）
```

## CI（`.github/workflows/ci.yml` 的 `e2e-windows` 作业）

- 运行器：`windows-latest`；步骤：Node 22 + Rust stable → `npm ci` → `node e2e/cdp/build_config.mjs` →
  `npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json` → 生成样本与预置 `config.json` →
  启动应用（无需环境变量，调试参数已在构建配置内）→ `node e2e/cdp/run_e2e.mjs` → 失败上传日志目录工件。
- Linux 侧以 CLI/核心测试为主；GUI 可选 `tauri-driver` + `xvfb`（未纳入必过作业）。

## 走查发现并已修复的真实缺陷（v0.13.0）

- 旧版 `redo_last`（重做删除）直接调用 `trash::delete` 把撤销恢复的文件丢进系统回收站，但重新入栈的撤销项仍指向已不存在的
  `.fmg_trash_hidden` 旧路径；导致「删除 → 撤销 → 重做 → 再次撤销」第二次撤销报 `os error 2` 失败。
- 修复：`src-tauri/src/services/undo.rs` 的 `redo_last` 改为重新走 `soft_delete_core`（同盘隐藏回收目录）并重建新的 `trash_path` 入栈；
  由本 E2E 第 5 步覆盖验证（删除→撤销→重做→再次撤销全部恢复）。

## 备注

- 已处理 E2E 中观察到的文件监听刷新与 `doRedo` 内部刷新的时序竞争：重做/再次撤销后显式点击 `#btnRefreshList` 同步列表（属测试同步步骤，不改产品行为）。
- 若原生对话框步骤需要自动化，建议新增无对话框的测试目录注入命令，而不是在 E2E 中硬编码本机路径。
