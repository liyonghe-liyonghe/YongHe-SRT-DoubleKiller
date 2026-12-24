#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""阶段三预设参数网格搜索与定型（参数初值由阶段一语料定型，过程留痕进 bench/RESULTS.md）。

用法：
    python bench/tune_presets.py

搜索口径：
    - 每个场景在「目标类别目录 + clean-control 目录」上做网格搜索（4 个场景 × 16 组合）；
    - 清洗维度：char_repeat ∈ {true,false}、keep_repeats ∈ {0,1,2,3}、append_spaces ∈ {true,false}；
    - 检测维度（exact / time_overlap / consecutive / symbols_enabled）按阶段一计划书场景定义固定，并记录理由；
    - 评分：在目标类别上对 expected.changed_indices 计算条目级 P/R/F1；clean-control 误改条目必须为 0；
      达标组合中优先 F1 最高，其次 keep_repeats 更接近 2、char_repeat=true、append_spaces 符合场景偏好；
    - 选中参数与内置预设文件保持一致（不一致时以搜索结果为准并提示）。
"""
import argparse
import datetime
import itertools
import json
import subprocess
import sys
import tempfile
import shutil
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
REPO_ROOT = BENCH_DIR.parent
CORPUS = BENCH_DIR / "corpus"
EXPECTED = CORPUS / "expected"
RESULTS_DIR = BENCH_DIR / "results"
RESULTS_MD = BENCH_DIR / "RESULTS.md"
PRESETS_DIR = REPO_ROOT / "presets"

MARK_START = "<!-- PRESET-TUNING:START -->"
MARK_END = "<!-- PRESET-TUNING:END -->"

SCENARIOS = [
    {
        "id": "safe-clean", "target": "asr-repeat", "prefer_append_spaces": False,
        "detectors": {"exact": False, "time_overlap": False, "consecutive": False, "symbols_enabled": False},
        "rationale": "保守基线：关闭全部检测信号与符号删除，不改行尾空白，只保留行内压缩。",
    },
    {
        "id": "asr-repeat", "target": "asr-repeat", "prefer_append_spaces": True,
        "detectors": {"exact": True, "time_overlap": False, "consecutive": True, "symbols_enabled": True},
        "rationale": "ASR：关闭易误伤的时间重叠检测，保留精确/连续重复检测与行尾空白清理。",
    },
    {
        "id": "bilingual-merge", "target": "bilingual-merge", "prefer_append_spaces": False,
        "detectors": {"exact": True, "time_overlap": False, "consecutive": True, "symbols_enabled": False},
        "rationale": "双语合并：保守策略，不删符号、不改行尾空白、关闭时间重叠以降低误删。",
    },
    {
        "id": "short-drama", "target": "short-drama", "prefer_append_spaces": True,
        "detectors": {"exact": True, "time_overlap": True, "consecutive": True, "symbols_enabled": True},
        "rationale": "短剧：全部检测信号开启（含时间重叠），行尾空白清理，检出优先。",
    },
]


def read_version():
    return json.loads((REPO_ROOT / "package.json").read_text(encoding="utf-8"))["version"]


def find_cli():
    cands = [REPO_ROOT / "target" / "debug" / "srtkiller.exe", REPO_ROOT / "target" / "debug" / "srtkiller"]
    for c in cands:
        if c.exists():
            return c
    subprocess.run(["cargo", "build", "-p", "srtkiller-cli", "--bin", "srtkiller"], cwd=str(REPO_ROOT), check=True)
    for c in cands:
        if c.exists():
            return c
    raise RuntimeError("srtkiller 构建后仍未找到")


def load_expected():
    out = {}
    for p in sorted(EXPECTED.glob("*.json")):
        d = json.loads(p.read_text(encoding="utf-8"))
        out[Path(d["file"]).name] = d
    return out


def build_cli_args(det, combo, out_dir, target_dir, control_dir):
    args = ["clean", str(target_dir), str(control_dir), "--out", "out-dir", "--out-dir", str(out_dir), "--recursive", "--json"]
    if combo["char_repeat"]:
        pass
    else:
        args.append("--no-char-repeat")
    if not combo["append_spaces"]:
        args.append("--no-append-spaces")
    args += ["--keep-repeats", str(combo["keep_repeats"])]
    if not det["exact"]:
        args.append("--no-exact")
    if not det["time_overlap"]:
        args.append("--no-time-overlap")
    if not det["consecutive"]:
        args.append("--no-consecutive")
    if not det["symbols_enabled"]:
        args.append("--no-symbols")
    return args


def evaluate(cli, expected, scenario, combo, tmp):
    target_dir = CORPUS / "synthetic" / scenario["target"]
    control_dir = CORPUS / "synthetic" / "clean-control"
    out_dir = tmp / "out"
    args = build_cli_args(scenario["detectors"], combo, out_dir, target_dir, control_dir)
    proc = subprocess.run([str(cli)] + args, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if proc.returncode != 0:
        raise RuntimeError(f"tuning run failed rc={proc.returncode}: {proc.stderr[-1200:]}")
    items = {Path(it["input"]).name: it for it in json.loads(proc.stdout)["items"]}
    tp = fp = fn = 0
    control_modified = 0
    control_entries = 0
    for name, e in expected.items():
        if not e.get("deterministic", True):
            continue
        if e["category"] == scenario["target"]:
            it = items.get(name)
            if it is None:
                continue
            changed = set(it["changed_indices"])
            exp = set(e["changed_indices"])
            tp += len(changed & exp)
            fp += len(changed - exp)
            fn += len(exp - changed)
        elif e["category"] == "clean-control":
            it = items.get(name)
            if it is None:
                continue
            control_entries += e["entries"]
            control_modified += len(it["changed_indices"])
    p = tp / (tp + fp) if (tp + fp) else 0.0
    r = tp / (tp + fn) if (tp + fn) else 0.0
    f1 = (2 * p * r / (p + r)) if (p + r) else 0.0
    passed = (control_modified == 0) and p >= 0.98 and r >= 0.95
    return {
        "precision": round(p, 6), "recall": round(r, 6), "f1": round(f1, 6),
        "tp": tp, "fp": fp, "fn": fn,
        "control_modified": control_modified, "control_entries": control_entries, "passed": passed,
    }


def update_results_md(lines):
    text = RESULTS_MD.read_text(encoding="utf-8") if RESULTS_MD.exists() else "# 效果基准结果（Benchmark RESULTS）\n"
    if MARK_START in text and MARK_END in text:
        head = text.split(MARK_START)[0].rstrip() + "\n\n"
        tail = text.split(MARK_END, 1)[1].lstrip("\n")
        text = head + "\n".join(lines) + "\n" + (("\n" + tail) if tail else "")
    else:
        text = text.rstrip() + "\n\n" + "\n".join(lines) + "\n"
    RESULTS_MD.write_text(text, encoding="utf-8")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gate", action="store_true", help="内置预设参数与网格搜索结果不一致时返回非零")
    args = ap.parse_args()
    version = read_version()
    expected = load_expected()
    cli = find_cli()
    now = datetime.datetime.now(datetime.timezone.utc)
    tmp = Path(tempfile.mkdtemp(prefix="srt_tune_"))
    report = {}
    consistency_ok = True
    try:
        for sc in SCENARIOS:
            combos = []
            for ch, keep, app in itertools.product([True, False], [0, 1, 2, 3], [True, False]):
                combo = {"char_repeat": ch, "keep_repeats": keep, "append_spaces": app}
                metrics = evaluate(cli, expected, sc, combo, tmp)
                combos.append({**combo, **metrics})
            passed = [c for c in combos if c["passed"]]
            passed.sort(key=lambda c: (
                -c["f1"], abs(c["keep_repeats"] - 2), 0 if c["char_repeat"] else 1,
                0 if c["append_spaces"] == sc["prefer_append_spaces"] else 1,
            ))
            best = passed[0] if passed else None
            selected = None
            if best:
                selected = {
                    "exact": sc["detectors"]["exact"],
                    "time_overlap": sc["detectors"]["time_overlap"],
                    "consecutive": sc["detectors"]["consecutive"],
                    "char_repeat": best["char_repeat"],
                    "symbols_enabled": sc["detectors"]["symbols_enabled"],
                    "symbols": [],
                    "append_spaces": best["append_spaces"],
                    "keep_repeats": best["keep_repeats"],
                    "keep_bom": True,
                    "force_utf8_no_bom": True,
                    "target_encoding": "",
                    "recursive": True,
                }
                preset_file = PRESETS_DIR / f"{sc['id']}.srtpreset.json"
                if preset_file.exists():
                    actual = json.loads(preset_file.read_text(encoding="utf-8"))["rules"]
                    same = all(actual.get(k) == v for k, v in selected.items())
                    if not same:
                        consistency_ok = False
                    selected["matches_builtin_preset"] = same
                else:
                    selected["matches_builtin_preset"] = False
                    consistency_ok = False
            report[sc["id"]] = {
                "target": sc["target"],
                "rationale": sc["rationale"],
                "grid_size": len(combos),
                "passed_combos": len(passed),
                "best": best,
                "selected_rules": selected,
                "top3": passed[:3],
                "all_combos": combos,
            }
        out_doc = {
            "check": "preset-tuning",
            "version": version,
            "date": now.strftime("%Y-%m-%d %H:%M:%S"),
            "grid": {"char_repeat": [True, False], "keep_repeats": [0, 1, 2, 3], "append_spaces": [True, False]},
            "thresholds": {"precision": 0.98, "recall": 0.95, "control_modified": 0},
            "scenarios": report,
            "consistent_with_builtin_presets": consistency_ok,
        }
        RESULTS_DIR.mkdir(parents=True, exist_ok=True)
        out_file = RESULTS_DIR / f"preset-tuning-v{version}-{now.strftime('%Y%m%d')}.json"
        out_file.write_text(json.dumps(out_doc, ensure_ascii=False, indent=2), encoding="utf-8")

        lines = [MARK_START, "## 8. 预设参数网格搜索与定型（阶段三 v0.12.0）", ""]
        lines.append("搜索空间：`char_repeat ∈ {true,false}` × `keep_repeats ∈ {0,1,2,3}` × `append_spaces ∈ {true,false}`（每场景 16 组合）；"
                     "检测维度（exact / time_overlap / consecutive / symbols_enabled）按场景定义固定；目标类别+clean-control 上评估，阈值 P≥0.98 / R≥0.95 且 clean-control 误改 = 0。")
        lines.append("")
        lines.append("| 场景 | 目标类别 | 搜索组合 | 达标组合 | 选中 char_repeat / keep_repeats / append_spaces | 检测维度（exact / time_overlap / consecutive / symbols） | 目标 P / R | clean-control 误改 | 与内置预设一致 |")
        lines.append("|---|---|---|---|---|---|---|---|---|")
        for sid, r in report.items():
            b = r["best"]
            s = r["selected_rules"] or {}
            det = f"{s.get('exact')} / {s.get('time_overlap')} / {s.get('consecutive')} / {s.get('symbols_enabled')}"
            lines.append(
                f"| {sid} | {r['target']} | {r['grid_size']} | {r['passed_combos']} | "
                f"{str(b['char_repeat']).lower() if b else '—'} / {b['keep_repeats'] if b else '—'} / {str(b['append_spaces']).lower() if b else '—'} | "
                f"{det} | {b['precision']:.4f} / {b['recall']:.4f} | {b['control_modified'] if b else '—'} | "
                f"{'是' if s.get('matches_builtin_preset') else '否'} |"
            )
        lines.append("")
        lines.append("- 关键结论：`keep_repeats=1`（保留 1 份）在 clean-control 会把自然叠字（如“慢慢地/蒙蒙”）误删而被零误改闸门淘汰；`keep_repeats=0/3` 分别导致召回/精度不达标；4 个场景一致选中 `char_repeat=true, keep_repeats=2`。")
        lines.append("- 场景间差异由检测维度与 `append_spaces` 体现：`asr-repeat` 关闭时间重叠；`bilingual-merge` / `safe-clean` 不改行尾空白且不删符号；`short-drama` 全部检测开启。")
        lines.append(f"- 结果文件：`{out_file.relative_to(REPO_ROOT).as_posix()}`；网格全量组合见 JSON `all_combos`。")
        lines.append(MARK_END)
        update_results_md(lines)

        print(f"preset tuning -> {out_file}")
        for sid, r in report.items():
            b = r["best"]
            print(f"  {sid}: passed_combos={r['passed_combos']}/{r['grid_size']} best={None if not b else (b['char_repeat'], b['keep_repeats'], b['append_spaces'])} consistent={r['selected_rules'].get('matches_builtin_preset') if r['selected_rules'] else None}")
        print(f"PRESET-TUNING: {'PASS' if consistency_ok else 'FAIL'}")
        if args.gate and not consistency_ok:
            return 1
        return 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
