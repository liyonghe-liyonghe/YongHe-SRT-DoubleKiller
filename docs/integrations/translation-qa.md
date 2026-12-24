# 集成文档：翻译 QA 门禁（本地脚本 / CI 使用 `scan` 与 `clean --check`）

适用：字幕翻译（机翻/人工译后）入库前做重复内容门禁：用 `srtkiller scan --json` 看明细，用 `srtkiller clean --check`
拿退出码；不修改任何文件，纯本地、零联网。

## 1. 退出码用法

| 命令 | 退出码 0 | 退出码 1 | 退出码 2 | 退出码 3 |
|---|---|---|---|---|
| `srtkiller clean <输入...> --out copy --check` | 无需清理 | 存在需清理条目 | 用法/配置错误 | I/O 或部分文件失败 |
| `srtkiller scan <输入...> --json` | 扫描完成 | —（不返回 1） | 用法/配置错误 | 扫描中有文件失败 |

`--check` 与 `--dry-run` 均不写入、不备份、不建副本；`--check` 额外以退出码 `1` 表达“需要处理”。

## 2. 最小本地脚本示例（Python）

```python
#!/usr/bin/env python3
"""字幕入库前门禁：返回 0 通过；1 需清理；2/3 配置或 I/O 错误。"""
import json, subprocess, sys

inputs = sys.argv[1:] or ["translated/"]
p = subprocess.run(
    ["srtkiller", "scan", *inputs, "--recursive", "--json"],
    capture_output=True, text=True, encoding="utf-8",
)
if p.returncode not in (0, 3):
    print("scan 用法/配置错误:", p.stderr.strip(), file=sys.stderr); sys.exit(p.returncode)
doc = json.loads(p.stdout)
print("scan summary:", doc["summary"])
if p.returncode == 3:
    print("存在扫描失败文件，按 CI 策略阻断", file=sys.stderr); sys.exit(3)

# 门禁：有需清理内容即失败（退出码 1）
c = subprocess.run(
    ["srtkiller", "clean", *inputs, "--out", "copy", "--check", "--quiet"],
    capture_output=True, text=True, encoding="utf-8",
)
if c.returncode == 1:
    print("发现可清理重复内容（未改写任何文件）；请先清理后重新提交", file=sys.stderr)
    sys.exit(1)
if c.returncode != 0:
    print(c.stderr.strip(), file=sys.stderr); sys.exit(c.returncode)
print("QA 通过：无需清理")
sys.exit(0)
```

## 3. CI 配置示例（GitHub Actions 片段）

```yaml
- name: Build srtkiller
  run: cargo build -p srtkiller-cli --bin srtkiller --release

- name: Subtitle duplicate gate
  run: |
    ./target/release/srtkiller clean subtitles/ --out copy --check --quiet \
      --report subtitles-qa.json --report-format json
  # 退出码 1 表示存在可清理重复内容（门禁失败）；0 通过；2/3 错误
```

- 若希望把结果归档，`--report subtitles-qa.json` 会同时记录 `summary` 与逐文件明细；门禁失败时报告仍会写出（dry-run/check 合法）。
- 机翻常见“重复行动号召/重复整句”可先看 `scan --json` 的 `changed_entries`、`consecutives`、`overlaps` 三项定位文件与条数。

## 4. 可选：自动清理后再校验

```bash
# 生成副本目录，保留译文原稿不动
srtkiller clean translated/ --out out-dir --out-dir translated_clean --recursive \
  --report translated-clean.csv --report-format csv
# 对清理后的目录复查（应为退出码 0）
srtkiller clean translated_clean/ --out copy --check --quiet
```

CSV 报告与 GUI 批量报告同源（UTF-8 带 BOM、CRLF、表头 `文件路径,操作,结果,说明`），可直接导入表格审阅。

## 5. 口径说明

- 阶段二（v0.11.0）可用 `--keep-repeats`、`--no-time-overlap`、`--no-consecutive` 等规则参数调整策略；场景预设（如 `bilingual-merge`、`safe-clean`）在 v0.12.0 提供。
- `clean --check` 只考核规则可判定的重复（行内连续重复压缩、连续重复与时间重叠检测信号）；语义近似重复不在口径内。
