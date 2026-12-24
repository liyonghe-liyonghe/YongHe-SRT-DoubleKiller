# Pull Request 模板

## 变更概述

- 类型：功能 / 修复 / 测试 / 文档 / 预设 / 工程化
- 关联 Issue：#
- 变更说明（用户可感知行为、边界与兼容性）：

## 测试与闸门（勾选已运行项）

- [ ] `cargo test --workspace` 全绿（新增/修改行为均有测试断言）
- [ ] `cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` 通过
- [ ] `npm ci && npm run build` 通过
- [ ] `node scripts/check_locales.mjs` → 15 语缺键 0
- [ ] `node scripts/bump_version.mjs --check` 通过（抬版时已运行 `bump_version.mjs <x.y.z>`）
- [ ] `python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`
- [ ] `python bench/tune_presets.py --gate` / `python bench/verify_presets.py --gate`（涉及预设/规则时）
- [ ] `python bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS`（涉及清理/编码/输出时）

## 文档与兼容性

- [ ] `CHANGELOG.md` / `CHANGELOG.zh.md` 已同步（用户可感知变更）
- [ ] 修改配置/预设/规则字段时：schema、TS 类型、CLI、文档（`docs/cli.md` / `docs/presets.md`）同步
- [ ] 修改界面文案时：15 语词条与帮助正文补齐，语种全量列举
- [ ] 未引入联网行为或应用内规则商店；预设仍为本地文件导入
- [ ] 未提交构建产物/密钥/真实隐私样本
- [ ] 提交社区预设时已按 `.github/PRESET_SUBMISSION_TEMPLATE.md` 附上参数依据与指标
