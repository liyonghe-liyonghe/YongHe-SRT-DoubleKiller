# 发布与交接手册（RELEASING）

## 1. 版本抬升（单一入口）

```bash
node scripts/bump_version.mjs --check      # 自检：全部版本位置一致（预期 BUMP-VERSION-CHECK: PASS）
node scripts/bump_version.mjs 0.14.0       # 抬版：一次更新全部位置并自检
node scripts/bump_version.mjs --check      # 再次确认
```

`bump_version.mjs` 覆盖的 16 处版本位置（以 `package.json` 为当前版本源）：

1. `package.json` `version`
2. `package-lock.json` 顶层 `version` 与 `packages[""].version`
3. `crates/srtkiller-core/Cargo.toml` `version`
4. `crates/srtkiller-cli/Cargo.toml` `version`
5. `src-tauri/Cargo.toml` `version`
6. `Cargo.lock` 三个 workspace 成员（`yonghe-srt-doublekiller` / `srtkiller-core` / `srtkiller-cli`，兼容 LF/CRLF）
7. `src-tauri/tauri.conf.json` `version`
8. `src-tauri/tauri.conf.json` 窗口标题 `vX.Y.Z`
9. `index.html` 标题 `vX.Y.Z`
10. `src/i18n.ts` `APP_VERSION`
11. `src-tauri/src/state.rs` `APP_VERSION`
12. `src/generated/help_i18n.ts` 15 语帮助正文版本串（30 处）
13. `README.md` 版本/发布标签/发行包名（8 处）
14. `README.zh.md` 同（8 处）

脚本**不修改**：`CHANGELOG*.md`（需人工写新版本节）、`presets/*.srtpreset.json` 的 `minAppVersion`（最低兼容版本，不随抬版变化）、历史文档与语料。脚本先全部在内存替换成功再统一落盘，失败不会留下半抬版状态。

## 2. 发布前检查清单

- [ ] 新版本使用独立版本文件夹（`SRT字幕重复清理工具-tauri-VX.Y.Z`，由上一版本复制派生、排除可重建产物），上一版本目录冻结不改
- [ ] `node scripts/bump_version.mjs <x.y.z>` 成功且 `--check` PASS
- [ ] `CHANGELOG.md` 与 `CHANGELOG.zh.md` 同步新增 `<x.y.z>` 版本节（新增/修复/更新/验证）且 `node scripts/release_notes.mjs --check` 通过
- [ ] 许可证与发布元数据：`node scripts/check_release_meta.mjs` → `RELEASE-META: PASS`（标准 MIT LICENSE、`THIRD_PARTY_NOTICES.md` 与 `licenses/` 25 项对齐、`Cargo.toml`/`package.json` 许可字段、README/帮助 15 语许可表述、截图与校验文档）
- [ ] `cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` 通过
- [ ] `cargo test --workspace` 全绿（当前 95 项：core 66 / CLI 20（14 集成 + 6 单元）/ src-tauri 9）
- [ ] `npm ci && npm run build` 通过；`npm run test:unit`（vitest 20 项）通过
- [ ] Windows E2E：`node e2e/cdp/build_config.mjs` → `npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json` → 启动应用 → `node e2e/cdp/run_e2e.mjs` → `E2E-CDP: PASS（7 步）`
- [ ] 覆盖率：运行 `pwsh -File scripts/coverage_e2e.ps1`（Rust 单测/集成测试 + coverage-hook 插桩应用跑 CDP E2E，profraw 合并报告）；v0.13.0 基线为核心模块 `srtkiller-core` 行覆盖 **93.52%**（≥85% 达标）、全 Rust 行覆盖 **72.71%**（≥70% 达标），报告见 `bench/results/coverage-v0.13.0-20261224.txt`
- [ ] `node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS（15 语缺键 0）`
- [ ] `python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`
- [ ] `python bench/tune_presets.py --gate` → `PRESET-TUNING: PASS`（内置预设与网格搜索一致）
- [ ] `python bench/verify_presets.py --gate` → `PRESET-ASSERTIONS: PASS`
- [ ] `python bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS`
- [ ] `python scripts/ci_local.py` → `LOCAL-CI: PASS`（已含 release meta 与 release notes 检查）
- [ ] 截图/帮助/标题栏与当前版本一致：按 §6 重拍 `README-resource/` 8 张配图（当前版本标题栏、帮助含 GitHub 主页按钮、中文 4 张 + 英文 4 张不跨语种复用）
- [ ] Windows 构建：`npm run tauri build` → NSIS 安装包 + 绿色 exe；Linux 构建：`.deb` + `.AppImage`（ubuntu-22.04 构建，在 22.04 与 24.04 做启动验证）
- [ ] CLI 两平台压缩包与预设包：随 Release 附件分发（`srtkiller-v<ver>-windows-x64.zip`、`srtkiller-v<ver>-linux-x64.tar.gz`、`YongHe-SRT-DoubleKiller-presets-v<ver>.tar.gz`）
- [ ] 发布产物：`SHA256SUMS`、`sbom.cdx.json`（`node scripts/make_sbom.mjs`）、GitHub 构建来源证明（`attest-build-provenance`）、签名路径按 `docs/VERIFYING_RELEASES.md` 处理
- [ ] Release 说明取 `CHANGELOG.md` / `CHANGELOG.zh.md` 当前版本节（`node scripts/release_notes.mjs release-notes.md` 生成双语正文）
- [ ] 回写方案/进度记录

## 3. 标签、分支与发布流水线（`.github/workflows/release.yml`）

- 版本标签：`git tag -a v<x.y.z> -m "v<x.y.z>: ..."`，与版本文件夹内提交一致；推送 `main` 与标签后触发 `release.yml`。
- 触发：`push.tags: ["v*"]` 自动发布；`workflow_dispatch` 干跑（只构建、生成全部附件与校验和并上传工作流工件，不创建 GitHub Release）。
- 作业结构：
  1. `build-windows`（windows-latest）：`npm ci` → 可选签名配置（`scripts/release_tauri_config.mjs` 读 Secrets `WINDOWS_SIGN_COMMAND` 或 `WINDOWS_CERTIFICATE_THUMBPRINT` 写入临时 `--config`，未配置则走降级不签名路径）→ `npm run tauri build` 产出 NSIS 安装包 + 绿色 exe → `cargo build -p srtkiller-cli --release` 并打包 CLI zip → 在干净 Windows 运行器启动验证绿色 exe（及 NSIS 静默安装后启动验证）→ 若启用签名则 `signtool verify /pa` 断言安装包/绿色 exe/CLI exe 全通过 → 上传工件。
  2. `build-linux`（ubuntu-22.04）：安装 WebKitGTK 依赖 → `npm ci` → `npm run tauri build` 产出 `.deb` + `.AppImage`（`APPIMAGE_EXTRACT_AND_RUN=1`）→ `cargo build -p srtkiller-cli --release` 打包 Linux CLI tar.gz 与预设包 → 在 22.04 上 `xvfb-run` 启动验证 `.deb` 与 `.AppImage` → 上传工件。
  3. `verify-linux-24`（ubuntu-24.04，依赖 `build-linux`）：下载 Linux 工件并在 24.04 上再次做 `.deb` 静默安装与 `.AppImage` 启动验证（兼容性矩阵）。
  4. `release`（ubuntu-22.04，依赖全部构建与验证作业）：下载全部工件 → 规范附件命名 → `node scripts/make_sbom.mjs sbom.cdx.json` 生成 SBOM → `node scripts/release_notes.mjs release-notes.md` 生成双语说明 → 生成 `SHA256SUMS` → `actions/attest-build-provenance@v2` 为全部附件登记 GitHub 构建来源证明 → 标签推送时用 `gh release create/upload` 创建 Release 并上传全部附件与说明；干跑时仅上传工作流工件 → 最后逐文件校验 `SHA256SUMS` 自洽。
- 失败时日志与中间产物通过 Actions 工件保留；任何附件校验不一致不得发布。
- `main` 分支保护：`ci.yml` 的 Windows + Ubuntu-22.04 测试矩阵与 `e2e-windows` 作业为必需状态检查（`strict`，禁止强推/删除分支）。
- 单一事实源：版本号以 `package.json` 为准，其余位置由 `bump_version.mjs` 同步与校验。

## 4. 代码签名与降级路径（阶段五裁决）

- **首选（路径 A）**：SignPath Foundation 开源项目免费签名申请（人工审核）。仓库侧前置件已就绪：[CODE_SIGNING_POLICY.md](../CODE_SIGNING_POLICY.md) / [CODE_SIGNING_POLICY.zh.md](../CODE_SIGNING_POLICY.zh.md)（含 SignPath 规定的 `Free code signing provided by SignPath.io, certificate by SignPath Foundation` 声明、Authors/Reviewers/Approvers 角色、MFA 要求与隐私政策），README 首页与 Release 说明均已链接；申请表已于 2026-12-24 通过 <https://signpath.org/apply> 由维护者本人提交（完成 reCAPTCHA、MFA 与条款确认，申请人为 Yonghe Li / 1042398123@qq.com，页面回执 Form submitted / Thank you, we'll be in touch soon），目前处于 SignPath Foundation 人工审核阶段（尚未获批）。获批后在仓库 Secrets 配置 `WINDOWS_SIGN_COMMAND`（外部签名命令/服务）或 `WINDOWS_CERTIFICATE_THUMBPRINT`（证书指纹）并启用 `release.yml` 的签名验证步骤（`signtool verify /pa`）。
- **当前状态（路径 B 降级，v0.14.0）**：SignPath Foundation 申请已于 2026-12-24 提交并等待人工审核（尚未获批），发布走**未签名降级路径**：`SHA256SUMS` + GitHub 构建来源证明 + `sbom.cdx.json`；README 与 `docs/VERIFYING_RELEASES.md` 已明示未签名与 SmartScreen 提示；`release.yml` 保留签名接入位（配置 Secrets 即可切换，不改业务代码）。
- 证书、令牌、密钥只存 GitHub Secrets 与保管人处，不入库、不写文档正文。

## 5. 包管理器与商店渠道（本阶段不执行）

按用户裁决（2026-12-24），阶段五**不注册 winget / AUR / Flathub 账号、不提交清单、不指定共同维护人**；三渠道本阶段不做，后续如需重启另行立项。本手册仅固化接入前置条件，Release 附件命名与 `SHA256SUMS` 保持稳定以供未来清单引用：

| 渠道 | 账号/前置 | 清单类型 | SHA256 引用 | 静默参数（供参考） | 包名与 AppID |
|---|---|---|---|---|---|
| winget（microsoft/winget-pkgs） | GitHub 账号需签署 CLA/DCO；提交 PR | Windows Package Manager manifest（Installer：`YongHe-SRT-DoubleKiller.YongHe-SRT-DoubleKiller`，`InstallerType: nsis`） | `InstallerSha256` 取 `SHA256SUMS` 的 `YongHe-SRT-DoubleKiller_<ver>_x64-setup.exe` 行 | NSIS `/S`；当前用户安装 | `YongHe-SRT-DoubleKiller`；AppID `com.srtcleaner.tauri` |
| AUR | AUR 账号与包名所有权、共同维护人指定 | `PKGBUILD`（`yonghe-srt-doublekiller-bin` 等 `-bin` 包，`source_*` 指向 `.deb` 或 `.AppImage` + `sha256sums`） | `sha256sums` 取 `SHA256SUMS` 的 `.deb` / `.AppImage` 行 | 不适用（解包安装） | 包名 `yonghe-srt-doublekiller-bin`；AppID `com.srtcleaner.tauri` |
| Flathub | Flathub 账号与 AppID `com.srtcleaner.tauri` 所有权 | Flatpak manifest（构建/引用 `.deb` 或 AppImage，`finish-args` 需桌面与文件访问权限） | 内联或 external data 引用 `SHA256SUMS` 中 `.deb` / `.AppImage` 行 | 不适用 | `com.srtcleaner.tauri` |

> 以上仅为前置条件登记，**本阶段未执行任何账号注册或清单提交**。

## 6. README 截图重拍流程（8 张：中文 4 + 英文 4）

1. 生成演示素材目录（固定 9 个字幕文件：SRT/ASS/VTT/LRC + GBK 样例）：

   ```powershell
   node scripts/make_demo_fixtures.mjs D:\YongHe-SRT-Demo
   ```

2. 构建带 WebView2 远程调试（CDP 9222）的 debug 应用，并启动本地静态服务（`dist/` → `http://127.0.0.1:1420`）：

   ```powershell
   npm run build
   node e2e/cdp/build_config.mjs
   npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json
   python -m http.server 1420 --bind 127.0.0.1 --directory dist
   ```

3. 运行截图脚本（依次以 zh-CN / en-US 启动应用，自动完成扫描、批量另存、切换浅色主题、打开帮助中心，并用窗口级截屏写入 `README-resource/`）：

   ```powershell
   node scripts/capture_screenshots.mjs --fixtures D:\YongHe-SRT-Demo
   ```

   产出 8 张：`README-resource/程序主页.png`、`批量处理.png`、`浅色主题与ASS样式渲染.png`、`帮助中心.png`（中文）与 `main-window.png`、`batch-processing.png`、`light-theme-ass-rendering.png`、`help-center.png`（英文）。

4. 校验：`node scripts/check_release_meta.mjs` 检查 README 相对路径引用一致、零绝对盘符路径、8 张 PNG 有效且中英不复用；人工复核标题栏版本号为当前版本、帮助中心底部含 GitHub 主页按钮、界面语种与 README 对应。

5. 触发条件：每次修改窗口标题版本号、帮助中心内容/布局或主界面布局后必须重拍；截图脚本与演示素材脚本随库维护。

## 7. 交接与 bus factor 措施

- **交接文档**：`README.zh.md`/`README.md`（构建/运行/测试）、`CONTRIBUTING.md`（参与路径）、`docs/ARCHITECTURE.md`（模块边界/数据流/扩展指南）、`docs/cli.md`、`docs/presets.md`、`docs/integrations/*`、`docs/VERIFYING_RELEASES.md`（发布产物校验与签名状态）、本手册。
- **发布脚本化**：`bump_version.mjs`（版本）、`check_locales.mjs`（15 语）、`check_release_meta.mjs`（许可/声明/文档/流水线元数据闸门）、`make_sbom.mjs`（SBOM）、`release_notes.mjs`（双语发布说明）、`release_tauri_config.mjs`（签名接入位）、`make_demo_fixtures.mjs` + `capture_screenshots.mjs`（截图）、`ci_local.py`（本地等价 CI）、`coverage_e2e.ps1`（覆盖率+E2E）、`bench/*`（基准与断言闸门）。
- **共同维护人邀请说明**：欢迎在 Issue/讨论中自荐或邀请长期贡献者成为共同维护人；合并权限按需授予，范围限于对应目录（如 `presets/community/` 审核、文档/测试维护）；具体人选由现任维护者与候选人协商后登记于本文件附录（当前仅维护者 YongHe，待邀请）。
- **凭据归属与轮换清单**（只列名称与保管人，**不落任何密钥/令牌/证书正文**）：

| 凭据/账号 | 用途 | 当前保管人 | 轮换周期/备注 |
|---|---|---|---|
| GitHub 仓库写权限（`liyonghe-liyonghe/YongHe-SRT-DoubleKiller`） | 推送、标签、Release、分支保护设置 | 维护者 YongHe | 人员变动时立即轮换/摘除 |
| GitHub Actions Secrets（`WINDOWS_SIGN_COMMAND`、`WINDOWS_CERTIFICATE_THUMBPRINT`，可选 `WINDOWS_CERT_DIGEST` / `WINDOWS_TIMESTAMP_URL`） | Windows 代码签名接入位（当前未配置，走降级路径） | 维护者 YongHe | 不落库、不写文档正文；泄露即吊销重签 |
| SignPath Foundation 账号/令牌（获批后启用） | 开源代码签名服务接入 | 申请已于 2026-12-24 提交，审核中；账号/令牌未配置 | 获批后按 SignPath 流程接入并登记 |
| 商业代码签名证书/私钥（如改用路径 B 商业证书） | Windows 安装包/可执行签名 | 未购置 | 硬件/托管存储；到期前续签 |
| 社区分发账号（winget/AUR/Flathub） | 阶段五按裁决**不注册** | — | 后续重启另行立项与登记 |
| 本机配置/日志路径 | `config_dir`（`config.json`、`config_backups/`）与 `log_dir`（会话日志 7 天轮转） | 用户本机 | 不含远程凭据；导出配置前请脱敏本机路径 |
| 预设/语料许可档案 | `bench/corpus/LICENSES.md`、`presets/*` license 字段 | 维护者 YongHe | 新增素材/预设必须登记 |

- **知识分散**：架构文档 + 测试（≥80）+ benchmark 断言 + CI 双平台 + 自动发布与校验手册，使新维护者仅凭仓库即可完成 build/test/抬版/发布；具体交接走查见 `CONTRIBUTING.md` 与 `docs/ARCHITECTURE.md` §4。
