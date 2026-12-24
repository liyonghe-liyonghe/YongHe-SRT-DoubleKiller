# 变更日志

[English](CHANGELOG.md) | [中文](CHANGELOG.zh.md) | [README](README.zh.md)

本文件记录泳和字幕内容重复清理（YongHe-SRT-DoubleKiller）的显著变更；版本号与程序版本一致。

## v0.14.0 — 2026-12-24

### 相较上一公开版本 v0.9.0 的累计更新（v0.10.0 → v0.14.0 全览）

> v0.14.0 是上一公开版本 v0.9.0 之后的正式发布版本；下面按阶段汇总 v0.10.0～v0.14.0 的全部显著变化（各版本细目见本文件后续对应版本节）。

- **v0.10.0 用证据证明价值**：新增公开基准语料与工具 `bench/`（77 个合成文件 / 3,146 条目，覆盖 8 类场景、5 种格式、6 种编码 × LF/CRLF；另 2 套 CC-BY 3.0 开放电影字幕 Sintel / Tears of Steel 共 4 文件 / 204 条目），一键基准 `bench/run_benchmark.py`、正则脚本与 Subtitle Edit 对照基线、`bench/RESULTS.md`、2 篇真实案例（`docs/cases/`）与无头清理入口 `headless_clean`；合成集条目级 P=1.0000 / R=0.9989 / F1=0.9994、clean-control 误改 0/460。
- **v0.11.0 变成流水线组件**：Cargo workspace 拆分纯逻辑库 `srtkiller-core` 与 CLI `srtkiller`；新增 `scan` / `clean` / `watch` / `presets` 子命令、退出码契约 `0/1/2/3/4`、`--out copy|overwrite|out-dir`、`--dry-run`、`--check`、`--report`（JSON/CSV）、`--encoding`、`--jobs`；watch-folder 守护（防抖、写入稳定判定、忽略规则、输出目录防回环、JSONL 日志、优雅退出）；配置 schema 3.0.0 无损迁移；ASR 后处理与翻译 QA 集成文档；CLI 与 GUI/基准输出逐字节一致（81 文件黄金闸门），Linux CLI 不依赖 Tauri/WebKit/GTK（41 crate 隔离断言）。
- **v0.12.0 独特点产品化**：场景预设 schema v1（`*.srtpreset.json`，严格字段校验与字段级错误）；4 个内置预设 `safe-clean` / `asr-repeat` / `bilingual-merge` / `short-drama`（由基准网格搜索定型并逐预设断言目标 P/R 与 clean-control 零误改）；GUI 顶部预设选择与「规则包」面板（本地导入/导出/校验/恢复默认/差异查看）；CLI `--preset` 与 `srtkiller presets list|show|validate`；社区预设目录/模板/`preset-validate.yml`；15 种语言词条与帮助补齐，新增 `check_locales.mjs` 缺键检查。
- **v0.13.0 补工程化**：GitHub Actions `ci.yml` Windows + Ubuntu-22.04 双平台矩阵与 `e2e-windows` 作业，启用 `main` 分支保护（要求三项检查）；测试由 25 项扩至 95 项 Rust + 20 项前端 vitest；真实 CDP E2E（7 步，入库 `e2e/cdp/`）并修复重做删除/撤销与列表同步缺陷；覆盖率工具链与合并报告：核心模块行覆盖 93.52%（≥85%）、全 Rust 行覆盖 72.71%（≥70%，不排除文件）；`CONTRIBUTING.md` / `docs/ARCHITECTURE.md` / `docs/RELEASING.md` / `SECURITY.md` / 行为准则 / Issue 与 PR 模板；抬版单一入口 `scripts/bump_version.mjs` 与本地等价 CI `scripts/ci_local.py`。
- **v0.14.0 补分发与信任**：标准 MIT `LICENSE` 与 `THIRD_PARTY_NOTICES.md`（25 项第三方组件与 `licenses/` 对齐，GitHub 识别恢复为 MIT）；自动发布流水线 `release.yml`（`v*` 标签一键产出 NSIS 安装包 / 绿色 exe / `.deb` / `.AppImage` / 双平台 CLI 压缩包 / 预设包 / `SHA256SUMS` / `sbom.cdx.json` + GitHub 构建来源证明 + 双语 Release 说明，支持 `workflow_dispatch` 干跑）；Windows 未签名降级路径（SignPath Foundation 申请已于 2026-12-24 提交并等待审核，仓库侧 `CODE_SIGNING_POLICY.md` 已就绪，流水线保留签名接入位）；重拍 8 张 v0.14.0 README 截图（中英各 4）；修复前端任务状态竞态与 Linux 跨平台问题。核心清理语义与本地运行/零联网定位保持不变。

### 新增（分发与信任）

- **标准 MIT 许可证规范化**：`LICENSE` 只保留标准 MIT 正文（版权行不变）；第三方组件清单与说明迁至 `THIRD_PARTY_NOTICES.md`（Rust 直接依赖 18 项 + npm 直接依赖 7 项 = 25 项，与 `licenses/` 25 份许可全文一一对应，含 encoding_rs 的 BSD-3-Clause 附加条款、notify 的 CC0-1.0、walkdir 的 Unlicense/MIT 双许可）；`src-tauri/Cargo.toml`、`crates/srtkiller-core/Cargo.toml`、`crates/srtkiller-cli/Cargo.toml` 与根 `Cargo.toml`（`[workspace.package]`）增加 `license = "MIT"`，`package.json` 增加 `"license": "MIT"`；README 双语、`SECURITY.md`、`CONTRIBUTING.md` 引用改指 `THIRD_PARTY_NOTICES.md`；帮助中心 15 种语言（`normal`/`detail` 共 30 处）版本节同步增加本地化 MIT 许可行并指向 `LICENSE` 与 `THIRD_PARTY_NOTICES.md`。
- **自动发布流水线 `.github/workflows/release.yml`**：`v*` 标签推送自动发布，支持 `workflow_dispatch` 干跑（只产出与上传工作流工件，不创建 Release）。
  - `build-windows`（windows-latest）：构建 NSIS 安装包 + 绿色 exe，构建并打包 Windows CLI（`srtkiller-v<ver>-windows-x64.zip`，含内置预设与许可文件）；在干净 Windows 运行器做绿色 exe 启动冒烟与 NSIS 静默安装后启动冒烟（校验标题含 `v<ver>`）；预留签名接入位并在启用时执行 `signtool verify /pa` 断言安装包/绿色 exe/CLI exe 全通过。
  - `build-linux`（ubuntu-22.04）：构建 `.deb` + `.AppImage`，构建并打包 Linux CLI（`srtkiller-v<ver>-linux-x64.tar.gz`）与内置预设包（`YongHe-SRT-DoubleKiller-presets-v<ver>.tar.gz`），校验 CLI 无 webkit/gtk 依赖；在 22.04 以 `xvfb-run` 对 `.deb` 与 `.AppImage` 做启动冒烟。
  - `verify-linux-24`（ubuntu-24.04）：下载 Linux 产物，在 24.04 再次执行 `.deb` 静默安装与 `.AppImage` 启动冒烟（22.04 / 24.04 双版本兼容验证）。
  - `release`（ubuntu-22.04）：校验标签与版本一致 → 聚合附件 → `scripts/make_sbom.mjs` 生成 CycloneDX 1.5 `sbom.cdx.json` → `scripts/release_notes.mjs` 从双语 CHANGELOG 生成 `release-notes.md` → 生成并自检 `SHA256SUMS` → `actions/attest-build-provenance@v2` 为全部附件登记 GitHub 构建来源证明 → 标签推送时 `gh release create/upload` 发布附件与双语说明；干跑仅上传 `release-bundle` 工作流工件。
- **发布/校验脚本与文档**：新增 `scripts/make_sbom.mjs`（CycloneDX 1.5：Cargo workspace 全部依赖含 Cargo.lock SHA-256 + `package-lock.json` npm 包含 integrity SHA-512）、`scripts/release_notes.mjs`（双语发布说明抽取，`--check` 判据）、`scripts/release_tauri_config.mjs`（Windows 签名接入位：按 Secrets 生成 `WINDOWS_SIGN_COMMAND` 或 `WINDOWS_CERTIFICATE_THUMBPRINT` 的 `--config` 覆盖）、`scripts/check_release_meta.mjs`（许可/声明/README/帮助/截图/发布文档/流水线元数据闸门，`RELEASE-META: PASS/FAIL`）、`scripts/make_demo_fixtures.mjs`（固定 9 个演示字幕文件）与 `scripts/capture_screenshots.mjs` + `scripts/capture_window.ps1`（CDP 驱动 + 窗口级截屏）；新增 `docs/VERIFYING_RELEASES.md`（SHA256、`gh attestation verify`、SBOM、签名验证与当前未签名状态/SmartScreen 指引）；`docs/RELEASING.md` 增补发布流水线、签名路径、截图流程与凭据清单；`ci.yml` 与 `scripts/ci_local.py` 接入 `check_release_meta.mjs` 与 `release_notes.mjs --check`。
- **Windows 代码签名状态（按裁决路径 B 降级）**：SignPath Foundation 开源签名申请已于 2026-12-24 由维护者本人通过 signpath.org/apply 完成 reCAPTCHA、MFA 与条款确认并提交（申请人 Yonghe Li / GitHub 账号邮箱；页面回执 `Form submitted / Thank you, we'll be in touch soon`），目前等待 SignPath Foundation 人工审核（尚未获批）；仓库侧要求的公开代码签名政策 [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md) / [CODE_SIGNING_POLICY.zh.md](CODE_SIGNING_POLICY.zh.md) 已就绪并纳入 `RELEASE-META` 闸门。本版本按裁决走降级不签名路径——发布提供 `SHA256SUMS` + GitHub 构建来源证明 + `sbom.cdx.json`，README 与 `docs/VERIFYING_RELEASES.md` 明示未签名状态与 SmartScreen 提示；`release.yml` 保留签名接入位（在 Secrets 配置 `WINDOWS_SIGN_COMMAND` 或 `WINDOWS_CERTIFICATE_THUMBPRINT` 即自动启用签名与验证，无需改业务代码）。
- **外部渠道（按裁决本阶段不做）**：winget / AUR / Flathub 不注册账号、不提交清单、不指定共同维护人；`docs/RELEASING.md` 仅登记三渠道接入前置条件（账号要求、清单类型、SHA256 引用、静默参数、包名与 AppID `com.srtcleaner.tauri`）。
- **README 截图更新（8 张）**：`README-resource/` 中文 4 张（`程序主页.png`、`批量处理.png`、`浅色主题与ASS样式渲染.png`、`帮助中心.png`）与英文 4 张（`main-window.png`、`batch-processing.png`、`light-theme-ass-rendering.png`、`help-center.png`）全部重拍为当前 v0.14.0 界面：标题栏 `v0.14.0`、中文/英文界面各自对应、帮助中心底部含 GitHub 主页按钮、浅色主题 + ASS 样式渲染，中英不跨语种复用。

### 修复（发布验证发现）

- **前端任务状态竞态**（`src/main.ts`）：扫描/分析/批量任务完成极快时，`task://state` 的 `idle` 事件可能先于启动 IPC 返回，原实现返回后无条件 `taskRunning = true` 会永久禁用「扫描并分析 / 批量另存副本 / 批量覆盖原文件 / 刷新」等按钮（CI E2E 在 1 文件样本上复现）。改为在 `await` 前先置运行态，返回后仅在仍处运行态时回填 `taskId`，失败路径同步复位；`e2e/cdp/run_e2e.mjs` 增加「批量另存按钮就绪」「刷新按钮就绪」显式等待条件。

### 验证

- 零回归：`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace` 95 项、`npm run build`、`npm run test:unit` 20 项、`LOCALE-CHECK`、`BUMP-VERSION-CHECK`、`BENCH-GATE`、`PRESET-TUNING`、`PRESET-ASSERTIONS`、`CLI-GOLDEN`、`LOCAL-CI: PASS`（含新增 `RELEASE-META: PASS` 与 `RELEASE-NOTES: PASS`）。
- 发布链路实测：`node scripts/make_sbom.mjs` 生成 CycloneDX 1.5 SBOM（Cargo 507 组件 + npm 109 组件 = 616 组件）；`node scripts/release_notes.mjs` 生成双语说明；打 `v0.14.0` 标签后 `release.yml` 自动产出全部附件与校验和，来源证明可通过 `gh attestation verify` 校验；GitHub 许可证识别为 MIT（`LICENSE` 仅标准 MIT 正文）。

## v0.13.0 — 2026-12-24

### 新增（工程化）

- 测试扩充：`cargo test --workspace` 由 47 项增至 **95 项**（`srtkiller-core` 66、`srtkiller-cli` 20（14 集成 + 6 单元）、`src-tauri` 9）；新增核心边界（parsers 多格式/时间/坏块、duplicate 预算/保留语义/多活动重叠、process 符号/守卫/行尾/长行/审阅/多格式、encoding UTF-16/GBK/BOM/未知回退、diff 字符/token/行/上限、health 序号/时间轴/空条目、rules 映射与扁平序列化、pipeline 原子写/备份幂等/50MB 上限/并行保序/编码策略/扫描根/错误码）与 CLI 集成（编码策略、`--jobs` 并行等价、`--quiet` 输出、目录递归开关、CSV 逗号路径转义、杂项退出码）。
- CI 流水线 `.github/workflows/ci.yml`：Windows + Ubuntu-22.04 双平台矩阵（Node 22/Rust stable 缓存、WebKitGTK 依赖、`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、CLI 构建、`npm ci && npm run build`、15 语缺键检查、版本一致性自检、benchmark/preset/golden 闸门、`cargo llvm-cov` 覆盖率工件上传）；Windows 追加 `e2e-windows` 作业（带 WebView2 远程调试启动并运行 CDP E2E）。
- 抬版单一入口 `scripts/bump_version.mjs`：`<x.y.z>` 一次更新 16 处版本位置（package/package-lock、三个 Cargo.toml、Cargo.lock 三成员、tauri.conf.json 版本与标题、index.html 标题、前后端 `APP_VERSION`、帮助 15 语 30 处、双语 README）并先内存替换后统一落盘；`--check` 校验全部位置一致（`BUMP-VERSION-CHECK: PASS`）。
- GUI E2E 入库：`e2e/cdp/run_e2e.mjs`（零外部依赖，Node 22 内置 WebSocket）与 `e2e/cdp/README.md`，覆盖启动 → 目录就绪 → 扫描分析 → 全选 → 批量另存副本 → 撤销/重做快捷键健康检查 → 帮助中心（含场景预设）→ 内置自检（Ctrl+Shift+T）。
- 社区与交接文档：`CONTRIBUTING.md`、`docs/ARCHITECTURE.md`（模块图/数据流/扩展指南/不变量）、`docs/RELEASING.md`（抬版清单、发布检查、分支保护、bus factor 与凭据归属/轮换清单，仅列名称不落密钥）、`SECURITY.md`、`CODE_OF_CONDUCT.md`；`.github/ISSUE_TEMPLATE/{bug_report,feature_request,preset_request}.yml` 与 `config.yml`、`.github/PULL_REQUEST_TEMPLATE.md`。
- 本地 CI `scripts/ci_local.py` 增补 `cargo fmt --check`、`cargo clippy -D warnings`、`scripts/bump_version.mjs --check`。

### 质量与闸门

- 格式与静态检查：`cargo fmt --all -- --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 通过（既有风格类 lint 在根 `Cargo.toml` `[workspace.lints.clippy]` 显式放行，真实缺陷类 lint 保持拦截）。
- 测试：`cargo test --workspace` 95 项全绿；`npm run build` 通过；`npm run test:unit`（vitest 20 项）通过；`node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS`。
- 闸门与回归：`BENCH-GATE: PASS`、`PRESET-TUNING: PASS`、`PRESET-ASSERTIONS: PASS`、`CLI-GOLDEN: PASS`（81 文件）、`CLI-INDEP: PASS`（41 crate 无 tauri/webkit/gtk）、`LOCAL-CI: PASS`（Windows）。
- 抬版脚本自检：`node scripts/bump_version.mjs 0.12.0→0.13.0` 成功且 `--check` PASS（16 处一致）。
- 基准闸门退化演练：临时篡改 `bench/corpus/expected/asr-repeat__asr-repeat-01.json` 期望改动集合（保留 5 项）→ `run_benchmark.py --gate` 返回退出码 1 且输出 `BENCH-GATE: FAIL`（P=0.9808 / R=0.9988 / F1=0.9897，asr-repeat 触发 Recall 阈值失败）；恢复原文件后复跑 `BENCH-GATE: PASS`。
- 未完成项：见下方「三轮补强」——覆盖率、GitHub 远端推送/CI/分支保护与 Linux 侧验证已在三轮补齐（或按实跑结果登记）。

### 更新

- 版本号抬升至 `0.13.0`（经 `scripts/bump_version.mjs` 同步全部位置）；目录 `SRT字幕重复清理工具-tauri-V0.13.0`（由 V0.12.0 派生），V0.12.0 及更早目录冻结。
- 双语 README「测试」节更新为 89 项 + vitest 20 项并补充本地 CI / CI 流水线 / E2E / 架构与发布文档入口。

### 重做补强（v0.13.0 二轮：工具补齐与实跑闭环）

- **工具已补齐安装**：`rustup component add llvm-tools-preview`（经 rsproxy 镜像）；`cargo install cargo-llvm-cov --locked`（0.9.4）；`npm install -D vitest`（4.1.12，package.json 增 `test:unit` 脚本，lock 内解析地址统一回 `registry.npmjs.org`）。
- **覆盖率实测**（`cargo llvm-cov --workspace --summary-only`，报告存 `bench/results/coverage-v0.13.0-20261224.txt`）：
  - 核心模块 `srtkiller-core`：行覆盖 **93.28%**（regions 94.70% / functions 93.62%）→ ≥85% 达标；
  - 二轮时全 Rust（含 src-tauri 薄壳与 CLI）行覆盖 44.50%，未达 70%；三轮通过 CLI 进程内单元测试 + 插桩 E2E（coverage-hook）合并后达 **72.71%**，达标（详见下方「三轮补强」）。
- **前端 vitest 单测 20 项**：新增 `src/logic.ts`（审阅切换 `reviewToggleAction` 接入 `preview.ts`、文件筛选 `filterRows`、统计 `summarize`）与 `src/__tests__/logic.test.ts`（12 项）、`src/__tests__/presets.test.ts`（8 项：预设校验/差异/导出往返）；`ci_local.py` 与 `ci.yml` 均已加入 `npm run test:unit`。
- **Windows E2E 实跑并修复真实缺陷**：`E2E-CDP: PASS（7 步）`（启动 → 目录就绪 → 扫描分析 → 批量另存成功=1 失败=0 → 删除/Ctrl+Z/Ctrl+Y/Ctrl+Z → 帮助含场景预设 → 内置自检通过 24 / 失败 0）。
  - 新增 `e2e/cdp/build_config.mjs`：读取 `tauri.conf.json` 生成仅含 `additionalBrowserArgs=--remote-debugging-port=9222` 的临时覆盖配置，经 `npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json` 构建，不污染正式配置；`ci.yml` 的 `e2e-windows` 作业与 `e2e/cdp/README.md` 同步更新。
  - **修复 `redo_last` 缺陷**（`src-tauri/src/services/undo.rs`）：旧逻辑重做删除调用 `trash::delete` 进系统回收站，但重新入栈的撤销项仍指向已不存在的旧 `.fmg_trash_hidden` 路径，导致「删除→撤销→重做→再次撤销」第二次撤销报 `os error 2`；改为重新走 `soft_delete_core` 并重建新的 `trash_path` 入栈，由 E2E 第 5 步覆盖验证。
- **新增模块测试**：`crates/srtkiller-core/src/events.rs`（SilentSink/RecordSink 与事件记录，+1 项）与 `src-tauri/src/error.rs`（错误构造/Display/JSON 往返/From 转换/错误码常量，+1 项）；二轮时 Rust 测试 87 → 89 项。
- **仍需外部条件**：GitHub Actions 远端双平台实跑与分支保护启用（本地已提供等价 `ci_local.py` 与 `ci.yml`）；Linux 本地 CI 与 `ldd` 未在本机执行。

### 覆盖率达标补强（v0.13.0 三轮）

- **CLI 进程内单元测试**：`crates/srtkiller-cli/src/main.rs` 增 6 项单元测试（参数解析全分支、编码/符号/预设加载与退出码映射、输出模式/CSV 报告/汇总、`cmd_scan`/`cmd_clean`/`cmd_presets` 全分支、`watch --once` 与忽略规则、watch 致命路径），CLI 行覆盖由 0% 提升至 main 86.22% / presets 80.00% / watch 47.41%；Rust 测试总数 89 → **95 项**（core 66 / CLI 20 / src-tauri 9）。
- **E2E 插桩覆盖率合并**：`src-tauri` 增可选 feature `coverage-hook`（仅插桩构建启用：`RunEvent::Exit` 调用 `__llvm_profile_write_file()`，正式构建无额外符号）；`lib.rs` 改用 `build().run(callback)`（行为等价）；新增 `scripts/coverage_e2e.ps1`：`cargo llvm-cov --workspace --no-report` + `RUSTFLAGS=-C instrument-coverage --cfg=coverage` + `TAURI_CONFIG` 调试覆盖 + `coverage-hook` 构建 → 本地静态服务器 + 预置配置运行 7 步 CDP E2E → profraw 并入 `target/llvm-cov-target` → `cargo llvm-cov report --object <app.exe>`。
- **覆盖率实测（合并后，未排除任何文件）**：
  - 核心模块 `srtkiller-core`：行覆盖 **93.52%**（2743/2933；regions 94.97% / functions 94.68%）→ ≥85% **达标**；
  - 全 Rust（含 src-tauri 薄壳与 CLI）：行覆盖 **72.71%**（6364/8753；regions 73.85% / functions 75.95%）→ ≥70% **达标**；
  - 报告：`bench/results/coverage-v0.13.0-20261224.txt`；复现：`pwsh -File scripts/coverage_e2e.ps1 -Offline`。
- **CI 同步**：`ci.yml` 的 `e2e-windows` 作业改为安装 `llvm-tools-preview` + `cargo-llvm-cov` 后执行 `scripts/coverage_e2e.ps1`，上传 `coverage-summary.txt` / `coverage-full.lcov` 工件；test 矩阵保持双平台 95 测试 + vitest + 三道闸门。
- **Linux 与远端**：GitHub 仓库（public，token 具 admin 权限）经本地代理完成 `main` 与标签推送；`ci.yml` 由 GitHub Actions 在 Windows + Ubuntu-22.04 实跑（实跑结论与本机 WSL `yonghe-ubuntu` 的 Linux `cargo test --workspace` 结果见进度记录）；`main` 分支保护启用（要求双平台检查通过方可合并）。

### CI 实跑修复（v0.13.0 四轮）

- **Windows clippy 1.100 兼容**：`src-tauri/src/services/scan.rs` 的 `should_exclude_dir` 拆出按平台编译的 `is_hidden_dir`（Windows 恒为 false），消除 `clippy::needless_bool`（`-D warnings` 失败项）。
- **Linux clippy `-D warnings` 兼容**：`batch.rs`/`undo.rs` 的 `std::process::Command`、`undo.rs` 的 `PathBuf`、`scan.rs` 的 `EXCLUDE_DIRS_WIN` 全部加 `#[cfg(windows)]` 门控。
- **Linux watch 行为与测试**：新目录事件补扫其内字幕文件（`enqueue_dir_files`），修复 Linux inotify 下新建目录与其中文件几乎同时出现时可能漏事件的问题；`watch_run_fatal_paths` 与 out-dir 测试改为跨平台构造（缺失目录位于临时目录下、out-dir 以普通文件阻断创建）。
- **重做删除后的列表同步**（`undo.rs::redo_last`）：重做删除成功的文件同步从内存文件列表移除（与 `delete_files` 一致），修复重做后列表残留已删除条目、需手动刷新才消失的缺陷（CI E2E 第 5 步实测暴露）；本机 WSL `yonghe-ubuntu` 全量 `cargo test --workspace --offline` 95 项通过，Linux `ldd target/debug/srtkiller` 仅依赖 libc/libgcc（webkit/gtk 计数 0）。
- **E2E 与覆盖率脚本加固**：`e2e/cdp/run_e2e.mjs`「目录就绪」改为等待真实 `.dir-tag` 渲染（原判断会被空列表占位文字提前满足）；`scripts/coverage_e2e.ps1` 报告前执行 `cargo llvm-cov clean --workspace` 清理旧覆盖率对象（避免旧/新源码映射叠加造成行数虚增与覆盖率稀释）、插桩构建固定 `CARGO_INCREMENTAL=0`、补齐关闭窗口与 app 日志诊断；`ci.yml` 失败日志上传路径修正为 `~/AppData/Local/com.srtcleaner.tauri/logs` 与 `~/AppData/Roaming/com.srtcleaner.tauri/logs`。
- **覆盖率复测（未排除任何文件）**：核心 93.52%（2743/2933）≥85%；全 Rust 72.71%（6364/8753；regions 73.85% / functions 75.95%）≥70%；报告更新为 `bench/results/coverage-v0.13.0-20261224.txt`。

## v0.12.0 — 2026-12-24

### 新增

- 场景预设（规则包）schema v1：`schema/srtpreset.schema.json` + `srtkiller-core::preset`（`Preset` 结构 `deny_unknown_fields`、字段级错误 `{field,message}`、`id` 小写连字符、语义化版本、`minAppVersion` 高于当前版本时拒绝加载、`rules` 仅允许 CleanRules 字段、`keep_repeats 0..=10` / `target_encoding` 边界与 `Config::normalize` 同源），支持 `*.srtpreset.json` 文件合法性校验与 UTF-8 严格编码检查。
- 4 个内置场景预设（`presets/`，附 `presets/index.json` 清单与 sha256）：`safe-clean`（保守基线）、`asr-repeat`（ASR 复读清理，关闭时间重叠）、`bilingual-merge`（双语合并去重，保守）、`short-drama`（短剧字幕，全部检测开启）；参数由 `bench/tune_presets.py` 在阶段一合成语料上网格搜索定型（每场景 16 组合，结果写入 `bench/RESULTS.md` 第 8 节与 `bench/results/preset-tuning-v0.12.0-*.json`）。
- 预设质量断言：`bench/verify_presets.py --gate` 对 4 个内置预设逐一验证目标类别 P≥0.98 / R≥0.95 且 clean-control 零误改，写入 `bench/RESULTS.md` 第 9 节与 `bench/results/preset-assertions-v0.12.0-*.json`。
- CLI 预设支持：`srtkiller presets list|show|validate`、`scan/clean/watch --preset <内置名称|*.srtpreset.json 文件>`（`default` 别名保留）；显式规则参数可覆盖预设字段；内置预设编译期内嵌，外部文件按路径解析并校验。
- GUI 场景预设与规则包管理：顶部工具栏新增「场景预设」下拉（`safe-clean` / `asr-repeat` / `bilingual-merge` / `short-drama` / 自定义）；内联「规则包」面板（三模式均可见、不新增弹窗层级）支持导入本地预设、导出当前规则为预设、校验预设、恢复默认规则、查看与当前差异；手动改动任一清理规则自动回到自定义；新增后端命令 `preset_validate_file`、`preset_save_file`（导出前后端再次校验，保证 CLI 可直接 validate）。
- 配置 schema 3.0.0 新增 `active_preset` 字段（缺失无损迁移为 `""`，非法值自动修复为空）。
- 多语与帮助：15 语界面新增 19 个预设词条；帮助中心 15 语补「场景预设（规则包）」小节；新增 `scripts/check_locales.mjs` 缺键检查并入本地 CI（`LOCALE-CHECK: PASS（15 语缺键 0）`）。
- 轻生态与文档：`docs/presets.md`、`presets/community/`（README + `example.srtpreset.json` 模板）、`.github/PRESET_SUBMISSION_TEMPLATE.md`、`.github/workflows/preset-validate.yml`（社区预设校验 CI 示例）。

### 质量与闸门

- 测试：`cargo test --workspace` 共 47 项全绿（srtkiller-core 31、srtkiller-cli 集成 8、src-tauri 8；含 schema 各类非法用例 ≥2 例、配置 2.0.0→3.0.0 迁移、GUI 导出预设往返校验与等价参数逐字节一致、原 25 项单测保留）。
- 预设定型与断言：`python bench/tune_presets.py --gate` → `PRESET-TUNING: PASS`（4 场景选中参数与内置预设一致）；`python bench/verify_presets.py --gate` → `PRESET-ASSERTIONS: PASS`（4 预设目标 P=1.0000 / R=1.0000，clean-control 误改 0）。
- 回归：`python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`；`python bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS`（81 文件逐字节一致）；`node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS`；`python scripts/ci_local.py --offline` → `LOCAL-CI: PASS`（Windows）。
- 未完成项：GitHub push / Release 打包待凭据与外部条件；Linux 侧本地 CI 与 GUI 运行时目视点验未在本机执行。

### 更新

- 版本号全量抬升至 `0.12.0`（`package.json`、`package-lock.json`、三个 crate 的 `Cargo.toml`、`Cargo.lock`、`tauri.conf.json`、`index.html`、前后端版本常量、帮助中心 15 语、双语 README）；目录为 `SRT字幕重复清理工具-tauri-V0.12.0`（由 V0.11.0 派生），V0.11.0 及更早目录冻结。
- README 双语「特性」新增场景预设与规则包说明；`docs/cli.md` 相关预设用法见 `docs/presets.md`。

## v0.11.0 — 2026-12-24

### 新增

- Cargo workspace 化：根 `Cargo.toml` 统一管理 `crates/srtkiller-core`（纯逻辑核心库，不依赖 Tauri）、`crates/srtkiller-cli`（`srtkiller` 可执行）与 `src-tauri`（Tauri 薄壳）。
- `srtkiller` CLI v1（`crates/srtkiller-cli`）：`scan` / `clean` / `watch` / `presets` 子命令；退出码契约 `0/1/2/3/4`；`--out copy|overwrite|out-dir`、`--dry-run`、`--check`、`--report`（JSON/CSV，CSV 列与 GUI 批量报告同源）、`--symbols`、`--encoding auto|keep|utf-8|utf-8-bom`、`--jobs` 与规则参数；完整说明见 `docs/cli.md`。
- watch-folder 守护：notify 事件 + 500 ms 防抖 + 写入稳定判定（大小/mtime 连续两次轮询不变且可读）+ 忽略规则（隐藏项、`.fmg_bak`、临时后缀、`*_clean.*`、输出目录防回环）+ 单文件失败继续与指数退避重试 + Ctrl-C/SIGTERM 优雅退出 + JSONL 日志（含 FNV-1a 64 文件指纹）。
- 核心库 `srtkiller-core`：迁入 `parsers`/`duplicate`/`process`/`encoding`/`diff`/`health` 全部模块（原 18 个单测随迁全绿）；新增 `CleanRules`（清理规则单源，默认值与 GUI 一致）、`EventSink`/`ProgressSink` 抽象（GUI 侧 `TauriEventSink` 适配，事件名与 JSON 载荷不变）、纯函数管线 `scan_files`/`analyze_file`/`clean_file`/`apply_batch`。
- 配置服务 `schema_version` 2.0.0 → 3.0.0：`Config` 以 `#[serde(flatten)]` 内嵌 `CleanRules`（JSON 字段与前端 API 保持扁平不变），2.0.0 配置无损迁移（字段值全保留，迁移事件记入修复项）。
- 集成文档：`docs/integrations/asr-postprocess.md`（ASR 后处理等价参数与 faster-whisper 串联）、`docs/integrations/translation-qa.md`（`scan --json` 与 `clean --check` 门禁脚本与 CI 示例）。
- 本地 CI 脚本 `scripts/ci_local.py`：npm 构建 + `cargo test --workspace` + CLI/无头构建 + 依赖树独立性检查（`CLI-INDEP`，不含 tauri/webkit/gtk）+ benchmark 闸门 + CLI 黄金等价性闸门。

### 质量与闸门

- 测试：`cargo test --workspace` 共 38 项全绿（srtkiller-core 24、srtkiller-cli 集成 6、src-tauri 8，含原 25 项全部保留）。
- 等价性：`bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS`（81 个 benchmark 语料文件，CLI 输出与阶段一无头入口逐字节一致）；`bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`（语义零回归）。
- 独立性：`cargo tree -p srtkiller-cli` 共 41 个 crate，无 tauri/webkit/gtk 依赖。
- 本地 CI：`python scripts/ci_local.py --offline` → `LOCAL-CI: PASS`（Windows）。
- 未完成项：Linux 侧本地 CI 与 `ldd srtkiller` 未在本机执行；GitHub push / Release 打包（CLI 两平台压缩包）待凭据与外部条件。

### 更新

- 版本号全量抬升至 `0.11.0`（`package.json`、`package-lock.json`、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json`、`index.html`、前后端版本常量、帮助中心 15 语、双语 README）；目录为 `SRT字幕重复清理工具-tauri-V0.11.0`（由 V0.10.0 派生），V0.10.0 及更早目录冻结。
- GUI 默认清理语义不变（`src-tauri` 41 个 Tauri 命令签名与前端 API 未变；`core/` 模块迁至 `srtkiller-core` 后通过同名别名导出）。

## v0.10.0 — 2026-12-24

### 新增

- 阶段一公开语料与基准工具 `bench/`：`bench/generate_corpus.py`（固定种子 20261224）确定性生成 77 个合成文件、3,146 条目（8 类场景、5 种格式、6 种编码 × LF/CRLF）及逐文件期望标注；`bench/run_benchmark.py` 一键复现并产出 `bench/results/v0.10.0-<日期>.json` 与 `bench/RESULTS.md`（`--gate` 按出口阈值返回退出码）。
- 无头清理入口 `src-tauri/examples/headless_clean.rs`：复用 `core::encoding`、`core::process`、`core::duplicate` 与 GUI 默认 `Config`，仅做最小命令行参数解析（`--out-dir` / `--recursive` / `--json` / `--format`），供 benchmark 与阶段二正式 CLI 回归对照。
- 真实素材集：2 套 CC-BY 3.0 开放电影字幕（Sintel、Tears of Steel，共 4 个文件 204 条目），逐文件许可登记见 `bench/corpus/LICENSES.md`，每套附 `source.json`（来源页面、署名、许可链接）。
- 对照基线：`bench/baselines/regex_baseline.py`（常见正则脚本做法：行内重复保留 1 份 + 连续重复行删除 + 整条精确重复删除）与 `bench/baselines/subtitle_edit_baseline.md`（Subtitle Edit 能力核对与标准操作流程；本机下载端点不可达，人工计时待补录）。
- 真实场景案例：`docs/cases/case-bilingual-merge.md`（Sintel 德英合并双语 26 条）与 `docs/cases/case-open-movie-batch.md`（2 套 4 文件批量清理）。
- 双语 README 新增「效果基准（Benchmark）」小节（两件镜像结构更新为 7 节）。

### 质量基准结论（合成标注集）

- 条目级变更检出 Precision 1.0000 / Recall 0.9989 / F1 0.9994（`asr-repeat`、`short-drama` 均 1.0000）；确定性样例期望文本完全一致 76/76 文件（100%）；`clean-control` 误改 0/460；受保护片段被删 0.00%；连续重复与时间重叠 pair 级 P/R/F1 均 1.0000；编码判定 12/12；`python bench/run_benchmark.py --gate` 输出 `BENCH-GATE: PASS`。
- 真实素材暴露行为：204 条中 49 条被改动，主要为英文省略号 `...` → `..`（31 条）、拖音/拟声词压缩（8 条，含 1 条兼含省略号）、行尾空白清理（10 条）；未删除条目、无乱码；记入案例文档与 `bench/RESULTS.md` 局限，供阶段三预设设计处理。
- 已知缺陷单列：`edge-09-known-miss`（前缀含与重复单元同名子串时 `okokok` 漏压）标注 `deterministic=false`，不计入确定性闸门，留待后续先补失败用例再最小修复。

### 更新

- 版本号全量抬升至 `0.10.0`（`package.json`、`package-lock.json`、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json`、`index.html`、前后端版本常量、帮助中心 15 语、双语 README）；目录为 `SRT字幕重复清理工具-tauri-V0.10.0`（由 V0.9.0 目录派生，排除可重建产物），V0.9.0 及更早版本目录冻结。
- 默认清理语义不变（未改动 `core/` 处理逻辑与既有 Tauri 命令）。

### 验证

- Windows：`npm run build`（tsc + vite）通过；`cargo test` 25/25 通过；`python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`。
- 未完成项：GitHub push / 远端标签与 Release 附件打包（本机无仓库写入凭据，且未执行双平台打包）；Subtitle Edit 人工计时待补录。

## v0.9.0 — 2026-12-24

### 新增

- 程序标题同时显示中英文程序名：`泳和字幕内容重复清理（YongHe-SRT-DoubleKiller） v0.9.0`（窗口标题、HTML 标题与 15 种界面语言同步）。
- 内置帮助中心新增 GitHub 主页链接：底部「GitHub 主页 ↗」按钮与 15 种语言帮助正文「版本」节链接，点击后经系统默认浏览器打开；双语 README 同步新增 GitHub 主页链接。
- 新增 Linux 版支持（与 Windows 版同源同版本）：提供 `.deb` 安装包与 `.AppImage` 便携包，新增 `src-tauri/tauri.linux.conf.json` 打包配置（`deb` + `appimage`）。
- 帮助中心（15 种语言普通/详细说明）与双语 README 增加 Windows / Linux 双平台明确支持提示。
- 新增变更日志文档：`CHANGELOG.zh.md`（中文）与 `CHANGELOG.md`（英文）。

### 修复

- 修复文件列表表头「状态」列文字显示不完整、与「文件名」粘连：`status` 默认列宽由 18px 调整为 36px，表头居中并支持省略裁剪，行内状态图标保持居中。
- 修复 Linux（WebKitGTK）下原生下拉框不采用主题配色导致白底浅色字看不清的问题：统一关闭原生外观并用 `currentColor` 绘制下拉箭头。
- 修复 Linux 下补充中文字体与等宽字体回退（Noto Sans CJK、WenQuanYi Micro Hei、DejaVu Sans Mono、Noto Sans Mono 等）。
- 修复 Linux 下 CSV 导出默认保存路径的分隔符、顶层点号目录被扫描逻辑误排除、界面语言环境变量探测（`LANGUAGE` 等）与 `xdg-open` 失败时回退 `gio open` 的问题。

### 更新

- 版本号全量抬升至 `0.9.0`（`package.json`、`package-lock.json`、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json`、`index.html`、前端与后端版本常量、帮助中心、README）；目录升级为 `SRT字幕重复清理工具-tauri-V0.9.0`，V0.8.0 保留为冻结旧版。
- 盘点更新开源组件致谢：按 `Cargo.lock` 与 `package-lock.json` 锁定版本核对全部 25 个第三方组件（Rust 直接依赖 18 项含 `tauri-build`、前端 npm 直接依赖 7 项）；帮助中心 15 种语言致谢表与 `LICENSE` 逐项对齐，补充 `tauri-build`、`rand` 与 `@tauri-apps/*` 包条目，版本号与许可证标注更新至锁定值。
- 仓库整理：`.gitignore` 增加 `release/`（本地打包发布产物不随库，发行包见 GitHub Releases）；移除旧版重复图标 `src-tauri/icons/字幕去重.ico`（与 `icon.ico` 内容相同且未被引用）。

### 验证

- Windows：`npm run build`（tsc + vite）通过；Rust 单元测试 25/25 通过；`npm run tauri build` 生成 NSIS 安装包与绿色版 exe（文件版本 0.9.0）。
- Linux（WSL Ubuntu 24.04）：`cargo test` 25/25 通过（含 doctest）；`npm run build` 与 `npm run tauri build` 通过，生成 `.deb` 与 `.AppImage`；实际启动、目录扫描分析、帮助内 GitHub 链接打开及 `.deb` 安装后启动均验证通过。

## v0.8.0 — 2026-12-23

- 首次公开发布（标签 `v0.8.0`）：Tauri v2 + Rust 桌面版，支持 SRT、ASS、SSA、VTT、LRC 五种子幕格式的批量扫描、重复检测与清理、左右对照预览、ASS 样式渲染、多编码宽容解码、15 种界面语言与内置帮助中心；提供 Windows NSIS 安装包与绿色版 exe。
