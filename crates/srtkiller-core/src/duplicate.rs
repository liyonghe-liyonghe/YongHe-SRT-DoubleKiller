//! 重复检测与行内压缩（复刻原版 findLongestRepeat / compressRepeats / detectTimeOverlap / detectConsecutiveRepeat）
use crate::parsers::time_to_ms;
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::cmp::Ordering;

pub const REPEAT_MAX_LINE_LEN: usize = 2000;
pub const REPEAT_OP_BUDGET: u64 = 500_000;

#[derive(Clone, Debug)]
pub struct RepeatMatch {
    pub start: usize,
    pub length: usize,
    pub count: usize,
    pub end: usize,
}

/// 后缀数组 + LCP：查找至少连续出现 min_run 次的最长重复子串
/// 预算 500,000 次字符比较，超预算立即放弃返回 None
pub fn find_longest_repeat(chars: &[char], min_run: usize) -> Option<RepeatMatch> {
    let len = chars.len();
    if len < min_run || len > REPEAT_MAX_LINE_LEN {
        return None;
    }
    let budget = REPEAT_OP_BUDGET;
    let ops = Cell::new(0u64);
    let mut suffixes: Vec<usize> = (0..len).collect();
    suffixes.sort_by(|&a, &b| {
        ops.set(ops.get() + 1);
        if ops.get() > budget {
            return Ordering::Equal;
        }
        let rem_a = len - a;
        let rem_b = len - b;
        let max_cmp = rem_a.min(rem_b);
        for k in 0..max_cmp {
            ops.set(ops.get() + 1);
            if chars[a + k] != chars[b + k] {
                return if chars[a + k] < chars[b + k] {
                    Ordering::Less
                } else {
                    Ordering::Greater
                };
            }
        }
        rem_a.cmp(&rem_b)
    });
    if ops.get() > budget {
        return None;
    }

    let mut best: Option<RepeatMatch> = None;
    for j in 1..len {
        ops.set(ops.get() + 1);
        if ops.get() > budget {
            break;
        }
        let s1 = suffixes[j - 1];
        let s2 = suffixes[j];
        let mut lcp = 0usize;
        let max_lcp = (len - s1).min(len - s2);
        for k in 0..max_lcp {
            ops.set(ops.get() + 1);
            if ops.get() > budget {
                lcp = 0;
                break;
            }
            if chars[s1 + k] != chars[s2 + k] {
                break;
            }
            lcp += 1;
        }
        if lcp < 1 {
            continue;
        }
        // 向前扩展：寻找真正的连续重复起点
        let mut pos = s1.min(s2);
        while pos >= lcp {
            let mut prev_match = true;
            for x in 0..lcp {
                ops.set(ops.get() + 1);
                if chars[pos - lcp + x] != chars[s1 + x] {
                    prev_match = false;
                    break;
                }
            }
            if prev_match {
                pos -= lcp;
            } else {
                break;
            }
            if ops.get() > budget {
                break;
            }
        }
        // 向后计数连续重复
        let mut count = 0usize;
        let mut end = pos;
        while end + lcp <= len {
            let mut next_match = true;
            for y in 0..lcp {
                ops.set(ops.get() + 1);
                if chars[end + y] != chars[s1 + y] {
                    next_match = false;
                    break;
                }
            }
            if next_match {
                count += 1;
                end += lcp;
            } else {
                break;
            }
            if ops.get() > budget {
                break;
            }
        }
        if count >= min_run {
            let better = match &best {
                None => true,
                Some(b) => lcp > b.length || (lcp == b.length && count > b.count),
            };
            if better {
                best = Some(RepeatMatch {
                    start: pos,
                    length: lcp,
                    count,
                    end,
                });
            }
        }
    }
    best
}

/// 行内连续重复压缩：保留前 keep 份、删除其后；keep<=0 表示不压缩
pub fn compress_repeats(text: &str, keep: i32) -> String {
    if keep <= 0 {
        return text.to_string();
    }
    let min_run = (keep + 1) as usize;
    let keep_n = keep as usize;
    let mut chars: Vec<char> = text.chars().collect();
    let mut safety = 0;
    while safety < 100 {
        let found = match find_longest_repeat(&chars, min_run) {
            Some(f) => f,
            None => break,
        };
        if found.count <= keep_n {
            break;
        }
        // 保留前 keep 份，删除后面重复部分（与 v0.1.44 语义一致）
        let cut_start = found.start + found.length * keep_n;
        let mut next: Vec<char> = Vec::with_capacity(chars.len() - (found.end - cut_start));
        next.extend_from_slice(&chars[..cut_start]);
        next.extend_from_slice(&chars[found.end..]);
        chars = next;
        safety += 1;
    }
    chars.into_iter().collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Overlap {
    pub a: usize,
    pub b: usize,
    pub text: String,
}

#[derive(Clone, Debug, Default)]
pub struct DetectEntry {
    pub time_start: String,
    pub time_end: String,
    pub text: String,
}

/// 时间重叠检测：按开始时间排序 + 活动区间线性扫描
pub fn detect_time_overlap(entries: &[DetectEntry]) -> Vec<Overlap> {
    let mut overlaps: Vec<Overlap> = Vec::new();
    let mut items: Vec<(usize, i64, i64)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let s = time_to_ms(&e.time_start);
        let en = time_to_ms(&e.time_end);
        if s < 0 || en < 0 {
            continue;
        }
        items.push((i, s, en));
    }
    items.sort_by(|x, y| (x.1, x.0).cmp(&(y.1, y.0)));
    let mut active: Vec<(usize, i64, i64)> = Vec::new();
    for cur in &items {
        let mut still: Vec<(usize, i64, i64)> = Vec::new();
        for act in &active {
            if act.2 > cur.1 {
                still.push(*act);
                let a_entry = &entries[act.0];
                let b_entry = &entries[cur.0];
                if !a_entry.text.is_empty() && a_entry.text == b_entry.text {
                    let a = act.0.min(cur.0);
                    let b = act.0.max(cur.0);
                    overlaps.push(Overlap {
                        a,
                        b,
                        text: a_entry.text.clone(),
                    });
                }
            }
        }
        still.push(*cur);
        active = still;
    }
    overlaps.sort_by(|p, q| (p.a, p.b).cmp(&(q.a, q.b)));
    overlaps
}

/// 连续重复检测：相邻两条 text 非空且完全相等
pub fn detect_consecutive(entries: &[DetectEntry]) -> Vec<Overlap> {
    let mut repeats: Vec<Overlap> = Vec::new();
    if entries.len() < 2 {
        return repeats;
    }
    for i in 0..entries.len() - 1 {
        if !entries[i].text.is_empty() && entries[i].text == entries[i + 1].text {
            repeats.push(Overlap {
                a: i,
                b: i + 1,
                text: entries[i].text.clone(),
            });
        }
    }
    repeats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compress_basic() {
        assert_eq!(compress_repeats("哈哈哈哈哈哈", 2), "哈哈");
        assert_eq!(compress_repeats("哈哈哈哈哈哈", 1), "哈");
        assert_eq!(compress_repeats("哈哈哈", 0), "哈哈哈");
        assert_eq!(compress_repeats("你好你好你好", 2), "你好你好");
        assert_eq!(compress_repeats("abcabcabc", 2), "abcabc");
        assert_eq!(compress_repeats("abcabcabc", 1), "abc");
        // 保留前 keep 份语义
        assert_eq!(compress_repeats("X汉字汉字汉字Y", 2), "X汉字汉字Y");
    }

    #[test]
    fn compress_budget_degenerate() {
        // 2000 字符同字符：预算护栏内返回（不卡死），长度不增
        let s: String = std::iter::repeat('a').take(2000).collect();
        let out = compress_repeats(&s, 2);
        assert!(out.chars().count() <= 2000);
        // 超长行跳过
        let long: String = std::iter::repeat('b').take(2001).collect();
        assert_eq!(compress_repeats(&long, 2), long);
    }

    #[test]
    fn overlap_and_consecutive() {
        let mk = |s: &str, e: &str, t: &str| DetectEntry {
            time_start: s.into(),
            time_end: e.into(),
            text: t.into(),
        };
        let entries = vec![
            mk("00:00:01,000", "00:00:05,000", "Hello"),
            mk("00:00:03,000", "00:00:07,000", "Hello"),
        ];
        let ov = detect_time_overlap(&entries);
        assert_eq!(ov.len(), 1);
        assert_eq!((ov[0].a, ov[0].b), (0, 1));
        let no_ov = vec![
            mk("00:00:01,000", "00:00:02,000", "Hello"),
            mk("00:00:03,000", "00:00:04,000", "Hello"),
        ];
        assert_eq!(detect_time_overlap(&no_ov).len(), 0);
        // 重叠但异文不报
        let diff = vec![
            mk("00:00:01,000", "00:00:05,000", "A"),
            mk("00:00:03,000", "00:00:07,000", "B"),
        ];
        assert_eq!(detect_time_overlap(&diff).len(), 0);
        // 非法时间过滤
        let bad = vec![
            mk("bad", "bad", "A"),
            mk("00:00:01,000", "00:00:02,000", "A"),
        ];
        assert_eq!(detect_time_overlap(&bad).len(), 0);
        // 连续重复
        let consec = vec![
            mk("00:00:01,000", "00:00:02,000", "A"),
            mk("00:00:03,000", "00:00:04,000", "A"),
            mk("00:00:05,000", "00:00:06,000", ""),
        ];
        let rep = detect_consecutive(&consec);
        assert_eq!(rep.len(), 1);
        assert_eq!((rep[0].a, rep[0].b), (0, 1));
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn longest_repeat_limits_and_budget() {
        let chars: Vec<char> = "ababab".chars().collect();
        let m = find_longest_repeat(&chars, 3).unwrap();
        assert_eq!(m.length, 2);
        assert!(m.count >= 3);
        let too_long: Vec<char> = std::iter::repeat('x')
            .take(REPEAT_MAX_LINE_LEN + 1)
            .collect();
        assert!(find_longest_repeat(&too_long, 2).is_none());
        assert!(find_longest_repeat(&['a', 'b'], 3).is_none());
    }

    #[test]
    fn keep_semantics_zero_one_two() {
        assert_eq!(compress_repeats("你好你好你好", 0), "你好你好你好");
        assert_eq!(compress_repeats("你好你好你好", 1), "你好");
        assert_eq!(compress_repeats("你好你好你好", 2), "你好你好");
        assert_eq!(compress_repeats("哈", 2), "哈");
    }

    #[test]
    fn compress_multiple_sites_and_mixed_text() {
        assert_eq!(
            compress_repeats("前缀：快来快来快来！中间 哈哈哈 尾巴", 2),
            "前缀：快来快来！中间 哈哈 尾巴"
        );
        assert_eq!(compress_repeats("　　", 2), "　　");
        assert_eq!(compress_repeats("", 2), "");
    }

    #[test]
    fn overlap_pairs_include_multiple_active_and_are_sorted() {
        let mk = |s: &str, e: &str, t: &str| DetectEntry {
            time_start: s.into(),
            time_end: e.into(),
            text: t.into(),
        };
        let entries = vec![
            mk("00:00:01,000", "00:00:09,000", "A"),
            mk("00:00:03,000", "00:00:07,000", "A"),
            mk("00:00:05,000", "00:00:08,000", "A"),
            mk("00:00:06,000", "00:00:07,000", "B"),
        ];
        let ov = detect_time_overlap(&entries);
        let pairs: Vec<(usize, usize)> = ov.iter().map(|o| (o.a, o.b)).collect();
        assert_eq!(pairs, vec![(0, 1), (0, 2), (1, 2)]);
    }

    #[test]
    fn consecutive_and_overlap_skip_empty_and_bad_times() {
        let mk = |s: &str, e: &str, t: &str| DetectEntry {
            time_start: s.into(),
            time_end: e.into(),
            text: t.into(),
        };
        let entries = vec![mk("", "", ""), mk("", "", "")];
        assert!(detect_consecutive(&entries).is_empty());
        let bad = vec![mk("bad", "bad", "A"), mk("bad", "bad", "A")];
        assert!(detect_time_overlap(&bad).is_empty());
        let consec = vec![
            mk("00:00:01,000", "00:00:02,000", "A"),
            mk("00:00:03,000", "00:00:04,000", "A"),
        ];
        assert_eq!(detect_consecutive(&consec).len(), 1);
        let one = vec![mk("00:00:01,000", "00:00:02,000", "A")];
        assert!(detect_consecutive(&one).is_empty());
    }
}
