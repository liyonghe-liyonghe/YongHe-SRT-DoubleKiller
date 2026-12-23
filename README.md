# YongHe — Subtitle Duplicate Content Cleaner

[English](README.md) | [中文](README.zh.md)

YongHe-SRT-DoubleKiller batch-scans, detects, and cleans duplicate content in SRT, ASS, SSA, VTT, and LRC subtitle files, compares original and processed results side by side, and saves cleaned copies or overwrites the originals; everything runs locally and no file is ever uploaded.
Supports 15 interface languages: Simplified Chinese (简体中文), Traditional Chinese (Hong Kong) (繁體中文（香港）), Traditional Chinese (Taiwan) (繁體中文（台灣）), English, French (Français), Spanish (Español), Portuguese (Português), Russian (Русский), Greek (Ελληνικά), German (Deutsch), Italian (Italiano), Japanese (日本語), Korean (한국어), Arabic (العربية), and Thai (ไทย).
Built with Tauri v2 + Rust, MIT licensed.

![main-window.png](README-resource/main-window.png)

*Figure 1: Main window — directories and specific character/string management on the left, the file list grouped by directory with scan status in the middle, and original-vs-processed previews on the right, with differences highlighted and per-entry ✓/✗ review.*

![batch-processing.png](README-resource/batch-processing.png)

*Figure 2: Batch processing — result summary after "Save Copies" (succeeded / failed / skipped counts), with one-click CSV report export.*

![light-theme-ass-rendering.png](README-resource/light-theme-ass-rendering.png)

*Figure 3: Light theme and ASS style rendering — ASS subtitle overlay tags such as bold and italic are rendered in preview under the light (warm cream) theme while duplicate differences stay highlighted.*

![help-center.png](README-resource/help-center.png)

*Figure 4: Built-in Help Center — dual views (Normal / Detailed) with full-text search, explaining rules, buttons, and options item by item.*

- Version: `0.8.0`
- License: MIT (see `LICENSE`)
- First public tag: `v0.8.0`
- Repository URL: https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller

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
- **Parallel processing and local-only operation**: the Rust backend analyzes files in parallel with rayon; everything runs locally and nothing is uploaded.
- **Portable and configurable**: configuration, logs, and backups are local JSON / text files; configuration supports save, export, import, automatic backup restore (last 5 kept), and subtitle backup cleanup.

## Running

Option 1 (Windows): download the installer or executable from the Release attachments and install or run it directly (the portable executable needs no installation).

Option 2: build from source and run (see the next section).

## Building from Source

Prerequisites:

- Rust (edition 2021; Tauri 2.x)
- Tauri v2 desktop dependencies (Windows requires WebView2 and MSVC build tools)
- Node.js (for Vite builds and the Tauri CLI; the frontend is TypeScript + Vite with no UI framework)

Steps:

```powershell
npm install
npm run tauri build
```

Run in development mode:

```powershell
npm run tauri dev
```

## Testing

```powershell
cd src-tauri
cargo test
```

There are currently 25 `#[test]` cases (distributed across `src-tauri/src/core/` and `src-tauri/src/services/`). Frontend type check and build: `npm run build` (`tsc --noEmit && vite build`).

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
scripts/             Mechanical extractor for legacy HTA assets (development aid, not a runtime dependency)
```

For the shipped scope, see `.gitignore` (`node_modules/`, `dist/`, `src-tauri/target/`, and `src-tauri/gen/` are local build outputs and are not committed).

## License

This project is MIT licensed; see `LICENSE` for details. There are 25 third-party components in total (18 direct Rust dependencies and 7 direct frontend npm dependencies); the full list is in the `Third-party components` section of `LICENSE`, and full license texts are archived in the `licenses/` directory. Among them, encoding_rs includes an additional BSD-3-Clause clause (`licenses/encoding_rs-LICENSE.txt`), notify is CC0-1.0 (`licenses/notify-LICENSE.txt`), and walkdir is dual-licensed under Unlicense/MIT (`licenses/walkdir-LICENSE.txt`). Version numbers are the locked versions in `src-tauri/Cargo.lock` and `package-lock.json` (verified 2026-12-23).

### Maintenance notes

- Both README files change together: when either file adds or edits a section, mirror it in the other at the same position; the six level-2 sections stay mirrored in structure and order (Features / Running / Building from Source / Testing / Directory Structure / License).
- Version lines stay in sync: when bumping the version, update the version line and the first-public-tag line in both files together.
- Image resources stay unified: new screenshots go to `README-resource/` and are referenced with relative paths in both files, with no absolute drive paths.
- Per-language screenshots: `README.zh.md` references Chinese-interface screenshots and `README.md` references English-interface screenshots; a new language README must ship its own screenshots captured in that interface language, never reusing another language's set.
- Language descriptions: wherever interface languages are mentioned, list every supported language one by one rather than stating only the count.
