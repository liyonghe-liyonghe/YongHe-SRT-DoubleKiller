# 架构说明（ARCHITECTURE）

## 1. 总览

YongHe-SRT-DoubleKiller 采用 **Cargo workspace + 纯逻辑核心 + 多前端** 结构：同一套 `srtkiller-core` 同时服务 Tauri GUI、无头 CLI 与阶段一 benchmark 无头入口，保证三端清理语义与输出字节一致。

```
┌──────────────────────┐   ┌──────────────────────┐   ┌──────────────────────────┐
│  Tauri GUI (src/)    │   │ srtkiller CLI        │   │ benchmark 无头入口        │
│  TypeScript + Vite   │   │ crates/srtkiller-cli │   │ src-tauri/examples/      │
│  原生 DOM / 15 语     │   │ scan/clean/watch/    │   │ headless_clean.rs        │
│  预设/规则包面板      │   │ presets              │   │ (阶段一基准/黄金对照)     │
└─────────┬────────────┘   └─────────┬────────────┘   └────────────┬─────────────┘
          │ Tauri IPC (commands)    │ 直接调用                     │ 直接调用
┌─────────▼──────────────────────────▼────────────────────────────────▼─────────┐
│                         crates/srtkiller-core（不依赖 Tauri/WebView/GTK）        │
│  parsers  duplicate  process  encoding  diff  health  rules  preset           │
│  pipeline (scan_files/analyze_file/clean_file/apply_batch/原子写/.fmg_bak)      │
│  events (EventSink / ProgressSink / SilentSink / RecordSink)                   │
└───────────────────────────────────────────────────────────────────────────────┘
          ▲
┌─────────┴─────────────────────────────────────────────────────────────────────┐
│ src-tauri（Tauri v2 薄壳）：commands.rs / state.rs / error.rs                  │
│ services: analyze / batch / cache / config / events(TauriEventSink) / log /    │
│           preview / scan / selftest / undo / watch                            │
│ lib.rs: `pub mod core { pub use srtkiller_core::*; }`（同名别名导出，保持     │
│          既有 `crate::core::*` 路径与 41+ 命令签名不变）                       │
└───────────────────────────────────────────────────────────────────────────────┘
```

工作区成员（根 `Cargo.toml`）：`crates/srtkiller-core`、`crates/srtkiller-cli`、`src-tauri`；release profile 在根统一配置（`opt-level="s"`、`lto=true`、`panic="abort"`、`strip=true`）。构建产物在仓库根 `target/`。

## 2. 模块职责

### 2.1 srtkiller-core

| 模块 | 职责 | 关键点 |
|---|---|---|
| `parsers` | SRT/ASS/SSA/VTT/LRC 解析与序列化 | SRT 状态机 + 坏块计数 + >5000 行块降级兼容解析；通用格式 Raw 片段逐字节保留 |
| `duplicate` | 重复检测与行内压缩 | `compress_repeats`（后缀数组 + LCP，保留前 keep 份，`REPEAT_OP_BUDGET=500_000`，`REPEAT_MAX_LINE_LEN=2000`）；`detect_time_overlap`（同文区间相交，活动区间扫描）；`detect_consecutive`（相邻同文） |
| `process` | 清洗管线 | 符号删除 → 行尾补空格 → 行内压缩 → 行尾收敛 → 防误清空守卫 → 审阅拒绝保留原文；`Review::{Approved,Rejected}` |
| `encoding` | 编码检测与写回 | BOM → 严格 UTF-8 → chardetng GB → ANSI；`encode_text` 优先级：target_encoding → force_utf8_no_bom → keep_bom/原编码 |
| `diff` | 差异引擎 | char（≤300 字符）/ token / line 三种 LCS 策略，输出 `eq/del/add` 操作 |
| `health` | 字幕健康检查 | 序号断裂（黄）、时间轴逆序（红）、空条目（灰） |
| `rules` | 清理规则单源 `CleanRules` | 12 个字段默认值与 GUI 默认 Config 一致；`normalize` 边界（`keep_repeats 0..=10`、`target_encoding` 枚举、symbols 去重）；`process_config`/`encode_options` 映射 |
| `preset` | 场景预设 schema v1 | `Preset`（`deny_unknown_fields`）、字段级 `PresetError{field,message}`、语义化版本、`minAppVersion` 门槛、rules 白名单校验 |
| `pipeline` | 纯函数管线 | `scan_files_detailed`、`analyze_file`、`clean_file`（copy/overwrite/out-dir）、`apply_batch`（单文件失败隔离、`jobs` 分片并行保序）、`write_atomic_bytes`、`backup_original`（同目录 `.fmg_bak/` 已存在则跳过，失败拒覆盖）、`generate_copy_path`（`_clean(n)` 命名）、`fnv1a64_hex` |
| `events` | 事件抽象 | `EventSink::emit(event, Value)`、`ProgressSink::progress`；GUI 侧 `TauriEventSink`，CLI 侧 `SilentSink` |

### 2.2 srtkiller-cli

- `main.rs`：手写参数解析（兼容 `--flag value` 与 `--flag=value`）、子命令 `scan`/`clean`/`watch`/`presets`、退出码契约（`0/1/2/3/4`）、报告 JSON/CSV（CSV 列与 GUI 批量报告同源：`文件路径,操作,结果,说明`，UTF-8 BOM + CRLF）。
- `presets.rs`：内置 4 个预设经 `include_str!` 编译期内嵌（与仓库 `presets/*.srtpreset.json` 同源）；外部 `*.srtpreset.json` 按路径读取并校验。
- `watch.rs`：`notify` 递归监听 + 500 ms 防抖 + 写入稳定判定（大小/mtime 连续两次轮询不变且可读）+ 已处理指纹去重（路径→大小/mtime/FNV 哈希）+ 忽略规则（隐藏项、`.fmg_bak`、临时后缀、`*_clean.*`、输出目录前缀）+ 指数退避重试（`E_IO` 最多 3 次）+ Ctrl-C/SIGTERM 优雅退出 + JSONL 日志。

### 2.3 src-tauri（GUI 薄壳）

- `commands.rs`：Tauri IPC 命令（41 个原有命令 + 阶段三 `preset_validate_file`/`preset_save_file`），只做参数校验与调用服务。
- `services/config.rs`：`Config` 以 `#[serde(flatten)]` 内嵌 `CleanRules` + `Deref/DerefMut`（保持扁平 JSON 与前端 API）；`schema_version=3.0.0`，2.0.0 无损迁移，新增 `active_preset`；环形备份 5 份 + 导入导出（兼容旧版嵌套 `rules`/camelCase）。
- `services/analyze.rs` / `batch.rs`：通过 `TauriEventSink` 经 `EventSink` 发射事件（`analyze://*`、`batch://*` 名称与载荷不变）；写入/备份/副本命名复用 `core::pipeline`。
- 其余服务：`scan`（目录枚举与指纹）、`preview`（diff 预览模型）、`cache`（LRU 分析缓存）、`undo`（删除/重命名多级撤销，隐藏回收目录 `.fmg_trash_hidden`）、`watch`（GUI 侧目录监听防抖）、`log`（7 天轮转）、`selftest`（19 项内置自检）。

### 2.4 前端（src/）

- 原生 TypeScript + Vite，无 UI 框架；`main.ts` 负责初始化/事件绑定/任务编排，`preview.ts` 左右对照与审阅，`file_list.ts` 虚拟滚动列表，`theme.ts` 主题/缩放，`presets.ts` 场景预设（构建期 JSON 导入内置预设、TS 校验与 Rust 同口径、GUI 导出/差异）。
- i18n：`i18n.ts` 为 zh-CN/en-US 基准包与回退链；`i18n_locales/` 13 个语言包；`generated/help_i18n.ts` 15 语帮助正文（normal/detail 双视图）。

## 3. 数据流（一次清理的完整链路）

```
GUI 批量另存/覆盖： 扫描(scan) → 分析(analyze: decode_with_detection → process_subtitle_text → detect_* → Summary)
  → 缓存/预览 → 批量(batch: 逐条 ensure_processed) → encode_text(按 Config 编码策略)
  → 原子写(临时文件 → rename) / 覆盖前 .fmg_bak 备份 → 报告(CSV/JSON)

CLI clean：        scan_files_detailed → apply_batch(clean_file: analyze_file → write_output_text → write_atomic_bytes)
  → 报告 JSON/CSV（与 GUI 同源列）→ 退出码契约

CLI watch：        notify 事件 → should_ignore 过滤 → pending（防抖+稳定判定+指纹去重）→ clean_file → JSONL 日志

benchmark：        generate_corpus.py → 合成语料 + expected 标注 → headless_clean/CLI/GUI core 产出 → 指标与闸门
```

## 4. 如何扩展

### 4.1 新增解析器（如新的字幕格式）

1. `crates/srtkiller-core/src/parsers.rs`：把扩展名加入 `SUPPORTED_FORMATS` 与 `normalize_format`；实现 `parse_xxx` 返回 `ParsedGeneric`（Raw 片段必须原样保留）并接入 `parse_subtitle_generic` 与 `serialize_subtitle_generic`。
2. `pipeline.rs` 的 `entry_texts` 如需要专用解析则补分支；`src-tauri` 前端格式筛选默认值与 `fmt_filters` 同步（`Config::default` 与 `normalize`）。
3. 测试：`parsers.rs` 边界单测；`bench/generate_corpus.py` 增补 `formats` 夹具；`bench/run_benchmark.py --gate` 复跑确保零回归。
4. 文档：`README` 双语特性、`docs/ARCHITECTURE.md`、`CHANGELOG`。

### 4.2 新增预设 / 修改内置预设

1. 在 `presets/` 新增/修改 `<id>.srtpreset.json`（schema v1，仅 CleanRules 字段；`version` 递增；`minAppVersion` 不低于所需能力版本）。
2. 更新 `presets/index.json`（id、version、sha256、tags、minAppVersion）；CLI 内置表 `crates/srtkiller-cli/src/presets.rs` 的 `BUILTIN_IDS/BUILTIN_JSON` 同步；前端 `src/presets.ts` 导入与 `index.html` 下拉选项同步。
3. 运行 `python bench/tune_presets.py --gate`（参数定型留痕）与 `python bench/verify_presets.py --gate`（目标类别 P≥0.98 / R≥0.95 + clean-control 零误改；必要时在 `verify_presets.py` 的 `ASSERTIONS` 增加断言）。
4. 更新 `docs/presets.md` 与 `CHANGELOG`。

### 4.3 新增 Tauri 命令 / 服务能力

1. 在 `src-tauri/src/commands.rs` 定义 `#[tauri::command]` 并在 `lib.rs` 的 `invoke_handler!` 注册；参数做边界校验，错误用 `AppError`。
2. 前端在 `src/api.ts` 增类型与 `call<T>("cmd", {...})` 包裹，注意 camelCase 参数名与 Tauri 约定。
3. 纯逻辑优先下沉到 `srtkiller-core`，便于 CLI/测试共享；若涉及事件发射，经 `EventSink` 统一出口。
4. 测试：core/pipeline 单测 + `src-tauri` 服务单测；涉及预设/规则字段时同步 schema/TS/CLI/文档。

## 5. 不变量与关键约束

- **零回归**：`cargo test --workspace`、`bench/run_benchmark.py --gate`、`bench/verify_cli_golden.py --gate`、`bench/verify_presets.py --gate`、`node scripts/check_locales.mjs` 全绿。
- **字节等价**：GUI core 路径、CLI、headless 入口共享 `core::pipeline` 与 `CleanRules` 默认值，输出逐字节一致（`CLI-GOLDEN` 81 文件）。
- **本地优先**：运行期零联网；预设只做本地文件导入。
- **安全写入**：默认 copy 不覆盖；overwrite 必须显式且先写 `.fmg_bak`（备份失败拒绝覆盖）；写入原子化（临时文件 + rename）；50 MB 单文件上限。
- **编码/换行**：`bench/corpus/**` 与 `bench/results/**` 由 `.gitattributes -text` 固定字节（UTF-16/GBK/LF/CRLF 夹具不可被换行转换破坏）。
