//! 字幕解析：SRT / ASS / SSA / VTT / LRC（纯函数，复刻原版 v0.1.124 解析语义）
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const SUPPORTED_FORMATS: [&str; 5] = ["srt", "ass", "ssa", "vtt", "lrc"];

pub fn normalize_format(fmt: &str) -> String {
    let f = fmt.trim_start_matches('.').to_lowercase();
    match f.as_str() {
        "srt" | "ass" | "ssa" | "vtt" | "lrc" => f,
        _ => "srt".to_string(),
    }
}

pub fn format_from_path(path: &str) -> String {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    normalize_format(&ext)
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SrtEntry {
    pub index: String,
    pub time_start: String,
    pub time_end: String,
    pub text: String,
    pub raw_index: String,
    pub raw_time: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ParseMeta {
    pub bad_blocks: usize,
    pub fallback_used: bool,
}

static SRT_TIME_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{2}:\d{2}:\d{2}[,\.]\d{3})\s*-->\s*(\d{2}:\d{2}:\d{2}[,\.]\d{3})").unwrap()
});

const PARSE_MAX_BLOCK_LINES: usize = 5000;

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// 旧版解析（按空行分块），作为状态机异常时的回退保障
pub fn parse_srt_legacy(text: &str) -> Vec<SrtEntry> {
    let mut entries = Vec::new();
    let norm = normalize_newlines(text);
    for block in norm.split("\n\n") {
        let block = block.trim();
        if block.is_empty() {
            continue;
        }
        let lines: Vec<&str> = block.split('\n').collect();
        let mut entry = SrtEntry::default();
        entry.index = lines[0].trim().to_string();
        entry.raw_index = lines[0].to_string();
        if lines.len() > 1 {
            entry.raw_time = lines[1].to_string();
            if let Some(caps) = SRT_TIME_RE.captures(lines[1]) {
                entry.time_start = caps[1].to_string();
                entry.time_end = caps[2].to_string();
            }
        }
        if lines.len() > 2 {
            entry.text = lines[2..].join("\n");
        }
        entries.push(entry);
    }
    entries
}

/// 状态机解析：逐行处理，兼容缺失序号/多余空行/异常块（跳过并告警）
pub fn parse_srt(text: &str) -> (Vec<SrtEntry>, ParseMeta) {
    let mut meta = ParseMeta::default();
    let norm = normalize_newlines(text);
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut entries: Vec<SrtEntry> = Vec::new();
    let mut state = 0u8; // 0=IDLE 1=TIME 2=TEXT
    let mut cur: Option<SrtEntry> = None;
    let mut txt_lines: Vec<String> = Vec::new();

    let flush =
        |cur: &mut Option<SrtEntry>, txt_lines: &mut Vec<String>, entries: &mut Vec<SrtEntry>| {
            if let Some(mut e) = cur.take() {
                e.text = std::mem::take(txt_lines).join("\n");
                entries.push(e);
            }
        };

    for line in lines {
        let trimmed = line.trim();
        if state == 0 {
            if trimmed.is_empty() {
                continue;
            }
            if let Some(caps) = SRT_TIME_RE.captures(trimmed) {
                let e = SrtEntry {
                    index: String::new(),
                    time_start: caps[1].to_string(),
                    time_end: caps[2].to_string(),
                    text: String::new(),
                    raw_index: String::new(),
                    raw_time: line.to_string(),
                };
                cur = Some(e);
                txt_lines.clear();
                state = 2;
            } else {
                cur = Some(SrtEntry {
                    index: trimmed.to_string(),
                    time_start: String::new(),
                    time_end: String::new(),
                    text: String::new(),
                    raw_index: line.to_string(),
                    raw_time: String::new(),
                });
                txt_lines.clear();
                state = 1;
            }
        } else if state == 1 {
            if trimmed.is_empty() {
                if cur.is_some() {
                    meta.bad_blocks += 1;
                    cur = None;
                }
                state = 0;
                continue;
            }
            if let Some(caps) = SRT_TIME_RE.captures(trimmed) {
                if let Some(e) = cur.as_mut() {
                    e.raw_time = line.to_string();
                    e.time_start = caps[1].to_string();
                    e.time_end = caps[2].to_string();
                }
                state = 2;
            } else {
                // 非时间轴行：视为异常块，跳过该块
                if cur.is_some() {
                    meta.bad_blocks += 1;
                    cur = None;
                }
                state = 0;
            }
        } else {
            // TEXT
            if trimmed.is_empty() {
                flush(&mut cur, &mut txt_lines, &mut entries);
                state = 0;
            } else {
                txt_lines.push(line.to_string());
                if txt_lines.len() > PARSE_MAX_BLOCK_LINES {
                    meta.fallback_used = true;
                    meta.bad_blocks = 0;
                    return (parse_srt_legacy(text), meta);
                }
            }
        }
    }
    if state == 2 {
        flush(&mut cur, &mut txt_lines, &mut entries);
    } else if cur.is_some() {
        meta.bad_blocks += 1;
    }
    (entries, meta)
}

/// 毫秒 → SRT 时间字符串（HH:MM:SS,mmm）
pub fn ms_to_srt(ms: i64) -> String {
    let ms = if ms < 0 { 0 } else { ms };
    let h = ms / 3_600_000;
    let rem = ms % 3_600_000;
    let m = rem / 60_000;
    let rem = rem % 60_000;
    let s = rem / 1000;
    let mm = rem % 1000;
    format!("{:02}:{:02}:{:02},{:03}", h, m, s, mm)
}

/// SRT 时间字符串（HH:MM:SS,mmm 或 .mmm）转毫秒，非法返回 -1
pub fn time_to_ms(t: &str) -> i64 {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(\d{2}):(\d{2}):(\d{2})[,\.](\d{3})$").unwrap());
    if let Some(caps) = RE.captures(t) {
        let h: i64 = caps[1].parse().unwrap_or(0);
        let m: i64 = caps[2].parse().unwrap_or(0);
        let s: i64 = caps[3].parse().unwrap_or(0);
        let ms: i64 = caps[4].parse().unwrap_or(0);
        return ((h * 3600) + (m * 60) + s) * 1000 + ms;
    }
    -1
}

/// ASS/SSA 时间(H:MM:SS.cc 百分秒) → 毫秒
pub fn ass_time_to_ms(t: &str) -> i64 {
    if t.is_empty() {
        return 0;
    }
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(\d+):(\d{1,2}):(\d{1,2})\.(\d{1,2})").unwrap());
    if let Some(caps) = RE.captures(t) {
        let h: i64 = caps[1].parse().unwrap_or(0);
        let m: i64 = caps[2].parse().unwrap_or(0);
        let s: i64 = caps[3].parse().unwrap_or(0);
        let cc: i64 = caps[4].parse().unwrap_or(0);
        return ((h * 3600 + m * 60 + s) * 1000) + cc * 10;
    }
    0
}

/// LRC 时间标签[mm:ss.xx] → 毫秒（1 位×100、2 位×10、3 位原值）
pub fn lrc_time_to_ms(t: &str) -> i64 {
    if t.is_empty() {
        return 0;
    }
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(\d{1,2}):(\d{1,2})(?:\.(\d{1,3}))?").unwrap());
    if let Some(caps) = RE.captures(t) {
        let mi: i64 = caps[1].parse().unwrap_or(0);
        let s: i64 = caps[2].parse().unwrap_or(0);
        let frac = caps.get(3).map(|m| m.as_str()).unwrap_or("");
        let ms: i64 = if frac.len() == 1 {
            frac.parse::<i64>().unwrap_or(0) * 100
        } else if frac.len() == 2 {
            frac.parse::<i64>().unwrap_or(0) * 10
        } else if frac.len() >= 3 {
            frac.parse::<i64>().unwrap_or(0)
        } else {
            0
        };
        return (mi * 60 + s) * 1000 + ms;
    }
    0
}

#[derive(Clone, Debug)]
pub enum SubExtra {
    None,
    AssPrefix(String),
    Vtt {
        identifier: String,
        time_line: String,
    },
    LrcTags(String),
}

#[derive(Clone, Debug)]
pub struct SubEntry {
    pub text: String,
    pub new_text: Option<String>,
    pub time_start: String,
    pub time_end: String,
    pub display_time: String,
    pub display_idx: usize,
    pub extra: SubExtra,
    pub start_ms: i64,
}

#[derive(Clone, Debug)]
pub enum Segment {
    Raw(String),
    Sub(SubEntry),
}

#[derive(Clone, Debug, Default)]
pub struct ParsedGeneric {
    pub segments: Vec<Segment>,
}

impl ParsedGeneric {
    pub fn sub_count(&self) -> usize {
        self.segments
            .iter()
            .filter(|s| matches!(s, Segment::Sub(_)))
            .count()
    }
    pub fn entries(&self) -> Vec<&SubEntry> {
        self.segments
            .iter()
            .filter_map(|s| match s {
                Segment::Sub(e) => Some(e),
                _ => None,
            })
            .collect()
    }
}

fn is_ci_prefix(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len() && s.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn is_note_or_style(blk: &str, kw: &str) -> bool {
    if !is_ci_prefix(blk, kw) {
        return false;
    }
    let rest = &blk[kw.len()..];
    rest.chars()
        .next()
        .map(|c| c.is_whitespace())
        .unwrap_or(false)
}

pub fn parse_vtt(text: &str) -> ParsedGeneric {
    let mut out = ParsedGeneric::default();
    if text.is_empty() {
        return out;
    }
    static VTT_TIME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(\d{1,2}:\d{2}:\d{2}\.\d{1,3})\s*-->\s*(\d{1,2}:\d{2}:\d{2}\.\d{1,3})")
            .unwrap()
    });
    static BLOCK_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n{2,}").unwrap());
    let norm = normalize_newlines(text);
    let mut entry_count = 0usize;
    for blk_raw in BLOCK_SPLIT.split(&norm) {
        let blk = blk_raw.trim();
        if is_ci_prefix(blk, "WEBVTT")
            || is_note_or_style(blk, "NOTE")
            || is_note_or_style(blk, "STYLE")
        {
            out.segments.push(Segment::Raw(blk_raw.to_string()));
            continue;
        }
        let lines: Vec<&str> = blk.split('\n').collect();
        let time_idx = lines.iter().position(|l| VTT_TIME.is_match(l));
        if let Some(ti) = time_idx {
            let identifier = if ti > 0 {
                lines[..ti].join("\n")
            } else {
                String::new()
            };
            let time_line = lines[ti].to_string();
            let sub_text = if ti + 1 < lines.len() {
                lines[ti + 1..].join("\n")
            } else {
                String::new()
            };
            let caps = VTT_TIME.captures(&time_line).unwrap();
            entry_count += 1;
            let seg = SubEntry {
                text: sub_text,
                new_text: None,
                time_start: caps[1].to_string(),
                time_end: caps[2].to_string(),
                display_time: time_line.clone(),
                display_idx: entry_count,
                extra: SubExtra::Vtt {
                    identifier,
                    time_line,
                },
                start_ms: 0,
            };
            out.segments.push(Segment::Sub(seg));
        } else {
            out.segments.push(Segment::Raw(blk_raw.to_string()));
        }
    }
    out
}

pub fn parse_ass(text: &str) -> ParsedGeneric {
    let mut out = ParsedGeneric::default();
    if text.is_empty() {
        return out;
    }
    let norm = normalize_newlines(text);
    let lines: Vec<&str> = norm.split('\n').collect();

    let mut format_idx: HashMap<String, usize> = HashMap::new();
    format_idx.insert("Start".to_string(), 1);
    format_idx.insert("End".to_string(), 2);
    format_idx.insert("Text".to_string(), 9);
    let mut in_events = false;
    for raw in &lines {
        if is_ci_prefix(raw, "[Events]") {
            in_events = true;
            continue;
        }
        if raw.starts_with('[') {
            in_events = false;
            continue;
        }
        if in_events && is_ci_prefix(raw, "Format:") {
            let cols = &raw[7..];
            format_idx.clear();
            for (c, col) in cols.split(',').enumerate() {
                format_idx.insert(col.trim().to_string(), c);
            }
            break;
        }
    }
    let text_idx = *format_idx.get("Text").unwrap_or(&9);
    let start_idx = *format_idx.get("Start").unwrap_or(&1);
    let end_idx = *format_idx.get("End").unwrap_or(&2);

    static DL_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?s)^([Dd]ialogue:)\s?([\s\S]*)$").unwrap());
    let mut entry_count = 0usize;
    for line in &lines {
        if let Some(caps) = DL_RE.captures(line) {
            let kw = caps.get(1).map(|m| m.as_str()).unwrap_or("Dialogue:");
            let rest = caps.get(2).map(|m| m.as_str()).unwrap_or("");
            let sp = if line.chars().nth(kw.len()) == Some(' ') {
                " "
            } else {
                ""
            };
            let parts: Vec<&str> = rest.split(',').collect();
            if parts.len() > text_idx && parts.len() > start_idx && parts.len() > end_idx {
                let prefix = format!("{}{}{},", kw, sp, parts[..text_idx].join(","));
                let sub_text = parts[text_idx..].join(",");
                let start = parts
                    .get(start_idx)
                    .copied()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("0:00:00.00");
                let end = parts
                    .get(end_idx)
                    .copied()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("0:00:00.00");
                entry_count += 1;
                let seg = SubEntry {
                    text: sub_text,
                    new_text: None,
                    time_start: ms_to_srt(ass_time_to_ms(start)),
                    time_end: ms_to_srt(ass_time_to_ms(end)),
                    display_time: format!("{} --> {}", start, end),
                    display_idx: entry_count,
                    extra: SubExtra::AssPrefix(prefix),
                    start_ms: 0,
                };
                out.segments.push(Segment::Sub(seg));
            } else {
                out.segments.push(Segment::Raw(line.to_string()));
            }
        } else {
            out.segments.push(Segment::Raw(line.to_string()));
        }
    }
    out
}

pub fn parse_lrc(text: &str) -> ParsedGeneric {
    let mut out = ParsedGeneric::default();
    if text.is_empty() {
        return out;
    }
    let norm = normalize_newlines(text);
    let lines: Vec<&str> = norm.split('\n').collect();
    static TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^((?:\[[0-9]{1,2}:[0-9]{2}(?:\.[0-9]{1,3})?\])+)([\s\S]*)$").unwrap()
    });
    static FIRST_TIME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\[([0-9]{1,2}:[0-9]{2}(?:\.[0-9]{1,3})?)\]").unwrap());
    let mut entry_count = 0usize;
    for line in &lines {
        let matched = TAG_RE
            .captures(line)
            .filter(|c| c.get(1).map(|m| m.as_str().len()).unwrap_or(0) > 0);
        if let Some(caps) = matched {
            let tags = caps[1].to_string();
            let sub_text = caps.get(2).map(|m| m.as_str()).unwrap_or("").to_string();
            let start_ms = FIRST_TIME
                .captures(&tags)
                .map(|c| lrc_time_to_ms(&c[1]))
                .unwrap_or(0);
            entry_count += 1;
            let seg = SubEntry {
                text: sub_text,
                new_text: None,
                time_start: ms_to_srt(start_ms),
                time_end: ms_to_srt(start_ms + 1),
                display_time: tags.clone(),
                display_idx: entry_count,
                extra: SubExtra::LrcTags(tags),
                start_ms,
            };
            out.segments.push(Segment::Sub(seg));
        } else {
            out.segments.push(Segment::Raw(line.to_string()));
        }
    }
    // time_end：下一条 start；末条 start+2000ms
    let sub_positions: Vec<usize> = out
        .segments
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            if matches!(s, Segment::Sub(_)) {
                Some(i)
            } else {
                None
            }
        })
        .collect();
    for k in 0..sub_positions.len() {
        let pos = sub_positions[k];
        let next_start = if k + 1 < sub_positions.len() {
            if let Segment::Sub(next) = &out.segments[sub_positions[k + 1]] {
                Some(next.time_start.clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Segment::Sub(cur) = &mut out.segments[pos] {
            cur.time_end = next_start.unwrap_or_else(|| ms_to_srt(cur.start_ms + 2000));
        }
    }
    out
}

pub fn parse_subtitle_generic(text: &str, format: &str) -> ParsedGeneric {
    match normalize_format(format).as_str() {
        "vtt" => parse_vtt(text),
        "ass" | "ssa" => parse_ass(text),
        "lrc" => parse_lrc(text),
        _ => ParsedGeneric::default(),
    }
}

/// 通用字幕序列化：Raw 片段逐字节原样输出
pub fn serialize_subtitle_generic(parsed: &ParsedGeneric, format: &str) -> String {
    let fmt = normalize_format(format);
    match fmt.as_str() {
        "vtt" => {
            let mut blocks: Vec<String> = Vec::new();
            for seg in &parsed.segments {
                match seg {
                    Segment::Raw(t) => blocks.push(t.clone()),
                    Segment::Sub(s) => {
                        let mut blk: Vec<String> = Vec::new();
                        if let SubExtra::Vtt { identifier, .. } = &s.extra {
                            if !identifier.is_empty() {
                                blk.push(identifier.clone());
                            }
                        }
                        if let SubExtra::Vtt { time_line, .. } = &s.extra {
                            blk.push(time_line.clone());
                        }
                        blk.push(s.new_text.clone().unwrap_or_else(|| s.text.clone()));
                        blocks.push(blk.join("\n"));
                    }
                }
            }
            blocks.join("\n\n")
        }
        "ass" | "ssa" => {
            let mut lines: Vec<String> = Vec::new();
            for seg in &parsed.segments {
                match seg {
                    Segment::Raw(t) => lines.push(t.clone()),
                    Segment::Sub(s) => {
                        let prefix = match &s.extra {
                            SubExtra::AssPrefix(p) => p.as_str(),
                            _ => "",
                        };
                        lines.push(format!(
                            "{}{}",
                            prefix,
                            s.new_text.clone().unwrap_or_else(|| s.text.clone())
                        ));
                    }
                }
            }
            lines.join("\n")
        }
        "lrc" => {
            let mut lines: Vec<String> = Vec::new();
            for seg in &parsed.segments {
                match seg {
                    Segment::Raw(t) => lines.push(t.clone()),
                    Segment::Sub(s) => {
                        let tags = match &s.extra {
                            SubExtra::LrcTags(t) => t.as_str(),
                            _ => "",
                        };
                        lines.push(format!(
                            "{}{}",
                            tags,
                            s.new_text.clone().unwrap_or_else(|| s.text.clone())
                        ));
                    }
                }
            }
            lines.join("\n")
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_basic_and_edge_cases() {
        let input = "1\n00:00:01,000 --> 00:00:02,000\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\n\n3\n00:00:05,000 --> 00:00:06,000\nTest";
        let (e, m) = parse_srt(input);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].text, "Hello");
        assert_eq!(e[2].time_start, "00:00:05,000");
        assert_eq!(m.bad_blocks, 0);
        let (e2, _) = parse_srt("");
        assert_eq!(e2.len(), 0);
        // 畸形块跳过
        let (e3, m3) = parse_srt("abc\nxyz\n\n1\n00:00:01,000 --> 00:00:02,000\nOK");
        assert!(e3.iter().any(|x| x.text == "OK"));
        assert!(m3.bad_blocks >= 1);
        // 缺序号
        let (e4, _) = parse_srt("00:00:01,000 --> 00:00:02,000\nNoIndex");
        assert_eq!(e4.len(), 1);
        assert_eq!(e4[0].index, "");
        assert_eq!(e4[0].raw_time, "00:00:01,000 --> 00:00:02,000");
        // 点号时间轴
        let (e5, _) = parse_srt("1\n00:00:01.000 --> 00:00:02.500\nDot");
        assert_eq!(e5[0].time_start, "00:00:01.000");
        // 超 5000 行块降级
        let mut big = String::from("1\n00:00:01,000 --> 00:00:02,000\n");
        for _ in 0..5001 {
            big.push_str("line\n");
        }
        let (e6, m6) = parse_srt(&big);
        assert!(m6.fallback_used);
        assert_eq!(e6.len(), 1);
    }

    #[test]
    fn ass_custom_format_and_comma_text() {
        let input = "[Script Info]\nTitle: t\n\n[Events]\nFormat: Layer, Start, End, Style, Text\nDialogue: 0,0:00:01.50,0:00:02.25,Default,Hello, world, again\nComment: 0,0:00:01.00,0:00:02.00,Default,ignored";
        let parsed = parse_ass(input);
        assert_eq!(parsed.sub_count(), 1);
        let subs = parsed.entries();
        assert_eq!(subs[0].text, "Hello, world, again");
        assert_eq!(subs[0].time_start, "00:00:01,500");
        assert_eq!(subs[0].time_end, "00:00:02,250");
        let out = serialize_subtitle_generic(&parsed, "ass");
        assert!(out.contains("Comment: 0,0:00:01.00,0:00:02.00,Default,ignored"));
        assert!(out.contains("Dialogue: 0,0:00:01.50,0:00:02.25,Default,Hello, world, again"));
        assert!(out.starts_with("[Script Info]\nTitle: t"));
    }

    #[test]
    fn vtt_identifier_and_raw() {
        let input = "WEBVTT\n\nNOTE this is note\n\nSTYLE\n::cue { color: red }\n\nid-1\n00:00:01.000 --> 00:00:02.500\nHello\n\n00:00:03.000 --> 00:00:04.000\nPlain";
        let parsed = parse_vtt(input);
        assert_eq!(parsed.sub_count(), 2);
        let subs = parsed.entries();
        assert_eq!(subs[0].text, "Hello");
        match &subs[0].extra {
            SubExtra::Vtt {
                identifier,
                time_line,
            } => {
                assert_eq!(identifier, "id-1");
                assert_eq!(time_line, "00:00:01.000 --> 00:00:02.500");
            }
            _ => panic!("expected vtt extra"),
        }
        let out = serialize_subtitle_generic(&parsed, "vtt");
        assert_eq!(out, input);
    }

    #[test]
    fn lrc_multi_tags_and_last_end() {
        let input = "[ar:Artist]\n[00:01.5]第一句\n[00:03.25][00:06.123]副歌";
        let parsed = parse_lrc(input);
        assert_eq!(parsed.sub_count(), 2);
        let subs = parsed.entries();
        assert_eq!(subs[0].time_start, "00:00:01,500");
        assert_eq!(subs[0].time_end, "00:00:03,250");
        assert_eq!(subs[1].time_start, "00:00:03,250");
        assert_eq!(subs[1].time_end, "00:00:05,250");
        assert_eq!(serialize_subtitle_generic(&parsed, "lrc"), input);
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn ass_ssa_time_and_events_toggle() {
        let input = "[Script Info]\nTitle: x\n\n[Events]\nFormat: Layer, Start, End, Style, Text\nDialogue: 0,0:00:01.05,0:01:02.50,Default,Hi\nComment: 0,0:00:01.00,0:00:02.00,Default,ignored";
        let p = parse_ass(input);
        assert_eq!(p.sub_count(), 1);
        let e = &p.entries()[0];
        assert_eq!(e.text, "Hi");
        assert_eq!(e.time_start, "00:00:01,050");
        assert_eq!(e.time_end, "00:01:02,500");
        let out = serialize_subtitle_generic(&p, "ass");
        assert!(out.contains("Comment: 0,0:00:01.00,0:00:02.00,Default,ignored"));
    }

    #[test]
    fn vtt_cue_settings_and_notes_preserved() {
        let vtt = "WEBVTT\n\nNOTE a note\n\ncue-7\n00:00:01.000 --> 00:00:02.500 align:center line:80%\nHello";
        let p = parse_vtt(vtt);
        assert_eq!(p.sub_count(), 1);
        let e = &p.entries()[0];
        assert_eq!(e.text, "Hello");
        match &e.extra {
            SubExtra::Vtt {
                identifier,
                time_line,
            } => {
                assert_eq!(identifier, "cue-7");
                assert!(time_line.contains("align:center"));
            }
            _ => panic!("vtt extra expected"),
        }
        assert_eq!(serialize_subtitle_generic(&p, "vtt"), vtt);
    }

    #[test]
    fn lrc_metadata_and_ragged_marks() {
        let lrc = "[ar:Singer]\n[00:01.5]one\n[00:03.25][00:06.123]two\n[00:09]three";
        let p = parse_lrc(lrc);
        assert_eq!(p.sub_count(), 3);
        let es = p.entries();
        assert_eq!(es[0].text, "one");
        assert_eq!(es[0].time_start, "00:00:01,500");
        assert_eq!(es[1].text, "two");
        assert_eq!(es[1].time_end, "00:00:09,000");
        assert_eq!(es[2].text, "three");
        assert_eq!(serialize_subtitle_generic(&p, "lrc"), lrc);
    }

    #[test]
    fn time_helpers_and_format_normalize() {
        assert_eq!(ms_to_srt(3661001), "01:01:01,001");
        assert_eq!(time_to_ms("00:00:01.250"), 1250);
        assert_eq!(time_to_ms("bad"), -1);
        assert_eq!(ass_time_to_ms("1:02:03.45"), 3723450);
        assert_eq!(lrc_time_to_ms("01:02.5"), 62500);
        assert_eq!(normalize_format(".VTT"), "vtt");
        assert_eq!(normalize_format("unknown"), "srt");
        assert_eq!(format_from_path("a/b/c.SSA"), "ssa");
    }

    #[test]
    fn srt_state_machine_handles_garbage_and_crlf() {
        let input = "junk\n\n1\r\n00:00:01,000 --> 00:00:02,000\r\nline1\r\nline2\r\n\r\nbad index\nnot time\n\n2\n00:00:03,000 --> 00:00:04,000\nok";
        let (entries, meta) = parse_srt(input);
        let texts: Vec<&str> = entries.iter().map(|e| e.text.as_str()).collect();
        assert!(texts.contains(&"line1\nline2"));
        assert!(texts.contains(&"ok"));
        assert!(meta.bad_blocks >= 1);
    }
}
