#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""阶段二本地 CI 脚本（阶段四接入 GitHub Actions 前的双平台等价入口）。

用法：
    python scripts/ci_local.py [--offline]

步骤（任一失败即非零退出）：
    1. npm run build（TypeScript 类型检查 + Vite 构建）
    2. cargo test --workspace（GUI 薄壳 + core + CLI 全量测试）
    3. cargo build -p srtkiller-cli --bin srtkiller
    4. cargo build -p yonghe-srt-doublekiller --example headless_clean
    5. cargo tree -p srtkiller-cli 独立性检查（不含 tauri / webkit / gtk 依赖）
    6. python bench/run_benchmark.py --gate（BENCH-GATE）
    7. python bench/verify_cli_golden.py --gate（CLI-GOLDEN：CLI 与阶段一无头入口逐字节一致）
"""
import os
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent


def run(step, cmd, cwd=REPO_ROOT, capture=False):
    print(f"\n[ci] >>> {step}: {' '.join(cmd)}", flush=True)
    proc = subprocess.run(cmd, cwd=str(cwd), capture_output=capture, text=True, encoding="utf-8", errors="replace")
    if capture:
        if proc.stdout and len(proc.stdout) < 4000:
            print(proc.stdout, end="")
        if proc.stderr and proc.returncode != 0:
            print(proc.stderr[-2000:], file=sys.stderr)
    if proc.returncode != 0:
        print(f"[ci] FAIL: {step} (rc={proc.returncode})", file=sys.stderr)
        sys.exit(proc.returncode)
    return proc


def main():
    offline = "--offline" in sys.argv[1:]
    cargo_flags = ["--offline"] if offline else []

    # 1) 前端构建与单元测试（Windows 下 npm 为 .cmd 包装）
    npm_cmd = "npm.cmd" if os.name == "nt" else "npm"
    run("npm run build", [npm_cmd, "run", "build"])
    run("frontend unit tests (vitest)", [npm_cmd, "run", "test:unit"])

    # 2) 全量测试（Windows 下偶发链接文件锁，重试同一步）
    last_err = None
    for attempt in range(1, 6):
        proc = subprocess.run(
            ["cargo", "test", "--workspace", *cargo_flags],
            cwd=str(REPO_ROOT), text=True, encoding="utf-8", errors="replace",
        )
        if proc.returncode == 0:
            break
        last_err = proc.returncode
        print(f"[ci] cargo test 第 {attempt} 次失败（疑似文件锁），重试…", flush=True)
    if last_err is not None:
        print("[ci] FAIL: cargo test --workspace", file=sys.stderr)
        sys.exit(last_err)

    # 2b) 格式、clippy 与版本一致性（阶段四并入）
    run("cargo fmt --check", ["cargo", "fmt", "--all", "--", "--check"])
    run(
        "cargo clippy -D warnings",
        ["cargo", "clippy", "--workspace", "--all-targets", *cargo_flags, "--", "-D", "warnings"],
    )
    run("bump version check", ["node", "scripts/bump_version.mjs", "--check"])
    run("release metadata gate", ["node", "scripts/check_release_meta.mjs"])
    run("release notes check", ["node", "scripts/release_notes.mjs", "--check"])

    # 3/4) CLI 与阶段一无头入口
    run("cargo build srtkiller", ["cargo", "build", "-p", "srtkiller-cli", "--bin", "srtkiller", *cargo_flags])
    run(
        "cargo build headless_clean",
        ["cargo", "build", "-p", "yonghe-srt-doublekiller", "--example", "headless_clean", *cargo_flags],
    )

    # 5) 独立性：CLI 依赖树不得出现 tauri / webkit / gtk（按 crate 名判定，避免路径目录名干扰）
    tree = run(
        "cargo tree -p srtkiller-cli",
        ["cargo", "tree", "-p", "srtkiller-cli", "--prefix", "none", "--format", "{p}", *cargo_flags],
        capture=True,
    )
    names = {
        line.split()[0].lower()
        for line in tree.stdout.splitlines()
        if line.strip() and " v" in line
    }
    forbidden = ["tauri", "webkit", "gtk"]
    bad = sorted(n for n in names if any(tok in n for tok in forbidden))
    if bad:
        print(f"[ci] FAIL: CLI 依赖树包含禁止项: {bad}", file=sys.stderr)
        sys.exit(1)
    print(f"[ci] CLI-INDEP: PASS（cargo tree -p srtkiller-cli 共 {len(names)} 个 crate，无 tauri/webkit/gtk 依赖）")

    # 6) 15 语缺键检查（阶段三并入 CI）
    run("locale missing-key check", ["node", "scripts/check_locales.mjs"])

    # 7) 基准、预设定型/断言与黄金等价性（顺序：benchmark 重生 RESULTS.md → tune/verify 追加标记节 → golden）
    py = sys.executable
    run("benchmark --gate", [py, "bench/run_benchmark.py", "--gate"])
    run("preset tuning --gate", [py, "bench/tune_presets.py", "--gate"])
    run("preset assertions --gate", [py, "bench/verify_presets.py", "--gate"])
    run("cli golden --gate", [py, "bench/verify_cli_golden.py", "--gate"])

    print("\n[ci] LOCAL-CI: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
