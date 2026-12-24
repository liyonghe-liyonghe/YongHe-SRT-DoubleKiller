//! 差异引擎（策略模式：char / token / line；LCS 动态规划，输出统一操作序列）
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub const CHAR_DIFF_MAX_LEN: usize = 300;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffOp {
    pub t: String,
    pub s: String,
}

impl DiffOp {
    fn new(t: &str, s: String) -> Self {
        Self {
            t: t.to_string(),
            s,
        }
    }
}

fn merge_adjacent(ops: Vec<DiffOp>) -> Vec<DiffOp> {
    let mut merged: Vec<DiffOp> = Vec::new();
    for op in ops {
        if let Some(last) = merged.last_mut() {
            if last.t == op.t {
                last.s.push_str(&op.s);
                continue;
            }
        }
        merged.push(op);
    }
    merged
}

/// 通用 LCS（作用于可比较元素序列），返回交替的 eq/del/add（未合并）
fn lcs_ops<T: PartialEq + Clone>(a: &[T], b: &[T], joiner: impl Fn(&[T]) -> String) -> Vec<DiffOp> {
    let n = a.len();
    let m = b.len();
    let w = m + 1;
    let mut dp = vec![0u32; (n + 1) * w];
    for i in 1..=n {
        for j in 1..=m {
            dp[i * w + j] = if a[i - 1] == b[j - 1] {
                dp[(i - 1) * w + (j - 1)] + 1
            } else {
                dp[(i - 1) * w + j].max(dp[i * w + (j - 1)])
            };
        }
    }
    let mut ops: Vec<DiffOp> = Vec::new();
    let mut i = n;
    let mut j = m;
    while i > 0 && j > 0 {
        if a[i - 1] == b[j - 1] {
            ops.push(DiffOp::new("eq", joiner(&a[i - 1..i])));
            i -= 1;
            j -= 1;
        } else if dp[(i - 1) * w + j] >= dp[i * w + (j - 1)] {
            ops.push(DiffOp::new("del", joiner(&a[i - 1..i])));
            i -= 1;
        } else {
            ops.push(DiffOp::new("add", joiner(&b[j - 1..j])));
            j -= 1;
        }
    }
    while i > 0 {
        ops.push(DiffOp::new("del", joiner(&a[i - 1..i])));
        i -= 1;
    }
    while j > 0 {
        ops.push(DiffOp::new("add", joiner(&b[j - 1..j])));
        j -= 1;
    }
    ops.reverse();
    ops
}

/// 字符级 LCS；任一侧超过 lim 返回 None（回退整行高亮）。按 Unicode 标量处理。
pub fn diff_chars(a: &str, b: &str, max_len: usize) -> Option<Vec<DiffOp>> {
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    let lim = if max_len == 0 {
        CHAR_DIFF_MAX_LEN
    } else {
        max_len
    };
    if ca.len() > lim || cb.len() > lim {
        return None;
    }
    let raw = lcs_ops(&ca, &cb, |sl| sl.iter().collect::<String>());
    Some(merge_adjacent(raw))
}

/// 分词：连续 字母/数字/中日韩统一表意文字/CJK扩展 为词，其余（空格、标点、符号）各自成 token
pub fn tokenize_diff_input(s: &str) -> Vec<String> {
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"[A-Za-z0-9\u{3400}-\u{9FFF}\u{F900}-\u{FAFF}]+|[^\sA-Za-z0-9\u{3400}-\u{9FFF}\u{F900}-\u{FAFF}]+").unwrap()
    });
    let out: Vec<String> = RE.find_iter(s).map(|m| m.as_str().to_string()).collect();
    if out.is_empty() && !s.is_empty() {
        return vec![s.to_string()];
    }
    out
}

/// token 级 LCS（按 token 数限制）
pub fn diff_tokens(a: &str, b: &str, max_len: usize) -> Option<Vec<DiffOp>> {
    let ta = tokenize_diff_input(a);
    let tb = tokenize_diff_input(b);
    let lim = if max_len == 0 {
        CHAR_DIFF_MAX_LEN
    } else {
        max_len
    };
    if ta.len() > lim || tb.len() > lim {
        return None;
    }
    let raw = lcs_ops(&ta, &tb, |sl| sl.join(""));
    Some(merge_adjacent(raw))
}

/// 行级 LCS（整行为最小单位，无长度上限）
pub fn diff_lines(a: &str, b: &str) -> Vec<DiffOp> {
    let la: Vec<String> = a.split('\n').map(|s| s.to_string()).collect();
    let lb: Vec<String> = b.split('\n').map(|s| s.to_string()).collect();
    lcs_ops(&la, &lb, |sl| sl.join("\n"))
}

/// 策略入口：返回操作序列；line 策略返回行级操作（前端整行高亮由外层类提供）
pub fn compute(a: &str, b: &str, strategy: &str, max_len: usize) -> Option<Vec<DiffOp>> {
    match strategy {
        "token" => diff_tokens(a, b, max_len),
        "line" => Some(diff_lines(a, b)),
        _ => diff_chars(a, b, max_len),
    }
}

/// 判断字符串是否由同一字符重复组成，是则返回该字符
pub fn get_unique_char(s: &str) -> Option<char> {
    let mut it = s.chars();
    let c = it.next()?;
    if it.all(|x| x == c) {
        Some(c)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes(ops: &[DiffOp]) -> usize {
        ops.iter().filter(|o| o.t != "eq").count()
    }

    #[test]
    fn char_diff_basic() {
        let ops = diff_chars("abc", "aXc", 0).unwrap();
        assert!(changes(&ops) >= 2);
        let all_eq = diff_chars("hello", "hello", 0).unwrap();
        assert!(all_eq.iter().all(|o| o.t == "eq"));
        // 合并相邻同类型
        let ops2 = diff_chars("abcdef", "abXYef", 0).unwrap();
        assert_eq!(ops2.iter().filter(|o| o.t == "del").count(), 1);
        assert_eq!(ops2.iter().filter(|o| o.t == "add").count(), 1);
        // 超长回退
        let long = "x".repeat(301);
        assert!(diff_chars(&long, "y", 0).is_none());
    }

    #[test]
    fn token_and_line_diff() {
        let ops = diff_tokens("你好 世界", "你好 地球", 0).unwrap();
        assert!(ops.iter().any(|o| o.t == "del" && o.s == "世界"));
        assert!(ops.iter().any(|o| o.t == "add" && o.s == "地球"));
        let lines = diff_lines("a\nb\nc", "a\nx\nc");
        assert_eq!(lines.iter().filter(|o| o.t == "del").count(), 1);
        assert_eq!(lines.iter().filter(|o| o.t == "add").count(), 1);
        assert_eq!(get_unique_char("好好好"), Some('好'));
        assert_eq!(get_unique_char("你好"), None);
        // line 策略无上限
        let big = "z".repeat(400);
        assert!(compute(&big, "q", "line", 300).is_some());
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn char_diff_insert_delete_replace() {
        let ops = diff_chars("abc", "abXc", 100).unwrap();
        assert!(ops.iter().any(|o| o.t == "add" && o.s == "X"));
        let joined: String = ops
            .iter()
            .filter(|o| o.t != "del")
            .map(|o| o.s.clone())
            .collect();
        assert_eq!(joined, "abXc");
        let del = diff_chars("abcd", "ad", 100).unwrap();
        assert!(del.iter().any(|o| o.t == "del" && o.s == "bc"));
    }

    #[test]
    fn char_diff_limit_returns_none() {
        let long = "a".repeat(10);
        assert!(diff_chars(&long, "b", 5).is_none());
        assert!(diff_chars("a", &long, 5).is_none());
        assert!(diff_chars(&long, &long, 0).is_some());
    }

    #[test]
    fn tokenize_splits_words_and_punctuation() {
        let toks = tokenize_diff_input("Hello, 世界!");
        assert_eq!(toks, vec!["Hello", ",", "世界", "!"]);
        let ops = diff_tokens("你好世界", "你好朋友", 100).unwrap();
        assert!(ops.iter().any(|o| o.t == "del"));
        assert!(ops.iter().any(|o| o.t == "add"));
    }

    #[test]
    fn line_diff_and_strategy_entry_and_unique_char() {
        let ops = diff_lines("a\nb\nc", "a\nX\nc");
        assert!(ops.iter().any(|o| o.t == "del" && o.s == "b"));
        assert!(ops.iter().any(|o| o.t == "add" && o.s == "X"));
        assert!(compute("a", "b", "line", 1).is_some());
        assert!(compute("a", "b", "char", 1).is_some());
        assert_eq!(get_unique_char("aaaa"), Some('a'));
        assert_eq!(get_unique_char("aab"), None);
        assert_eq!(get_unique_char(""), None);
    }
}
