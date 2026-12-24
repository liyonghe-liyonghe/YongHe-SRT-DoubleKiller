#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""阶段一 benchmark 执行入口：一键复现合成语料与真实素材上的清理/检测指标，产出结果 JSON 与 RESULTS.md。

用法：
    python bench/run_benchmark.py           # 运行并产出 bench/results/<版本>-<日期>.json 与 bench/RESULTS.md
    python bench/run_benchmark.py --gate    # 额外按出口闸门阈值判定，未达标返回非零退出码

口径（见 RESULTS.md「指标口径」）：
    - 条目级变更检出：期望变更集合（expected.changed_indices） vs 工具实际改动条目集合（changed_indices）；
    - 期望文本完全一致率：工具输出条目文本序列与期望条目文本序列逐条完全相等；
    - 误改率：clean-control 组被改动（含删除）条目占比；
    - 受保护片段被删比例：标注应保留片段字符中未在结果条目内出现的字符占比；
    - 连续重复 / 时间重叠：工具返回的 pair 集合与标注集合逐对比较；
    - 耗时：工具单文件 elapsed_ms 汇总 + 整批挂钟耗时 + 冷启动；峰值内存优先用 psutil 采集。
"""
import argparse
import datetime
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
REPO_ROOT = BENCH_DIR.parent
CORPUS_DIR = BENCH_DIR / "corpus"
EXPECTED_DIR = CORPUS_DIR / "expected"
RESULTS_DIR = BENCH_DIR / "results"
BASELINES_DIR = BENCH_DIR / "baselines"

THRESHOLDS = {
    "min_files": 60,
    "min_entries": 3000,
    "categories": 8,
    "formats": 5,
    "encodings": 6,
    "real_sets_min": 2,
    "recall_asr_short_drama": 0.95,
    "precision_asr_short_drama": 0.98,
    "clean_control_modified": 0,
    "deterministic_exact_match": 1.0,
}


def find_exe():
    # v0.11.0 起 Cargo workspace 化：构建产物统一落在仓库根 target/；保留旧路径兜底
    cands = [
        REPO_ROOT / "target" / "debug" / "examples" / "headless_clean.exe",
        REPO_ROOT / "target" / "debug" / "examples" / "headless_clean",
        REPO_ROOT / "src-tauri" / "target" / "debug" / "examples" / "headless_clean.exe",
        REPO_ROOT / "src-tauri" / "target" / "debug" / "examples" / "headless_clean",
    ]
    for c in cands:
        if c.exists():
            return c
    print("[bench] headless_clean 未构建，执行 cargo build -p yonghe-srt-doublekiller --example headless_clean ...", flush=True)
    subprocess.run(
        ["cargo", "build", "-p", "yonghe-srt-doublekiller", "--example", "headless_clean"],
        cwd=str(REPO_ROOT),
        check=True,
    )
    for c in cands:
        if c.exists():
            return c
    raise RuntimeError("headless_clean 构建后仍未找到可执行文件")


def run_tool(exe, corpus_dir, out_dir):
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(exe), str(corpus_dir), "--out-dir", str(out_dir), "--recursive", "--json"],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    wall = time.perf_counter() - t0
    if proc.returncode != 0:
        print(proc.stderr[-2000:], file=sys.stderr)
        raise RuntimeError(f"headless_clean failed rc={proc.returncode}")
    data = json.loads(proc.stdout)
    return data, wall


def normalize_tool_files(tool_files):
    out = []
    for f in tool_files:
        out.append({
            "input_path": f["input"].replace("\\", "/"),
            "name": Path(f["input"]).name,
            "format": f["format"],
            "encoding_in": f["encoding_in"],
            "encoding_out": f["encoding_out"],
            "entries": f["entries"],
            "changed_indices": sorted(f.get("changed_indices", [])),
            "output_entries": f.get("output_entries", []),
            "entry_map": f.get("output_entries", []),
            "consecutive_pairs": sorted(f.get("consecutive_pairs", [])),
            "overlap_pairs": sorted(f.get("overlap_pairs", [])),
            "bad_blocks": f.get("bad_blocks", 0),
            "fallback_used": f.get("fallback_used", False),
            "long_line_skips": f.get("long_line_skips", 0),
            "elapsed_ms": f.get("elapsed_ms", 0.0),
        })
    return out


def run_baseline(corpus_dir, out_path):
    script = BASELINES_DIR / "regex_baseline.py"
    subprocess.run(
        [sys.executable, str(script), "--corpus", str(corpus_dir), "--out", str(out_path)],
        check=True,
    )
    data = json.loads(Path(out_path).read_text(encoding="utf-8"))
    files = []
    for f in data["files"]:
        files.append({
            "input_path": f["input"].replace("\\", "/"),
            "name": Path(f["input"]).name,
            "entries": f.get("entries", 0),
            "changed_indices": sorted(f.get("changed_indices", [])),
            "output_entries": f.get("output_entries", []),
            "entry_map": f.get("entry_map", []),
            "consecutive_pairs": sorted(f.get("consecutive_pairs", [])),
            "overlap_pairs": [],
            "elapsed_ms": f.get("elapsed_ms", 0.0),
        })
    return files


def levenshtein(a, b, cap=None):
    if a == b:
        return 0
    if len(a) < len(b):
        a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a, 1):
        cur = [i]
        for j, cb in enumerate(b, 1):
            cost = 0 if ca == cb else 1
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + cost))
        prev = cur
    return prev[-1]


def frac(n, d):
    return (n / d) if d else 0.0


def prf(tp, fp, fn):
    p = frac(tp, tp + fp)
    r = frac(tp, tp + fn)
    f1 = (2 * p * r / (p + r)) if (p + r) > 0 else 0.0
    return {"precision": round(p, 6), "recall": round(r, 6), "f1": round(f1, 6),
            "tp": tp, "fp": fp, "fn": fn}


def eval_runner(files, expected_map, mode):
    """对一组 runner 结果（tool 或 baseline）在合成标注集上计算指标。mode 仅用于标记。

    返回 (per_category, overall, deterministic, pairs, encoding, control, known_misses, exact_detail)
    """
    per_cat = {}
    overall_tp = overall_fp = overall_fn = 0
    det_files = det_exact_files = 0
    det_entries = det_match_entries = 0
    det_edit_sum = 0.0
    det_edit_chars = 0
    protected_total = protected_lost = 0
    pair_stats = {"consecutive": {"tp": 0, "fp": 0, "fn": 0}, "overlap": {"tp": 0, "fp": 0, "fn": 0}}
    enc_checked = enc_ok = 0
    enc_out_checked = enc_out_ok = 0
    control = {"files": 0, "entries": 0, "modified_entries": 0, "modified_files": 0,
               "protected_total_chars": 0, "protected_lost_chars": 0}
    known_misses = []
    exact_detail = []

    for f in files:
        name = f["name"]
        e = expected_map.get(name)
        if not e:
            continue
        cat = e["category"]
        st = per_cat.setdefault(cat, {"files": 0, "entries": 0, "tp": 0, "fp": 0, "fn": 0})
        st["files"] += 1
        st["entries"] += e["entries"]
        exp_changed = set(e["changed_indices"])
        got_changed = set(f["changed_indices"])
        tp = len(exp_changed & got_changed)
        fp = len(got_changed - exp_changed)
        fn = len(exp_changed - got_changed)
        st["tp"] += tp
        st["fp"] += fp
        st["fn"] += fn
        overall_tp += tp
        overall_fp += fp
        overall_fn += fn

        # 受保护片段
        entry_map = f.get("entry_map") or []
        for pf in e.get("protected_fragments", []):
            idx = pf["entry"]
            text = pf["text"]
            protected_total += len(text)
            actual = entry_map[idx] if 0 <= idx < len(entry_map) else None
            if actual is None or text not in actual:
                protected_lost += len(text)

        # 连续重复 / 时间重叠 pair 对比
        if mode == "tool":
            exp_c = sorted(tuple(x) for x in e.get("consecutive_pairs", []))
            got_c = sorted(tuple(x) for x in f.get("consecutive_pairs", []))
            pair_stats["consecutive"]["tp"] += len(set(exp_c) & set(got_c))
            pair_stats["consecutive"]["fp"] += len(set(got_c) - set(exp_c))
            pair_stats["consecutive"]["fn"] += len(set(exp_c) - set(got_c))
            exp_o = sorted(tuple(x) for x in e.get("overlap_pairs", []))
            got_o = sorted(tuple(x) for x in f.get("overlap_pairs", []))
            pair_stats["overlap"]["tp"] += len(set(exp_o) & set(got_o))
            pair_stats["overlap"]["fp"] += len(set(got_o) - set(exp_o))
            pair_stats["overlap"]["fn"] += len(set(exp_o) - set(got_o))
            if cat == "encoding-matrix":
                enc_checked += 1
                if f.get("encoding_in") == e.get("encoding_in_expected"):
                    enc_ok += 1
                enc_out_checked += 1
                if f.get("encoding_out") == e.get("encoding_out_expected"):
                    enc_out_ok += 1
        else:
            # baseline 没有 overlap 检测；不纳入 overlap 指标
            exp_c = sorted(tuple(x) for x in e.get("consecutive_pairs", []))
            got_c = sorted(tuple(x) for x in f.get("consecutive_pairs", []))
            pair_stats["consecutive"]["tp"] += len(set(exp_c) & set(got_c))
            pair_stats["consecutive"]["fp"] += len(set(got_c) - set(exp_c))
            pair_stats["consecutive"]["fn"] += len(set(exp_c) - set(got_c))

        is_det = bool(e.get("deterministic", True))
        out_entries = f["output_entries"]
        exp_entries = e["expected_entries"]
        exact = out_entries == exp_entries
        if is_det:
            det_files += 1
            det_entries += len(exp_entries)
            if exact:
                det_exact_files += 1
                det_match_entries += len(exp_entries)
            else:
                n = min(len(out_entries), len(exp_entries))
                det_match_entries += sum(1 for i in range(n) if out_entries[i] == exp_entries[i])
                if len(out_entries) != len(exp_entries):
                    det_edit_sum += sum(len(x) for x in exp_entries)
                    det_edit_chars += sum(len(x) for x in exp_entries)
                else:
                    a = "\n".join(exp_entries)
                    b = "\n".join(out_entries)
                    det_edit_sum += levenshtein(a, b)
                    det_edit_chars += max(len(a), len(b))
                if mode == "tool":
                    exact_detail.append({
                        "file": e["file"],
                        "expected_entries": len(exp_entries),
                        "actual_entries": len(out_entries),
                        "matched_entries": sum(1 for i in range(min(len(out_entries), len(exp_entries)))
                                               if out_entries[i] == exp_entries[i]),
                        "expected_changed": len(exp_changed),
                        "actual_changed": len(got_changed),
                    })
        else:
            if not exact or exp_changed != got_changed:
                known_misses.append({
                    "file": e["file"],
                    "expected_entries": exp_entries,
                    "actual_entries": out_entries,
                    "expected_changed": sorted(exp_changed),
                    "actual_changed": sorted(got_changed),
                    "note": e.get("notes", ""),
                })

        if cat == "clean-control":
            control["files"] += 1
            control["entries"] += e["entries"]
            mod = len(got_changed)
            control["modified_entries"] += mod
            if mod > 0:
                control["modified_files"] += 1
            control["protected_total_chars"] += sum(len(x) for x in e["expected_entries"])
            lost_chars = 0
            for i, exp_t in enumerate(e["expected_entries"]):
                actual = entry_map[i] if i < len(entry_map) else None
                if actual != exp_t:
                    lost_chars += len(exp_t)
            control["protected_lost_chars"] += lost_chars

    cats = {}
    for cat, st in per_cat.items():
        cats[cat] = {
            "files": st["files"],
            "entries": st["entries"],
            **prf(st["tp"], st["fp"], st["fn"]),
        }
    overall = prf(overall_tp, overall_fp, overall_fn)
    deterministic = {
        "files": det_files,
        "exact_match_files": det_exact_files,
        "file_exact_match_rate": round(frac(det_exact_files, det_files), 6),
        "entries": det_entries,
        "matched_entries": det_match_entries,
        "entry_exact_match_rate": round(frac(det_match_entries, det_entries), 6),
        "sum_edit_distance": int(det_edit_sum),
        "sum_compared_chars": int(det_edit_chars),
        "normalized_edit_distance": round(frac(det_edit_sum, det_edit_chars), 6),
    }
    pairs = {k: prf(v["tp"], v["fp"], v["fn"]) for k, v in pair_stats.items()}
    protected = {
        "total_chars": protected_total,
        "lost_chars": protected_lost,
        "lost_ratio": round(frac(protected_lost, protected_total), 6),
    }
    control["modified_ratio"] = round(frac(control["modified_entries"], control["entries"]), 6)
    encoding = {
        "in_checked": enc_checked,
        "in_matched": enc_ok,
        "out_checked": enc_out_checked,
        "out_matched": enc_out_ok,
    }
    return {
        "per_category": cats,
        "overall": overall,
        "deterministic": deterministic,
        "pairs": pairs,
        "protected": protected,
        "control": control,
        "encoding": encoding,
        "known_misses": known_misses,
        "exact_detail": exact_detail,
    }


def real_stats(files, expected_map):
    out = []
    for f in files:
        e = expected_map.get(f["name"])
        is_real = "real/" in f["input_path"] or e is None
        if not is_real:
            continue
        out.append({
            "file": f["input_path"].split("/corpus/", 1)[-1] if "/corpus/" in f["input_path"] else f["input_path"],
            "entries": f.get("entries", 0),
            "changed_entries": len(f.get("changed_indices", [])),
            "changed_ratio": round(frac(len(f.get("changed_indices", [])), f.get("entries", 0)), 6),
            "consecutive_pairs": len(f.get("consecutive_pairs", [])),
            "overlap_pairs": len(f.get("overlap_pairs", [])),
            "encoding_in": f.get("encoding_in"),
            "encoding_out": f.get("encoding_out"),
            "elapsed_ms": f.get("elapsed_ms", 0.0),
        })
    return out


def machine_info():
    info = {
        "platform": platform.platform(),
        "machine": platform.machine(),
        "processor": platform.processor(),
        "cpu_count": os.cpu_count(),
        "python": platform.python_version(),
    }
    try:
        import psutil  # type: ignore
        vm = psutil.virtual_memory()
        info["ram_total_gb"] = round(vm.total / (1024 ** 3), 1)
        info["psutil"] = psutil.__version__
    except Exception:  # noqa: BLE001
        info["ram_total_gb"] = None
        info["psutil"] = None
    return info


def read_version():
    try:
        return json.loads((REPO_ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    except Exception:  # noqa: BLE001
        return "unknown"


def fmt_pct(x):
    return f"{x * 100:.2f}%"


def build_results_md(doc):
    lines = []
    ap = lines.append
    ap("# 效果基准结果（Benchmark RESULTS）")
    ap("")
    ap(f"- 生成时间：{doc['meta']['date']}（UTC）")
    ap(f"- 被测版本：v{doc['meta']['tool_version']}（无头入口 `src-tauri/examples/headless_clean.rs`，复用 `core::process` 与 GUI 默认 `Config`）")
    ap(f"- 语料种子：{doc['meta']['seed']}（`bench/generate_corpus.py` 确定性生成）")
    m = doc["meta"]["machine"]
    ap(f"- 机器：{m['platform']}｜CPU {m['processor'] or m['machine']}（{m['cpu_count']} 线程）｜内存 {m['ram_total_gb']} GB｜Python {m['python']}")
    ap(f"- 复现：`python bench/run_benchmark.py`（`--gate` 启用闸门退出码）")
    ap("")
    ap("## 1. 语料构成")
    ap("")
    cs = doc["corpus"]
    ap(f"- 合成语料：{cs['synthetic_files']} 个文件、{cs['synthetic_entries']} 条目；分类 {len(cs['categories'])}（{', '.join(cs['categories'])}）；格式 {len(cs['formats'])}（{', '.join(cs['formats'])}）；编码 {len(cs['encodings'])}（{', '.join(cs['encodings'])}）")
    ap(f"- 真实素材：{cs['real_files']} 个文件、{len(cs['real_sets'])} 套（{', '.join(cs['real_sets'])}），全部为 CC-BY 开放电影字幕，逐文件登记见 `bench/corpus/LICENSES.md` 与 `bench/corpus/real/*/source.json`")
    ap("")
    ap("## 2. 工具结果（合成标注集）")
    ap("")
    ap("### 2.1 条目级变更检出（期望改动条目 vs 实际改动条目）")
    ap("")
    ap("| 分类 | 文件 | 条目 | Precision | Recall | F1 | TP | FP | FN |")
    ap("|---|---|---|---|---|---|---|---|---|")
    for cat, st in doc["tool"]["synthetic"]["per_category"].items():
        ap(f"| {cat} | {st['files']} | {st['entries']} | {st['precision']:.4f} | {st['recall']:.4f} | {st['f1']:.4f} | {st['tp']} | {st['fp']} | {st['fn']} |")
    ov = doc["tool"]["synthetic"]["overall"]
    ap(f"| **合计** | - | - | **{ov['precision']:.4f}** | **{ov['recall']:.4f}** | **{ov['f1']:.4f}** | {ov['tp']} | {ov['fp']} | {ov['fn']} |")
    ap("")
    ap("### 2.2 输出正确性")
    ap("")
    de = doc["tool"]["synthetic"]["deterministic"]
    ap(f"- 确定性文件期望文本完全一致率：{de['exact_match_files']}/{de['files']} = {fmt_pct(de['file_exact_match_rate'])}（条目级 {de['matched_entries']}/{de['entries']} = {fmt_pct(de['entry_exact_match_rate'])}）")
    ap(f"- 字符编辑距离（归一化，0 为完全一致）：{de['normalized_edit_distance']:.6f}（{de['sum_edit_distance']} / {de['sum_compared_chars']} 字符）")
    ap(f"- 受保护片段被删比例：{fmt_pct(doc['tool']['synthetic']['protected']['lost_ratio'])}（{doc['tool']['synthetic']['protected']['lost_chars']} / {doc['tool']['synthetic']['protected']['total_chars']} 字符）")
    ctl = doc["tool"]["synthetic"]["control"]
    ap(f"- clean-control 误改：改动条目 {ctl['modified_entries']} / {ctl['entries']}（{fmt_pct(ctl['modified_ratio'])}），受影响文件 {ctl['modified_files']} / {ctl['files']}，受保护字符丢失 {ctl['protected_lost_chars']} / {ctl['protected_total_chars']}")
    ap("")
    ap("### 2.3 检测信号（连续重复 / 时间重叠 pair 级）")
    ap("")
    ap("| 信号 | Precision | Recall | F1 | TP | FP | FN |")
    ap("|---|---|---|---|---|---|---|")
    for k in ("consecutive", "overlap"):
        st = doc["tool"]["synthetic"]["pairs"][k]
        ap(f"| {k} | {st['precision']:.4f} | {st['recall']:.4f} | {st['f1']:.4f} | {st['tp']} | {st['fp']} | {st['fn']} |")
    ap("")
    enc = doc["tool"]["synthetic"]["encoding"]
    ap(f"- 编码判定：输入编码命中 {enc['in_matched']}/{enc['in_checked']}，默认输出编码 UTF-8 命中 {enc['out_matched']}/{enc['out_checked']}")
    ap("")
    ap("### 2.4 已知漏压（非确定性样例，不计入确定性闸门）")
    ap("")
    if doc["tool"]["synthetic"]["known_misses"]:
        for km in doc["tool"]["synthetic"]["known_misses"]:
            ap(f"- `{km['file']}`：期望 `{km['expected_entries']}`，实际 `{km['actual_entries']}`；{km['note']}")
    else:
        ap("- 无")
    ap("")
    ap("## 3. 对照基线（`bench/baselines/regex_baseline.py`，常见正则脚本做法）")
    ap("")
    bl = doc["baseline"]["synthetic"]
    ap("| 分类 | Precision | Recall | F1 | TP | FP | FN |")
    ap("|---|---|---|---|---|---|---|")
    for cat, st in bl["per_category"].items():
        ap(f"| {cat} | {st['precision']:.4f} | {st['recall']:.4f} | {st['f1']:.4f} | {st['tp']} | {st['fp']} | {st['fn']} |")
    bo = bl["overall"]
    ap(f"| **合计** | **{bo['precision']:.4f}** | **{bo['recall']:.4f}** | **{bo['f1']:.4f}** | {bo['tp']} | {bo['fp']} | {bo['fn']} |")
    ap("")
    bd = bl["deterministic"]
    bc = bl["control"]
    ap(f"- 基线确定性条目完全一致率：{fmt_pct(bd['entry_exact_match_rate'])}（{bd['matched_entries']}/{bd['entries']}）；clean-control 误改 {bc['modified_entries']} / {bc['entries']}（{fmt_pct(bc['modified_ratio'])}）；受保护片段被删 {fmt_pct(bl['protected']['lost_ratio'])}")
    ap("- 基线规则：行内重复片段保留 1 份（本工具保留 2 份）+ 连续重复行整条删除 + 全文精确重复整条删除；无时间重叠检测。基线不解析格式语义（直接按文本块切条目），故在格式/编码/边界类目上会放大误伤。")
    ap("")
    ap("## 4. 真实素材（CC-BY 开放电影字幕，无人工标注 · 仅报告统计与鲁棒性）")
    ap("")
    ap("| 文件 | 条目 | 改动条目 | 改动占比 | 连续重复 pair | 时间重叠 pair | 输入编码 | 输出编码 | 耗时 ms |")
    ap("|---|---|---|---|---|---|---|---|---|")
    for r in doc["tool"]["real"]["files"]:
        ap(f"| {r['file']} | {r['entries']} | {r['changed_entries']} | {fmt_pct(r['changed_ratio'])} | {r['consecutive_pairs']} | {r['overlap_pairs']} | {r['encoding_in']} | {r['encoding_out']} | {r['elapsed_ms']:.2f} |")
    ap("")
    real_rows = doc["tool"]["real"]["files"]
    real_entries_total = sum(r["entries"] for r in real_rows)
    real_changed_total = sum(r["changed_entries"] for r in real_rows)
    ap(f"- 真实素材集尚未做人工双复核标注，因此不计入 Precision/Recall/F1；仅用于验证解析、编码、鲁棒性与吞吐。真实文本暴露的行为：{len(real_rows)} 个文件共 {real_entries_total} 条目中 {real_changed_total} 条被改动，绝大多数为英文省略号 `...` 被行内压缩为 `..`、长音重复被压缩（如 `Whoaaa!`→`Whoaa!`、`Nooooo!`→`Noo!`、`RAAAAAAAAH!`→`RAAH!`）以及行尾空白清理；这些属于默认配置下的规则可判定改动，但提示阶段三预设设计需要评估标点/拟声词保护策略（见 `docs/cases/` 两篇案例记录）。")
    ap("")
    ap("## 5. 性能与资源")
    ap("")
    tm = doc["tool"]["timing"]
    ap(f"- 合成集整批挂钟耗时：{tm['synthetic_wall_ms']:.1f} ms；单文件 elapsed 合计 {tm['synthetic_elapsed_sum_ms']:.1f} ms；冷启动 {tm['cold_start_ms']:.1f} ms")
    ap(f"- 吞吐：{tm['files_per_sec']:.1f} 文件/秒，{tm['entries_per_sec']:.0f} 条目/秒（合成集）")
    ap(f"- 峰值内存（psutil，若可用）：{tm['peak_memory_mb']}")
    ap("")
    ap("## 6. 出口闸门判定")
    ap("")
    ap("| 检查项 | 实测 | 阈值 | 结果 |")
    ap("|---|---|---|---|")
    for chk in doc["gate"]["checks"]:
        ap(f"| {chk['name']} | {chk['value']} | {chk['threshold']} | {'PASS' if chk['pass'] else 'FAIL'} |")
    ap("")
    ap(f"**BENCH-GATE: {'PASS' if doc['gate']['passed'] else 'FAIL'}**")
    ap("")
    ap("## 7. 指标口径与局限")
    ap("")
    ap("- **条目级变更检出**：期望改动集合由生成器按标注意图直接给出；工具实际改动集合来自无头入口 `output_entries` 与原始条目的逐条比对（写入阶段会清除行尾空格，故不依赖 `changed_count` 的中间计数）。")
    ap("- **期望文本完全一致率**：确定性样例（全部 category 除显式标注 `deterministic=false` 的已知漏压样例外）逐条比对输出条目文本；`edge-09-known-miss` 单列为已知实现缺陷（前缀含同名子串时后缀数组相邻 LCP 被掩盖导致漏压），不计入闸门，留待后续版本先补失败用例再最小修复。")
    ap("- **检测信号**：仅考核后端实际输出的连续重复（`detect_consecutive`）与时间重叠（`detect_time_overlap`）pair 集合；配置项 `exact`（精确匹配）在当前后端无独立输出，纳入阶段二 CLI 报告时再补。")
    ap("- **语义近似重复不纳入**：本口径只考核规则可判定的重复；语义近似（改写、近义复述）不在 v0.10.0 口径内。")
    ap("- **真实素材限制**：仅 CC-BY 开放电影字幕，2 套 4 文件 204 条目；无独立人工双复核标注，故只报告统计，不报告 F1。")
    ap("- **通用编辑器对照**：见 `bench/baselines/subtitle_edit_baseline.md`。")
    ap("")
    return "\n".join(lines) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gate", action="store_true", help="按出口闸门阈值判定，未达标返回非零退出码")
    ap.add_argument("--skip-run", action="store_true", help="仅重算已有结果（调试用，需已存在 tool/baseline 结果文件）")
    args = ap.parse_args()

    manifest = json.loads((CORPUS_DIR / "manifest.json").read_text(encoding="utf-8"))
    expected_map = {}
    for p in sorted(EXPECTED_DIR.glob("*.json")):
        e = json.loads(p.read_text(encoding="utf-8"))
        expected_map[Path(e["file"]).name] = e

    exe = find_exe()
    tmp_root = Path(tempfile.mkdtemp(prefix="srt_bench_"))
    out_dir = tmp_root / "clean_out"
    try:
        tool_raw, tool_wall = run_tool(exe, CORPUS_DIR, out_dir)
        tool_files = normalize_tool_files(tool_raw["files"])
        base_json = tmp_root / "regex_baseline_results.json"
        base_files = run_baseline(CORPUS_DIR, base_json)

        # 冷启动测量：单文件单进程
        sample = next((CORPUS_DIR / "synthetic" / "asr-repeat").glob("*.srt"))
        t0 = time.perf_counter()
        subprocess.run(
            [str(exe), str(sample), "--out-dir", str(tmp_root / "cold"), "--json"],
            capture_output=True, text=True, encoding="utf-8", errors="replace", check=True,
        )
        cold_start_ms = (time.perf_counter() - t0) * 1000.0

        # 峰值内存（psutil 可用时采样子进程）
        peak_mem_mb = None
        try:
            import psutil  # type: ignore
            proc = subprocess.Popen(
                [str(exe), str(CORPUS_DIR), "--out-dir", str(tmp_root / "mem_out"), "--recursive", "--json"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
            p = psutil.Process(proc.pid)
            peak = 0
            while proc.poll() is None:
                try:
                    peak = max(peak, p.memory_info().rss)
                except Exception:  # noqa: BLE001
                    break
                time.sleep(0.01)
            proc.wait()
            peak_mem_mb = round(peak / (1024 ** 2), 1)
        except Exception:  # noqa: BLE001
            peak_mem_mb = None
    finally:
        shutil.rmtree(tmp_root, ignore_errors=True)

    synth_tool = [f for f in tool_files if "/synthetic/" in f["input_path"] or f["name"] in expected_map]
    synth_names = {f["name"] for f in synth_tool}
    real_tool = [f for f in tool_files if f["name"] not in synth_names]
    synth_base = [f for f in base_files if f["name"] in expected_map]
    real_base = [f for f in base_files if f["name"] not in expected_map]

    tool_eval = eval_runner(synth_tool, expected_map, "tool")
    base_eval = eval_runner(synth_base, expected_map, "baseline")

    synth_elapsed_sum = sum(f["elapsed_ms"] for f in synth_tool)
    n_synth = len(synth_tool)
    entries_synth = sum(f["entries"] for f in synth_tool)
    timing = {
        "synthetic_wall_ms": round(tool_wall * 1000.0, 1),
        "synthetic_elapsed_sum_ms": round(synth_elapsed_sum, 1),
        "cold_start_ms": round(cold_start_ms, 2),
        "files_per_sec": round(frac(n_synth, tool_wall), 1),
        "entries_per_sec": round(frac(entries_synth, tool_wall), 0),
        "peak_memory_mb": peak_mem_mb,
    }

    # 语料统计与闸门
    cs = manifest["summary"]
    real_files = [f for f in manifest["files"] if f["source"] == "real"]
    real_sets = sorted({f.get("set_dir") for f in real_files})
    real_license_ok = all((f.get("license_info") or {}).get("license") not in (None, "", "UNKNOWN") for f in real_files)

    checks = []

    def add_check(name, value, threshold, ok):
        checks.append({"name": name, "value": value, "threshold": threshold, "pass": bool(ok)})

    add_check("语料文件数 ≥ 60", cs["synthetic_files"], ">= 60", cs["synthetic_files"] >= THRESHOLDS["min_files"])
    add_check("语料条目数 ≥ 3000", cs["synthetic_entries"], ">= 3000", cs["synthetic_entries"] >= THRESHOLDS["min_entries"])
    add_check("类别覆盖 = 8", len(cs["categories"]), "= 8", len(cs["categories"]) == THRESHOLDS["categories"])
    add_check("格式覆盖 = 5", len(cs["formats"]), "= 5", len(cs["formats"]) == THRESHOLDS["formats"])
    add_check("编码覆盖 = 6", len(cs["encodings"]), "= 6", len(cs["encodings"]) == THRESHOLDS["encodings"])
    add_check("真实素材套数 ≥ 2", len(real_sets), ">= 2", len(real_sets) >= THRESHOLDS["real_sets_min"])
    add_check("真实素材许可登记完整", str(real_license_ok), "true", real_license_ok)
    for cat in ("asr-repeat", "short-drama"):
        st = tool_eval["per_category"].get(cat, {})
        add_check(f"{cat} Recall ≥ 0.95", f"{st.get('recall', 0):.4f}", ">= 0.95", st.get("recall", 0) >= THRESHOLDS["recall_asr_short_drama"])
        add_check(f"{cat} Precision ≥ 0.98", f"{st.get('precision', 0):.4f}", ">= 0.98", st.get("precision", 0) >= THRESHOLDS["precision_asr_short_drama"])
    ctl = tool_eval["control"]
    add_check("clean-control 误改条目 = 0", ctl["modified_entries"], "== 0", ctl["modified_entries"] == THRESHOLDS["clean_control_modified"])
    det = tool_eval["deterministic"]
    add_check("确定性期望文本完全一致率 = 100%", f"{det['file_exact_match_rate']:.4f}", "= 1.0", det["file_exact_match_rate"] >= THRESHOLDS["deterministic_exact_match"])
    add_check("编码判定命中（encoding-matrix）", f"{tool_eval['encoding']['in_matched']}/{tool_eval['encoding']['in_checked']}", "全部", tool_eval["encoding"]["in_matched"] == tool_eval["encoding"]["in_checked"])

    gate_passed = all(c["pass"] for c in checks)

    version = read_version()
    now = datetime.datetime.now(datetime.timezone.utc)
    date_str = now.strftime("%Y%m%d")
    doc = {
        "meta": {
            "date": now.strftime("%Y-%m-%d %H:%M:%S"),
            "tool_version": version,
            "seed": manifest.get("seed"),
            "machine": machine_info(),
            "headless_exe": exe.name,
        },
        "corpus": {
            "synthetic_files": cs["synthetic_files"],
            "synthetic_entries": cs["synthetic_entries"],
            "categories": cs["categories"],
            "formats": cs["formats"],
            "encodings": cs["encodings"],
            "real_files": len(real_files),
            "real_sets": real_sets,
            "real_entries": sum((r.get("entries") or 0) for r in real_tool),
        },
        "tool": {
            "synthetic": tool_eval,
            "real": {"files": real_stats(tool_files, expected_map)},
            "timing": timing,
        },
        "baseline": {
            "synthetic": base_eval,
            "real": {"files": real_stats(base_files, expected_map)},
        },
        "gate": {"passed": gate_passed, "checks": checks},
        "limitations": [
            "语义近似重复不纳入 v0.10.0 口径",
            "真实素材无独立人工双复核标注，只报告统计不报告 F1",
            "exact（精确匹配）配置项在后端无独立输出，未纳入 pair 指标",
            "edge-09-known-miss 为已知实现缺陷，单列不计入确定性闸门",
        ],
    }

    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    result_file = RESULTS_DIR / f"v{version}-{date_str}.json"
    result_file.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    md = build_results_md(doc)
    (BENCH_DIR / "RESULTS.md").write_text(md, encoding="utf-8")

    print(f"benchmark results -> {result_file}")
    print(f"benchmark summary -> {BENCH_DIR / 'RESULTS.md'}")
    ov = tool_eval["overall"]
    print(f"tool overall: P={ov['precision']:.4f} R={ov['recall']:.4f} F1={ov['f1']:.4f}")
    print(f"deterministic exact file rate: {det['file_exact_match_rate']:.4f}")
    print(f"clean-control modified entries: {ctl['modified_entries']}/{ctl['entries']}")
    print(f"BENCH-GATE: {'PASS' if gate_passed else 'FAIL'}")
    if args.gate and not gate_passed:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
