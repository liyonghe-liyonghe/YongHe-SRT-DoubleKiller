//! 字幕健康检查：序号断裂(黄) / 时间轴逆序(红) / 空条目(灰)
use crate::parsers::{time_to_ms, SrtEntry};

#[derive(Clone, Debug, Default)]
pub struct Health {
    pub seq: Vec<usize>,
    pub time: Vec<usize>,
    pub empty: Vec<usize>,
}

impl Health {
    pub fn has_seq(&self, i: usize) -> bool {
        self.seq.contains(&i)
    }
    pub fn has_time(&self, i: usize) -> bool {
        self.time.contains(&i)
    }
    pub fn has_empty(&self, i: usize) -> bool {
        self.empty.contains(&i)
    }
}

/// JS parseInt 语义：取字符串前导整数（允许前导空白与正负号）
fn parse_leading_int(s: &str) -> Option<i64> {
    let t = s.trim_start();
    let mut chars = t.chars().peekable();
    let mut sign = 1i64;
    if let Some(&c) = chars.peek() {
        if c == '-' || c == '+' {
            if c == '-' {
                sign = -1;
            }
            chars.next();
        }
    }
    let mut num = String::new();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            num.push(c);
            chars.next();
        } else {
            break;
        }
    }
    if num.is_empty() {
        return None;
    }
    num.parse::<i64>().ok().map(|v| v * sign)
}

/// 序号断裂：数字序号未按 +1 连续递增
pub fn check_sequence(entries: &[SrtEntry]) -> Vec<usize> {
    let mut flags = Vec::new();
    let mut prev: Option<i64> = None;
    for (i, e) in entries.iter().enumerate() {
        let idx = match parse_leading_int(e.index.trim()) {
            Some(v) => v,
            None => continue,
        };
        if let Some(p) = prev {
            if idx != p + 1 {
                flags.push(i);
            }
        }
        prev = Some(idx);
    }
    flags
}

/// 时间轴逆序：起始早于上一条起始，或结束早于开始
pub fn check_timeline_order(entries: &[SrtEntry]) -> Vec<usize> {
    let mut flags = Vec::new();
    let mut prev_start: i64 = -1;
    for (i, e) in entries.iter().enumerate() {
        let s = time_to_ms(&e.time_start);
        let en = time_to_ms(&e.time_end);
        if s < 0 {
            continue;
        }
        let mut bad = false;
        if prev_start >= 0 && s < prev_start {
            bad = true;
        }
        if en >= 0 && en < s {
            bad = true;
        }
        if bad {
            flags.push(i);
        }
        prev_start = s;
    }
    flags
}

/// 空条目：有序号/时间轴但正文 trim 后为空
pub fn check_empty_entries(entries: &[SrtEntry]) -> Vec<usize> {
    entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if e.text.trim().is_empty() {
                Some(i)
            } else {
                None
            }
        })
        .collect()
}

pub fn check_srt(entries: &[SrtEntry]) -> Health {
    Health {
        seq: check_sequence(entries),
        time: check_timeline_order(entries),
        empty: check_empty_entries(entries),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(index: &str, s: &str, e: &str, text: &str) -> SrtEntry {
        SrtEntry {
            index: index.into(),
            time_start: s.into(),
            time_end: e.into(),
            text: text.into(),
            raw_index: index.into(),
            raw_time: String::new(),
        }
    }

    #[test]
    fn health_cases() {
        let seq = vec![
            mk("1", "00:00:01,000", "00:00:02,000", "a"),
            mk("3", "00:00:03,000", "00:00:04,000", "b"),
        ];
        assert!(check_sequence(&seq).contains(&1));
        let tl = vec![
            mk("1", "00:00:05,000", "00:00:06,000", "a"),
            mk("2", "00:00:01,000", "00:00:02,000", "b"),
        ];
        assert!(check_timeline_order(&tl).contains(&1));
        let empty = vec![
            mk("1", "00:00:01,000", "00:00:02,000", "a"),
            mk("2", "00:00:03,000", "00:00:04,000", "  "),
        ];
        assert!(check_empty_entries(&empty).contains(&1));
        // end < start
        let bad_end = vec![mk("1", "00:00:05,000", "00:00:01,000", "a")];
        assert!(check_timeline_order(&bad_end).contains(&0));
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    fn mk(idx: &str, s: &str, e: &str, text: &str) -> SrtEntry {
        SrtEntry {
            index: idx.into(),
            time_start: s.into(),
            time_end: e.into(),
            text: text.into(),
            raw_index: String::new(),
            raw_time: String::new(),
        }
    }

    #[test]
    fn sequence_flags_gaps_and_non_numeric() {
        let entries = vec![
            mk("1", "00:00:01,000", "00:00:02,000", "a"),
            mk("3", "00:00:03,000", "00:00:04,000", "b"),
            mk("x", "00:00:05,000", "00:00:06,000", "c"),
            mk("6", "00:00:07,000", "00:00:08,000", "d"),
        ];
        assert_eq!(check_sequence(&entries), vec![1, 3]);
    }

    #[test]
    fn timeline_order_flags_reversed_and_backwards_start() {
        let entries = vec![
            mk("1", "00:00:05,000", "00:00:06,000", "a"),
            mk("2", "00:00:03,000", "00:00:04,000", "b"),
            mk("3", "00:00:10,000", "00:00:09,000", "c"),
            mk("4", "bad", "bad", "d"),
        ];
        assert_eq!(check_timeline_order(&entries), vec![1, 2]);
    }

    #[test]
    fn empty_entries_and_aggregate() {
        let entries = vec![
            mk("1", "00:00:01,000", "00:00:02,000", "  "),
            mk("2", "00:00:03,000", "00:00:04,000", "ok"),
            mk("4", "00:00:05,000", "00:00:06,000", ""),
        ];
        assert_eq!(check_empty_entries(&entries), vec![0, 2]);
        let h = check_srt(&entries);
        assert!(h.has_seq(2));
        assert!(h.has_empty(0) && h.has_empty(2));
        assert!(!h.has_time(1));
    }
}
