# bench/corpus 语料许可登记（LICENSES）

本文件逐类、逐文件登记 `bench/corpus/` 下全部语料的来源与许可，供 benchmark 复现与合规审计。

## 一、合成语料（`synthetic/`）

- 来源：由 `bench/generate_corpus.py` 在本仓库内程序化生成（固定随机种子 `20261224`，确定性产出）；
  文本内容为原创构造，不含任何第三方版权素材。
- 许可：随本仓库以 MIT 许可发布，仅用于测试与基准评测。
- 覆盖：8 类（asr-repeat、translation-qa、bilingual-merge、short-drama、encoding-matrix、formats、
  clean-control、edge），5 种格式（srt、ass、ssa、vtt、lrc），6 种编码（UTF-8、UTF-8-BOM、UTF-16LE、
  UTF-16BE、GB18030、GBK）× LF / CRLF。
- 逐文件清单：见 `bench/corpus/manifest.json` 的 `files`（`source = synthetic`）。

## 二、真实素材（`real/`）

仅采用用户裁决口径（2026-12-24）：**只用 CC-BY 开放电影字幕**；不使用版权不明字幕、公共领域音频
Whisper 产出或用户自有素材。每套素材含 `source.json` 记录来源与署名。

| 套 | 文件 | 来源片目 | 许可 | 署名 | 来源页面 | 下载日期 | 条目数 |
|---|---|---|---|---|---|---|---|
| 1 | `real/sintel-open-movie/sintel_en.srt` | Sintel（Blender Open Movie） | CC-BY 3.0 | Sintel © copyright Blender Foundation \| durian.blender.org | https://durian.blender.org/download/ | 2026-12-24 | 26 |
| 1 | `real/sintel-open-movie/sintel_de.srt` | Sintel（Blender Open Movie） | CC-BY 3.0 | Sintel © copyright Blender Foundation \| durian.blender.org | https://durian.blender.org/download/ | 2026-12-24 | 26 |
| 2 | `real/tears-of-steel-open-movie/TOS-en.srt` | Tears of Steel（Blender Open Movie） | CC-BY 3.0 | Tears of Steel © copyright Blender Foundation \| mango.blender.org | https://mango.blender.org/download/ | 2026-12-24 | 76 |
| 2 | `real/tears-of-steel-open-movie/TOS-de.srt` | Tears of Steel（Blender Open Movie） | CC-BY 3.0 | Tears of Steel © copyright Blender Foundation \| mango.blender.org | https://mango.blender.org/download/ | 2026-12-24 | 76 |

- 许可说明：Sintel 与 Tears of Steel 为 Blender Foundation 开源电影（CC-BY 3.0）；上表字幕文件取自两部
  影片官方下载页列出的 `.srt` 字幕链接，原样入库、未作改写。
- 许可全文：https://creativecommons.org/licenses/by/3.0/
- 全部真实文件均在 `bench/corpus/manifest.json` 中有 `source = real` 记录，并含 `license_info`。

## 三、使用边界

- `synthetic/` 与 `real/` 仅用于本仓库 benchmark、测试与案例文档；如需再分发真实字幕，请保留上表署名、
  许可链接与来源页面。
- 不使用未登记来源的字幕；新增真实素材必须先补 `source.json` 并在本表逐文件登记。
