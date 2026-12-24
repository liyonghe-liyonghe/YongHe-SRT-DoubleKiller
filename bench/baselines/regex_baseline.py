#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""对照基线：常见正则脚本做法（非本工具实现）。

做法（按常见批处理脚本习惯，刻意保持“朴素”）：
    1. 行内连续重复片段正则压缩：`(.{1,8}?)\\1{2,}` → 保留 1 份（反复直到不再变化）；
    2. 连续重复行去重：相邻条目原文相同则删除后一条；
    3. 整条精确重复删除：全文相同文本只保留首次出现。
不实现时间重叠检测，不改写时间轴与格式结构。

用法：
    python bench/baselines/regex_baseline.py --corpus bench/corpus --out bench/baselines/regex_baseline_results.json
"""
import argparse
import json
import re
import sys
import time
from pathlib import Path

SUPPORTED_EXTS = {".srt", ".ass", ".ssa", ".vtt", ".lrc"}
RE_REPEAT = re.compile(r"(.{1,8}?)\1{2,}")
RE_SRT_TIME = re.compile(r"(\d{2}:\d{2}:\d{2}[,.]\d{3})\s*-->\s*(\d{2}:\d{2}:\d{2}[,.]\d{3})")
RE_VTT_TIME = re.compile(r"(\d{1,2}:\d{2}:\d{2}\.\d{1,3})\s*-->\s*(\d{1,2}:\d{2}:\d{2}\.\d{1,3})")
RE_LRC_LINE = re.compile(r"^((?:\[[0-9]{1,2}:[0-9]{2}(?:\.[0-9]{1,3})?\])+)([\s\S]*)$")


def fmt_from_path(path):
    ext = path.suffix.lower().lstrip(".")
    return ext if ext in ("srt", "ass", "ssa", "vtt", "lrc") else "srt"


def decode_text(data):
    if data.startswith(b"\xef\xbb\xbf"):
        return data[3:].decode("utf-8", errors="replace")
    if data.startswith(b"\xff\xfe"):
        return data[2:].decode("utf-16-le", errors="replace")
    if data.startswith(b"\xfe\xff"):
        return data[2:].decode("utf-16-be", errors="replace")
    try:
        return data.decode("utf-8")
    except UnicodeDecodeError:
        for enc in ("gb18030", "gbk"):
            try:
                return data.decode(enc)
            except UnicodeDecodeError:
                continue
        return data.decode("utf-8", errors="replace")


def parse_entries(text, fmt):
    norm = text.replace("\r\n", "\n").replace("\r", "\n")
    entries = []
    if fmt == "srt":
        for block in re.split(r"\n{2,}", norm.strip()):
            lines = block.split("\n")
            ti = next((i for i, l in enumerate(lines) if RE_SRT_TIME.search(l)), None)
            if ti is None:
                continue
            entries.append("\n".join(lines[ti + 1:]))
    elif fmt == "vtt":
        for block in re.split(r"\n{2,}", norm.strip()):
            lines = block.split("\n")
            if lines[0].startswith("WEBVTT") or lines[0].startswith("NOTE") or lines[0].startswith("STYLE"):
                continue
            ti = next((i for i, l in enumerate(lines) if RE_VTT_TIME.search(l)), None)
            if ti is None:
                continue
            entries.append("\n".join(lines[ti + 1:]))
    elif fmt in ("ass", "ssa"):
        for line in norm.split("\n"):
            if line.lower().startswith("dialogue:"):
                parts = line.split(",", 9)
                if len(parts) >= 10:
                    entries.append(parts[9])
    elif fmt == "lrc":
        for line in norm.split("\n"):
            m = RE_LRC_LINE.match(line)
            if m:
                entries.append(m.group(2))
    return entries


def collapse_inline(line):
    out = line
    for _ in range(50):
        new = RE_REPEAT.sub(r"\1", out)
        if new == out:
            break
        out = new
    return out


def clean_entries(orig):
    after_inline = []
    for t in orig:
        after_inline.append("\n".join(collapse_inline(l) for l in t.split("\n")))
    # 连续重复行去重（基于行内压缩后文本）
    kept_flags = [True] * len(orig)
    for i in range(1, len(orig)):
        if after_inline[i] and after_inline[i] == after_inline[i - 1]:
            kept_flags[i] = False
    # 整条精确重复删除
    seen = set()
    for i in range(len(orig)):
        if not kept_flags[i]:
            continue
        t = after_inline[i]
        if t and t in seen:
            kept_flags[i] = False
        elif t:
            seen.add(t)
    entry_map = []
    output_entries = []
    changed = []
    for i, t in enumerate(orig):
        if kept_flags[i]:
            new_t = after_inline[i]
            entry_map.append(new_t)
            output_entries.append(new_t)
            if new_t != t:
                changed.append(i)
        else:
            entry_map.append(None)
            changed.append(i)
    consec = [
        [i, i + 1]
        for i in range(len(orig) - 1)
        if orig[i] and orig[i] == orig[i + 1]
    ]
    return {
        "output_entries": output_entries,
        "entry_map": entry_map,
        "changed_indices": changed,
        "consecutive_pairs": consec,
        "overlap_pairs": [],
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", default=str(Path(__file__).resolve().parent.parent / "corpus"))
    ap.add_argument("--out", default=str(Path(__file__).resolve().parent / "regex_baseline_results.json"))
    args = ap.parse_args()
    corpus = Path(args.corpus)
    files = []
    for sub in ("synthetic", "real"):
        base = corpus / sub
        if not base.exists():
            continue
        for p in sorted(base.rglob("*")):
            if p.is_file() and p.suffix.lower() in SUPPORTED_EXTS:
                files.append(p)
    results = []
    for p in files:
        t0 = time.time()
        data = p.read_bytes()
        text = decode_text(data)
        fmt = fmt_from_path(p)
        orig = parse_entries(text, fmt)
        res = clean_entries(orig)
        res["elapsed_ms"] = round((time.time() - t0) * 1000.0, 2)
        res["input"] = p.as_posix()
        res["entries"] = len(orig)
        results.append(res)
    out = {"baseline": "regex_baseline", "version": "naive-script-v1", "files": results}
    Path(args.out).write_text(json.dumps(out, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"regex_baseline: {len(results)} files -> {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
