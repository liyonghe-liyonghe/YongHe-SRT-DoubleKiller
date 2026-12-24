# 真实场景案例一：双语合并字幕清理（Sintel · CC-BY 3.0）

## 1. 素材来源与许可（CC-BY 署名）

- 片目：**Sintel**（Blender Open Movie，© copyright Blender Foundation | durian.blender.org）
- 许可：CC-BY 3.0（https://creativecommons.org/licenses/by/3.0/）
- 来源页面：https://durian.blender.org/download/
- 使用文件（官方下载页 `*Subtitles (.srt)` 链接，原样获取，未改写）：
  - `bench/corpus/real/sintel-open-movie/sintel_de.srt`（德语，26 条）
  - `bench/corpus/real/sintel-open-movie/sintel_en.srt`（英语，26 条）
- 派生关系：本案例把上述两份官方语种字幕按条目序号 1:1 合并为双语条目（德语行在上、英语行在下），派生文件为
  `docs/cases/assets/sintel_en_de_bilingual.srt`（26 条、2,288 字节）。派生文件依 CC-BY 3.0 保留原署名，并在此声明为
  衍生作品，仅用于清理效果案例记录。
- 不使用版权不明字幕；不采用公共领域音频 Whisper 产出，也不使用用户自有素材（符合 2026-12-24 用户裁决口径）。

## 2. 复现步骤

```powershell
# 1) 合并双语（按序号对齐；de 行在上、en 行在下），已生成 docs/cases/assets/sintel_en_de_bilingual.srt
# 2) 以无头入口按 GUI 默认配置清理（副本输出到临时目录）
src-tauri\target\debug\examples\headless_clean.exe docs\cases\assets\sintel_en_de_bilingual.srt --out-dir %TEMP%\case_bilingual --json
```

无头入口复用 `core::encoding` → `core::process` 与 `services::config::Config::default()`（与 GUI 默认规则一致：
`append_spaces=true`、`char_repeat=true`、`keep_repeats=2`、`symbols_enabled=true`、`symbols=[]`、
`force_utf8_no_bom=true`、`target_encoding=""`；`exact/time_overlap/consecutive=true` 用于检测信号）。

## 3. 结果（2026-12-24，本机 Windows 10 / Rust 1.98 release-debug 构建，单文件）

| 指标 | 结果 |
|---|---|
| 条目数 | 26 |
| 被改动条目 | 4（15.38%） |
| 时间重叠 pair | 0 |
| 连续重复 pair | 0 |
| 编码 | UTF-8 → UTF-8（默认输出 UTF-8 无 BOM） |
| 耗时 | 24.65 ms |

改动明细（原文 → 输出）：

| 条目 | 原文 | 输出 | 原因 |
|---|---|---|---|
| 5 | `Also...` / `So...` | `Also..` / `So...` | `...` 被行内压缩（保留 2 份）压成 `..` |
| 6 | `...was führt dich in die Lande der` / `Torwaechter?` + 英文行 | `..was führt dich in die Lande der` / `Torwaechter?` + 英文行 | 行首 `...` → `..` |
| 12 | `Wir sind fast fertig. Ruhig...` / `We're almost done. Shhh...` | `Wir sind fast fertig. Ruhig...` / `We're almost done. Shh...` | 英文行 `Shhh` 三连同字符 → 保留 2 份 `Shh` |
| 25 | `Scales...` / `Scales...` | `Scales..` / `Scales...` | 德语行 `...` → `..`（英语行只出现一次 `...` 不触发） |

## 4. 失败样例与原因分析

1. **标点误伤（非目标重复被改动）**：`...`（三连字符）与 `Shhh`（三连同字母）被行内压缩规则判定为“连续重复片段”，
   按 `keep_repeats=2` 保留 2 份后改写为 `..` 与 `Shh`。对字幕语义来说省略号与拖音不是应清理的重复，
   这属于默认配置在真实字幕上的**过改**。
2. **漏压（已知缺陷，另见 benchmark）**：当前后缀数组 + LCP 实现在前缀含与重复单元同名子串时会漏压
   （`edge-09-known-miss`：`Look, okokok!` 未压缩）；本案例素材未触发。
3. **能力缺口（记录）**：双语合并常见“成块重复/交错重复”（条目 A,B,A,B）当前后端没有对应检测输出
   （配置项 `exact` 在后端无独立实现）；本案例素材无此模式，时间重叠 pair 为 0。

## 5. 人工抽检结论

- 人工逐条核对 4 条改动：全部是标点/拖音字符级压缩，没有双语段落被整条删除，没有条目丢失或时间轴变化；
  其余 22 条原样保留。
- 结论：默认配置在该双语素材上**不删条、不改时间轴、无乱码**；但会改动省略号与拖音，建议阶段三
  `bilingual-merge` 预设评估标点/拟声词保护或更保守策略（例如行内压缩白名单/排除标点连写），
  并将“是否允许改写标点”写入预设描述与 benchmark 断言。

## 6. 局限

- 仅 1 部影片、26 条、两个语种；真实影片不同语种字幕的条目切分通常不完全对齐，本案例按序号对齐属简化。
- 无独立人工双复核标注；改动原因由规则与逐条对照直接判定（字符串级可复核）。
- 未覆盖时间重叠与成块重复场景（另见合成语料 `short-drama` / `bilingual-merge` 类目）。
