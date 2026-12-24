//! 预览模型：双侧条目 + 每行 diff 操作序列 + 健康标注 + 编码标签 + 摘要
//! 后端算好 diff，前端只负责着色渲染
use crate::core::diff::{diff_chars, diff_tokens, DiffOp, CHAR_DIFF_MAX_LEN};
use crate::core::health::check_srt;
use crate::core::parsers::{normalize_format, parse_srt, parse_subtitle_generic};
use crate::core::process::Review;
use crate::error::AppResult;
use crate::services::analyze::ensure_processed;
use crate::state::{AppState, Summary};
use regex::Regex;
use serde::Serialize;
use std::sync::{Arc, LazyLock};
use tauri::AppHandle;

static PREVIEW_TRAILING_WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)[ \t]+$").unwrap());

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewLine {
    pub orig: String,
    pub proc: String,
    pub changed: bool,
    pub fallback: bool,
    pub ops: Option<Vec<DiffOp>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewEntry {
    pub sub_idx: usize,
    pub index_label: String,
    pub time_display: String,
    pub orig_text: String,
    pub proc_text: String,
    pub is_diff: bool,
    pub health: Option<String>,
    pub review: Option<String>,
    pub lines: Vec<PreviewLine>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewModel {
    pub idx: usize,
    pub name: String,
    pub format: String,
    pub encoding: Option<String>,
    pub enc_confidence: Option<f64>,
    pub summary: Option<Summary>,
    pub modified: bool,
    pub entries: Vec<PreviewEntry>,
    pub visible: Vec<usize>,
    pub diffs: Vec<usize>,
}

fn build_lines(orig_text: &str, proc_text: &str, strategy: &str) -> Vec<PreviewLine> {
    let o_lines: Vec<&str> = orig_text.split('\n').collect();
    let p_lines: Vec<&str> = proc_text.split('\n').collect();
    let n = o_lines.len().max(p_lines.len());
    let mut lines = Vec::with_capacity(n);
    for j in 0..n {
        let ol = o_lines.get(j).copied().unwrap_or("");
        let pl = p_lines.get(j).copied().unwrap_or("");
        if ol == pl {
            lines.push(PreviewLine {
                orig: ol.to_string(),
                proc: pl.to_string(),
                changed: false,
                fallback: false,
                ops: None,
            });
            continue;
        }
        let (ops, fallback) = match strategy {
            "char" => match diff_chars(ol, pl, CHAR_DIFF_MAX_LEN) {
                Some(o) => (Some(o), false),
                None => (None, true),
            },
            "token" => match diff_tokens(ol, pl, CHAR_DIFF_MAX_LEN) {
                Some(o) => (Some(o), false),
                None => (None, true),
            },
            _ => (None, true), // line 策略：整行高亮由外层 diff-del/diff-add 提供
        };
        lines.push(PreviewLine {
            orig: ol.to_string(),
            proc: pl.to_string(),
            changed: true,
            fallback,
            ops,
        });
    }
    lines
}

fn review_str(r: Option<&Review>) -> Option<String> {
    match r {
        Some(Review::Approved) => Some("approved".into()),
        Some(Review::Rejected) => Some("rejected".into()),
        None => None,
    }
}

pub fn build_preview(
    app: &AppHandle,
    state: &Arc<AppState>,
    idx: usize,
) -> AppResult<PreviewModel> {
    let eff = ensure_processed(app, state, idx)?;
    let (name, format, review_map, summary) = {
        let files = state.files.read();
        let f = files.get(idx).ok_or_else(|| {
            crate::error::AppError::recoverable("E_INDEX", format!("文件索引无效: {}", idx))
        })?;
        (
            f.name.clone(),
            f.format.clone(),
            f.review.clone(),
            f.summary.clone(),
        )
    };
    let cfg = state.config.read().clone();
    let preview_proc = if cfg.append_spaces {
        PREVIEW_TRAILING_WS
            .replace_all(&eff.processed, "")
            .into_owned()
    } else {
        eff.processed.clone()
    };
    let fmt = normalize_format(&format);
    let mut entries: Vec<PreviewEntry> = Vec::new();
    let mut visible: Vec<usize> = Vec::new();
    let mut diffs: Vec<usize> = Vec::new();

    if fmt == "srt" {
        let (o_entries, _) = parse_srt(&eff.content);
        let (p_entries, _) = parse_srt(&preview_proc);
        let health = check_srt(&o_entries);
        let max_len = o_entries.len().max(p_entries.len());
        for i in 0..max_len {
            let o_text = o_entries.get(i).map(|e| e.text.clone()).unwrap_or_default();
            let p_text = p_entries.get(i).map(|e| e.text.clone()).unwrap_or_default();
            let is_diff = o_text != p_text;
            let h = if health.has_time(i) {
                Some("time")
            } else if health.has_seq(i) {
                Some("seq")
            } else if health.has_empty(i) {
                Some("empty")
            } else {
                None
            };
            let index_label = o_entries
                .get(i)
                .map(|e| e.raw_index.clone())
                .unwrap_or_default();
            let time_display = o_entries
                .get(i)
                .map(|e| e.raw_time.clone())
                .unwrap_or_default();
            let review = review_str(review_map.get(&i));
            let lines = build_lines(&o_text, &p_text, &cfg.diff_strategy);
            entries.push(PreviewEntry {
                sub_idx: i,
                index_label,
                time_display,
                orig_text: o_text,
                proc_text: p_text,
                is_diff,
                health: h.map(|s| s.to_string()),
                review,
                lines,
            });
            if is_diff || !cfg.show_diff_only {
                visible.push(i);
                if is_diff {
                    diffs.push(i);
                }
            }
        }
    } else {
        let orig_parsed = parse_subtitle_generic(&eff.content, &fmt);
        let proc_parsed = parse_subtitle_generic(&preview_proc, &fmt);
        let oe = orig_parsed.entries();
        let pe = proc_parsed.entries();
        let max_len = oe.len().max(pe.len());
        for i in 0..max_len {
            let o_text = oe.get(i).map(|e| e.text.clone()).unwrap_or_default();
            let p_text = pe.get(i).map(|e| e.text.clone()).unwrap_or_default();
            let is_diff = o_text != p_text;
            let index_label = oe
                .get(i)
                .map(|e| e.display_idx.to_string())
                .unwrap_or_else(|| (i + 1).to_string());
            let time_display = oe
                .get(i)
                .map(|e| e.display_time.clone())
                .unwrap_or_default();
            let review = review_str(review_map.get(&i));
            let lines = build_lines(&o_text, &p_text, &cfg.diff_strategy);
            entries.push(PreviewEntry {
                sub_idx: i,
                index_label,
                time_display,
                orig_text: o_text,
                proc_text: p_text,
                is_diff,
                health: None,
                review,
                lines,
            });
            if is_diff || !cfg.show_diff_only {
                visible.push(i);
                if is_diff {
                    diffs.push(i);
                }
            }
        }
    }

    Ok(PreviewModel {
        idx,
        name,
        format,
        encoding: Some(eff.encoding.clone()),
        enc_confidence: Some(eff.enc_confidence),
        summary,
        modified: eff.modified,
        entries,
        visible,
        diffs,
    })
}
