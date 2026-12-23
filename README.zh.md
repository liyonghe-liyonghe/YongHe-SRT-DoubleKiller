# 泳和字幕内容重复清理

[English](README.md) | [中文](README.zh.md)

泳和字幕内容重复清理（YongHe-SRT-DoubleKiller）把 SRT、ASS、SSA、VTT、LRC 五种子幕文件批量扫描、重复检测与清理，原始与处理后左右对照预览，支持另存副本或覆盖原文件；全程本地运行，不上传任何文件。
支持 15 种界面语言：简体中文、繁體中文（香港）、繁體中文（台灣）、English、Français、Español、Português、Русский、Ελληνικά、Deutsch、Italiano、日本語、한국어、العربية、ไทย。
基于 Tauri v2 + Rust 构建，MIT 许可。

![程序主页.png](README-resource/程序主页.png)

*图 1：主界面 —— 左栏为目录列表与特定字符/串管理，中栏为按目录分组的文件列表与扫描状态，右栏为“原始文件 / 处理后预览”对照，差异以色块高亮并可逐条 ✓/✗ 审阅。*

![批量处理.png](README-resource/批量处理.png)

*图 2：批量处理 —— “批量另存副本”完成后的结果汇总（成功 / 失败 / 跳过计数），可一键导出 CSV 报告。*

![浅色主题与ASS样式渲染.png](README-resource/浅色主题与ASS样式渲染.png)

*图 3：浅色主题与 ASS 样式渲染 —— 浅色（奶油暖调）主题下预览 ASS 字幕，粗体、斜体等覆盖标签按样式呈现，重复内容差异同步高亮。*

![帮助中心.png](README-resource/帮助中心.png)

*图 4：内置帮助中心 —— “普通说明 / 详细说明”双视图与全文搜索，逐项说明规则、按钮与选项。*

- 版本：`0.8.0`
- 许可：MIT（见 `LICENSE`）
- 首个公开标签：`v0.8.0`
- 仓库地址：https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller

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
- **并行处理与本地运行**：Rust 后端使用 rayon 按并发数并行分析；全程本地运行，不上传任何文件。
- **便携与可配置**：配置、日志、备份均为本地 JSON / 文本文件；配置支持保存、导出、导入、自动备份恢复（保留最近 5 份）与清理字幕备份。

## 运行

方式一（Windows）：下载 Release 附件中的安装包或可执行文件，按需安装或直接运行（绿色版 exe 无需安装）。

方式二：从源码构建后运行（见下节）。

## 从源码构建

前置工具链：

- Rust（edition 2021；Tauri 2.x）
- Tauri v2 桌面依赖（Windows 需 WebView2、MSVC 构建工具）
- Node.js（用于 Vite 构建与 Tauri CLI；前端为 TypeScript + Vite，无 UI 框架）

步骤：

```powershell
npm install
npm run tauri build
```

开发模式运行：

```powershell
npm run tauri dev
```

## 测试

```powershell
cd src-tauri
cargo test
```

现查 `#[test]` 用例 25 个（分布于 `src-tauri/src/core/` 与 `src-tauri/src/services/`）。前端类型检查与构建：`npm run build`（`tsc --noEmit && vite build`）。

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
scripts/             旧版 HTA 素材机械抽取脚本（开发辅助，非运行时依赖）
```

随库范围见 `.gitignore`（`node_modules/`、`dist/`、`src-tauri/target/`、`src-tauri/gen/` 为本地构建产物，不随库）。

## 许可

本项目 MIT 许可，详见 `LICENSE`。第三方组件共 25 项（Rust 直接依赖 18 项、前端 npm 直接依赖 7 项），清单见 `LICENSE` 的 `Third-party components` 小节，许可全文归档于 `licenses/` 目录。其中 encoding_rs 含 BSD-3-Clause 附加条款（`licenses/encoding_rs-LICENSE.txt`），notify 采用 CC0-1.0（`licenses/notify-LICENSE.txt`），walkdir 为 Unlicense/MIT 双许可（`licenses/walkdir-LICENSE.txt`）；版本号取自 `src-tauri/Cargo.lock` 与 `package-lock.json` 的锁定版本（核对日期 2026-12-23）。

### 维护说明

- 双件同增同改：任一件新增或修改章节，另一件同位同步；二级节结构与顺序保持 6 节镜像（特性 / 运行 / 从源码构建 / 测试 / 目录结构 / 许可）。
- 版本行双件同步：每次抬版，双件版本行与首个公开标签行一起改。
- 图片资源统一：新增配图一律落 `README-resource/`，双件一律相对路径引用，零绝对盘符路径。
- 配图按语种分套：`README.zh.md` 引用中文界面配图，`README.md` 引用英文界面配图；新增语种 README 时同步新拍该语种界面配图，禁止跨语种复用。
- 语种说明：任一处提及界面语种须逐语种全量列举，不得只写数量。
