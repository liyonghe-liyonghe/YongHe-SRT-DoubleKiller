# 参与贡献（CONTRIBUTING）

感谢你愿意为 **YongHe-SRT-DoubleKiller（泳和字幕内容重复清理）** 做出贡献。本仓库覆盖五种子幕格式（SRT / ASS / SSA / VTT / LRC）的批量扫描、重复检测与清理、15 语界面与帮助、无头 CLI 与场景预设。全程本地运行、零联网；请保持这一产品定位。

## 1. 环境与快速开始

前置：Node.js 22（或兼容 LTS）、Rust stable（edition 2021，Tauri v2）、Python 3.12（benchmark/校验脚本）；Linux 额外需要 WebKitGTK 等依赖（见 `README.zh.md`「从源码构建」）。

```bash
npm ci                         # 安装前端依赖
npm run build                  # tsc --noEmit + vite build（类型检查与前端构建）
cargo test --workspace         # 全量 Rust 测试（core + CLI 集成 + Tauri 壳）
cargo build -p srtkiller-cli --bin srtkiller   # 构建 CLI（target/debug/srtkiller[.exe]）
node scripts/check_locales.mjs # 15 语缺键检查（必须 0 缺失）
node scripts/bump_version.mjs --check          # 版本位置一致性自检
python scripts/ci_local.py     # 本地 CI：构建 + 测试 + 基准 + 预设断言 + 黄金等价 + 缺键检查
```

无头清理入口示例：`python bench/run_benchmark.py --gate`（`BENCH-GATE: PASS`）、`python bench/verify_cli_golden.py --gate`（`CLI-GOLDEN: PASS`）、`python bench/verify_presets.py --gate`（`PRESET-ASSERTIONS: PASS`）。

## 2. 仓库结构与改动落位

| 路径 | 职责 | 改动注意 |
|---|---|---|
| `crates/srtkiller-core/` | 纯逻辑核心库（解析、重复检测、编码、差异、健康检查、规则、预设、纯函数管线）；不依赖 Tauri | 新算法/规则优先改这里；必须补单测 |
| `crates/srtkiller-cli/` | 无头 CLI `srtkiller`（scan / clean / watch / presets）与集成测试（`tests/cli.rs`） | 保持退出码契约 `0/1/2/3/4` 与 `docs/cli.md` 同步 |
| `src-tauri/` | Tauri v2 薄壳：命令层、配置/预览/批量/撤销/监听服务、`core` 同名别名导出 | 不改变 41+ 命令签名与前端 API；事件名/载荷保持兼容 |
| `src/` | 前端（TypeScript + Vite，原生 DOM，自研 i18n） | 文案改动必须 15 语齐全（见 §4） |
| `bench/` | 合成与真实（CC-BY 3.0）语料、基准、正则基线、预设定型与断言、黄金等价校验 | 不修改 `bench/corpus/expected/*` 凑指标；阈值改动须写理由 |
| `presets/`、`schema/` | 场景预设（`*.srtpreset.json`，schema v1）与清单索引 | 预设规则只允许 CleanRules 字段；改动内置预设须过 `verify_presets.py --gate` |
| `docs/` | CLI、预设、架构、发布、集成文档、案例 | 与实现同 PR 更新 |
| `scripts/` | `check_locales.mjs`、`bump_version.mjs`、`ci_local.py` 等工具脚本 | 保持零外部依赖（Node 内置模块优先） |
| `e2e/cdp/` | Windows WebView2 CDP 走查脚本 | 去一次性路径，用显式等待条件 |

## 3. 提交规范

- 一个 PR 聚焦一件事：功能/修复 + 对应测试 + 文档 + `CHANGELOG.zh.md`/`CHANGELOG.md`（若用户可感知）。
- 提交信息建议沿用 `feat: ...` / `fix: ...` / `docs: ...` / `test: ...` / `chore: ...`。
- 新行为先写失败测试（或 benchmark 断言）再实现；不提交被注释掉的测试或空断言。
- 不提交本地构建产物：`node_modules/`、`dist/`、`target/`、`src-tauri/target/`、`release/` 已在 `.gitignore`。
- 语料/预设等需要字节精确的文件已由 `.gitattributes` 标记 `-text`，请勿改动其换行或编码。

## 4. 15 语词条与帮助要求

- 界面基准包在 `src/i18n.ts`（`ZH`/`EN` 两套键必须一致）；其余 13 个语言包在 `src/i18n_locales/*.ts`，**键集必须与 zh-CN 完全一致**（缺键/重复键会被脚本拦下）。
- 新增或修改词条：至少补齐 15 种语言的译文（不明确的语种可回退英文，但键必须存在）；`node scripts/check_locales.mjs` 必须 `LOCALE-CHECK: PASS（15 语缺键 0）`。
- 帮助中心正文位于 `src/generated/help_i18n.ts`（15 语 `normal`/`detail` 双视图）；新增功能需同步 15 语说明；涉及第三方组件致谢时须与 `THIRD_PARTY_NOTICES.md`/`licenses/` 对齐（当前 25 项，`node scripts/check_release_meta.mjs` 校验）。
- 提及界面语种时必须逐语种全量列举，不写"等"字省略。

## 5. 配置与兼容性约定

- `Config.schema_version` 当前为 `3.0.0`；新字段必须有默认值并保证旧配置无损迁移（写入 `services/config.rs` 迁移测试）。
- 清理规则唯一真源为 `srtkiller-core::rules::CleanRules`；新增清理参数必须同步：预设 schema（`schema/srtpreset.schema.json`）、`preset.rs` 白名单、TS 类型（`src/api.ts`/`src/presets.ts`）、CLI 规则参数与 `docs/cli.md`/`docs/presets.md`。
- 预设（`*.srtpreset.json`）只允许 CleanRules 字段；`minAppVersion` 高于当前版本必须拒绝加载且错误定位到字段。

## 6. CHANGELOG 与版本抬升

- 每个用户可感知的变更同步写入 `CHANGELOG.md` 与 `CHANGELOG.zh.md`（结构镜像：新增/修复/更新/验证 等节）。
- 抬版只走单一入口：`node scripts/bump_version.mjs <x.y.z>`，脚本会更新全部版本位置并自检 16 处一致；随后**手写** CHANGELOG 新版本节；`node scripts/bump_version.mjs --check` 必须 PASS。
- 发布流程与检查清单见 `docs/RELEASING.md`。

## 7. 预设贡献流程

1. 参考 `docs/presets.md` 与 `presets/community/example.srtpreset.json`，在 `presets/community/` 新增 `<id>.srtpreset.json`。
2. 本地运行 `srtkiller presets validate presets/community/<id>.srtpreset.json` 与 `python bench/verify_presets.py --gate`。
3. 按 `.github/PULL_REQUEST_TEMPLATE.md` 与 `.github/PRESET_SUBMISSION_TEMPLATE.md` 说明适用场景、参数依据与对照指标；CI `preset-validate.yml` 会校验 schema/边界/`minAppVersion`。
4. 预设仍以本地文件显式导入使用；不引入应用内联网商店或自动下载。

## 8. 报告问题与安全

- 普通缺陷/需求/预设请求使用 `.github/ISSUE_TEMPLATE/` 模板（附版本、系统、复现步骤、脱敏字幕样本）。
- 安全漏洞请按 `SECURITY.md` 私下报告，不要在公开 Issue 中贴敏感信息。

## 9. 行为准则

参与本项目即表示同意遵守 `CODE_OF_CONDUCT.md`。
