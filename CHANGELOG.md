# Changelog

[English](CHANGELOG.md) | [中文](CHANGELOG.zh.md) | [README](README.md)

Notable changes to YongHe-SRT-DoubleKiller (泳和字幕内容重复清理). Version numbers match the application version.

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
