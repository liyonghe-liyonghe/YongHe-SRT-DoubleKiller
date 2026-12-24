//! headless_clean：阶段一 benchmark 无头清理入口
//! 复用 core 管线（encoding → process → encode/write）与 GUI 默认配置，只做最小命令行参数解析。
//! 用法：headless_clean <输入文件或目录...> --out-dir <输出目录> [--recursive] [--json]
//! 退出码：0 成功；2 用法错误；3 读写/处理失败。
use regex::Regex;
use serde::Serialize;
use srt_cleaner_lib::core::duplicate::{detect_consecutive, detect_time_overlap};
use srt_cleaner_lib::core::encoding::{decode_with_detection, encode_text, EncodeOptions};
use srt_cleaner_lib::core::parsers::{
    format_from_path, normalize_format, parse_srt, parse_subtitle_generic,
};
use srt_cleaner_lib::core::process::process_subtitle_text;
use srt_cleaner_lib::services::analyze::make_process_config;
use srt_cleaner_lib::services::config::Config;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Instant;

static TRAILING_WS_MULTILINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)[ \t]+$").unwrap());

#[derive(Serialize)]
struct FileResult {
    input: String,
    output: String,
    format: String,
    encoding_in: String,
    encoding_out: String,
    entries: usize,
    changed_entries: usize,
    changed_indices: Vec<usize>,
    modified: bool,
    bad_blocks: usize,
    fallback_used: bool,
    long_line_skips: usize,
    overlaps: usize,
    consecutives: usize,
    overlap_pairs: Vec<[usize; 2]>,
    consecutive_pairs: Vec<[usize; 2]>,
    output_entries: Vec<String>,
    elapsed_ms: f64,
}

#[derive(Serialize)]
struct BenchOut {
    tool: &'static str,
    version: &'static str,
    files: Vec<FileResult>,
}

fn collect_files(paths: &[PathBuf], recursive: bool) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_file() {
            out.push(p.clone());
        } else if p.is_dir() {
            let mut stack = vec![p.clone()];
            while let Some(dir) = stack.pop() {
                let entries = fs::read_dir(&dir)
                    .map_err(|e| format!("读取目录失败 {}: {}", dir.display(), e))?;
                let mut children: Vec<PathBuf> = Vec::new();
                for ent in entries {
                    let ent = ent.map_err(|e| format!("遍历目录失败 {}: {}", dir.display(), e))?;
                    children.push(ent.path());
                }
                children.sort();
                for c in children.into_iter().rev() {
                    if c.is_dir() {
                        if recursive {
                            stack.push(c);
                        }
                    } else if c.is_file() {
                        let ext = c
                            .extension()
                            .and_then(|s| s.to_str())
                            .map(|s| s.to_lowercase())
                            .unwrap_or_default();
                        if ["srt", "ass", "ssa", "vtt", "lrc"].contains(&ext.as_str()) {
                            out.push(c);
                        }
                    }
                }
            }
        } else {
            return Err(format!("输入不存在: {}", p.display()));
        }
    }
    Ok(out)
}

fn output_entry_texts(text: &str, fmt: &str) -> Vec<String> {
    if fmt == "srt" {
        parse_srt(text).0.into_iter().map(|e| e.text).collect()
    } else {
        parse_subtitle_generic(text, fmt)
            .entries()
            .into_iter()
            .map(|e| e.text.clone())
            .collect()
    }
}

fn run_one(
    input: &Path,
    out_dir: &Path,
    cfg: &Config,
    format_override: Option<&str>,
) -> Result<FileResult, String> {
    let t0 = Instant::now();
    let input_s = input.to_string_lossy().to_string();
    let fmt = match format_override {
        Some(f) => normalize_format(f),
        None => format_from_path(&input_s),
    };
    let bytes = fs::read(input).map_err(|e| format!("读取失败 {}: {}", input_s, e))?;
    let (text, info) = decode_with_detection(&bytes);
    let pcfg = make_process_config(cfg, HashMap::new());
    let out = process_subtitle_text(&text, &fmt, &pcfg);
    let overlap_pairs: Vec<[usize; 2]> = if cfg.time_overlap {
        detect_time_overlap(&out.entries)
            .into_iter()
            .map(|o| [o.a, o.b])
            .collect()
    } else {
        Vec::new()
    };
    let consecutive_pairs: Vec<[usize; 2]> = if cfg.consecutive {
        detect_consecutive(&out.entries)
            .into_iter()
            .map(|o| [o.a, o.b])
            .collect()
    } else {
        Vec::new()
    };
    let overlaps = overlap_pairs.len();
    let consecutives = consecutive_pairs.len();

    let mut out_text = out.text.clone();
    if cfg.append_spaces {
        // 与 services/batch.rs write_with_target 一致：写入时统一清除行尾空白
        out_text = TRAILING_WS_MULTILINE
            .replace_all(&out_text, "")
            .into_owned();
    }
    let opts = EncodeOptions {
        target_encoding: &cfg.target_encoding,
        orig_encoding: &info.encoding,
        keep_bom: cfg.keep_bom,
        force_utf8_no_bom: cfg.force_utf8_no_bom,
    };
    let (out_bytes, out_enc) = encode_text(&out_text, &opts);
    fs::create_dir_all(out_dir)
        .map_err(|e| format!("创建输出目录失败 {}: {}", out_dir.display(), e))?;
    let out_path = out_dir.join(input.file_name().unwrap_or_default());
    fs::write(&out_path, &out_bytes)
        .map_err(|e| format!("写入失败 {}: {}", out_path.display(), e))?;

    let after = output_entry_texts(&out_text, &fmt);
    let mut changed_indices = Vec::new();
    for (i, e) in out.entries.iter().enumerate() {
        let after_text = after.get(i).map(|s| s.as_str()).unwrap_or("");
        if after_text != e.text {
            changed_indices.push(i);
        }
    }

    Ok(FileResult {
        input: input_s,
        output: out_path.to_string_lossy().to_string(),
        format: fmt,
        encoding_in: info.encoding.clone(),
        encoding_out: out_enc,
        entries: out.entries.len(),
        changed_entries: out.changed_count,
        changed_indices,
        modified: out.modified,
        bad_blocks: out.bad_blocks,
        fallback_used: out.fallback_used,
        long_line_skips: out.long_line_skips,
        overlaps,
        consecutives,
        overlap_pairs,
        consecutive_pairs,
        output_entries: after,
        elapsed_ms: (t0.elapsed().as_secs_f64() * 1000.0 * 100.0).round() / 100.0,
    })
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut inputs: Vec<PathBuf> = Vec::new();
    let mut out_dir: Option<PathBuf> = None;
    let mut recursive = false;
    let mut json = false;
    let mut format_override: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("--out-dir 缺少参数");
                    std::process::exit(2);
                }
                out_dir = Some(PathBuf::from(&args[i]));
            }
            "--recursive" => recursive = true,
            "--json" => json = true,
            "--format" => {
                i += 1;
                if i >= args.len() {
                    eprintln!("--format 缺少参数");
                    std::process::exit(2);
                }
                format_override = Some(args[i].clone());
            }
            other if other.starts_with("--") => {
                eprintln!("未知参数: {}", other);
                std::process::exit(2);
            }
            other => inputs.push(PathBuf::from(other)),
        }
        i += 1;
    }
    let out_dir = match out_dir {
        Some(d) => d,
        None => {
            eprintln!("用法: headless_clean <输入...> --out-dir <输出目录> [--recursive] [--json] [--format <fmt>]");
            std::process::exit(2);
        }
    };
    if inputs.is_empty() {
        eprintln!("缺少输入路径");
        std::process::exit(2);
    }
    let files = match collect_files(&inputs, recursive) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(3);
        }
    };
    let cfg = Config::default();
    let mut results = Vec::with_capacity(files.len());
    for f in &files {
        match run_one(f, &out_dir, &cfg, format_override.as_deref()) {
            Ok(r) => results.push(r),
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(3);
            }
        }
    }
    let out = BenchOut {
        tool: "headless_clean",
        version: env!("CARGO_PKG_VERSION"),
        files: results,
    };
    if json {
        println!("{}", serde_json::to_string(&out).unwrap());
    } else {
        for f in &out.files {
            println!(
                "{} -> {} | format={} enc={}->{} entries={} changed={} overlaps={} consecutives={} elapsed={}ms",
                f.input, f.output, f.format, f.encoding_in, f.encoding_out,
                f.entries, f.changed_entries, f.overlaps, f.consecutives, f.elapsed_ms
            );
        }
        println!("done: {} files", out.files.len());
    }
}
