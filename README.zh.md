# 泳和字幕内容重复清理

[English](README.md) | [中文](README.zh.md) | [变更日志](CHANGELOG.zh.md) | [GitHub 主页](https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller)

泳和字幕内容重复清理（YongHe-SRT-DoubleKiller）把 SRT、ASS、SSA、VTT、LRC 五种子幕文件批量扫描、重复检测与清理，原始与处理后左右对照预览，支持另存副本或覆盖原文件；全程本地运行，不上传任何文件。
支持 15 种界面语言：简体中文、繁體中文（香港）、繁體中文（台灣）、English、Français、Español、Português、Русский、Ελληνικά、Deutsch、Italiano、日本語、한국어、العربية、ไทย。
基于 Tauri v2 + Rust 构建，MIT 许可。
支持 Windows 与 Linux 双平台版本，同源同版本（Windows：NSIS 安装包 / 绿色版 exe；Linux：`.deb` / `.AppImage`）。

![程序主页.png](README-resource/程序主页.png)

*图 1：主界面 —— 左栏为目录列表与特定字符/串管理，中栏为按目录分组的文件列表与扫描状态，右栏为“原始文件 / 处理后预览”对照，差异以色块高亮并可逐条 ✓/✗ 审阅。*

![批量处理.png](README-resource/批量处理.png)

*图 2：批量处理 —— “批量另存副本”完成后的结果汇总（成功 / 失败 / 跳过计数），可一键导出 CSV 报告。*

![浅色主题与ASS样式渲染.png](README-resource/浅色主题与ASS样式渲染.png)

*图 3：浅色主题与 ASS 样式渲染 —— 浅色（奶油暖调）主题下预览 ASS 字幕，粗体、斜体等覆盖标签按样式呈现，重复内容差异同步高亮。*

![帮助中心.png](README-resource/帮助中心.png)

*图 4：内置帮助中心 —— “普通说明 / 详细说明”双视图与全文搜索，逐项说明规则、按钮与选项。*

- 版本：`0.14.0`
- 许可：MIT（见 `LICENSE`）
- 本次公开发布标签：`v0.14.0`
- 支持平台：Windows / Linux
- 变更日志：[CHANGELOG.zh.md](CHANGELOG.zh.md)
- GitHub 主页：https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller

## 特性

- **五种子幕格式统一清理**：支持 SRT（`.srt`）、ASS（`.ass`）、SSA（`.ssa`）、VTT（`.vtt`）、LRC（`.lrc`）；目录可通过对话框多选添加或拖拽添加，支持包含多层子目录。
- **重复检测与行内压缩**：精确匹配、时间重叠检测、连续重复三类重复检测，外加行内重复压缩（连续重复片段保留 2 次 / 1 次 / 不压缩）；可在检测前移除特定字符/串（按 Unicode 区块批量添加，支持导入 / 导出）。
- **左右对照预览与逐条审阅**：原始文件与处理后预览同屏对照，字符级 / 词级 / 行级差异高亮，支持仅显示差异、同步滚动、差异导航、预览内搜索，并可对每条差异选择 ✓ 保留或 ✗ 拒绝。
- **ASS / SSA 样式渲染**：预览中渲染粗体、斜体、下划线、颜色、字号等覆盖标签。
- **安全输出与多级撤销**：`批量另存副本` 生成 `原名_clean.后缀` 副本（重名自动追加序号），`批量覆盖原文件` 覆盖前先备份到 `.fmg_bak`；批量任务支持暂停 / 继续 / 停止与断点续传；删除（软删除至同盘隐藏目录 `.fmg_trash_hidden`，失败回退系统回收站）与重命名支持多级撤销（`Ctrl+Z`）和重做（`Ctrl+Y`），并可导出 CSV 报告。
- **多编码宽容解码**：按 BOM → 严格 UTF-8 → 统计嗅探（GB 系）→ ANSI 兜底的顺序识别 UTF-8、UTF-8 BOM、UTF-16LE、UTF-16BE、GB18030/GBK 等编码；输出可选择保持原编码、UTF-8 无 BOM 或 UTF-8 带 BOM，并支持检测时行尾补空格与写入时清理行尾空格。
- **大列表与实时刷新**：文件列表采用虚拟滚动，流畅处理上千文件；目录变更经 500ms 防抖自动刷新（平台不支持时回退低频轮询）。
- **三种模式与双主题**：简单 / 普通 / 高级三模式渐进披露；深色为默认主题，另提供浅色（奶油暖调）护眼主题；界面字体 100%~200% 可调。
- **多语言界面**：提供 15 种界面语言：简体中文、繁體中文（香港）、繁體中文（台灣）、English、Français、Español、Português、Русский、Ελληνικά、Deutsch、Italiano、日本語、한국어、العربية、ไทย；界面与内置帮助均提供这 15 种语言，缺失词条按回退链回退。界面语言可随时切换；字幕正文语种由素材决定，程序不翻译字幕正文。
- **场景预设与规则包**：内置 4 个场景预设（`safe-clean` / `asr-repeat` / `bilingual-merge` / `short-drama`，schema v1 `*.srtpreset.json`），可在顶部工具栏选择套用；「规则包」面板支持导入本地预设、导出当前规则为预设、校验、恢复默认规则与查看差异；CLI 提供 `--preset` 与 `srtkiller presets list|show|validate`；预设只做本地文件导入，不联网下载（详见 `docs/presets.md`）。
- **并行处理与本地运行**：Rust 后端使用 rayon 按并发数并行分析；全程本地运行，不上传任何文件。
- **便携与可配置**：配置、日志、备份均为本地 JSON / 文本文件；配置支持保存、导出、导入、自动备份恢复（保留最近 5 份）与清理字幕备份。

## 运行

方式一（Windows）：下载 Release 附件中的 `YongHe-SRT-DoubleKiller_0.14.0_x64-setup.exe`（安装包）或 `yonghe-srt-doublekiller.exe`（绿色版），按需安装或直接运行（绿色版 exe 无需安装）。

方式二（Linux）：下载 Release 附件中的 `YongHe-SRT-DoubleKiller_0.14.0_amd64.deb` 或 `YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage`；`.deb` 用 `sudo apt install ./YongHe-SRT-DoubleKiller_0.14.0_amd64.deb` 安装，`.AppImage` 赋予可执行权限后直接运行（`chmod +x YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage && ./YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage`）。Linux 版与 Windows 版同源同版本号。

方式三：从源码构建后运行（见下节）。

**关于 Windows 代码签名与校验**：当前发布版本未进行代码签名（SignPath Foundation 开源签名申请尚未获批或审核未完成），Windows 首次运行可能触发 SmartScreen 提示，请核对发布来源后选择“仍要运行”。每次发布的 Release 附件同时提供 `SHA256SUMS`、`sbom.cdx.json`、CLI 压缩包与预设包；下载后请按 `docs/VERIFYING_RELEASES.md` 校验 SHA256 与 GitHub 构建来源证明。

## 从源码构建

前置工具链：

- Rust（edition 2021；Tauri 2.x）
- Tauri v2 桌面依赖（Windows 需 WebView2、MSVC 构建工具）
- Node.js（用于 Vite 构建与 Tauri CLI；前端为 TypeScript + Vite，无 UI 框架）
- 仅 Linux（Ubuntu/Debian）：`sudo apt install build-essential curl wget file libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf`

步骤：

```bash
npm install
npm run tauri build
```

Windows 上生成 NSIS 安装包（`src-tauri/tauri.conf.json`）；Linux 上生成 `.deb` 与 `.AppImage` 包（`src-tauri/tauri.linux.conf.json`）。

开发模式运行：

```bash
npm run tauri dev
```

## 测试

```bash
cd src-tauri
cargo test
```

现查 `#[test]` 用例 95 项（`crates/srtkiller-core` 66、`crates/srtkiller-cli` 20 = 14 集成 + 6 单元、`src-tauri` 9；`cargo test --workspace` 运行）+ 前端 vitest 单测 20 项（`npm run test:unit`）。覆盖率：核心 `srtkiller-core` 行覆盖 93.52%，全 Rust（含 E2E 合并）行覆盖 72.71%（`pwsh -File scripts/coverage_e2e.ps1`，达核心 ≥85% / 全 Rust ≥70% 目标）。前端类型检查与构建：`npm run build`（`tsc --noEmit && vite build`）。本地等价 CI：`python scripts/ci_local.py`（含 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、15 语缺键检查、benchmark/预设/黄金闸门、`scripts/bump_version.mjs --check`）；CI 流水线见 `.github/workflows/ci.yml`，E2E 走查见 `e2e/cdp/`，架构/发布/贡献文档见 `docs/ARCHITECTURE.md`、`docs/RELEASING.md`、`CONTRIBUTING.md`。

## 效果基准（Benchmark）

公开语料与可复现基准位于 `bench/`：`python bench/run_benchmark.py` 一键复现（加 `--gate` 按出口阈值返回退出码）。语料由固定种子脚本 `bench/generate_corpus.py` 确定性产出：合成语料 77 个文件、3,146 条目，覆盖 8 类场景、5 种格式、6 种编码 × LF / CRLF；真实素材为 2 套 CC-BY 3.0 开放电影字幕（Sintel、Tears of Steel，共 4 个文件 204 条目），逐文件许可登记见 `bench/corpus/LICENSES.md`。

在合成标注集（确定性样例）上的实测结论（详见 `bench/RESULTS.md`）：

- 条目级变更检出：Precision 1.0000、Recall 0.9989、F1 0.9994（`asr-repeat`、`short-drama` 均为 1.0000）；
- 确定性样例期望文本完全一致：76/76 文件 = 100%（条目级 3,144/3,144）；
- `clean-control` 误改条目 0/460；受保护片段被删 0.00%；
- 连续重复与时间重叠 pair 级 Precision / Recall / F1 均为 1.0000；编码判定 12/12 命中；
- 对照 `bench/baselines/regex_baseline.py`（常见正则脚本做法）：Precision 0.7296、Recall 1.0000、F1 0.8437、受保护片段被删 32.27%。

真实素材（无人工双复核标注，不计 F1）实测改动 49/204 条，主要为英文省略号 `...` 被行内压缩为 `..`、拖音压缩与行尾空白清理，未删除条目、无乱码；记录与复现见 `docs/cases/case-bilingual-merge.md` 与 `docs/cases/case-open-movie-batch.md`。口径边界：仅考核规则可判定的重复，语义近似重复不纳入；已知漏压样例 `edge-09-known-miss` 单列且不计入闸门。

## 目录结构

```
src/                 前端（TypeScript + Vite，原生 DOM；自研 i18n 与语言包）
  i18n_locales/      13 个独立语言包（简体中文与英文基准包位于 src/i18n.ts）
  generated/         生成物：15 种语言帮助内容、旧版静态样式与主题令牌
  styles/            样式与 CSS 变量主题令牌
src-tauri/           Rust 后端（Tauri v2）
  src/               解析、去重、编码、差异、批量、撤销、配置、监听等 core/services 与命令层
  capabilities/      桌面权限配置
  icons/             应用图标
  tauri.linux.conf.json  Linux 打包目标（.deb / .AppImage），Linux 构建时自动合并
scripts/             旧版 HTA 素材机械抽取脚本（开发辅助，非运行时依赖）
CHANGELOG.md         变更日志（英文）
CHANGELOG.zh.md      变更日志（中文）
```

随库范围见 `.gitignore`（`node_modules/`、`dist/`、`src-tauri/target/`、`src-tauri/gen/` 为本地构建产物，`release/` 为本地打包发布产物，均不随库；发行包见 GitHub Releases）。

## 许可

本项目 MIT 许可，详见 `LICENSE`。第三方组件共 25 项（Rust 直接依赖 18 项、前端 npm 直接依赖 7 项），清单见 `THIRD_PARTY_NOTICES.md`，许可全文归档于 `licenses/` 目录。其中 encoding_rs 含 BSD-3-Clause 附加条款（`licenses/encoding_rs-LICENSE.txt`），notify 采用 CC0-1.0（`licenses/notify-LICENSE.txt`），walkdir 为 Unlicense/MIT 双许可（`licenses/walkdir-LICENSE.txt`）；版本号取自 `src-tauri/Cargo.lock` 与 `package-lock.json` 的锁定版本（核对日期 2026-12-24）；内置帮助中心 15 种语言的「开源组件致谢」表已按同一清单逐项列出全部 25 个组件（含 `tauri-build`、`rand` 与 `@tauri-apps/*` 各包）。

### 代码签名政策（Code signing policy）

本项目的 Windows 发布产物计划通过 SignPath Foundation 提供的免费代码签名（Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)）；申请已于 2026-12-24 提交、正在等待 SignPath Foundation 审核/批准（尚未获批），v0.14.0 当前为未签名发布（校验方式与 SmartScreen 提示见 `docs/VERIFYING_RELEASES.md`）。完整角色职责、安全要求与隐私政策见 [CODE_SIGNING_POLICY.zh.md](CODE_SIGNING_POLICY.zh.md)（English: [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md)）。

### 维护说明

- 双件同增同改：任一件新增或修改章节，另一件同位同步；二级节结构与顺序保持 7 节镜像（特性 / 运行 / 从源码构建 / 测试 / 效果基准（Benchmark） / 目录结构 / 许可）。
- 版本行双件同步：每次抬版，双件版本行与公开发布标签行一起改。
- GitHub 主页链接：双件 README 与内置帮助中心（15 语正文与底部链接按钮）均指向 https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller；Windows 版与 Linux 版同源同版本号。
- 变更日志同步：每次版本变更同步更新 `CHANGELOG.md` 与 `CHANGELOG.zh.md`，版本节保持一致。
- 开源组件致谢同步：`THIRD_PARTY_NOTICES.md`、`licenses/` 目录与帮助中心 15 语致谢表须在组件清单、版本与许可证口径上保持一致（`node scripts/check_release_meta.mjs` 校验）。
- 发布校验同步：每次发布须同时提供 `SHA256SUMS`、SBOM 与 GitHub 构建来源证明，并保持 `docs/VERIFYING_RELEASES.md` 的校验步骤与当前签名状态一致。
- 图片资源统一：新增配图一律落 `README-resource/`，双件一律相对路径引用，零绝对盘符路径。
- 配图按语种分套：`README.zh.md` 引用中文界面配图，`README.md` 引用英文界面配图；新增语种 README 时同步新拍该语种界面配图，禁止跨语种复用。
- 语种说明：任一处提及界面语种须逐语种全量列举，不得只写数量。
