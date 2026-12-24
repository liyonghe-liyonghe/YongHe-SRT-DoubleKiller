# 场景预设（规则包）使用与开发指南（v0.12.0 · schema v1）

场景预设把「行内压缩 + 字符移除 + 检测策略 + 编码策略」固化为有 schema、有版本、可校验、可分享的 `*.srtpreset.json` 规则资产。
**本地优先不变**：预设只做本地文件显式导入，不做应用内联网商店、不自动下载。

## 1. 文件格式（schema v1）

- 文件扩展名：`*.srtpreset.json`
- JSON Schema：`schema/srtpreset.schema.json`（draft 2020-12，`additionalProperties: false`）
- Rust 结构：`crates/srtkiller-core/src/preset.rs` `Preset`（`#[serde(deny_unknown_fields)]` + 字段级错误 `PresetError{field,message}`）

| 字段 | 必填 | 说明 |
|---|---|---|
| `$schema` | 否 | schema 引用（`presets/*.json` 中用 `../schema/srtpreset.schema.json`） |
| `id` | 是 | 唯一标识，`^[a-z0-9]+(-[a-z0-9]+)*$` |
| `name` | 是 | `{ "zh": "...", "en": "..." }`，两者非空 |
| `description` | 是 | `{ "zh": "...", "en": "..." }`，写明适用/不适用场景与效果 |
| `version` | 是 | 语义化版本 `major.minor.patch[-pre]` |
| `author` / `license` | 是 | 作者与许可（字符串，非空） |
| `minAppVersion` | 是 | 允许加载的最低应用版本；**高于当前应用版本时拒绝加载**（如要求 `0.13.0` 在 `0.12.0` 上被拒） |
| `tags` | 是 | 非空字符串数组 |
| `rules` | 是 | **只允许 CleanRules 字段**（见下表），出现界面参数/分析并发参数（如 `ui_mode`、`analysis_concurrency`）即报错并定位 `rules.<字段>` |
| `notes` | 否 | 备注（参数定型依据等） |

`rules` 允许字段（与 GUI `CleanRules` 单源一致）：
`exact`、`time_overlap`、`consecutive`、`char_repeat`、`symbols_enabled`、`symbols`（非空字符串数组）、`append_spaces`、
`keep_repeats`（整数 **0–10**，越界拒绝）、`keep_bom`、`force_utf8_no_bom`、`target_encoding`（`""` / `utf8nobom` / `utf8bom`）、`recursive`。

校验错误按字段输出（CLI 退出码 `2`）：例如 `[rules.keep_repeats] 越界: keep_repeats 必须在 0..=10 之间，实际为 99`、`[minAppVersion] 预设要求最低应用版本 0.13.0，当前应用版本为 0.12.0，已拒绝加载`。

## 2. 内置场景预设（`presets/`）

| id | 名称 | 关键规则（相对默认差异） | 目标类别断言 | 适用/不适用 |
|---|---|---|---|---|
| `safe-clean` | 保守基线（最小改动） | `exact/time_overlap/consecutive/symbols_enabled=false`、`append_spaces=false`、`char_repeat=true`、`keep_repeats=2` | `asr-repeat` P/R 达标 + clean-control 0 误改 | 对照与回退；不删除符号、不改行尾空白 |
| `asr-repeat` | ASR 复读清理 | `time_overlap=false`，其余检测开启、行尾空白清理 | `asr-repeat` P/R 达标 + clean-control 0 误改 | Whisper/faster-whisper 等 ASR 产出；不面向需要时间重叠提示的场景 |
| `bilingual-merge` | 双语合并去重（保守） | `time_overlap=false`、`symbols_enabled=false`、`append_spaces=false` | `bilingual-merge` P/R 达标 + clean-control 0 误改 | 合并后的双语字幕（误删率优先）；成块/交错重复检测暂为已知能力缺口 |
| `short-drama` | 短剧字幕（激进） | 全部检测开启（含 `time_overlap=true`）、`append_spaces=true` | `short-drama` P/R 达标 + clean-control 0 误改 | 短剧/剧情字幕；检出优先 |

- 清单索引：`presets/index.json`（记录 id、version、sha256、tags、minAppVersion、file）。
- 参数定型：`python bench/tune_presets.py --gate`（网格搜索 `char_repeat × keep_repeats 0–3 × append_spaces`，每场景 16 组合；过程与选中参数写入 `bench/RESULTS.md` 第 8 节与 `bench/results/preset-tuning-v0.12.0-*.json`）。
- 预设质量断言：`python bench/verify_presets.py --gate`（4 个内置预设在目标类别达 P≥0.98 / R≥0.95 且 clean-control 误改 = 0，写入 `bench/RESULTS.md` 第 9 节与 `bench/results/preset-assertions-v0.12.0-*.json`）。

## 3. 使用方式

### CLI

```bash
srtkiller presets list                                # default + 4 个内置预设
srtkiller presets show asr-repeat                     # 查看预设 JSON
srtkiller presets validate my.srtpreset.json          # 校验（字段级错误、minAppVersion 门槛）
srtkiller clean subs/ --out copy --preset asr-repeat  # 用内置预设清理
srtkiller clean subs/ --out out-dir --out-dir out/ --preset ./my.srtpreset.json
srtkiller watch inbox/ --out copy --preset safe-clean --log-file watch.jsonl
```

显式规则参数优先于预设（如 `--preset asr-repeat --keep-repeats 3` 仅覆盖 `keep_repeats`）。`--preset default` 等价于 GUI 默认规则。
`watch` 同样接受 `--preset`。JSON 输出与报告格式见 `docs/cli.md`。

### GUI

- 顶部工具栏「场景预设」下拉：选择内置预设即套用其清理规则（`active_preset` 写入配置）；之后手动改动任一清理规则会回到「自定义」（`active_preset=""`）。
-「规则包」按钮展开/收起内联管理面板（三种模式均可见，不新增弹窗层级）：
  - **导入预设**：选择本地 `*.srtpreset.json`，经后端校验后应用其规则（导入即校验，错误按字段提示）；
  - **导出当前为预设**：把当前 12 项 CleanRules 字段导出为 `*.srtpreset.json`（写出前后端再次校验，保证 CLI `presets validate` 可直接通过）；
  - **校验预设**：选择本地文件只校验不套用；
  - **恢复默认规则**：恢复 CleanRules 默认值并回到自定义；
  - **与当前差异**：列出所选预设（自定义时以默认规则为基准）与当前配置不一致的字段。
- 配置 `schema_version` 3.0.0 新增 `active_preset` 字段；旧配置（2.0.0 / 阶段二 3.0.0）缺失该字段时无损迁移为 `""`。

## 4. 社区预设提交流程（轻生态，起步于同仓库）

1. 在 `presets/community/` 下新增 `<id>.srtpreset.json`（可参考 `presets/community/example.srtpreset.json`），遵循 schema v1，`id` 不得与内置/已合并预设重复。
2. 本地自检：
   ```bash
   cargo build -p srtkiller-cli --bin srtkiller
   ./target/debug/srtkiller presets validate presets/community/<id>.srtpreset.json
   python bench/verify_presets.py --gate    # 至少确认内置预设断言仍全过
   ```
3. 按 `.github/PRESET_SUBMISSION_TEMPLATE.md` 提交 PR（说明适用场景、参数依据、在哪些语料上做过对照，是否附带 benchmark 断言）。
4. 校验 CI 示例：`.github/workflows/preset-validate.yml` 在 PR 修改 `presets/**/*.srtpreset.json` 时逐个执行 `srtkiller presets validate`（schema 字段、未知字段、边界、`minAppVersion` 门槛）。
5. 维护者审核合并后，预设仍以本地文件导入方式使用；应用内不提供在线商店/自动下载。

## 5. 往返一致与验证记录

- GUI 导出预设 JSON（schema v1，仅 CleanRules 字段）→ `srtkiller presets validate` 通过 → CLI 用该预设文件清理与 GUI 用同规则清理走同一核心库 `srtkiller-core` 的 `clean_file` 管线，输出逐字节一致（CLI 集成测试 `preset_commands_and_clean_with_preset` 覆盖内置 vs 文件等价；`bench/verify_cli_golden.py --gate` 覆盖 CLI 与阶段一无头入口逐字节一致）。
- 15 语缺键检查：`node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS（15 语缺键 0）`；帮助中心 15 语已补「场景预设（规则包）」小节。
