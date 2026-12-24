# Changelog

[English](CHANGELOG.md) | [中文](CHANGELOG.zh.md) | [README](README.md)

Notable changes to YongHe-SRT-DoubleKiller (泳和字幕内容重复清理). Version numbers match the application version.

## v0.14.0 — 2026-12-24

### Cumulative changes since the previous public release v0.9.0 (v0.10.0 → v0.14.0)

> v0.14.0 is the public release following v0.9.0; this overview summarizes all notable changes delivered across v0.10.0–v0.14.0 (detailed per-version entries follow in later sections of this file).

- **v0.10.0 — evidence of value**: added the public benchmark corpus and tooling under `bench/` (77 synthetic files / 3,146 entries covering 8 scenario categories, 5 formats, and 6 encodings × LF/CRLF, plus 2 CC-BY 3.0 open-movie subtitle sets — Sintel and Tears of Steel, 4 files / 204 entries), one-command benchmark `bench/run_benchmark.py`, regex-script and Subtitle Edit baselines, `bench/RESULTS.md`, 2 real-world case studies (`docs/cases/`), and the headless cleanup entry `headless_clean`; synthetic entry-level P=1.0000 / R=0.9989 / F1=0.9994 with clean-control 0/460 modified.
- **v0.11.0 — pipeline component**: Cargo workspace split into the pure `srtkiller-core` library and `srtkiller` CLI; new `scan` / `clean` / `watch` / `presets` subcommands, exit-code contract `0/1/2/3/4`, `--out copy|overwrite|out-dir`, `--dry-run`, `--check`, `--report` (JSON/CSV), `--encoding`, `--jobs`; watch-folder daemon (debounce, stable-write check, ignore rules, out-dir loop prevention, JSONL log, graceful shutdown); lossless config schema 3.0.0 migration; ASR post-processing and translation QA integration docs; byte-identical CLI/GUI/benchmark output (81-file golden gate) and a Linux CLI independent of Tauri/WebKit/GTK (41-crate isolation assertion).
- **v0.12.0 — productizing differentiators**: scene preset schema v1 (`*.srtpreset.json` with strict validation and field-level errors); 4 built-in presets `safe-clean` / `asr-repeat` / `bilingual-merge` / `short-drama` (tuned by benchmark grid search and gate-asserted for target P/R and zero clean-control changes); GUI preset picker and Rule packs panel (local import / export / validate / restore defaults / diff); CLI `--preset` and `srtkiller presets list|show|validate`; community presets folder/template/`preset-validate.yml`; complete 15-language UI strings and Help content with the new `check_locales.mjs` missing-key gate.
- **v0.13.0 — engineering**: GitHub Actions `ci.yml` with Windows + Ubuntu-22.04 matrix and the `e2e-windows` job, plus `main` branch protection requiring the three checks; tests expanded from 25 to 95 Rust tests + 20 frontend vitest tests; real CDP E2E (7 steps, checked in under `e2e/cdp/`) that also surfaced and fixed redo-delete/undo and list-sync defects; coverage toolchain and merged report with core 93.52% line coverage (≥85%) and all-Rust 72.71% (≥70%, no file exclusions); `CONTRIBUTING.md` / `docs/ARCHITECTURE.md` / `docs/RELEASING.md` / `SECURITY.md` / Code of Conduct / Issue & PR templates; single-entry version bump script `scripts/bump_version.mjs` and local equivalent CI `scripts/ci_local.py`.
- **v0.14.0 — distribution and trust**: standard MIT `LICENSE` and `THIRD_PARTY_NOTICES.md` (25 third-party components aligned with `licenses/`, GitHub license detection restored to MIT); automated `release.yml` pipeline (one tag push produces the NSIS installer / portable exe / `.deb` / `.AppImage` / both CLI archives / presets bundle / `SHA256SUMS` / `sbom.cdx.json` + GitHub build provenance attestations + bilingual release notes, with `workflow_dispatch` dry-run support); unsigned fallback path for Windows while the SignPath Foundation application (submitted 2026-12-24, pending review) is awaiting approval (repository-side `CODE_SIGNING_POLICY.md` is in place and the pipeline keeps the signing hook); 8 refreshed v0.14.0 README screenshots (4 zh + 4 en); fixed the frontend task-state race and Linux cross-platform issues. Core cleaning semantics and the local-only, zero-network stance are unchanged.

### Added (distribution and trust)

- **Standard MIT license cleanup**: `LICENSE` now contains only the standard MIT text (copyright line unchanged); the third-party component list moved to `THIRD_PARTY_NOTICES.md` (18 direct Rust dependencies + 7 direct npm dependencies = 25 items, aligned one-to-one with the 25 full license texts in `licenses/`, including the BSD-3-Clause addition for encoding_rs, CC0-1.0 for notify, and Unlicense/MIT for walkdir); `license = "MIT"` added to `src-tauri/Cargo.toml`, `crates/srtkiller-core/Cargo.toml`, `crates/srtkiller-cli/Cargo.toml` and root `Cargo.toml` (`[workspace.package]`), plus `"license": "MIT"` in `package.json`; both READMEs, `SECURITY.md` and `CONTRIBUTING.md` now reference `THIRD_PARTY_NOTICES.md`; the Help Center's Version section in all 15 languages (30 occurrences across `normal`/`detail`) adds a localized MIT license line pointing to `LICENSE` and `THIRD_PARTY_NOTICES.md`.
- **Automated release workflow `.github/workflows/release.yml`**: publishes on `v*` tag pushes and supports a `workflow_dispatch` dry run (builds and uploads workflow artifacts without creating a GitHub Release).
  - `build-windows` (windows-latest): builds the NSIS installer and portable exe, builds and packages the Windows CLI (`srtkiller-v<ver>-windows-x64.zip` with built-in presets and license files); runs launch smoke tests on a clean Windows runner for the portable exe and for the silently installed NSIS build (verifies the title contains `v<ver>`); keeps the signing hook and, when signing is configured, asserts `signtool verify /pa` passes for installer, portable exe and CLI exe.
  - `build-linux` (ubuntu-22.04): builds `.deb` + `.AppImage`, packages the Linux CLI (`srtkiller-v<ver>-linux-x64.tar.gz`) and presets bundle (`YongHe-SRT-DoubleKiller-presets-v<ver>.tar.gz`), verifies the CLI has no webkit/gtk linkage, and runs `xvfb-run` launch smoke tests for `.deb` and `.AppImage` on 22.04.
  - `verify-linux-24` (ubuntu-24.04): downloads the Linux assets and repeats `.deb` silent-install and `.AppImage` launch smoke tests on 24.04 (22.04/24.04 compatibility matrix).
  - `release` (ubuntu-22.04): verifies tag/version match → merges assets → generates CycloneDX 1.5 `sbom.cdx.json` via `scripts/make_sbom.mjs` → generates `release-notes.md` from both changelogs via `scripts/release_notes.mjs` → generates and self-checks `SHA256SUMS` → attests all assets with `actions/attest-build-provenance@v2` → on tag pushes publishes the GitHub Release with all assets and bilingual notes via `gh release create/upload`; dry runs upload only the `release-bundle` workflow artifact.
- **Release/verification scripts and docs**: new `scripts/make_sbom.mjs` (CycloneDX 1.5: all Cargo workspace dependencies with Cargo.lock SHA-256 plus npm packages from `package-lock.json` with SHA-512 integrity), `scripts/release_notes.mjs` (bilingual release notes extraction with `--check`), `scripts/release_tauri_config.mjs` (Windows signing hook generating a `--config` override for `WINDOWS_SIGN_COMMAND` or `WINDOWS_CERTIFICATE_THUMBPRINT` from Secrets), `scripts/check_release_meta.mjs` (license/notices/README/Help/screenshots/release-doc/workflow metadata gate, `RELEASE-META: PASS/FAIL`), `scripts/make_demo_fixtures.mjs` (fixed 9-file demo subtitle set) and `scripts/capture_screenshots.mjs` + `scripts/capture_window.ps1` (CDP-driven window-level captures); new `docs/VERIFYING_RELEASES.md` (SHA256, `gh attestation verify`, SBOM, signature verification and current unsigned/SmartScreen guidance); `docs/RELEASING.md` extended with release pipeline, signing path, screenshot process and credential inventory; `ci.yml` and `scripts/ci_local.py` now run `check_release_meta.mjs` and `release_notes.mjs --check`.
- **Windows code signing status (decision path B fallback)**: the SignPath Foundation open-source signing application was submitted on 2026-12-24 by the maintainer through signpath.org/apply (reCAPTCHA, MFA and terms confirmed; applicant Yonghe Li / GitHub account email; on-page receipt `Form submitted / Thank you, we'll be in touch soon`) and is awaiting SignPath Foundation manual review (not yet approved); the repository-side public Code signing policy required by SignPath, [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md) / [CODE_SIGNING_POLICY.zh.md](CODE_SIGNING_POLICY.zh.md), is in place and enforced by the `RELEASE-META` gate. This release follows the decided unsigned fallback path — `SHA256SUMS` + GitHub build provenance + `sbom.cdx.json`, with unsigned/SmartScreen guidance in both READMEs and `docs/VERIFYING_RELEASES.md`; `release.yml` retains the signing hook (setting `WINDOWS_SIGN_COMMAND` or `WINDOWS_CERTIFICATE_THUMBPRINT` in Secrets enables signing and `signtool verify /pa` without code changes).
- **External channels (not done in this phase per decision)**: winget / AUR / Flathub accounts are not registered, manifests are not submitted, and no co-maintainer is designated; `docs/RELEASING.md` records only the prerequisites (account requirements, manifest types, SHA256 references, silent parameters, package names and AppID `com.srtcleaner.tauri`).
- **README screenshots refreshed (8 items)**: all four Chinese screenshots (`程序主页.png`, `批量处理.png`, `浅色主题与ASS样式渲染.png`, `帮助中心.png`) and four English screenshots (`main-window.png`, `batch-processing.png`, `light-theme-ass-rendering.png`, `help-center.png`) in `README-resource/` were recaptured from the current v0.14.0 UI: `v0.14.0` title bar, matching zh/en interfaces, GitHub Homepage button in the Help Center footer, light theme with ASS style rendering, and no cross-language reuse.

### Fixed (found during release validation)

- **Frontend task-state race** (`src/main.ts`): when scan/analyze/batch tasks finish very quickly, the `task://state` `idle` event can arrive before the start IPC call returns; the old code then unconditionally set `taskRunning = true` after the await, permanently disabling "Scan & Analyze", "Save Copies", "Overwrite Originals" and "Refresh" (reproduced by CI E2E on the single-file fixture). The code now enters the running state before the `await`, binds `taskId` only if the task is still running when the call returns, and resets the state on failures; `e2e/cdp/run_e2e.mjs` also waits explicitly for the batch-save and refresh buttons to become enabled.

### Verification

- Zero regression: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (95 tests), `npm run build`, `npm run test:unit` (20 tests), `LOCALE-CHECK`, `BUMP-VERSION-CHECK`, `BENCH-GATE`, `PRESET-TUNING`, `PRESET-ASSERTIONS`, `CLI-GOLDEN`, and `LOCAL-CI: PASS` (including the new `RELEASE-META: PASS` and `RELEASE-NOTES: PASS`).
- Release pipeline verified: `node scripts/make_sbom.mjs` produces a CycloneDX 1.5 SBOM (507 Cargo components + 109 npm components = 616 components); `node scripts/release_notes.mjs` produces the bilingual notes; pushing tag `v0.14.0` lets `release.yml` produce all assets and checksums, provenance can be verified with `gh attestation verify`, and GitHub reports the repository license as MIT (standard MIT-only `LICENSE`).

## v0.13.0 — 2026-12-24

### Added (engineering)

- Test expansion: `cargo test --workspace` grows from 47 to **95 tests** (`srtkiller-core` 66, `srtkiller-cli` 20 (14 integration + 6 unit), `src-tauri` 9); new core boundary tests (parsers multi-format/time/bad blocks, duplicate budgets/keep semantics/multi-active overlaps, process symbols/guards/trailing whitespace/long lines/review/multi-format, encoding UTF-16/GBK/BOM/unknown fallback, diff char/token/line/limit, health sequence/timeline/empty, rules mapping & flat serialization, pipeline atomic write/idempotent backup/50MB cap/parallel order/encoding policy/scan roots/error codes) and CLI integration tests (encoding policies, `--jobs` parallel equivalence, `--quiet` output, recursive directory flag, CSV comma-path quoting, misc exit codes).
- CI pipeline `.github/workflows/ci.yml`: Windows + Ubuntu-22.04 matrix (Node 22/Rust stable caches, WebKitGTK deps, `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, CLI build, `npm ci && npm run build`, 15-language missing-key check, version consistency check, benchmark/preset/golden gates, `cargo llvm-cov` coverage artifact upload); Windows adds an `e2e-windows` job (launch with WebView2 remote debugging and run the CDP E2E script).
- Single-entry version bump `scripts/bump_version.mjs`: `<x.y.z>` updates 16 version positions in one shot (package/package-lock, three Cargo.toml files, three Cargo.lock members, tauri.conf.json version & title, index.html title, frontend/backend `APP_VERSION`, Help Center 15 languages × 2, both READMEs) with in-memory staging before writing; `--check` verifies all positions (`BUMP-VERSION-CHECK: PASS`).
- GUI E2E checked in: `e2e/cdp/run_e2e.mjs` (zero external deps, Node 22 built-in WebSocket) and `e2e/cdp/README.md`, covering startup → directories ready → scan/analyze → select all → batch save copy → undo/redo shortcut health check → Help Center (with scene presets) → built-in self-test (Ctrl+Shift+T).
- Community & handover docs: `CONTRIBUTING.md`, `docs/ARCHITECTURE.md` (module map/data flow/extension guide/invariants), `docs/RELEASING.md` (bump checklist, release gates, branch protection, bus-factor and credential ownership/rotation list — names only, no secrets), `SECURITY.md`, `CODE_OF_CONDUCT.md`; `.github/ISSUE_TEMPLATE/{bug_report,feature_request,preset_request}.yml` + `config.yml`, `.github/PULL_REQUEST_TEMPLATE.md`.
- Local CI `scripts/ci_local.py` now also runs `cargo fmt --check`, `cargo clippy -D warnings`, and `scripts/bump_version.mjs --check`.

### Quality and gates

- Format & static checks: `cargo fmt --all -- --check` passes; `cargo clippy --workspace --all-targets -- -D warnings` passes (legacy style-only lints explicitly allowed in root `Cargo.toml` `[workspace.lints.clippy]`; real-defect lints remain denied).
- Tests: `cargo test --workspace` 95 tests all green; `npm run build` passes; `npm run test:unit` (20 vitest tests) passes; `node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS`.
- Gates and regression: `BENCH-GATE: PASS`, `PRESET-TUNING: PASS`, `PRESET-ASSERTIONS: PASS`, `CLI-GOLDEN: PASS` (81 files), `CLI-INDEP: PASS` (41 crates, no tauri/webkit/gtk), `LOCAL-CI: PASS` (Windows).
- Bump script self-test: `node scripts/bump_version.mjs 0.12.0→0.13.0` succeeded and `--check` PASS (16 positions consistent).
- Benchmark gate degradation drill: temporarily tampered `bench/corpus/expected/asr-repeat__asr-repeat-01.json` expected changed set (kept 5 entries) → `run_benchmark.py --gate` exited 1 with `BENCH-GATE: FAIL` (P=0.9808 / R=0.9988 / F1=0.9897; asr-repeat failed the Recall threshold); after restoring the file it returned `BENCH-GATE: PASS`.
- Not completed: superseded by the round-3 addendum below (coverage target met; GitHub push/CI/branch protection and Linux verification executed in round 3).

### Changed

- Version bumped to `0.13.0` via `scripts/bump_version.mjs` across all positions; folder `SRT字幕重复清理工具-tauri-V0.13.0` (derived from V0.12.0); V0.12.0 and older folders stay frozen.
- Both READMEs' Testing sections updated to 89 Rust tests + 20 vitest tests and now link local CI / CI pipeline / E2E / architecture and releasing docs.

### Redo addendum (v0.13.0 round 2: tools installed and closed-loop verification)

- **Tools installed**: `rustup component add llvm-tools-preview` (via rsproxy mirror), `cargo install cargo-llvm-cov --locked` (0.9.4), `npm install -D vitest` (4.1.12; `test:unit` script added; lockfile resolved URLs normalized back to `registry.npmjs.org`).
- **Measured coverage** (`cargo llvm-cov --workspace --summary-only`; report saved at `bench/results/coverage-v0.13.0-20261224.txt`):
  - Core crate `srtkiller-core`: **93.28% line coverage** (regions 94.70% / functions 93.62%) → meets the ≥85% target;
  - At round 2, all Rust (including the src-tauri shell and CLI) was at 44.50% line coverage, below the 70% target; round 3 adds in-process CLI unit tests plus instrumented E2E (coverage-hook) merging, reaching **72.71%** (see the round-3 addendum below).
- **Frontend vitest unit tests (20)**: added `src/logic.ts` (`reviewToggleAction` wired into `preview.ts`, `filterRows`, `summarize`) with `src/__tests__/logic.test.ts` (12 tests) and `src/__tests__/presets.test.ts` (8 tests: validation / diff / export round-trip); `ci_local.py` and `ci.yml` both run `npm run test:unit`.
- **Windows E2E executed for real and a genuine defect fixed**: `E2E-CDP: PASS (7 steps)` (startup → directories ready → scan/analyze → batch save copy succeeded=1 failed=0 → delete / Ctrl+Z / Ctrl+Y / Ctrl+Z → Help with scene presets → built-in self-test 24 passed / 0 failed).
  - Added `e2e/cdp/build_config.mjs`: derives a temporary override config with only `additionalBrowserArgs=--remote-debugging-port=9222` from `tauri.conf.json`, built via `npx tauri build --debug --no-bundle --config e2e/cdp/.tauri.e2e.gen.json`, leaving the shipped config untouched; `ci.yml` `e2e-windows` job and `e2e/cdp/README.md` updated accordingly.
  - **Fixed `redo_last` defect** (`src-tauri/src/services/undo.rs`): the old redo-delete path called `trash::delete` (OS recycle bin) while pushing back undo items still pointing at the stale, nonexistent `.fmg_trash_hidden` path, so a second undo after redo failed with `os error 2`; redo now goes through `soft_delete_core` and rebuilds fresh `trash_path` entries, verified by E2E step 5.
- **New module tests**: `crates/srtkiller-core/src/events.rs` (SilentSink/RecordSink, +1) and `src-tauri/src/error.rs` (constructors/Display/JSON round-trip/From conversions/error-code constants, +1); Rust tests 87 → 89 at round 2.
- **Still external**: actual GitHub Actions runs on both platforms and branch protection (local equivalent `ci_local.py` and `ci.yml` provided); Linux local CI and `ldd` not executed on this machine.

### Coverage target completion (v0.13.0 round 3)

- **In-process CLI unit tests**: added 6 unit tests in `crates/srtkiller-cli/src/main.rs` (all argument-parsing branches, encoding/symbols/preset loading and exit-code mapping, out-mode/CSV report/summary, `cmd_scan`/`cmd_clean`/`cmd_presets` branches, `watch --once` and ignore rules, watch fatal paths). CLI line coverage rose from 0% to main 86.22% / presets 80.00% / watch 47.41%; Rust tests 89 → **95** (core 66 / CLI 20 / src-tauri 9).
- **Instrumented E2E coverage merge**: optional `coverage-hook` feature in `src-tauri` (enabled only for instrumented builds: calls `__llvm_profile_write_file()` on `RunEvent::Exit`; production builds carry no extra symbols); `lib.rs` now uses `build().run(callback)` (behaviour-equivalent); new `scripts/coverage_e2e.ps1`: `cargo llvm-cov --workspace --no-report` + `RUSTFLAGS=-C instrument-coverage --cfg=coverage` + `TAURI_CONFIG` debug override + `coverage-hook` build → local static server + preseeded config → 7-step CDP E2E → profraw merged into `target/llvm-cov-target` → `cargo llvm-cov report --object <app.exe>`.
- **Measured coverage (merged, no file exclusions)**:
  - Core crate `srtkiller-core`: **93.52% line coverage** (2743/2933; regions 94.97% / functions 94.68%) → ≥85% **met**;
  - All Rust (including src-tauri shell and CLI): **72.71% line coverage** (6364/8753; regions 73.85% / functions 75.95%) → ≥70% **met**;
  - Report: `bench/results/coverage-v0.13.0-20261224.txt`; reproduce: `pwsh -File scripts/coverage_e2e.ps1 -Offline`.
- **CI synced**: the `e2e-windows` job in `ci.yml` installs `llvm-tools-preview` + `cargo-llvm-cov`, runs `scripts/coverage_e2e.ps1`, and uploads `coverage-summary.txt` / `coverage-full.lcov` artifacts; the test matrix keeps dual-platform 95 tests + vitest + the three gates.
- **Linux and remote**: the public GitHub repository (token with admin permission) was pushed via the local proxy (`main` + tags); `ci.yml` is run for real by GitHub Actions on Windows + Ubuntu-22.04 (actual results and local WSL `yonghe-ubuntu` Linux `cargo test --workspace` outcome are recorded in the progress notes); `main` branch protection enabled (dual-platform checks required before merge).

### CI run fixes (v0.13.0 round 4)

- **Windows clippy 1.100 compatibility**: split `should_exclude_dir` in `src-tauri/src/services/scan.rs` into a platform-gated `is_hidden_dir` helper (always false on Windows), clearing `clippy::needless_bool` under `-D warnings`.
- **Linux clippy `-D warnings` compatibility**: cfg-gated the Windows-only `std::process::Command` imports in `batch.rs`/`undo.rs`, `PathBuf` in `undo.rs`, and `EXCLUDE_DIRS_WIN` in `scan.rs` with `#[cfg(windows)]`.
- **Linux watch behaviour and tests**: rescan subtitle files under newly created directories (`enqueue_dir_files`) so Linux inotify does not miss files appearing almost simultaneously with their directory; made `watch_run_fatal_paths` and the out-dir watch test OS-agnostic (missing input under the temp dir; out-dir blocked by a regular file).
- **Redo state sync** (`undo.rs::redo_last`): after a successful redo-delete, remove the deleted entries from the in-memory file list (matching `delete_files`), fixing stale deleted rows that previously remained until a manual refresh (found by CI E2E step 5); local WSL `yonghe-ubuntu` full `cargo test --workspace --offline` passes all 95 tests and Linux `ldd target/debug/srtkiller` depends only on libc/libgcc (zero webkit/gtk entries).
- **E2E and coverage script hardening**: `e2e/cdp/run_e2e.mjs` now waits for real `.dir-tag` elements instead of any non-empty container text (which the empty-list placeholder satisfied); `scripts/coverage_e2e.ps1` runs `cargo llvm-cov clean --workspace` before reporting (avoiding duplicated old/new coverage mappings that inflated line counts and diluted coverage), pins `CARGO_INCREMENTAL=0` for the instrumented build, and adds close/log diagnostics; fixed the CI failure-log upload paths to `~/AppData/Local/com.srtcleaner.tauri/logs` and `~/AppData/Roaming/com.srtcleaner.tauri/logs`.
- **Re-measured coverage (no file exclusions)**: core 93.52% (2743/2933) ≥85%; all Rust 72.71% (6364/8753; regions 73.85% / functions 75.95%) ≥70%; report refreshed at `bench/results/coverage-v0.13.0-20261224.txt`.

## v0.12.0 — 2026-12-24

### Added

- Scene preset (rule pack) schema v1: `schema/srtpreset.schema.json` plus `srtkiller-core::preset` (`Preset` with `deny_unknown_fields`, field-level errors `{field,message}`, lowercase-hyphen `id`, semantic versions, rejection when `minAppVersion` exceeds the current version, `rules` restricted to CleanRules fields, `keep_repeats 0..=10` / `target_encoding` bounds matching `Config::normalize`), with strict UTF-8 validation for `*.srtpreset.json` files.
- Four built-in scene presets (`presets/` with `presets/index.json` and sha256 entries): `safe-clean` (conservative baseline), `asr-repeat` (ASR repeat cleanup, time-overlap off), `bilingual-merge` (conservative bilingual merge dedupe), `short-drama` (all detectors on); parameters were fixed by `bench/tune_presets.py` grid search on the Stage-1 synthetic corpus (16 combinations per scenario; recorded in `bench/RESULTS.md` section 8 and `bench/results/preset-tuning-v0.12.0-*.json`).
- Preset quality assertions: `bench/verify_presets.py --gate` verifies each built-in preset reaches target-category P≥0.98 / R≥0.95 with zero clean-control modifications (recorded in `bench/RESULTS.md` section 9 and `bench/results/preset-assertions-v0.12.0-*.json`).
- CLI preset support: `srtkiller presets list|show|validate`, and `--preset <built-in id|*.srtpreset.json file>` for `scan/clean/watch` (the `default` alias is kept); explicit rule flags override preset fields; built-ins are embedded at compile time and external files are resolved by path and validated.
- GUI presets and rule-pack management: top-toolbar Scene preset dropdown (`safe-clean` / `asr-repeat` / `bilingual-merge` / `short-drama` / Custom); inline Rule packs panel (visible in all three modes, no new modal layer) supporting local preset import, export current rules as a preset, preset validation, restore default rules, and diff against current rules; editing any cleaning rule switches back to Custom; new backend commands `preset_validate_file` and `preset_save_file` (re-validated on export so the CLI can validate exported files directly).
- Config schema 3.0.0 gains `active_preset` (missing value migrates losslessly to `""`; invalid values are repaired to empty).
- Localization and help: 19 new preset keys across 15 UI languages; Help Center adds a "Scene presets (rule packs)" section in all 15 languages; new `scripts/check_locales.mjs` missing-key checker wired into the local CI (`LOCALE-CHECK: PASS`, 0 missing keys across 15 languages).
- Light ecosystem and docs: `docs/presets.md`, `presets/community/` (README + `example.srtpreset.json` template), `.github/PRESET_SUBMISSION_TEMPLATE.md`, and `.github/workflows/preset-validate.yml` (community preset validation CI example).

### Quality and gates

- Tests: `cargo test --workspace` — 47 tests all green (srtkiller-core 31, srtkiller-cli integration 8, src-tauri 8; includes ≥2 invalid cases per schema category, config 2.0.0→3.0.0 migration, GUI-exported preset round-trip validation and byte-equivalence against equivalent flags, and all original 25 unit tests retained).
- Preset tuning and assertions: `python bench/tune_presets.py --gate` → `PRESET-TUNING: PASS` (selected parameters match the built-in presets for all 4 scenarios); `python bench/verify_presets.py --gate` → `PRESET-ASSERTIONS: PASS` (4 presets achieve target P=1.0000 / R=1.0000 with 0 clean-control modifications).
- Regression: `python bench/run_benchmark.py --gate` → `BENCH-GATE: PASS`; `python bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS` (81 files byte-identical); `node scripts/check_locales.mjs` → `LOCALE-CHECK: PASS`; `python scripts/ci_local.py --offline` → `LOCAL-CI: PASS` (Windows).
- Not completed: GitHub push / Release packaging pending credentials and external conditions; Linux-side local CI and visual GUI runtime walkthrough not executed on this machine.

### Changed

- Version bumped to `0.12.0` everywhere (`package.json`, `package-lock.json`, the three crate `Cargo.toml` files, `Cargo.lock`, `tauri.conf.json`, `index.html`, frontend/backend version constants, 15-language Help Center, both READMEs); the folder is now `SRT字幕重复清理工具-tauri-V0.12.0` (derived from V0.11.0); V0.11.0 and older folders stay frozen.
- Both READMEs' Features sections mention scene presets and rule packs; CLI preset usage is documented in `docs/presets.md`.

## v0.11.0 — 2026-12-24

### Added

- Cargo workspace: the root `Cargo.toml` now manages `crates/srtkiller-core` (pure logic core library, no Tauri dependency), `crates/srtkiller-cli` (the `srtkiller` executable), and `src-tauri` (Tauri thin shell).
- `srtkiller` CLI v1 (`crates/srtkiller-cli`): `scan` / `clean` / `watch` / `presets` subcommands; exit-code contract `0/1/2/3/4`; `--out copy|overwrite|out-dir`, `--dry-run`, `--check`, `--report` (JSON/CSV with the same CSV columns as the GUI batch report), `--symbols`, `--encoding auto|keep|utf-8|utf-8-bom`, `--jobs`, and rule flags; full reference in `docs/cli.md`.
- watch-folder daemon: notify events + 500 ms debounce + write-stability check (size/mtime unchanged across two consecutive polls and readable) + ignore rules (hidden entries, `.fmg_bak`, temp suffixes, `*_clean.*`, output-directory loop guard) + per-file failure isolation with exponential backoff retry + graceful Ctrl-C/SIGTERM exit + JSONL log (with FNV-1a 64-bit file fingerprint).
- `srtkiller-core`: migrated all `parsers`/`duplicate`/`process`/`encoding`/`diff`/`health` modules (the original 18 unit tests moved along and stay green); added `CleanRules` (single source of the cleaning rules, defaults matching the GUI), `EventSink`/`ProgressSink` abstractions (GUI side adapts via `TauriEventSink`, event names and JSON payloads unchanged), and pure pipeline functions `scan_files`/`analyze_file`/`clean_file`/`apply_batch`.
- Config service `schema_version` 2.0.0 → 3.0.0: `Config` embeds `CleanRules` via `#[serde(flatten)]` (JSON fields and frontend API remain flat and unchanged); 2.0.0 configs migrate losslessly (all field values preserved; the migration is recorded as a repair entry).
- Integration docs: `docs/integrations/asr-postprocess.md` (equivalent flags for ASR post-processing and a faster-whisper pipeline) and `docs/integrations/translation-qa.md` (`scan --json` + `clean --check` gate script and CI example).
- Local CI script `scripts/ci_local.py`: npm build + `cargo test --workspace` + CLI/headless builds + dependency-tree independence check (`CLI-INDEP`, no tauri/webkit/gtk) + benchmark gate + CLI golden equivalence gate.

### Quality and gates

- Tests: `cargo test --workspace` — 38 tests all green (srtkiller-core 24, srtkiller-cli integration 6, src-tauri 8; all original 25 retained).
- Equivalence: `bench/verify_cli_golden.py --gate` → `CLI-GOLDEN: PASS` (81 benchmark corpus files, CLI output byte-identical to the Stage-1 headless entry); `bench/run_benchmark.py --gate` → `BENCH-GATE: PASS` (no semantic regression).
- Independence: `cargo tree -p srtkiller-cli` lists 41 crates, none of tauri/webkit/gtk.
- Local CI: `python scripts/ci_local.py --offline` → `LOCAL-CI: PASS` (Windows).
- Not completed: Linux-side local CI and `ldd srtkiller` were not executed on this machine; GitHub push / Release packaging (CLI archives for both platforms) is pending credentials and external conditions.

### Changed

- Version bumped to `0.11.0` everywhere (`package.json`, `package-lock.json`, `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `index.html`, frontend/backend version constants, 15-language Help Center, both READMEs); the folder is now `SRT字幕重复清理工具-tauri-V0.11.0` (derived from V0.10.0); V0.10.0 and older folders stay frozen.
- GUI default cleaning semantics unchanged (`src-tauri`'s 41 Tauri command signatures and frontend API untouched; the `core/` modules are re-exported under the same alias after moving to `srtkiller-core`).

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
