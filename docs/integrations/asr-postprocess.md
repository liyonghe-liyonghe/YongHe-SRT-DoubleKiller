# 集成文档：ASR 后处理（Whisper / faster-whisper 产出 → srtkiller）

适用：把 Whisper / faster-whisper 生成的 SRT 字幕接入 `srtkiller`，自动清理行内复读、相邻重复与时间重叠信号。

> 阶段二（v0.11.0）说明：场景预设在 v0.12.0 提供；当前使用**等价参数**实现 `asr-repeat` 策略，阶段三切换为
> `srtkiller clean --preset asr-repeat`（其余命令结构与退出码契约保持不变）。

## 1. 等价参数（阶段二）

`asr-repeat` 等价口径：行内连续重复保留 2 份 + 连续重复/时间重叠检测开启 + 精确匹配开启，不做符号删除、不叠加自定义规则：

```bash
srtkiller clean ./whisper_out \
  --out out-dir --out-dir ./whisper_out_clean \
  --recursive \
  --keep-repeats 2 \
  --encoding auto \
  --report ./asr-clean-report.json --report-format json
```

- 输入：`./whisper_out` 下的 `.srt`（同时支持 `.ass/.ssa/.vtt/.lrc`；目录递归，忽略隐藏文件与 `_clean` 副本命名）。
- 输出：`./whisper_out_clean/<相对路径>`，默认 `--encoding auto` 写 UTF-8 无 BOM（与 GUI 默认一致）；如需保持原编码用 `--encoding keep`。
- 不覆盖源文件；若确实需要覆盖，显式使用 `--out overwrite`（覆盖前自动备份到 `.fmg_bak/`）。

阶段三切换（v0.12.0 起）：

```bash
srtkiller clean ./whisper_out --out out-dir --out-dir ./whisper_out_clean --preset asr-repeat
```

## 2. 与 faster-whisper 串联（示例）

```python
# transcribe.py（示例，需自行安装 faster-whisper）
from faster_whisper import WhisperModel
model = WhisperModel("small", device="cpu", compute_type="int8")
segments, info = model.transcribe("audio.wav", language="zh", vad_filter=True)
with open("whisper_out/audio.srt", "w", encoding="utf-8") as f:
    for i, seg in enumerate(segments, 1):
        def ts(t):
            ms = int(t * 1000); h, ms = divmod(ms, 3600000); m, ms = divmod(ms, 60000); s, ms = divmod(ms, 1000)
            return f"{h:02d}:{m:02d}:{s:02d},{ms:03d}"
        f.write(f"{i}\n{ts(seg.start)} --> {ts(seg.end)}\n{seg.text.strip()}\n\n")
```

随后执行上节 `srtkiller clean ...`，并校验报告：

```bash
python - <<'PY'
import json
rep = json.load(open("asr-clean-report.json", encoding="utf-8"))
assert rep["summary"]["failed"] == 0, rep["summary"]
print("files:", rep["summary"]["total"],
      "changed_files:", rep["summary"]["changed_files"],
      "changed_entries:", rep["summary"]["changed_entries"])
PY
```

## 3. 预期输出

- 标准输出逐文件一行（`--json` 时输出完整 JSON 文档）：

  ```
  [成功] 另存副本 whisper_out/audio.srt -> whisper_out_clean/audio.srt | entries=42 changed=5 encoding=UTF-8->UTF-8 4.21ms
  clean: files=1 success=1 failed=0 changed_files=1 changed_entries=5 dry_run=false check=false
  ```

- 退出码：`0` 全部成功；`3` 有文件读取/写入失败（看 stderr 与报告 `failed`）；`2` 参数/配置错误。
- 报告 `items[].changed_entries` 为行内压缩实际改动的条目数；`entries` 为条目总数（坏块被解析器跳过时小于块数，并在 `--json` 的 `bad_blocks` 中可见）。

## 4. 回滚与安全

- 副本模式不修改源文件；覆盖模式可用 `.fmg_bak/<文件名>` 还原原始文件。
- 建议在流水线中固定 `--report` 路径并归档，作为本轮 ASR 产物的清理审计记录。

## 5. 可复现验证（本仓库）

```bash
cargo build -p srtkiller-cli --bin srtkiller
python bench/verify_cli_golden.py --gate    # CLI 输出与阶段一无头入口逐字节一致 → CLI-GOLDEN: PASS
```
