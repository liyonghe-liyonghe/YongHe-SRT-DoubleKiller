# 变更日志

[English](CHANGELOG.md) | [中文](CHANGELOG.zh.md) | [README](README.zh.md)

本文件记录泳和字幕内容重复清理（YongHe-SRT-DoubleKiller）的显著变更；版本号与程序版本一致。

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
