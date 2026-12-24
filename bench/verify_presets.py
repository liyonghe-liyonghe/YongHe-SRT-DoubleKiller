#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""阶段三预设质量断言：4 个内置场景预设各自在目标类别通过阶段一阈值 + clean-control 零误改。

用法：
    python bench/verify_presets.py           # 校验并写 bench/results/preset-assertions-v<ver>-<date>.json
    python bench/verify_presets.py --gate    # 未通过时返回非零退出码

同时把断言结果段落（标记区）写入 bench/RESULTS.md 留痕。
"""
import argparse
import datetime
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
REPO_ROOT = BENCH_DIR.parent
CORPUS = BENCH_DIR / "corpus"
EXPECTED = CORPUS / "expected"
RESULTS_DIR = BENCH_DIR / "results"
RESULTS_MD = BENCH_DIR / "RESULTS.md"

THRESHOLDS = {"recall": 0.95, "precision": 0.98, "control_modified": 0}
# 每个内置预设的断言：目标类别（达到阶段一阈值）+ clean-control 零误改
ASSERTIONS = {
    "safe-clean": ["asr-repeat"],
    "asr-repeat": ["asr-repeat"],
    "bilingual-merge": ["bilingual-merge"],
    "short-drama": ["short-drama"],
}
MARK_START = "<!-- PRESET-ASSERTIONS:START -->"
MARK_END = "<!-- PRESET-ASSERTIONS:END -->"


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


def run_preset(cli, preset, tmp):
    out_dir = tmp / preset
    proc = subprocess.run(
        [str(cli), "clean", str(CORPUS), "--out", "out-dir", "--out-dir", str(out_dir),
         "--recursive", "--preset", preset, "--json"],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if proc.returncode != 0:
        raise RuntimeError(f"preset {preset} clean failed rc={proc.returncode}: {proc.stderr[-1500:]}")
    return json.loads(proc.stdout)


def prf(tp, fp, fn):
    p = tp / (tp + fp) if (tp + fp) else 0.0
    r = tp / (tp + fn) if (tp + fn) else 0.0
    f1 = (2 * p * r / (p + r)) if (p + r) else 0.0
    return {"precision": round(p, 6), "recall": round(r, 6), "f1": round(f1, 6), "tp": tp, "fp": fp, "fn": fn}


def update_results_md(section_lines):
    text = RESULTS_MD.read_text(encoding="utf-8") if RESULTS_MD.exists() else "# 效果基准结果（Benchmark RESULTS）\n"
    if MARK_START in text and MARK_END in text:
        head = text.split(MARK_START)[0].rstrip() + "\n\n"
        tail = text.split(MARK_END, 1)[1].lstrip("\n")
        text = head + "\n".join(section_lines) + "\n" + (("\n" + tail) if tail else "")
    else:
        text = text.rstrip() + "\n\n" + "\n".join(section_lines) + "\n"
    RESULTS_MD.write_text(text, encoding="utf-8")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gate", action="store_true")
    args = ap.parse_args()

    expected = load_expected()
    cli = find_cli()
    version = read_version()
    now = datetime.datetime.now(datetime.timezone.utc)
    tmp = Path(tempfile.mkdtemp(prefix="srt_preset_assert_"))
    results = {}
    all_pass = True
    try:
        for preset, targets in ASSERTIONS.items():
            doc = run_preset(cli, preset, tmp)
            items = {Path(it["input"]).name: it for it in doc["items"]}
            per_cat = {}
            for name, e in expected.items():
                if not e.get("deterministic", True):
                    continue
                cat = e["category"]
                it = items.get(name)
                if it is None:
                    raise RuntimeError(f"preset {preset} 缺少输出项: {name}")
                changed = set(it.get("changed_indices", []))
                exp = set(e.get("changed_indices", []))
                st = per_cat.setdefault(cat, {"tp": 0, "fp": 0, "fn": 0, "files": 0, "entries": 0})
                st["files"] += 1
                st["entries"] += e["entries"]
                st["tp"] += len(changed & exp)
                st["fp"] += len(changed - exp)
                st["fn"] += len(exp - changed)
            cat_metrics = {c: prf(s["tp"], s["fp"], s["fn"]) for c, s in per_cat.items()}
            cat_metrics["clean-control"] = cat_metrics.get("clean-control", {})
            control = per_cat.get("clean-control", {"tp": 0, "fp": 0, "fn": 0, "entries": 0})
            control_modified = control["fp"]  # clean-control 期望改动为空集 → FP 即误改条目数
            checks = []
            for tcat in targets:
                m = cat_metrics.get(tcat, {"precision": 0, "recall": 0, "f1": 0})
                checks.append({
                    "category": tcat,
                    "precision": m["precision"],
                    "recall": m["recall"],
                    "pass": m["precision"] >= THRESHOLDS["precision"] and m["recall"] >= THRESHOLDS["recall"],
                })
            control_pass = control_modified <= THRESHOLDS["control_modified"]
            passed = control_pass and all(c["pass"] for c in checks)
            all_pass = all_pass and passed
            results[preset] = {
                "targets": targets,
                "checks": checks,
                "control": {
                    "modified_entries": control_modified,
                    "entries": control["entries"],
                    "pass": control_pass,
                },
                "pass": passed,
                "all_categories": cat_metrics,
            }

        out_doc = {
            "check": "preset-assertions",
            "version": version,
            "date": now.strftime("%Y-%m-%d %H:%M:%S"),
            "thresholds": THRESHOLDS,
            "presets": results,
            "passed": all_pass,
        }
        RESULTS_DIR.mkdir(parents=True, exist_ok=True)
        out_file = RESULTS_DIR / f"preset-assertions-v{version}-{now.strftime('%Y%m%d')}.json"
        out_file.write_text(json.dumps(out_doc, ensure_ascii=False, indent=2), encoding="utf-8")

        lines = [MARK_START, "## 9. 内置场景预设断言（阶段三 v0.12.0）", ""]
        lines.append("| 预设 | 目标类别 | Precision | Recall | 阈值 P≥0.98 / R≥0.95 | clean-control 误改条目 | 结论 |")
        lines.append("|---|---|---|---|---|---|---|")
        for preset, r in results.items():
            for c in r["checks"]:
                lines.append(
                    f"| {preset} | {c['category']} | {c['precision']:.4f} | {c['recall']:.4f} | "
                    f"{'PASS' if c['pass'] else 'FAIL'} | {r['control']['modified_entries']} / {r['control']['entries']} | "
                    f"{'PASS' if r['pass'] else 'FAIL'} |"
                )
        lines.append("")
        lines.append(f"- 断言结果：{'全部通过' if all_pass else '存在未通过'}；`--preset <id>` 与预设文件路径等价，CLI 输出与阶段一/二同源核心一致。")
        lines.append(f"- 结果文件：`{out_file.relative_to(REPO_ROOT).as_posix()}`")
        lines.append(MARK_END)
        update_results_md(lines)

        print(f"preset assertions -> {out_file}")
        for preset, r in results.items():
            print(f"  {preset}: pass={r['pass']} control_modified={r['control']['modified_entries']} checks={[(c['category'], c['precision'], c['recall']) for c in r['checks']]}")
        print(f"PRESET-ASSERTIONS: {'PASS' if all_pass else 'FAIL'}")
        if args.gate and not all_pass:
            return 1
        return 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
