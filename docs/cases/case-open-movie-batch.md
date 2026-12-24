# 真实场景案例二：开放电影字幕批量清理（CC-BY 3.0 · 2 套 4 文件）

## 1. 素材来源与许可（CC-BY 署名）

| 套 | 文件 | 片目 | 条目 | 许可与署名 | 来源页面 |
|---|---|---|---|---|---|
| 1 | `bench/corpus/real/sintel-open-movie/sintel_en.srt` | Sintel | 26 | CC-BY 3.0 · Sintel © copyright Blender Foundation \| durian.blender.org | https://durian.blender.org/download/ |
| 1 | `bench/corpus/real/sintel-open-movie/sintel_de.srt` | Sintel | 26 | CC-BY 3.0 · Sintel © copyright Blender Foundation \| durian.blender.org | https://durian.blender.org/download/ |
| 2 | `bench/corpus/real/tears-of-steel-open-movie/TOS-en.srt` | Tears of Steel | 76 | CC-BY 3.0 · Tears of Steel © copyright Blender Foundation \| mango.blender.org | https://mango.blender.org/download/ |
| 2 | `bench/corpus/real/tears-of-steel-open-movie/TOS-de.srt` | Tears of Steel | 76 | CC-BY 3.0 · Tears of Steel © copyright Blender Foundation \| mango.blender.org | https://mango.blender.org/download/ |

- 许可全文：https://creativecommons.org/licenses/by/3.0/
- 文件取自两部开源电影官方下载页列出的 `.srt` 链接，原样入库、未改写；逐文件登记见 `bench/corpus/LICENSES.md`，
  每套目录内 `source.json` 记录来源 URL 与署名；`bench/corpus/manifest.json` 中 `source = real`。

## 2. 复现步骤

```powershell
# 批量清理（副本输出到临时目录；GUI 默认配置）
src-tauri\target\debug\examples\headless_clean.exe bench\corpus\real --out-dir %TEMP%\case_open_movie --recursive --json

# 或在完整 benchmark 中复现真实素材统计（RESULTS.md §4）
python bench\run_benchmark.py
```

配置与 GUI 默认一致（无头入口构造 `Config::default()`）：`append_spaces=true`（写入时清理行尾空白）、
`char_repeat=true`、`keep_repeats=2`、`symbols_enabled=true`（`symbols` 为空）、`force_utf8_no_bom=true`、
`target_encoding=""`；检测信号 `exact/time_overlap/consecutive=true`。

## 3. 批量结果（2026-12-24，本机 Windows 10）

| 文件 | 条目 | 改动条目 | 改动占比 | 连续重复 pair | 时间重叠 pair | 输入编码/LF | 输出编码 | 耗时 ms |
|---|---|---|---|---|---|---|---|---|
| sintel_en.srt | 26 | 4 | 15.38% | 0 | 0 | UTF-8 / LF | UTF-8 | 21.55 |
| sintel_de.srt | 26 | 3 | 11.54% | 0 | 0 | UTF-8 / LF | UTF-8 | 4.96 |
| TOS-en.srt | 76 | 25 | 32.89% | 1 | 0 | UTF-8 / CRLF | UTF-8 | 15.61 |
| TOS-de.srt | 76 | 17 | 22.37% | 0 | 0 | UTF-8 / LF | UTF-8 | 14.97 |
| **合计** | **204** | **49** | **24.02%** | **1** | **0** | - | - | - |

- 49 条改动原因分类（逐条对照原文与输出后计数）：
  - 省略号 `...` → `..`：31 条（如 `...you have your robotics` → `..you have your robotics`、`Scales...` → `Scales..`）；
  - 拖音/拟声词三连以上字母压缩：7 条（`Whoaaa!` → `Whoaa!` ×2、`Nooooo!` → `Noo!`、`RAAAAAAAAH!` → `RAAH!` ×2、
    `Aaahhh!` → `Aaahh!`、`Neeein!` → `Neein!`）；
  - 省略号 + 拖音同条：1 条（`Shhh...` → `Shh...`）；
  - 行尾空白清理（`append_spaces` 写入规范）：10 条（如 `Go! Move your asses! Go go go! ` → 去掉行尾空格）。
- 编码与结构：4 个文件全部正常解码为 UTF-8（含 CRLF 文件 TOS-en），输出 UTF-8 无 BOM、LF 归一；**条目数全部保持
  不变（本工具批量清理不删除条目）**，无乱码、无空文件、无解析失败。
- 检出信号：连续重复 1 对（TOS-en），时间重叠 0 对。

## 4. 失败样例与原因

1. **标点误伤（占改动 32/49）**：`...` 被当作字符重复压成 `..`——规则可判定但不符合字幕语义，属于默认配置的过改；
   在文本中出现频次高（含行首 `...` 与句末 `...`），是本机真实素材上最突出的问题。
2. **拟声词/拖音压缩（占 8/49）**：`Whoaaa!`、`Nooooo!`、`RAAAAAAAAH!` 等表演性拖音被规范成保留 2 份；
   对语义无害但破坏表演文本，属同类误伤。
3. **行尾空白清理（10 条）**：`append_spaces` 的写入规范；内容不变，仅去行尾空格，属预期行为但需在文档/预设中明示。
4. **未检出项**：没有语义重复段落或时间重叠重复；`exact`（精确匹配）无独立后端输出，故不做精确重复报告。

## 5. 人工抽检结论

- 对 49 条改动逐条核对（原文/输出字符串级对照，可完全复核）：无一条属于“跨条重复字幕被误删”或“语义内容丢失”；
  全部为字符级规则命中或行尾空白规范化。
- 结论：本工具在 CC-BY 开放电影字幕上**解析/编码/批量处理稳定、不删条**；但默认配置会把英文省略号与拖音当作重复压缩，
  属于需要在阶段三预设（如 `safe-clean` / `bilingual-merge`）中显式处理的质量问题，并应以本案例作为预设断言的真实素材依据。
- 对照：正则基线脚本（`bench/baselines/regex_baseline.py`）在同一合成标注集上条目级 Precision 0.7296、Recall 1.0000、
  F1 0.8437，受保护片段被删 32.27%，确定性条目完全一致率仅 27.64%；本工具对应为 Precision 1.0000、Recall 0.9989、
  F1 0.9994、受保护片段被删 0.00%、确定性文件完全一致率 100%（见 `bench/RESULTS.md`）。

## 6. 局限

- 真实素材仅 2 套 4 文件 204 条（CC-BY 开放电影字幕，用户裁决口径）；未做独立人工双复核标注，因此只报告统计与抽检结论，
  不报告真实集 F1。
- 未覆盖中文、日文等其他语种真实字幕（阶段三 15 语词条与多语预设另测）。
- 通用编辑器（Subtitle Edit）手工计时未完成，见 `bench/baselines/subtitle_edit_baseline.md` 状态记录。
