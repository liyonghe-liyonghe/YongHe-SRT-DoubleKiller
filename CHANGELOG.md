# Changelog

[English](CHANGELOG.md) | [中文](CHANGELOG.zh.md) | [README](README.md)

Notable changes to YongHe-SRT-DoubleKiller (泳和字幕内容重复清理). Version numbers match the application version.

## v0.10.0 — 2026-12-24

### Added

- Stage-1 public corpus and benchmark under `bench/`: `bench/generate_corpus.py` (fixed seed 20261224) deterministically generates 77 synthetic files / 3,146 entries (8 scenario categories, 5 formats, 6 encodings × LF/CRLF) with per-file expected annotations; `bench/run_benchmark.py` reproduces everything in one command and writes `bench/results/v0.10.0-<date>.json` and `bench/RESULTS.md` (`--gate` returns a non-zero exit code on threshold failure).
- Headless cleaning entry `src-tauri/examples/headless_clean.rs`: reuses `core::encoding`, `core::process`, `core::duplicate` and the GUI default `Config`, with minimal CLI parsing (`--out-dir` / `--recursive` / `--json` / `--format`) for the benchmark and the Stage-2 CLI regression comparison.
- Real-material subset: 2 sets of CC-BY 3.0 open-movie subtitles (Sintel, Tears of Steel; 4 files, 204 entries) with a per-file license registry in `bench/corpus/LICENSES.md` and a `source.json` per set (source page, attribution, license URL).
- Comparison baselines: `bench/baselines/regex_baseline.py` (typical regex-script approach: collapse inline repeats to 1 copy + delete consecutive duplicate lines + delete exact duplicate entries) and `bench/baselines/subtitle_edit_baseline.md` (Subtitle Edit capability check and standard operating procedure; the download endpoint was unreachable here, so manual timing is pending).
- Real-world case studies: `docs/cases/case-bilingual-merge.md` (Sintel German+English merged bilingual, 26 entries) and `docs/cases/case-open-movie-batch.md` (batch cleaning of 2 sets / 4 files).
- Bilingual READMEs gained a Benchmark section (mirrored level-2 structure updated to seven sections).

### Benchmark conclusions (synthetic annotated set)

- Entry-level change detection: Precision 1.0000 / Recall 0.9989 / F1 0.9994 (`asr-repeat` and `short-drama` both 1.0000); deterministic expected-text exact match 76/76 files (100%); `clean-control` modified 0/460; protected fragments deleted 0.00%; consecutive-repeat and time-overlap pair P/R/F1 all 1.0000; encoding detection 12/12; `python bench/run_benchmark.py --gate` prints `BENCH-GATE: PASS`.
- Real-material findings: 49 of 204 entries changed, mainly ASCII ellipsis `...` → `..` (31 entries), elongated interjections (8 entries, 1 of which also had an ellipsis), and trailing-whitespace cleanup (10 entries); no entries deleted, no mojibake. Recorded in the case studies and benchmark limitations for Stage-3 preset design.
- Known defect listed separately: `edge-09-known-miss` (`okokok` not compressed when the prefix contains the same substring as the repeat unit) is marked `deterministic=false`, excluded from the deterministic gate, and left for a later fix-first-failing-test change.

### Changed

- Version bumped to `0.10.0` everywhere (`package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `index.html`, frontend/backend version constants, 15-language Help Center, both READMEs); the folder is now `SRT字幕重复清理工具-tauri-V0.10.0` (derived from V0.9.0 with rebuildable artifacts excluded); V0.9.0 and older folders stay frozen.
- Default cleaning semantics unchanged (`core/` processing logic and existing Tauri commands untouched).

### Verification

- Windows: `npm run build` (tsc + vite) passed; `cargo test` 25/25 passed; `python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`.
- Not completed: GitHub push / remote tag and Release attachment packaging (no repository write credentials on this machine and no dual-platform packaging run); Subtitle Edit manual timing pending.

## v0.9.0 — 2026-12-24

### Added

- The program title now shows both the Chinese and English names: `泳和字幕内容重复清理（YongHe-SRT-DoubleKiller） v0.9.0` (window title, HTML title, and all 15 interface languages).
- GitHub homepage links in the built-in Help Center: a `GitHub Homepage ↗` footer button and a link in the Version section of the 15-language help content; clicks open the system default browser. Both README files also include GitHub homepage links.
- Linux edition support from the same source and version as Windows: `.deb` package and `.AppImage` portable package, with a new `src-tauri/tauri.linux.conf.json` bundle configuration (`deb` + `appimage`).
- Explicit Windows / Linux dual-platform support statements in the Help Center (Normal / Detailed views in 15 languages) and both README files.
- Changelog documents: `CHANGELOG.md` (English) and `CHANGELOG.zh.md` (Chinese).

### Fixed

- Fixed the truncated / overlapping "状态" (Status) column header in the file list: the default `status` column width is now 36px instead of 18px, the header is centered with ellipsis overflow handling, and row status icons stay centered.
- Fixed native dropdowns on Linux (WebKitGTK) ignoring the theme colors (light text on a white background): native appearance is disabled and the arrow is drawn with `currentColor`.
- Added Linux font fallbacks for Chinese and monospace text (Noto Sans CJK, WenQuanYi Micro Hei, DejaVu Sans Mono, Noto Sans Mono, etc.).
- Fixed Linux-specific issues: CSV export default path separator, top-level dot-directories being excluded from scanning, locale environment detection (`LANGUAGE`, etc.), and falling back to `gio open` when `xdg-open` fails.

### Changed

- Bumped the version to `0.9.0` across `package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `index.html`, frontend/backend version constants, the Help Center, and both README files; the folder is now `SRT字幕重复清理工具-tauri-V0.9.0`, with V0.8.0 kept frozen.
- Audited and updated the open-source acknowledgments: all 25 third-party components (18 direct Rust dependencies including `tauri-build`, 7 direct frontend npm dependencies) were checked against the locked versions in `Cargo.lock` and `package-lock.json`; the 15-language Help Center acknowledgment tables and `LICENSE` are aligned item by item, adding `tauri-build`, `rand`, and the `@tauri-apps/*` packages, with versions and license notes updated to the locked values.
- Repository housekeeping: added `release/` to `.gitignore` (local packaged artifacts are not committed; release packages live in GitHub Releases); removed the legacy duplicate icon `src-tauri/icons/字幕去重.ico` (identical to `icon.ico` and unreferenced).

### Verification

- Windows: `npm run build` (tsc + vite) passed; Rust unit tests 25/25 passed; `npm run tauri build` produced the NSIS installer and portable exe (file version 0.9.0).
- Linux (WSL Ubuntu 24.04): `cargo test` 25/25 passed (including doctests); `npm run build` and `npm run tauri build` passed, producing `.deb` and `.AppImage`; launch, directory scan/analysis, GitHub link opening from Help, and launching after `.deb` installation were all verified.

## v0.8.0 — 2026-12-23

- First public release (tag `v0.8.0`): Tauri v2 + Rust desktop edition supporting batch scanning, duplicate detection and cleaning for SRT, ASS, SSA, VTT, and LRC subtitles, side-by-side preview, ASS style rendering, tolerant multi-encoding decoding, 15 interface languages, and a built-in Help Center; shipped as a Windows NSIS installer and portable exe.
