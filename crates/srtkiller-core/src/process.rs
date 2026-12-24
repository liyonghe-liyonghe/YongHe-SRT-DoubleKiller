//! 清洗管线 process_subtitle_text：严格保持原版顺序与守卫
//! 符号删除 → 行尾补空格 → 行内重复压缩 → 行尾收敛 → 防误清空守卫 → 审阅拒绝保留原文
use crate::duplicate::{compress_repeats, DetectEntry, REPEAT_MAX_LINE_LEN};
use crate::parsers::{
    normalize_format, parse_srt, parse_subtitle_generic, serialize_subtitle_generic, Segment,
};
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Review {
    Approved,
    Rejected,
}

#[derive(Clone, Debug)]
pub struct ProcessConfig {
    pub symbols_enabled: bool,
    pub symbols: Vec<String>,
    pub append_spaces: bool,
    pub char_repeat: bool,
    pub keep_repeats: i32,
    pub review: HashMap<usize, Review>,
}

impl Default for ProcessConfig {
    fn default() -> Self {
        Self {
            symbols_enabled: true,
            symbols: Vec::new(),
            append_spaces: true,
            char_repeat: true,
            keep_repeats: 2,
            review: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ProcessOutput {
    pub text: String,
    pub modified: bool,
    pub changed_count: usize,
    pub entries: Vec<DetectEntry>,
    pub long_line_skips: usize,
    pub bad_blocks: usize,
    pub fallback_used: bool,
}

/// 从文本中移除符号（符号列表逐个字面量删除，非正则语义）
pub fn strip_symbols(text: &str, cfg: &ProcessConfig) -> String {
    if !cfg.symbols_enabled || cfg.symbols.is_empty() {
        return text.to_string();
    }
    let mut result = text.to_string();
    for s in &cfg.symbols {
        if s.is_empty() {
            continue;
        }
        result = result.replace(s.as_str(), "");
    }
    result
}

/// 在每行末尾追加两个空格（仅非空行）
pub fn append_trailing_spaces(text: &str) -> String {
    let lines: Vec<String> = text
        .split('\n')
        .map(|l| {
            if l.is_empty() {
                String::new()
            } else {
                format!("{}  ", l)
            }
        })
        .collect();
    lines.join("\n")
}

static TRAILING_WS_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}$").unwrap());

fn clean_entry_text(orig: &str, cfg: &ProcessConfig, long_line_skips: &mut usize) -> String {
    let mut cleaned = strip_symbols(orig, cfg);
    if cfg.append_spaces {
        cleaned = append_trailing_spaces(&cleaned);
    }
    let mut new_text = if !cfg.char_repeat || cfg.keep_repeats <= 0 {
        cleaned
    } else if cleaned.chars().count() > REPEAT_MAX_LINE_LEN {
        *long_line_skips += 1;
        cleaned
    } else {
        compress_repeats(&cleaned, cfg.keep_repeats)
    };
    if cfg.append_spaces {
        new_text = TRAILING_WS_RE.replace(&new_text, "  ").into_owned();
        let new_all_ws = new_text.chars().all(|c| c.is_whitespace());
        let orig_all_ws = orig.chars().all(|c| c.is_whitespace());
        if new_all_ws && !orig_all_ws {
            new_text = orig.to_string();
        }
    }
    new_text
}

pub fn process_subtitle_text(text: &str, format: &str, cfg: &ProcessConfig) -> ProcessOutput {
    let fmt = normalize_format(format);
    if fmt == "srt" {
        process_srt(text, cfg)
    } else {
        process_generic(text, &fmt, cfg)
    }
}

fn process_srt(text: &str, cfg: &ProcessConfig) -> ProcessOutput {
    let (entries, meta) = parse_srt(text);
    let mut out = ProcessOutput {
        bad_blocks: meta.bad_blocks,
        fallback_used: meta.fallback_used,
        ..Default::default()
    };
    let mut output_blocks: Vec<String> = Vec::with_capacity(entries.len());
    let mut detect_entries: Vec<DetectEntry> = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        let mut new_text = clean_entry_text(&e.text, cfg, &mut out.long_line_skips);
        if cfg.review.get(&i) == Some(&Review::Rejected) {
            new_text = e.text.clone();
        }
        if new_text != e.text {
            out.modified = true;
            out.changed_count += 1;
        }
        output_blocks.push(format!("{}\n{}\n{}", e.raw_index, e.raw_time, new_text));
        detect_entries.push(DetectEntry {
            time_start: e.time_start.clone(),
            time_end: e.time_end.clone(),
            text: e.text.clone(),
        });
    }
    out.text = output_blocks.join("\n\n");
    out.entries = detect_entries;
    out
}

fn process_generic(text: &str, format: &str, cfg: &ProcessConfig) -> ProcessOutput {
    let mut parsed = parse_subtitle_generic(text, format);
    let mut out = ProcessOutput::default();
    let mut detect_entries: Vec<DetectEntry> = Vec::new();
    let mut sub_idx = 0usize;
    for seg in parsed.segments.iter_mut() {
        if let Segment::Sub(e) = seg {
            let new_text = clean_entry_text(&e.text, cfg, &mut out.long_line_skips);
            let mut final_text = new_text;
            if cfg.review.get(&sub_idx) == Some(&Review::Rejected) {
                final_text = e.text.clone();
            }
            if e.text != final_text {
                out.modified = true;
                out.changed_count += 1;
            }
            detect_entries.push(DetectEntry {
                time_start: e.time_start.clone(),
                time_end: e.time_end.clone(),
                text: e.text.clone(),
            });
            e.new_text = Some(final_text);
            sub_idx += 1;
        }
    }
    out.text = serialize_subtitle_generic(&parsed, format);
    out.entries = detect_entries;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg_default() -> ProcessConfig {
        ProcessConfig {
            symbols_enabled: true,
            symbols: vec![],
            append_spaces: true,
            char_repeat: true,
            keep_repeats: 2,
            review: HashMap::new(),
        }
    }

    #[test]
    fn srt_pipeline_and_review() {
        let input = "1\n00:00:01,000 --> 00:00:02,000\n哈哈哈哈哈哈\n\n2\n00:00:03,000 --> 00:00:04,000\nHello";
        // 关闭行尾补空格：仅压缩条目计为变更
        let mut cfg = cfg_default();
        cfg.append_spaces = false;
        let out = process_subtitle_text(input, "srt", &cfg);
        assert!(out.modified);
        assert_eq!(out.changed_count, 1);
        assert!(out
            .text
            .contains("1\n00:00:01,000 --> 00:00:02,000\n哈哈\n"));
        assert!(out.text.contains("2\n00:00:03,000 --> 00:00:04,000\nHello"));
        // 拒绝审阅：保留原文
        let mut cfg_rej = cfg_default();
        cfg_rej.append_spaces = false;
        cfg_rej.review.insert(0, Review::Rejected);
        let out2 = process_subtitle_text(input, "srt", &cfg_rej);
        assert!(!out2.modified);
        assert_eq!(out2.changed_count, 0);
        assert!(out2.text.contains("哈哈哈哈哈哈"));
        // 不压缩
        let mut cfg3 = cfg_default();
        cfg3.append_spaces = false;
        cfg3.keep_repeats = 0;
        let out3 = process_subtitle_text(input, "srt", &cfg3);
        assert!(!out3.modified);
    }

    #[test]
    fn srt_append_spaces_empirical() {
        // 以旧版真实函数实测结果为准（appendSpaces=true 时每个非空条目追加两个空格且计为变更）
        let input = "1\n00:00:01,000 --> 00:00:02,000\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\n哈哈哈哈哈哈";
        let out = process_subtitle_text(input, "srt", &cfg_default());
        assert!(out.modified);
        assert_eq!(out.changed_count, 2);
        assert_eq!(
            out.text,
            "1\n00:00:01,000 --> 00:00:02,000\nHello  \n\n2\n00:00:03,000 --> 00:00:04,000\n哈哈  "
        );
    }

    #[test]
    fn symbols_and_spaces_guard() {
        let input = "1\n00:00:01,000 --> 00:00:02,000\n★你好★";
        let mut cfg = cfg_default();
        cfg.symbols = vec!["★".into()];
        let out = process_subtitle_text(input, "srt", &cfg);
        assert!(out.text.contains("\n你好  "));
        // 全符号行：防误清空守卫应回退原文
        let input2 = "1\n00:00:01,000 --> 00:00:02,000\n★★★";
        let out2 = process_subtitle_text(input2, "srt", &cfg);
        assert!(out2.text.contains("★★★"));
        // append_spaces 关闭时无行尾空格
        let mut cfg4 = cfg_default();
        cfg4.append_spaces = false;
        cfg4.keep_repeats = 0;
        let out4 = process_subtitle_text("1\n00:00:01,000 --> 00:00:02,000\nHello", "srt", &cfg4);
        assert!(out4.text.ends_with("\nHello"));
    }

    #[test]
    fn ass_pipeline_keeps_raw() {
        let input = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,哈哈哈哈哈哈,ok\n";
        let mut cfg = cfg_default();
        cfg.append_spaces = false;
        let out = process_subtitle_text(input, "ass", &cfg);
        assert!(out.text.starts_with("[Events]\nFormat: Layer,"));
        assert!(out
            .text
            .contains("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,哈哈,ok"));
        assert!(out.modified);
        assert_eq!(out.changed_count, 1);
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    fn pc_default() -> ProcessConfig {
        ProcessConfig {
            symbols_enabled: true,
            symbols: vec![],
            append_spaces: false,
            char_repeat: true,
            keep_repeats: 2,
            review: HashMap::new(),
        }
    }

    #[test]
    fn strip_symbols_literal_and_multi_char() {
        let mut cfg = pc_default();
        cfg.symbols = vec!["★".into(), "（音效）".into()];
        assert_eq!(strip_symbols("★你好（音效）★", &cfg), "你好");
        cfg.symbols_enabled = false;
        assert_eq!(strip_symbols("★你好★", &cfg), "★你好★");
    }

    #[test]
    fn append_trailing_spaces_skips_empty_lines() {
        assert_eq!(append_trailing_spaces("a\n\nb"), "a  \n\nb  ");
    }

    #[test]
    fn guard_reverts_all_symbol_line() {
        let mut cfg = pc_default();
        cfg.symbols = vec!["★".into()];
        cfg.append_spaces = true;
        let out = process_subtitle_text("1\n00:00:01,000 --> 00:00:02,000\n★", "srt", &cfg);
        assert!(out.text.ends_with("\n★"), "{}", out.text);
        let out2 = process_subtitle_text("1\n00:00:01,000 --> 00:00:02,000\n★★★", "srt", &cfg);
        assert!(out2.text.contains("★★★"));
    }

    #[test]
    fn trailing_whitespace_collapsed_with_append_spaces() {
        let mut cfg = pc_default();
        cfg.append_spaces = true;
        cfg.char_repeat = false;
        cfg.keep_repeats = 0;
        let out = process_subtitle_text("1\n00:00:01,000 --> 00:00:02,000\nHello   ", "srt", &cfg);
        assert!(out.text.ends_with("Hello  "), "{:?}", out.text);
    }

    #[test]
    fn long_line_skip_and_multiformat_and_review() {
        let cfg = pc_default();
        let long: String = std::iter::repeat('啊').take(2005).collect();
        let input = format!("1\n00:00:01,000 --> 00:00:02,000\n{}", long);
        let out = process_subtitle_text(&input, "srt", &cfg);
        assert_eq!(out.long_line_skips, 1);
        assert!(out.text.contains(&long));
        let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\n好的好的好的好的";
        let out_v = process_subtitle_text(vtt, "vtt", &cfg);
        assert!(out_v.text.contains("好的好的"));
        assert!(!out_v.text.contains("好的好的好的"));
        let lrc = "[ar:X]\n[00:01.00]好好好好";
        let out_l = process_subtitle_text(lrc, "lrc", &cfg);
        assert!(out_l.text.contains("[ar:X]"));
        assert!(out_l.text.contains("好好"));
        let mut cfg_rej = pc_default();
        cfg_rej.review.insert(0, Review::Rejected);
        let out_r = process_subtitle_text(
            "1\n00:00:01,000 --> 00:00:02,000\n哈哈哈哈哈哈",
            "srt",
            &cfg_rej,
        );
        assert!(out_r.text.contains("哈哈哈哈哈哈"));
        assert!(!out_r.modified);
    }
}
