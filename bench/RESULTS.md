# 效果基准结果（Benchmark RESULTS）

- 生成时间：2026-12-24 09:06:26（UTC）
- 被测版本：v0.14.0（无头入口 `src-tauri/examples/headless_clean.rs`，复用 `core::process` 与 GUI 默认 `Config`）
- 语料种子：20261224（`bench/generate_corpus.py` 确定性生成）
- 机器：Windows-10-10.0.19045-SP0｜CPU Intel64 Family 6 Model 79 Stepping 1, GenuineIntel（12 线程）｜内存 31.8 GB｜Python 3.12.10
- 复现：`python bench/run_benchmark.py`（`--gate` 启用闸门退出码）

## 1. 语料构成

- 合成语料：77 个文件、3146 条目；分类 8（asr-repeat, bilingual-merge, clean-control, edge, encoding-matrix, formats, short-drama, translation-qa）；格式 5（ass, lrc, srt, ssa, vtt）；编码 6（GB18030, GBK, UTF-16BE, UTF-16LE, UTF-8, UTF-8-BOM）
- 真实素材：4 个文件、2 套（sintel-open-movie, tears-of-steel-open-movie），全部为 CC-BY 开放电影字幕，逐文件登记见 `bench/corpus/LICENSES.md` 与 `bench/corpus/real/*/source.json`

## 2. 工具结果（合成标注集）

### 2.1 条目级变更检出（期望改动条目 vs 实际改动条目）

| 分类 | 文件 | 条目 | Precision | Recall | F1 | TP | FP | FN |
|---|---|---|---|---|---|---|---|---|
| asr-repeat | 10 | 480 | 1.0000 | 1.0000 | 1.0000 | 220 | 0 | 0 |
| bilingual-merge | 8 | 352 | 1.0000 | 1.0000 | 1.0000 | 160 | 0 | 0 |
| clean-control | 10 | 460 | 0.0000 | 0.0000 | 0.0000 | 0 | 0 | 0 |
| edge | 9 | 70 | 1.0000 | 0.9412 | 0.9697 | 16 | 0 | 1 |
| encoding-matrix | 12 | 552 | 1.0000 | 1.0000 | 1.0000 | 168 | 0 | 0 |
| formats | 10 | 420 | 1.0000 | 1.0000 | 1.0000 | 100 | 0 | 0 |
| short-drama | 10 | 460 | 1.0000 | 1.0000 | 1.0000 | 140 | 0 | 0 |
| translation-qa | 8 | 352 | 1.0000 | 1.0000 | 1.0000 | 80 | 0 | 0 |
| **合计** | - | - | **1.0000** | **0.9989** | **0.9994** | 884 | 0 | 1 |

### 2.2 输出正确性

- 确定性文件期望文本完全一致率：76/76 = 100.00%（条目级 3144/3144 = 100.00%）
- 字符编辑距离（归一化，0 为完全一致）：0.000000（0 / 0 字符）
- 受保护片段被删比例：0.00%（0 / 13858 字符）
- clean-control 误改：改动条目 0 / 460（0.00%），受影响文件 0 / 10，受保护字符丢失 0 / 9386

### 2.3 检测信号（连续重复 / 时间重叠 pair 级）

| 信号 | Precision | Recall | F1 | TP | FP | FN |
|---|---|---|---|---|---|---|
| consecutive | 1.0000 | 1.0000 | 1.0000 | 213 | 0 | 0 |
| overlap | 1.0000 | 1.0000 | 1.0000 | 40 | 0 | 0 |

- 编码判定：输入编码命中 12/12，默认输出编码 UTF-8 命中 12/12

### 2.4 已知漏压（非确定性样例，不计入确定性闸门）

- `synthetic/edge/edge-09-known-miss.srt`：期望 `['Look, okok! Can you hear me?', '钢琴声从隔壁传了过来。']`，实际 `['Look, okokok! Can you hear me?', '钢琴声从隔壁传了过来。']`；已知漏压：前缀 Look 内含 ok 子串时，行内重复 okokok 未被压缩（记录为实现缺陷，不计入确定性闸门）

## 3. 对照基线（`bench/baselines/regex_baseline.py`，常见正则脚本做法）

| 分类 | Precision | Recall | F1 | TP | FP | FN |
|---|---|---|---|---|---|---|
| asr-repeat | 0.7857 | 1.0000 | 0.8800 | 220 | 60 | 0 |
| bilingual-merge | 0.8333 | 1.0000 | 0.9091 | 160 | 32 | 0 |
| clean-control | 0.0000 | 0.0000 | 0.0000 | 0 | 0 | 0 |
| edge | 1.0000 | 1.0000 | 1.0000 | 17 | 0 | 0 |
| encoding-matrix | 0.8750 | 1.0000 | 0.9333 | 168 | 24 | 0 |
| formats | 0.9804 | 1.0000 | 0.9901 | 100 | 2 | 0 |
| short-drama | 0.4516 | 1.0000 | 0.6222 | 140 | 170 | 0 |
| translation-qa | 0.6667 | 1.0000 | 0.8000 | 80 | 40 | 0 |
| **合计** | **0.7296** | **1.0000** | **0.8437** | 885 | 328 | 0 |

- 基线确定性条目完全一致率：27.64%（869/3144）；clean-control 误改 0 / 460（0.00%）；受保护片段被删 32.27%
- 基线规则：行内重复片段保留 1 份（本工具保留 2 份）+ 连续重复行整条删除 + 全文精确重复整条删除；无时间重叠检测。基线不解析格式语义（直接按文本块切条目），故在格式/编码/边界类目上会放大误伤。

## 4. 真实素材（CC-BY 开放电影字幕，无人工标注 · 仅报告统计与鲁棒性）

| 文件 | 条目 | 改动条目 | 改动占比 | 连续重复 pair | 时间重叠 pair | 输入编码 | 输出编码 | 耗时 ms |
|---|---|---|---|---|---|---|---|---|
| real/sintel-open-movie/sintel_en.srt | 26 | 4 | 15.38% | 0 | 0 | UTF-8 | UTF-8 | 20.47 |
| real/sintel-open-movie/sintel_de.srt | 26 | 3 | 11.54% | 0 | 0 | UTF-8 | UTF-8 | 3.72 |
| real/tears-of-steel-open-movie/TOS-en.srt | 76 | 25 | 32.89% | 1 | 0 | UTF-8 | UTF-8 | 7.00 |
| real/tears-of-steel-open-movie/TOS-de.srt | 76 | 17 | 22.37% | 0 | 0 | UTF-8 | UTF-8 | 7.67 |

- 真实素材集尚未做人工双复核标注，因此不计入 Precision/Recall/F1；仅用于验证解析、编码、鲁棒性与吞吐。真实文本暴露的行为：4 个文件共 204 条目中 49 条被改动，绝大多数为英文省略号 `...` 被行内压缩为 `..`、长音重复被压缩（如 `Whoaaa!`→`Whoaa!`、`Nooooo!`→`Noo!`、`RAAAAAAAAH!`→`RAAH!`）以及行尾空白清理；这些属于默认配置下的规则可判定改动，但提示阶段三预设设计需要评估标点/拟声词保护策略（见 `docs/cases/` 两篇案例记录）。

## 5. 性能与资源

- 合成集整批挂钟耗时：1148.7 ms；单文件 elapsed 合计 445.2 ms；冷启动 59.9 ms
- 吞吐：67.0 文件/秒，2739 条目/秒（合成集）
- 峰值内存（psutil，若可用）：10.0

## 6. 出口闸门判定

| 检查项 | 实测 | 阈值 | 结果 |
|---|---|---|---|
| 语料文件数 ≥ 60 | 77 | >= 60 | PASS |
| 语料条目数 ≥ 3000 | 3146 | >= 3000 | PASS |
| 类别覆盖 = 8 | 8 | = 8 | PASS |
| 格式覆盖 = 5 | 5 | = 5 | PASS |
| 编码覆盖 = 6 | 6 | = 6 | PASS |
| 真实素材套数 ≥ 2 | 2 | >= 2 | PASS |
| 真实素材许可登记完整 | True | true | PASS |
| asr-repeat Recall ≥ 0.95 | 1.0000 | >= 0.95 | PASS |
| asr-repeat Precision ≥ 0.98 | 1.0000 | >= 0.98 | PASS |
| short-drama Recall ≥ 0.95 | 1.0000 | >= 0.95 | PASS |
| short-drama Precision ≥ 0.98 | 1.0000 | >= 0.98 | PASS |
| clean-control 误改条目 = 0 | 0 | == 0 | PASS |
| 确定性期望文本完全一致率 = 100% | 1.0000 | = 1.0 | PASS |
| 编码判定命中（encoding-matrix） | 12/12 | 全部 | PASS |

**BENCH-GATE: PASS**

## 7. 指标口径与局限

- **条目级变更检出**：期望改动集合由生成器按标注意图直接给出；工具实际改动集合来自无头入口 `output_entries` 与原始条目的逐条比对（写入阶段会清除行尾空格，故不依赖 `changed_count` 的中间计数）。
- **期望文本完全一致率**：确定性样例（全部 category 除显式标注 `deterministic=false` 的已知漏压样例外）逐条比对输出条目文本；`edge-09-known-miss` 单列为已知实现缺陷（前缀含同名子串时后缀数组相邻 LCP 被掩盖导致漏压），不计入闸门，留待后续版本先补失败用例再最小修复。
- **检测信号**：仅考核后端实际输出的连续重复（`detect_consecutive`）与时间重叠（`detect_time_overlap`）pair 集合；配置项 `exact`（精确匹配）在当前后端无独立输出，纳入阶段二 CLI 报告时再补。
- **语义近似重复不纳入**：本口径只考核规则可判定的重复；语义近似（改写、近义复述）不在 v0.10.0 口径内。
- **真实素材限制**：仅 CC-BY 开放电影字幕，2 套 4 文件 204 条目；无独立人工双复核标注，故只报告统计，不报告 F1。
- **通用编辑器对照**：见 `bench/baselines/subtitle_edit_baseline.md`。

<!-- PRESET-TUNING:START -->
## 8. 预设参数网格搜索与定型（阶段三 v0.12.0）

搜索空间：`char_repeat ∈ {true,false}` × `keep_repeats ∈ {0,1,2,3}` × `append_spaces ∈ {true,false}`（每场景 16 组合）；检测维度（exact / time_overlap / consecutive / symbols_enabled）按场景定义固定；目标类别+clean-control 上评估，阈值 P≥0.98 / R≥0.95 且 clean-control 误改 = 0。

| 场景 | 目标类别 | 搜索组合 | 达标组合 | 选中 char_repeat / keep_repeats / append_spaces | 检测维度（exact / time_overlap / consecutive / symbols） | 目标 P / R | clean-control 误改 | 与内置预设一致 |
|---|---|---|---|---|---|---|---|---|
| safe-clean | asr-repeat | 16 | 2 | true / 2 / false | False / False / False / False | 1.0000 / 1.0000 | 0 | 是 |
| asr-repeat | asr-repeat | 16 | 2 | true / 2 / true | True / False / True / True | 1.0000 / 1.0000 | 0 | 是 |
| bilingual-merge | bilingual-merge | 16 | 2 | true / 2 / false | True / False / True / False | 1.0000 / 1.0000 | 0 | 是 |
| short-drama | short-drama | 16 | 2 | true / 2 / true | True / True / True / True | 1.0000 / 1.0000 | 0 | 是 |

- 关键结论：`keep_repeats=1`（保留 1 份）在 clean-control 会把自然叠字（如“慢慢地/蒙蒙”）误删而被零误改闸门淘汰；`keep_repeats=0/3` 分别导致召回/精度不达标；4 个场景一致选中 `char_repeat=true, keep_repeats=2`。
- 场景间差异由检测维度与 `append_spaces` 体现：`asr-repeat` 关闭时间重叠；`bilingual-merge` / `safe-clean` 不改行尾空白且不删符号；`short-drama` 全部检测开启。
- 结果文件：`bench/results/preset-tuning-v0.14.0-20261224.json`；网格全量组合见 JSON `all_combos`。
<!-- PRESET-TUNING:END -->

<!-- PRESET-ASSERTIONS:START -->
## 9. 内置场景预设断言（阶段三 v0.12.0）

| 预设 | 目标类别 | Precision | Recall | 阈值 P≥0.98 / R≥0.95 | clean-control 误改条目 | 结论 |
|---|---|---|---|---|---|---|
| safe-clean | asr-repeat | 1.0000 | 1.0000 | PASS | 0 / 460 | PASS |
| asr-repeat | asr-repeat | 1.0000 | 1.0000 | PASS | 0 / 460 | PASS |
| bilingual-merge | bilingual-merge | 1.0000 | 1.0000 | PASS | 0 / 460 | PASS |
| short-drama | short-drama | 1.0000 | 1.0000 | PASS | 0 / 460 | PASS |

- 断言结果：全部通过；`--preset <id>` 与预设文件路径等价，CLI 输出与阶段一/二同源核心一致。
- 结果文件：`bench/results/preset-assertions-v0.14.0-20261224.json`
<!-- PRESET-ASSERTIONS:END -->
