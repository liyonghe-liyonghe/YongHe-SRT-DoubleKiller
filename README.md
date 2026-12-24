# YongHe — Subtitle Duplicate Content Cleaner

[English](README.md) | [中文](README.zh.md) | [Changelog](CHANGELOG.md) | [GitHub Homepage](https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller)

YongHe-SRT-DoubleKiller batch-scans, detects, and cleans duplicate content in SRT, ASS, SSA, VTT, and LRC subtitle files, compares original and processed results side by side, and saves cleaned copies or overwrites the originals; everything runs locally and no file is ever uploaded.
Supports 15 interface languages: Simplified Chinese (简体中文), Traditional Chinese (Hong Kong) (繁體中文（香港）), Traditional Chinese (Taiwan) (繁體中文（台灣）), English, French (Français), Spanish (Español), Portuguese (Português), Russian (Русский), Greek (Ελληνικά), German (Deutsch), Italian (Italiano), Japanese (日本語), Korean (한국어), Arabic (العربية), and Thai (ไทย).
Built with Tauri v2 + Rust, MIT licensed.
Supported platforms: Windows and Linux editions built from the same source at the same version (Windows: NSIS installer / portable exe; Linux: `.deb` / `.AppImage`).

![main-window.png](README-resource/main-window.png)

*Figure 1: Main window — directories and specific character/string management on the left, the file list grouped by directory with scan status in the middle, and original-vs-processed previews on the right, with differences highlighted and per-entry ✓/✗ review.*

![batch-processing.png](README-resource/batch-processing.png)

*Figure 2: Batch processing — result summary after "Save Copies" (succeeded / failed / skipped counts), with one-click CSV report export.*

![light-theme-ass-rendering.png](README-resource/light-theme-ass-rendering.png)

*Figure 3: Light theme and ASS style rendering — ASS subtitle overlay tags such as bold and italic are rendered in preview under the light (warm cream) theme while duplicate differences stay highlighted.*

![help-center.png](README-resource/help-center.png)

*Figure 4: Built-in Help Center — dual views (Normal / Detailed) with full-text search, explaining rules, buttons, and options item by item.*

- Version: `0.14.0`
- License: MIT (see `LICENSE`)
- Public release tag: `v0.14.0`
- Supported platforms: Windows / Linux
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- GitHub Homepage: https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller

## Features

- **Unified cleaning for five subtitle formats**: SRT (`.srt`), ASS (`.ass`), SSA (`.ssa`), VTT (`.vtt`), and LRC (`.lrc`); add multiple directories via dialog or drag-and-drop, with multi-level subdirectory scanning.
- **Duplicate detection and inline compression**: three duplicate detectors — exact match, time-overlap detection, and consecutive duplicates — plus inline repeat compression (keep 2 / keep 1 / no compression for repeated fragments); specific characters/strings can be removed before detection (batch-add by Unicode block, import / export).
- **Side-by-side preview with per-entry review**: original and processed previews side by side with character / word / line-level diff highlighting, diff-only view, synchronized scrolling, diff navigation, in-preview search, and per-entry ✓ keep / ✗ reject review.
- **ASS / SSA style rendering**: overlay tags for bold, italic, underline, color, and font size are rendered in preview.
- **Safe output and multi-level undo**: `Save Copies` writes `原名_clean.ext` copies (auto-numbered on conflicts), while `Overwrite Originals` backs up each file to `.fmg_bak` first; batch jobs support pause / resume / stop and breakpoint resume; delete (soft-deleted to the same-drive hidden `.fmg_trash_hidden`, falling back to the system recycle bin) and rename support multi-level undo (`Ctrl+Z`) and redo (`Ctrl+Y`); CSV report export is available.
- **Tolerant multi-encoding decoding**: detects UTF-8, UTF-8 BOM, UTF-16LE, UTF-16BE, GB18030/GBK, and other encodings in the order BOM → strict UTF-8 → statistical sniffing (GB family) → ANSI fallback; output can keep the original encoding or convert to UTF-8 without BOM / UTF-8 with BOM; trailing-space padding during detection and trailing-space cleanup on write are supported.
- **Large lists and live refresh**: virtual scrolling handles thousands of files smoothly; directory changes trigger a debounced (500 ms) auto-refresh via the notify watcher, with a low-frequency polling fallback where unsupported.
- **Three UI modes and two themes**: Simple / Normal / Advanced progressive disclosure; dark is the default theme with an additional light (warm cream) eye-care theme; UI font size is adjustable from 100% to 200%.
- **Multilingual interface**: 15 interface languages: Simplified Chinese (简体中文), Traditional Chinese (Hong Kong) (繁體中文（香港）), Traditional Chinese (Taiwan) (繁體中文（台灣）), English, French (Français), Spanish (Español), Portuguese (Português), Russian (Русский), Greek (Ελληνικά), German (Deutsch), Italian (Italiano), Japanese (日本語), Korean (한국어), Arabic (العربية), and Thai (ไทย); the UI and built-in Help are both provided in all 15 languages, with missing entries resolved through the fallback chain. The interface language can be switched at any time; the language of subtitle body text is determined by the source material — the program does not translate it.
- **Scene presets & rule packs**: four built-in scene presets (`safe-clean` / `asr-repeat` / `bilingual-merge` / `short-drama`, schema v1 `*.srtpreset.json`) selectable from the top toolbar; the Rule packs panel imports local presets, exports current rules as a preset, validates presets, restores default rules, and shows the diff against current rules; the CLI offers `--preset` and `srtkiller presets list|show|validate`; presets are imported from local files only — no network downloads (see `docs/presets.md`).
- **Parallel processing and local-only operation**: the Rust backend analyzes files in parallel with rayon; everything runs locally and nothing is uploaded.
- **Portable and configurable**: configuration, logs, and backups are local JSON / text files; configuration supports save, export, import, automatic backup restore (last 5 kept), and subtitle backup cleanup.

## Running

Option 1 (Windows): download `YongHe-SRT-DoubleKiller_0.14.0_x64-setup.exe` (installer) or `yonghe-srt-doublekiller.exe` (portable) from the Release attachments and install or run it directly (the portable executable needs no installation).

Option 2 (Linux): download `YongHe-SRT-DoubleKiller_0.14.0_amd64.deb` or `YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage` from the Release attachments. Install the `.deb` with `sudo apt install ./YongHe-SRT-DoubleKiller_0.14.0_amd64.deb`, or make the `.AppImage` executable and run it directly (`chmod +x YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage && ./YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage`). The Linux build shares the same source and version number as the Windows build.

Option 3: build from source and run (see the next section).

**About Windows code signing and verification**: this release is not code-signed (the SignPath Foundation open-source signing application has not yet been approved or completed). Windows may show a SmartScreen prompt on first launch; confirm the download source and choose "Run anyway" if appropriate. Each Release also ships `SHA256SUMS`, `sbom.cdx.json`, CLI archives, and a presets bundle; after downloading, verify SHA256 checksums and the GitHub build provenance as described in `docs/VERIFYING_RELEASES.md`.

## Building from Source

Prerequisites:

- Rust (edition 2021; Tauri 2.x)
- Tauri v2 desktop dependencies (Windows requires WebView2 and MSVC build tools)
- Node.js (for Vite builds and the Tauri CLI; the frontend is TypeScript + Vite with no UI framework)
- Linux only (Ubuntu/Debian): `sudo apt install build-essential curl wget file libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf`

Steps:

```bash
npm install
npm run tauri build
```

On Windows this builds the NSIS installer (`src-tauri/tauri.conf.json`); on Linux it builds `.deb` and `.AppImage` bundles (`src-tauri/tauri.linux.conf.json`).

Run in development mode:

```bash
npm run tauri dev
```

## Testing

```bash
cd src-tauri
cargo test
```

There are currently 95 `#[test]` cases (`crates/srtkiller-core` 66, `crates/srtkiller-cli` 20 = 14 integration + 6 unit, `src-tauri` 9; run with `cargo test --workspace`) plus 20 frontend vitest unit tests (`npm run test:unit`). Coverage: core `srtkiller-core` 93.52% line coverage, all Rust (with merged E2E) 72.71% (`pwsh -File scripts/coverage_e2e.ps1`, meeting the ≥85% core / ≥70% all-Rust targets). Frontend type check and build: `npm run build` (`tsc --noEmit && vite build`). Local equivalent CI: `python scripts/ci_local.py` (includes `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, 15-language missing-key check, benchmark/preset/golden gates, `scripts/bump_version.mjs --check`); CI pipeline: `.github/workflows/ci.yml`; E2E walkthrough: `e2e/cdp/`; architecture/releasing/contributing docs: `docs/ARCHITECTURE.md`, `docs/RELEASING.md`, `CONTRIBUTING.md`.

## Benchmark

A public corpus and reproducible benchmark live in `bench/`: run `python bench/run_benchmark.py` (add `--gate` for threshold exit code). The corpus is produced deterministically by `bench/generate_corpus.py` (fixed seed): 77 synthetic files / 3,146 entries covering 8 scenario categories, 5 formats, and 6 encodings × LF / CRLF; the real subset contains 2 sets of CC-BY 3.0 open-movie subtitles (Sintel, Tears of Steel; 4 files, 204 entries) with a per-file license registry in `bench/corpus/LICENSES.md`.

Measured on the synthetic annotated set (deterministic samples; details in `bench/RESULTS.md`):

- Entry-level change detection: Precision 1.0000, Recall 0.9989, F1 0.9994 (`asr-repeat` and `short-drama` both 1.0000);
- Deterministic expected-text exact match: 76/76 files = 100% (3,144/3,144 entries);
- `clean-control` modified entries 0/460; protected fragments deleted 0.00%;
- Consecutive-repeat and time-overlap pair Precision / Recall / F1 all 1.0000; encoding detection 12/12;
- versus `bench/baselines/regex_baseline.py` (typical regex-script approach): Precision 0.7296, Recall 1.0000, F1 0.8437, protected fragments deleted 32.27%.

The real subset (no dual human annotation, F1 excluded) changed 49/204 entries, mainly ASCII ellipsis `...` compressed to `..`, elongated interjections, and trailing-whitespace cleanup; no entries were deleted and no mojibake occurred. Behavior records and reproduction are in `docs/cases/case-bilingual-merge.md` and `docs/cases/case-open-movie-batch.md`. Scope limits: rule-decidable duplicates only (semantic near-duplicates are out of scope); the known missed-compression sample `edge-09-known-miss` is listed separately and excluded from the gate.

## Directory Structure

```
src/                 Frontend (TypeScript + Vite, vanilla DOM; custom i18n with locale packs)
  i18n_locales/      13 standalone locale packs (Simplified Chinese and English base packs live in src/i18n.ts)
  generated/         Generated help content in 15 languages, legacy static CSS and theme tokens
  styles/            Styles and CSS-variable theme tokens
src-tauri/           Rust backend (Tauri v2)
  src/               Parsing, dedup, encoding, diff, batch, undo, config, watcher and command layer (core/services)
  capabilities/      Desktop permission configuration
  icons/             Application icons
  tauri.linux.conf.json  Linux bundle targets (.deb / .AppImage), auto-merged on Linux builds
scripts/             Mechanical extractor for legacy HTA assets (development aid, not a runtime dependency)
CHANGELOG.md         Changelog (English)
CHANGELOG.zh.md      Changelog (Chinese)
```

For the shipped scope, see `.gitignore` (`node_modules/`, `dist/`, `src-tauri/target/`, and `src-tauri/gen/` are local build outputs, and `release/` holds local packaged release artifacts; none are committed — release packages live in GitHub Releases).

## License

This project is MIT licensed; see `LICENSE` for details. There are 25 third-party components in total (18 direct Rust dependencies and 7 direct frontend npm dependencies); the full list is in `THIRD_PARTY_NOTICES.md`, and full license texts are archived in the `licenses/` directory. Among them, encoding_rs includes an additional BSD-3-Clause clause (`licenses/encoding_rs-LICENSE.txt`), notify is CC0-1.0 (`licenses/notify-LICENSE.txt`), and walkdir is dual-licensed under Unlicense/MIT (`licenses/walkdir-LICENSE.txt`). Version numbers are the locked versions in `src-tauri/Cargo.lock` and `package-lock.json` (verified 2026-12-24); the built-in Help Center's Open-Source Acknowledgments tables in all 15 languages list the same 25 components item by item, including `tauri-build`, `rand`, and the `@tauri-apps/*` packages.

### Code signing policy

Windows release artifacts are intended to be code-signed through SignPath Foundation's free code signing for open-source projects (Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)); the application was submitted on 2026-12-24 and is awaiting SignPath Foundation review/approval, and v0.14.0 is currently released unsigned (see `docs/VERIFYING_RELEASES.md` for verification and SmartScreen guidance). Full team roles, security requirements, and privacy policy are in [CODE_SIGNING_POLICY.md](CODE_SIGNING_POLICY.md) (中文: [CODE_SIGNING_POLICY.zh.md](CODE_SIGNING_POLICY.zh.md)).

### Maintenance notes

- Both README files change together: when either file adds or edits a section, mirror it in the other at the same position; the seven level-2 sections stay mirrored in structure and order (Features / Running / Building from Source / Testing / Benchmark / Directory Structure / License).
- Version lines stay in sync: when bumping the version, update the version line and the public-release-tag line in both files together.
- GitHub homepage link: both README files and the built-in Help Center (15-language content and the footer link button) point to https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller; the Windows and Linux editions share the same source and version.
- Changelog sync: update both `CHANGELOG.md` and `CHANGELOG.zh.md` on every version change, with matching version sections.
- Open-source acknowledgments sync: `THIRD_PARTY_NOTICES.md`, the `licenses/` directory, and the Help Center acknowledgment tables (15 languages) must stay aligned on component list, versions, and licenses (checked by `node scripts/check_release_meta.mjs`).
- Release verification sync: each release must ship `SHA256SUMS`, an SBOM, and GitHub build provenance, and keep `docs/VERIFYING_RELEASES.md` in sync with the current signing status.
- Image resources stay unified: new screenshots go to `README-resource/` and are referenced with relative paths in both files, with no absolute drive paths.
- Per-language screenshots: `README.zh.md` references Chinese-interface screenshots and `README.md` references English-interface screenshots; a new language README must ship its own screenshots captured in that interface language, never reusing another language's set.
- Language descriptions: wherever interface languages are mentioned, list every supported language one by one rather than stating only the count.
