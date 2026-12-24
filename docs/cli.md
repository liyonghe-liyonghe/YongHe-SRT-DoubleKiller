# srtkiller CLI 使用说明（v0.11.0 · 阶段二 v1）

`crates/srtkiller-cli` 提供无头命令行 `srtkiller`，与 GUI 共用同一核心库 `crates/srtkiller-core` 和同一默认清理规则
（`CleanRules::default()`，与 GUI 默认 `Config` 一致）。不依赖 Tauri / WebView / GTK，可独立分发 Windows x64 与 Linux x64 可执行文件。

- 构建：`cargo build -p srtkiller-cli --release`（产物 `target/release/srtkiller` 或 `srtkiller.exe`）
- 版本：`srtkiller --version` → `srtkiller 0.11.0`

## 1. 退出码契约

| 退出码 | 含义 |
|---|---|
| `0` | 正常完成；`--check` 下未发现需清理内容 |
| `1` | 仅 `clean --check`：发现至少一个条目需清理（不改写任何文件） |
| `2` | 用法 / 配置 / 预设错误（未知参数、非法取值、`--preset` 非 `default`、不支持的输入格式、`--symbols` 文件不可读、watch 使用 `--out overwrite` 等） |
| `3` | I/O 或部分文件失败（输入不存在、单文件读取/写入失败、超过 50 MB 上限等） |
| `4` | 守护致命错误（监听目录不存在、创建 watcher 失败、输出目录不可创建、日志文件不可打开） |

## 2. 子命令

### 2.1 `srtkiller scan`

```
srtkiller scan <输入文件或目录...> [--recursive|--no-recursive] [--preset default] [--json] [规则参数]
```

- 只分析不改写：逐文件输出格式、编码、条目数、改动条目数、连续重复 pair 数、时间重叠 pair 数。
- `--json`：输出 `{tool, version, command:"scan", files:[...], summary:{files, ok, errors, entries, changed_entries, modified_files, overlaps, consecutives}}`。
- 单文件分析失败记入 `error` 字段并继续；有错误时退出码 `3`。

### 2.2 `srtkiller clean`

```
srtkiller clean <输入文件或目录...> --out <copy|overwrite|out-dir> [--out-dir <目录>]
    [--preset default] [--symbols <文件>] [--encoding <auto|keep|utf-8|utf-8-bom>]
    [--jobs <N>] [--dry-run] [--check] [--report <路径>] [--report-format json|csv]
    [--json] [--quiet] [规则参数]
```

输出策略与安全约束：

- `--out copy`（默认推荐）：同目录生成 `原名_clean.后缀` 副本（重名自动追加 `(1)`、`(2)`…）；原文件不动。
- `--out overwrite`：必须显式指定；覆盖前把原文件备份到同目录 `.fmg_bak/<文件名>`（已存在则跳过备份；备份失败拒绝覆盖），再原子写入。
- `--out out-dir`：写入 `--out-dir` 目录并保持相对输入目录结构（文件输入写入目录根部）。
- `--dry-run`：执行完整分析但不写入、不备份、不建副本。
- `--check`：只检查是否需清理；有需清理条目 → 退出码 `1`，无 → `0`，且零写入（与 `--dry-run` 同效，但退出码不同）。省略 `--out` 时默认按 `copy` 计算目标路径。
- `--report <路径>`：输出结果报告（`--report-format json` 默认，或 `csv`）。
  - CSV 与 GUI 批量报告同源：UTF-8 带 BOM、CRLF、表头 `文件路径,操作,结果,说明`，行取 `input / action / 成功|失败 / reason`，标准 CSV 引号转义。
  - JSON：`{tool, version, command:"clean", time, dry_run, check, summary:{total, success, failed, changed_files, changed_entries}, items:[{path, action, ok:"成功"|"失败", reason, output, format, encoding_in, encoding_out, entries, changed_entries, modified, elapsed_ms}]}`。
- `--json`：标准输出为 JSON 文档 `{tool, version, command:"clean", dry_run, check, summary, items:[CleanOutcome...]}`。
- `--quiet`：不输出逐文件与汇总行，仅把失败项打到标准错误。
- `--jobs <N>`：按连续分片多线程处理（默认 1），结果顺序保持不变；`--out copy` 在同目录并发时由路径冲突计数保证命名唯一，`out-dir` 跨根同名文件建议保持 `--jobs 1`。

退出码：存在失败文件 → `3`；否则 `--check` 且存在需清理条目 → `1`；否则 `0`。

### 2.3 `srtkiller watch`

```
srtkiller watch <目录...> --out <copy|out-dir> [--out-dir <目录>] [--preset default]
    [--debounce-ms 500] [--once] [--log-file <jsonl>] [--symbols <文件>] [--encoding <...>] [规则参数]
```

- 仅接受 `copy` / `out-dir`（**不允许 overwrite**：守护模式默认不覆盖源文件，传 `overwrite` 退出码 `2`）。
- `--once`：一次性处理存量字幕后退出（不启动监听器，退出码 `0`）。
- 防抖 + 写入稳定判定：默认 `--debounce-ms 500`；文件大小与 mtime **连续两次轮询一致且可成功读取**、且距首次事件达到防抖时长才处理；读取后复核签名，期间被改写则等待下一轮；同一文件状态（大小 + mtime + 内容哈希）不重复处理。
- 忽略规则（不触发、不处理）：隐藏文件/目录（`.` 开头、`~$` 开头）、`.fmg_bak`、`.fmg_trash_hidden`、临时后缀（`*.tmp`、`*.part`、`*~`、`*.swp`、含 `.tmp_` 的本工具原子写临时文件）、自身产物命名（`*_clean.*`、`*_clean(n).*`）、输出目录内文件（防回环）、非 srt/ass/ssa/vtt/lrc 扩展名。
- 失败策略：单文件失败记录日志后继续；`E_IO` 类错误做指数退避重试（最多 3 次，间隔 160/320 ms）；Ctrl-C / SIGTERM 优雅退出（Windows 控制台事件、Unix 信号）。
- `--log-file <jsonl>`：追加写入 JSON Lines，每行一条事件：
  - 处理成功：`{"ts","tool":"srtkiller","version","event":"processed","file","hash","size","changed","entries","changed_entries","output","action","elapsed_ms"}`
  - 处理失败：`{"ts","tool","version","event":"error","file","hash","size","reason"}`
  - `hash` 为文件原始字节的 FNV-1a 64 位十六进制指纹；`ts` 为本地时间（含毫秒与偏移）。
- `--out out-dir` 时输出路径为 `<out-dir>/<相对监听根目录的路径>`，自动创建子目录。
- 退出码：正常终止/`--once` → `0`；致命错误 → `4`；参数/配置错误 → `2`。

### 2.4 `srtkiller presets`

```
srtkiller presets list             # 输出内置 default
srtkiller presets show default     # 输出默认 CleanRules（JSON）
srtkiller presets list --json      # {"presets":["default"]}
srtkiller presets validate <文件>   # v0.12.0（阶段三）提供；本版返回退出码 2
```

阶段二仅内置 `default` 规则集；预设文件（`*.srtpreset.json`）与场景预设（`asr-repeat` / `bilingual-merge` / `short-drama` / `safe-clean`）
在 v0.12.0 提供。在此之前 `--preset` 只接受 `default`，其余取值退出码 `2`。

## 3. 规则参数（scan / clean / watch 共用）

默认值与 GUI 默认 `Config` 一致（`CleanRules` 单源定义）：

| 参数 | 默认 | 说明 |
|---|---|---|
| `--keep-repeats <0..10>` | `2` | 行内连续重复片段保留前 N 份（0 = 不压缩） |
| `--no-char-repeat` | 关闭 | 关闭行内连续重复压缩 |
| `--no-time-overlap` / `--no-consecutive` / `--no-exact` | 开启 | 关闭对应检测信号 |
| `--no-symbols` | 开启 | 关闭特定字符/串删除（`--symbols <文件>` 会重新开启并载入符号） |
| `--no-append-spaces` | 开启 | 关闭“行尾补空格 + 写入清行尾空白”的默认行为（默认开启时写入会去掉每行 `[ \t]+$`） |
| `--recursive` / `--no-recursive` | 递归开启 | 目录输入是否递归子目录 |
| `--symbols <文件>` | 无 | 按行读取要删除的字面量字符/串（自动识别编码；空行与 `#` 开头注释行忽略，去重保序） |
| `--encoding <auto\|keep\|utf-8\|utf-8-bom>` | `auto` | 输出编码策略：`auto` 同 GUI 默认（UTF-8 无 BOM）；`keep` 保持原编码（UTF-16 带 BOM、GB 系写回 GBK、UTF-8-BOM 保持 BOM）；`utf-8` 强制 UTF-8 无 BOM；`utf-8-bom` 强制 UTF-8 带 BOM |
| `--preset <名称\|文件>` | 无 | 阶段二仅接受 `default` |

## 4. 安全与复用约束

- 50 MB 单文件上限：超过即跳过并记失败（退出码 3 或日志错误事件）。
- 写入一律原子写（临时文件 → 重命名，Windows 目标存在时先删后改名），临时名形如 `<目标>.tmp_<毫秒>_<序号>`。
- 坏块/降级解析计数沿用 core（`bad_blocks`、`fallback_used`、`long_line_skips` 在 `--json` 中可见）。
- 输出与 GUI/阶段一无头入口逐字节一致：见 `bench/verify_cli_golden.py --gate`（81 个 benchmark 文件对比，当前 `CLI-GOLDEN: PASS`）。

## 5. 示例

```bash
# 扫描并查看 JSON 摘要
srtkiller scan subs/ --recursive --json

# 安全副本清理并导出 CSV 报告
srtkiller clean subs/ --out copy --report report.csv --report-format csv

# 显式覆盖（自动备份到 .fmg_bak）
srtkiller clean episode.srt --out overwrite

# CI 门禁：有需清理条目则失败（退出码 1）
srtkiller clean subs/ --out copy --check --quiet

# 守护目录：新文件稳定写入后自动生成 _clean 副本并记录 JSONL
srtkiller watch inbox/ --out copy --debounce-ms 500 --log-file watch.jsonl

# 一次性批跑守护规则（不监听）
srtkiller watch inbox/ --out out-dir --out-dir cleaned/ --once
```
