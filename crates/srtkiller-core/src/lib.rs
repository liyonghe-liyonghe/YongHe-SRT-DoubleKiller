//! srtkiller-core：纯逻辑核心库（不依赖 Tauri / WebView / GTK）。
//! 供 GUI 薄壳（src-tauri）、CLI（srtkiller-cli）与 benchmark 无头入口共用。
pub mod diff;
pub mod duplicate;
pub mod encoding;
pub mod events;
pub mod health;
pub mod parsers;
pub mod pipeline;
pub mod preset;
pub mod process;
pub mod rules;
