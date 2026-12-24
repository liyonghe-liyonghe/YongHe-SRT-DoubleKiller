# 发布与交接手册（RELEASING）

## 1. 版本抬升（单一入口）

```bash
node scripts/bump_version.mjs --check      # 自检：全部版本位置一致（预期 BUMP-VERSION-CHECK: PASS）
node scripts/bump_version.mjs 0.13.0       # 抬版：一次更新全部位置并自检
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

- [ ] `node scripts/bump_version.mjs <x.y.z>` 成功且 `--check` PASS
- [ ] `CHANGELOG.md` 与 `CHANGELOG.zh.md` 同步新增 `<x.y.z>` 版本节（新增/修复/更新/验证）
- [ ] `cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` 通过
- [ ] `cargo test --workspace` 全绿（当前 95 项：core 66 / CLI 20（14 集成 + 6 单元）/ src-tauri 9）
- [ ] `npm ci && npm run build` 通过；`npm run test:unit`（vitest 20 项）通过
- [ ] Windows E2E：`node e2e/cdp/build_config.mjs` → `npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json` → 启动应用 → `node e2e/cdp/run_e2e.mjs` → `E2E-CDP: PASS（7 步）`
- [ ] 覆盖率：运行 `pwsh -File scripts/coverage_e2e.ps1`（Rust 单测/集成测试 + coverage-hook 插桩应用跑 CDP E2E，profraw 合并报告）；当前核心模块 `srtkiller-core` 行覆盖 **93.52%**（≥85% 达标）、全 Rust 行覆盖 **73.12%**（≥70% 达标），报告见 `bench/results/coverage-v0.13.0-20261224.txt`
- [ ] `node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS（15 语缺键 0）`
- [ ] `python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`
- [ ] `python bench/tune_presets.py --gate` → `PRESET-TUNING: PASS`（内置预设与网格搜索一致）
- [ ] `python bench/verify_presets.py --gate` → `PRESET-ASSERTIONS: PASS`
- [ ] `python bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS`
- [ ] `python scripts/ci_local.py` → `LOCAL-CI: PASS`
- [ ] 版本文件夹规范：新版本使用独立版本文件夹（`SRT字幕重复清理工具-tauri-VX.Y.Z`，由上一版本复制派生、排除可重建产物），旧版本目录冻结不改
- [ ] 截图/帮助/标题栏与当前版本一致（改动标题或主界面必须重拍 `README-resource/` 8 张配图）
- [ ] Windows 构建：`npm run tauri build` → NSIS 安装包 + 绿色 exe；Linux 构建：`.deb` + `.AppImage`（ubuntu-22.04 兼容旧 glibc，并在 22.04/24.04 做启动验证）
- [ ] CLI 两平台压缩包：`cargo build -p srtkiller-cli --release` 产物随 Release 附件分发
- [ ] 发布产物：`SHA256SUMS`、SBOM、GitHub 构建来源证明（`attest-build-provenance`）、签名路径按 `docs/VERIFYING_RELEASES.md` 处理
- [ ] Release 说明取 `CHANGELOG.md` / `CHANGELOG.zh.md` 当前版本节（双语）
- [ ] 回写方案/进度记录

## 3. 标签与分支

- 版本标签：`git tag -a v<x.y.z> -m "v<x.y.z>: ..."`，与版本文件夹内提交一致；推送 `main` 与标签后触发 `release.yml`（阶段五接入）。
- 分支保护（建议/要求）：`main` 必须通过 `ci.yml` 的 Windows + Ubuntu 双平台检查方可合并（GitHub Settings → Branches → Branch protection rules；含 E2E Windows 作业）。
- 单一事实源：版本号以 `package.json` 为准，其余位置由 `bump_version.mjs` 同步与校验。

## 4. CI 流水线（`.github/workflows/ci.yml`）

- 触发：`push` / `pull_request`；矩阵：`windows-latest`、`ubuntu-22.04`。
- 步骤：Node 22 + Rust stable 缓存 → Ubuntu 安装 WebKitGTK 依赖 → `cargo fmt --check` → `cargo clippy --workspace --all-targets -- -D warnings` → `cargo test --workspace` → 构建 CLI → `npm ci && npm run build` → `npm run test:unit`（vitest）→ `node scripts/check_locales.mjs` → `node scripts/bump_version.mjs --check` → benchmark/preset/golden 三道闸门 → `cargo llvm-cov --workspace --summary-only --lcov` 工件上传。
- Windows 追加作业（`e2e-windows`）：安装 `llvm-tools-preview` 与 `cargo-llvm-cov` 后执行 `pwsh -File scripts/coverage_e2e.ps1`（`cargo llvm-cov --workspace --no-report` → 以 `RUSTFLAGS=-C instrument-coverage` + `TAURI_CONFIG` 覆盖 + `coverage-hook` feature 构建应用 → 本地静态服务器 + 预置配置运行 `e2e/cdp/run_e2e.mjs` 7 步 → 合并 E2E profraw 生成 `target/coverage-summary.txt` 与 `coverage-full.lcov`）并上传 `coverage-e2e-windows` 工件。实测：本机 Windows 桌面会话 `E2E-CDP: PASS（7 步）`，合并覆盖率核心 93.52% / 全 Rust 73.12%。
- 社区预设校验：`.github/workflows/preset-validate.yml`（PR 修改 `presets/**/*.srtpreset.json` 时逐个 `srtkiller presets validate`）。

## 5. 交接与 bus factor 措施

- **交接文档**：`README.zh.md`/`README.md`（构建/运行/测试）、`CONTRIBUTING.md`（参与路径）、`docs/ARCHITECTURE.md`（模块边界/数据流/扩展指南）、`docs/cli.md`、`docs/presets.md`、`docs/integrations/*`、`docs/VERIFYING_RELEASES.md`（阶段五）。
- **发布脚本化**：`bump_version.mjs`（版本）、`check_locales.mjs`（15 语）、`scripts/ci_local.py`（本地等价 CI）、`bench/*`（基准与断言闸门）。
- **共同维护人邀请说明**：欢迎在 Issue/讨论中自荐或邀请长期贡献者成为共同维护人；合并权限按需授予，范围限于对应目录（如 `presets/community/` 审核、文档/测试维护）；具体人选由现任维护者与候选人协商后登记于本文件附录（当前仅维护者 YongHe，待邀请）。
- **凭据归属与轮换清单**（只列名称与保管人，**不落任何密钥/令牌/证书正文**）：

| 凭据/账号 | 用途 | 当前保管人 | 轮换周期/备注 |
|---|---|---|---|
| GitHub 仓库写权限（`liyonghe-liyonghe/YongHe-SRT-DoubleKiller`） | 推送、标签、Release、分支保护设置 | 维护者 YongHe | 人员变动时立即轮换/摘除 |
| GitHub Actions Secrets（`SIGNPATH_*` 等，阶段五按需创建） | 代码签名服务接入 | 待阶段五创建并登记 | 不落库、不写文档正文；泄露即吊销重签 |
| 代码签名证书/私钥（如走路径 B 商业证书） | Windows 安装包/可执行签名 | 待阶段五确定 | 硬件/托管存储；到期前续签 |
| 社区分发账号（winget/AUR/Flathub） | 阶段五按裁决**不注册** | — | 后续重启另行立项与登记 |
| 本机配置/日志路径 | `config_dir`（`config.json`、`config_backups/`）与 `log_dir`（会话日志 7 天轮转） | 用户本机 | 不含远程凭据；导出配置前请脱敏本机路径 |
| 预设/语料许可档案 | `bench/corpus/LICENSES.md`、`presets/*` license 字段 | 维护者 YongHe | 新增素材/预设必须登记 |

- **知识分散**：架构文档 + 测试（≥80）+ benchmark 断言 + CI 双平台，使新维护者仅凭仓库即可完成 build/test/抬版/发布干跑；具体交接走查见 `CONTRIBUTING.md` 与 `docs/ARCHITECTURE.md` §4。
