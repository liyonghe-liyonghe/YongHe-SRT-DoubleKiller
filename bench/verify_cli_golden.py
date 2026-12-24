#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""阶段二黄金等价性校验：同一 benchmark 语料上，CLI（srtkiller clean）输出与阶段一无头入口（headless_clean）逐字节一致。

用法：
    python bench/verify_cli_golden.py            # 校验并写 bench/results/cli-golden-<版本>-<日期>.json
    python bench/verify_cli_golden.py --gate     # 不一致时返回非零退出码（供 CI 回归）

说明：
    - 两侧共享同一核心库 srtkiller-core 与同一默认 CleanRules，差异仅来自参数解析/输出路径；
    - CLI 侧以 `--out out-dir` 保持相对结构输出；headless 侧扁平输出，按文件名配对比较字节。
"""
import argparse
import datetime
import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

BENCH_DIR = Path(__file__).resolve().parent
REPO_ROOT = BENCH_DIR.parent
CORPUS = BENCH_DIR / "corpus"
RESULTS_DIR = BENCH_DIR / "results"


def find_bin(cands, build_cmd, cwd):
    for c in cands:
        if c.exists():
            return c
    print(f"[golden] 未找到可执行文件，执行: {' '.join(build_cmd)}", flush=True)
    subprocess.run(build_cmd, cwd=str(cwd), check=True)
    for c in cands:
        if c.exists():
            return c
    raise RuntimeError(f"构建后仍未找到: {cands}")


def read_version():
    try:
        return json.loads((REPO_ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    except Exception:  # noqa: BLE001
        return "unknown"


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    h.update(p.read_bytes())
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gate", action="store_true")
    args = ap.parse_args()

    cli = find_bin(
        [REPO_ROOT / "target" / "debug" / "srtkiller.exe", REPO_ROOT / "target" / "debug" / "srtkiller"],
        ["cargo", "build", "-p", "srtkiller-cli", "--bin", "srtkiller"],
        REPO_ROOT,
    )
    headless = find_bin(
        [
            REPO_ROOT / "target" / "debug" / "examples" / "headless_clean.exe",
            REPO_ROOT / "target" / "debug" / "examples" / "headless_clean",
        ],
        ["cargo", "build", "-p", "yonghe-srt-doublekiller", "--example", "headless_clean"],
        REPO_ROOT,
    )

    tmp = Path(tempfile.mkdtemp(prefix="srt_golden_"))
    try:
        out_headless = tmp / "headless"
        out_cli = tmp / "cli"
        # 阶段一无头入口：扁平输出 + JSON
        h = subprocess.run(
            [str(headless), str(CORPUS), "--out-dir", str(out_headless), "--recursive", "--json"],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if h.returncode != 0:
            print(h.stderr[-2000:], file=sys.stderr)
            raise RuntimeError("headless_clean 失败")
        hdata = json.loads(h.stdout)

        # 阶段二 CLI：默认配置按 out-dir 保持相对结构输出
        c = subprocess.run(
            [str(cli), "clean", str(CORPUS), "--out", "out-dir", "--out-dir", str(out_cli), "--recursive", "--json"],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if c.returncode != 0:
            print(c.stderr[-2000:], file=sys.stderr)
            raise RuntimeError(f"srtkiller clean 失败 rc={c.returncode}")
        cdata = json.loads(c.stdout)

        cli_by_name = {}
        for it in cdata["items"]:
            if not it["ok"]:
                raise RuntimeError(f"CLI 处理失败: {it['input']} {it['reason']}")
            cli_by_name[Path(it["input"]).name] = Path(it["output"])

        compared = 0
        mismatches = []
        file_rows = []
        for f in hdata["files"]:
            name = Path(f["input"]).name
            h_out = Path(f["output"])
            c_out = cli_by_name.get(name)
            if c_out is None:
                mismatches.append({"file": name, "reason": "CLI 输出缺失"})
                continue
            hb = h_out.read_bytes() if h_out.exists() else None
            cb = c_out.read_bytes() if c_out.exists() else None
            compared += 1
            same = hb is not None and cb is not None and hb == cb
            if not same:
                mismatches.append({
                    "file": name,
                    "reason": "字节不一致",
                    "headless_len": None if hb is None else len(hb),
                    "cli_len": None if cb is None else len(cb),
                })
            file_rows.append({
                "file": name,
                "bytes": None if hb is None else len(hb),
                "sha256_headless": None if hb is None else hashlib.sha256(hb).hexdigest(),
                "sha256_cli": None if cb is None else hashlib.sha256(cb).hexdigest(),
                "identical": same,
            })

        version = read_version()
        now = datetime.datetime.now(datetime.timezone.utc)
        doc = {
            "check": "cli-golden-equivalence",
            "version": version,
            "date": now.strftime("%Y-%m-%d %H:%M:%S"),
            "corpus_files": len(hdata["files"]),
            "compared": compared,
            "mismatch_count": len(mismatches),
            "mismatches": mismatches,
            "cli_summary": cdata.get("summary"),
            "files": file_rows,
        }
        RESULTS_DIR.mkdir(parents=True, exist_ok=True)
        out_file = RESULTS_DIR / f"cli-golden-v{version}-{now.strftime('%Y%m%d')}.json"
        out_file.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"golden compared={compared} mismatches={len(mismatches)} -> {out_file}")
        if mismatches:
            for m in mismatches[:10]:
                print("  MISMATCH:", m)
            print("CLI-GOLDEN: FAIL")
            return 1 if args.gate else 0
        print("CLI-GOLDEN: PASS")
        return 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
