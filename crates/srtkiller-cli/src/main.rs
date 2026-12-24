//! srtkiller CLI（阶段二 v1）：
//!   srtkiller scan <输入...> [--recursive] [--preset default] [--json]
//!   srtkiller clean <输入...> --out <copy|overwrite|out-dir> [--out-dir <目录>] ...
//!   srtkiller watch <目录...> --out <copy|out-dir> [--out-dir <目录>] [--debounce-ms 500] [--once] [--log-file <jsonl>]
//!   srtkiller presets list|show|validate
//!
//! 退出码契约：0 正常/无待改；1 --check 发现需清理内容；2 用法/配置/预设错误；3 I/O 或部分文件失败；4 守护致命错误。
mod presets;
mod watch;

use serde::Serialize;
use srtkiller_core::encoding::decode_with_detection;
use srtkiller_core::pipeline::{
    analyze_file, apply_batch, scan_files_detailed, CleanOutcome, CoreError, OutMode,
};
use srtkiller_core::rules::CleanRules;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

pub const EXIT_OK: i32 = 0;
pub const EXIT_NEEDS_CLEAN: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_IO: i32 = 3;
pub const EXIT_WATCH_FATAL: i32 = 4;

pub const TOOL_NAME: &str = "srtkiller";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Scan,
    Clean,
    Watch,
    Presets,
}

pub struct Options {
    pub positional: Vec<String>,
    pub out: Option<String>,
    pub out_dir: Option<String>,
    pub preset: Option<String>,
    pub symbols: Option<String>,
    pub encoding: Option<String>,
    pub jobs: usize,
    pub dry_run: bool,
    pub check: bool,
    pub report: Option<String>,
    pub report_format: String,
    pub json: bool,
    pub quiet: bool,
    pub recursive: Option<bool>,
    pub keep_repeats: Option<i64>,
    pub char_repeat: Option<bool>,
    pub time_overlap: Option<bool>,
    pub consecutive: Option<bool>,
    pub exact: Option<bool>,
    pub symbols_enabled: Option<bool>,
    pub append_spaces: Option<bool>,
    pub debounce_ms: u64,
    pub once: bool,
    pub log_file: Option<String>,
    pub help: bool,
    pub version: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            positional: Vec::new(),
            out: None,
            out_dir: None,
            preset: None,
            symbols: None,
            encoding: None,
            jobs: 1,
            dry_run: false,
            check: false,
            report: None,
            report_format: "json".into(),
            json: false,
            quiet: false,
            recursive: None,
            keep_repeats: None,
            char_repeat: None,
            time_overlap: None,
            consecutive: None,
            exact: None,
            symbols_enabled: None,
            append_spaces: None,
            debounce_ms: 500,
            once: false,
            log_file: None,
            help: false,
            version: false,
        }
    }
}

fn usage_text(cmd: Option<Cmd>) -> &'static str {
    match cmd {
        None => {
            "用法:\n  srtkiller scan <输入...> [--recursive|--no-recursive] [--preset default] [--json] [规则参数]\n  srtkiller clean <输入...> --out <copy|overwrite|out-dir> [--out-dir <目录>] [--dry-run] [--check] [--report <路径>] [--report-format json|csv] [--json] [--quiet] [选项]\n  srtkiller watch <目录...> --out <copy|out-dir> [--out-dir <目录>] [--debounce-ms 500] [--once] [--log-file <jsonl>] [选项]\n  srtkiller presets list|show <名称>|validate <文件>\n选项:\n  --preset <名称|文件>     内置场景预设（default / safe-clean / asr-repeat / bilingual-merge / short-drama）或 *.srtpreset.json 文件\n  --symbols <文件>         按行读取要删除的特定字符/串（UTF-8/自动识别编码）\n  --encoding <auto|keep|utf-8|utf-8-bom>  输出编码策略（默认 auto 与 GUI 默认一致：UTF-8 无 BOM）\n  --jobs <N>               并行处理的文件数（默认 1）\n  --keep-repeats <0..10>   行内连续重复保留份数（默认 2）\n  --no-char-repeat / --no-time-overlap / --no-consecutive / --no-exact / --no-symbols / --no-append-spaces / --no-recursive\n  -h, --help；-V, --version\n退出码: 0 正常/无待改；1 --check 发现需清理；2 用法/配置/预设错误；3 I/O 或部分失败；4 守护致命错误"
        }
        Some(Cmd::Scan) => "用法: srtkiller scan <输入文件或目录...> [--recursive|--no-recursive] [--preset default] [--json] [规则参数]",
        Some(Cmd::Clean) => "用法: srtkiller clean <输入文件或目录...> --out <copy|overwrite|out-dir> [--out-dir <目录>] [--preset default] [--symbols <文件>] [--encoding <auto|keep|utf-8|utf-8-bom>] [--jobs <N>] [--dry-run] [--check] [--report <路径>] [--report-format json|csv] [--json] [--quiet] [规则参数]",
        Some(Cmd::Watch) => "用法: srtkiller watch <目录...> --out <copy|out-dir> [--out-dir <目录>] [--preset default] [--debounce-ms 500] [--once] [--log-file <jsonl>] [规则参数]",
        Some(Cmd::Presets) => "用法: srtkiller presets list | show <名称> | validate <文件>",
    }
}

fn next_val(norm: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    norm.get(*i)
        .cloned()
        .ok_or_else(|| format!("参数 {} 缺少取值", flag))
}

fn parse_args(args: &[String], cmd: Cmd) -> Result<Options, String> {
    let mut o = Options::default();
    // 预处理：把 `--flag=value` 规整为两条，便于统一解析。
    let mut norm: Vec<String> = Vec::with_capacity(args.len());
    for a in args {
        if let Some((k, v)) = a.split_once('=') {
            if k.starts_with("--") && k.len() > 2 {
                norm.push(k.to_string());
                norm.push(v.to_string());
                continue;
            }
        }
        norm.push(a.clone());
    }
    let mut i = 0usize;
    while i < norm.len() {
        let flag = norm[i].clone();
        match flag.as_str() {
            "-h" | "--help" => o.help = true,
            "-V" | "--version" => o.version = true,
            "--json" => o.json = true,
            "--quiet" => o.quiet = true,
            "--dry-run" => o.dry_run = true,
            "--check" => o.check = true,
            "--once" => o.once = true,
            "--recursive" => o.recursive = Some(true),
            "--no-recursive" => o.recursive = Some(false),
            "--no-char-repeat" => o.char_repeat = Some(false),
            "--no-time-overlap" => o.time_overlap = Some(false),
            "--no-consecutive" => o.consecutive = Some(false),
            "--no-exact" => o.exact = Some(false),
            "--no-symbols" => o.symbols_enabled = Some(false),
            "--no-append-spaces" => o.append_spaces = Some(false),
            "--out" => o.out = Some(next_val(&norm, &mut i, "--out")?),
            "--out-dir" => o.out_dir = Some(next_val(&norm, &mut i, "--out-dir")?),
            "--preset" => o.preset = Some(next_val(&norm, &mut i, "--preset")?),
            "--symbols" => o.symbols = Some(next_val(&norm, &mut i, "--symbols")?),
            "--encoding" => o.encoding = Some(next_val(&norm, &mut i, "--encoding")?),
            "--report" => o.report = Some(next_val(&norm, &mut i, "--report")?),
            "--report-format" => o.report_format = next_val(&norm, &mut i, "--report-format")?,
            "--log-file" => o.log_file = Some(next_val(&norm, &mut i, "--log-file")?),
            "--jobs" => {
                let v = next_val(&norm, &mut i, "--jobs")?;
                let n: usize = v
                    .parse()
                    .map_err(|_| format!("--jobs 需要正整数，收到: {}", v))?;
                if n < 1 {
                    return Err("--jobs 必须 >= 1".into());
                }
                o.jobs = n;
            }
            "--keep-repeats" => {
                let v = next_val(&norm, &mut i, "--keep-repeats")?;
                let n: i64 = v
                    .parse()
                    .map_err(|_| format!("--keep-repeats 需要 0..=10 的整数，收到: {}", v))?;
                if !(0..=10).contains(&n) {
                    return Err(format!("--keep-repeats 超出范围 0..=10: {}", n));
                }
                o.keep_repeats = Some(n);
            }
            "--debounce-ms" => {
                let v = next_val(&norm, &mut i, "--debounce-ms")?;
                o.debounce_ms = v
                    .parse()
                    .map_err(|_| format!("--debounce-ms 需要非负整数，收到: {}", v))?;
            }
            other if other.starts_with('-') && other != "-" => {
                return Err(format!("未知参数: {}（{}）", other, usage_text(Some(cmd))));
            }
            _ => o.positional.push(flag),
        }
        i += 1;
    }
    Ok(o)
}

fn apply_encoding(rules: &mut CleanRules, enc: &str) -> Result<(), String> {
    match enc {
        "auto" => {}
        "keep" => {
            rules.target_encoding = String::new();
            rules.keep_bom = true;
            rules.force_utf8_no_bom = false;
        }
        "utf-8" => {
            rules.target_encoding = String::new();
            rules.force_utf8_no_bom = true;
            rules.keep_bom = true;
        }
        "utf-8-bom" => {
            rules.target_encoding = "utf8bom".into();
            rules.force_utf8_no_bom = false;
        }
        other => {
            return Err(format!(
                "--encoding 取值非法: {}（允许 auto | keep | utf-8 | utf-8-bom）",
                other
            ));
        }
    }
    Ok(())
}

fn load_symbols(path: &str) -> Result<Vec<String>, String> {
    let bytes = fs::read(path).map_err(|e| format!("读取符号文件失败 {}: {}", path, e))?;
    let (text, _enc) = decode_with_detection(&bytes);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if seen.insert(t.to_string()) {
            out.push(t.to_string());
        }
    }
    Ok(out)
}

fn build_rules(o: &Options) -> Result<CleanRules, String> {
    let mut r = match &o.preset {
        Some(p) if p != "default" => match presets::resolve_preset(p, VERSION) {
            Ok(preset) => {
                let rules = preset.normalized_rules();
                rules
                    .validate()
                    .map_err(|e| format!("预设 {} 校验失败: {}", preset.id, e))?;
                rules
            }
            Err(e) => return Err(format!("预设错误 {}", e)),
        },
        _ => CleanRules::default(),
    };
    // 显式命令行参数覆盖预设/默认值（未提及的字段沿用预设或默认）
    if let Some(v) = o.exact {
        r.exact = v;
    }
    if let Some(v) = o.time_overlap {
        r.time_overlap = v;
    }
    if let Some(v) = o.consecutive {
        r.consecutive = v;
    }
    if let Some(v) = o.char_repeat {
        r.char_repeat = v;
    }
    if let Some(v) = o.symbols_enabled {
        r.symbols_enabled = v;
    }
    if let Some(v) = o.append_spaces {
        r.append_spaces = v;
    }
    if let Some(v) = o.recursive {
        r.recursive = v;
    }
    if let Some(k) = o.keep_repeats {
        r.keep_repeats = k;
    }
    if let Some(enc) = &o.encoding {
        apply_encoding(&mut r, enc)?;
    }
    if let Some(sp) = &o.symbols {
        let syms = load_symbols(sp)?;
        r.symbols_enabled = true;
        r.symbols = syms;
    }
    r.validate()?;
    Ok(r)
}

fn exit_for_core(e: &CoreError) -> i32 {
    match e.code.as_str() {
        "E_USAGE" | "E_FORMAT" | "E_CONFIG" | "E_PRESET" => EXIT_USAGE,
        _ => EXIT_IO,
    }
}

// ---------------------------------------------------------------- scan

#[derive(Serialize)]
struct ScanItemOut {
    path: String,
    format: String,
    encoding: String,
    enc_confidence: f64,
    entries: usize,
    changed_entries: usize,
    modified: bool,
    overlaps: usize,
    consecutives: usize,
    bad_blocks: usize,
    fallback_used: bool,
    long_line_skips: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[derive(Serialize, Default)]
struct ScanSummary {
    files: usize,
    ok: usize,
    errors: usize,
    entries: usize,
    changed_entries: usize,
    modified_files: usize,
    overlaps: usize,
    consecutives: usize,
}

#[derive(Serialize)]
struct ScanDoc {
    tool: &'static str,
    version: &'static str,
    command: &'static str,
    files: Vec<ScanItemOut>,
    summary: ScanSummary,
}

fn cmd_scan(o: &Options) -> i32 {
    if o.positional.is_empty() {
        eprintln!("{}", usage_text(Some(Cmd::Scan)));
        return EXIT_USAGE;
    }
    let rules = match build_rules(o) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}", e);
            return EXIT_USAGE;
        }
    };
    let inputs: Vec<PathBuf> = o.positional.iter().map(PathBuf::from).collect();
    let scanned = match scan_files_detailed(&inputs, rules.recursive) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e.message);
            return exit_for_core(&e);
        }
    };
    let mut files: Vec<ScanItemOut> = Vec::new();
    let mut summary = ScanSummary::default();
    for it in &scanned {
        summary.files += 1;
        match analyze_file(&it.path, &rules) {
            Ok(a) => {
                summary.ok += 1;
                summary.entries += a.entries;
                summary.changed_entries += a.changed_entries;
                if a.modified {
                    summary.modified_files += 1;
                }
                summary.overlaps += a.overlaps.len();
                summary.consecutives += a.consecutives.len();
                files.push(ScanItemOut {
                    path: a.path,
                    format: a.format,
                    encoding: a.encoding,
                    enc_confidence: a.enc_confidence,
                    entries: a.entries,
                    changed_entries: a.changed_entries,
                    modified: a.modified,
                    overlaps: a.overlaps.len(),
                    consecutives: a.consecutives.len(),
                    bad_blocks: a.bad_blocks,
                    fallback_used: a.fallback_used,
                    long_line_skips: a.long_line_skips,
                    error: None,
                });
            }
            Err(e) => {
                summary.errors += 1;
                files.push(ScanItemOut {
                    path: it.path.to_string_lossy().to_string(),
                    format: String::new(),
                    encoding: String::new(),
                    enc_confidence: 0.0,
                    entries: 0,
                    changed_entries: 0,
                    modified: false,
                    overlaps: 0,
                    consecutives: 0,
                    bad_blocks: 0,
                    fallback_used: false,
                    long_line_skips: 0,
                    error: Some(e.message),
                });
            }
        }
    }
    let doc = ScanDoc {
        tool: TOOL_NAME,
        version: VERSION,
        command: "scan",
        files,
        summary,
    };
    if o.json {
        println!("{}", serde_json::to_string_pretty(&doc).unwrap());
    } else if !o.quiet {
        for f in &doc.files {
            if let Some(err) = &f.error {
                println!("[错误] {} | {}", f.path, err);
            } else {
                let tag = if f.modified { "需清理" } else { "无改动" };
                println!(
                    "[{}] {} | entries={} changed={} overlaps={} consecutives={} enc={} format={}",
                    tag,
                    f.path,
                    f.entries,
                    f.changed_entries,
                    f.overlaps,
                    f.consecutives,
                    f.encoding,
                    f.format
                );
            }
        }
        println!(
            "scan: files={} ok={} errors={} entries={} changed_entries={} modified_files={} overlaps={} consecutives={}",
            doc.summary.files, doc.summary.ok, doc.summary.errors, doc.summary.entries,
            doc.summary.changed_entries, doc.summary.modified_files, doc.summary.overlaps, doc.summary.consecutives
        );
    }
    if doc.summary.errors > 0 {
        EXIT_IO
    } else {
        EXIT_OK
    }
}

// ---------------------------------------------------------------- clean

#[derive(Serialize)]
struct ReportItem {
    path: String,
    action: String,
    ok: String,
    reason: String,
    output: String,
    format: String,
    encoding_in: String,
    encoding_out: String,
    entries: usize,
    changed_entries: usize,
    modified: bool,
    elapsed_ms: f64,
}

#[derive(Serialize, Clone)]
struct ReportSummary {
    total: usize,
    success: usize,
    failed: usize,
    changed_files: usize,
    changed_entries: usize,
}

#[derive(Serialize)]
struct ReportDoc {
    tool: &'static str,
    version: &'static str,
    command: &'static str,
    time: String,
    dry_run: bool,
    check: bool,
    summary: ReportSummary,
    items: Vec<ReportItem>,
}

#[derive(Serialize)]
struct CleanDoc<'a> {
    tool: &'static str,
    version: &'static str,
    command: &'static str,
    dry_run: bool,
    check: bool,
    summary: ReportSummary,
    items: &'a [CleanOutcome],
}

fn summarize(outcomes: &[CleanOutcome]) -> ReportSummary {
    ReportSummary {
        total: outcomes.len(),
        success: outcomes.iter().filter(|o| o.ok).count(),
        failed: outcomes.iter().filter(|o| !o.ok).count(),
        changed_files: outcomes.iter().filter(|o| o.modified).count(),
        changed_entries: outcomes.iter().map(|o| o.changed_entries).sum(),
    }
}

fn report_items(outcomes: &[CleanOutcome]) -> Vec<ReportItem> {
    outcomes
        .iter()
        .map(|o| ReportItem {
            path: o.input.clone(),
            action: o.action.clone(),
            ok: if o.ok {
                "成功".into()
            } else {
                "失败".into()
            },
            reason: o.reason.clone(),
            output: o.output.clone(),
            format: o.format.clone(),
            encoding_in: o.encoding_in.clone(),
            encoding_out: o.encoding_out.clone(),
            entries: o.entries,
            changed_entries: o.changed_entries,
            modified: o.modified,
            elapsed_ms: o.elapsed_ms,
        })
        .collect()
}

fn csv_cell(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\r') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_report(
    path: &str,
    format: &str,
    outcomes: &[CleanOutcome],
    o: &Options,
) -> Result<(), String> {
    let p = PathBuf::from(path);
    if let Some(parent) = p.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建报告目录失败 {}: {}", parent.display(), e))?;
        }
    }
    if format == "csv" {
        let mut lines: Vec<String> = vec!["文件路径,操作,结果,说明".to_string()];
        for it in report_items(outcomes) {
            lines.push(format!(
                "{},{},{},{}",
                csv_cell(&it.path),
                csv_cell(&it.action),
                csv_cell(&it.ok),
                csv_cell(&it.reason)
            ));
        }
        let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(lines.join("\r\n").as_bytes());
        fs::write(&p, &bytes).map_err(|e| format!("写入报告失败 {}: {}", p.display(), e))?;
        return Ok(());
    }
    let doc = ReportDoc {
        tool: TOOL_NAME,
        version: VERSION,
        command: "clean",
        time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        dry_run: o.dry_run || o.check,
        check: o.check,
        summary: summarize(outcomes),
        items: report_items(outcomes),
    };
    let data = serde_json::to_string_pretty(&doc).map_err(|e| format!("报告序列化失败: {}", e))?;
    fs::write(&p, data.as_bytes()).map_err(|e| format!("写入报告失败 {}: {}", p.display(), e))?;
    Ok(())
}

fn resolve_out_mode(o: &Options) -> Result<OutMode, String> {
    let out = match &o.out {
        Some(v) => v.as_str(),
        None => {
            if o.check || o.dry_run {
                "copy"
            } else {
                return Err("clean 需要 --out <copy|overwrite|out-dir>".into());
            }
        }
    };
    match out {
        "copy" => {
            if o.out_dir.is_some() {
                return Err("--out-dir 只能与 --out out-dir 搭配使用".into());
            }
            Ok(OutMode::Copy)
        }
        "overwrite" => {
            if o.out_dir.is_some() {
                return Err("--out-dir 只能与 --out out-dir 搭配使用".into());
            }
            Ok(OutMode::Overwrite)
        }
        "out-dir" => {
            let d = o
                .out_dir
                .as_ref()
                .ok_or_else(|| "--out out-dir 必须同时提供 --out-dir <目录>".to_string())?;
            Ok(OutMode::OutDir(PathBuf::from(d)))
        }
        other => Err(format!(
            "--out 取值非法: {}（允许 copy | overwrite | out-dir）",
            other
        )),
    }
}

fn cmd_clean(o: &Options) -> i32 {
    if o.positional.is_empty() {
        eprintln!("{}", usage_text(Some(Cmd::Clean)));
        return EXIT_USAGE;
    }
    if o.report_format != "json" && o.report_format != "csv" {
        eprintln!(
            "--report-format 取值非法: {}（允许 json | csv）",
            o.report_format
        );
        return EXIT_USAGE;
    }
    let rules = match build_rules(o) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}", e);
            return EXIT_USAGE;
        }
    };
    let out_mode = match resolve_out_mode(o) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{}", e);
            return EXIT_USAGE;
        }
    };
    let inputs: Vec<PathBuf> = o.positional.iter().map(PathBuf::from).collect();
    let scanned = match scan_files_detailed(&inputs, rules.recursive) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{}", e.message);
            return exit_for_core(&e);
        }
    };
    let dry = o.dry_run || o.check;
    let outcomes = apply_batch(&scanned, &rules, &out_mode, dry, o.jobs);

    if let Some(rp) = &o.report {
        if let Err(e) = write_report(rp, &o.report_format, &outcomes, o) {
            eprintln!("{}", e);
            return EXIT_IO;
        }
    }

    let summary = summarize(&outcomes);
    if o.json {
        let doc = CleanDoc {
            tool: TOOL_NAME,
            version: VERSION,
            command: "clean",
            dry_run: dry,
            check: o.check,
            summary: summary.clone(),
            items: &outcomes,
        };
        println!("{}", serde_json::to_string_pretty(&doc).unwrap());
    } else if !o.quiet {
        for it in &outcomes {
            if it.ok {
                println!(
                    "[成功] {} {} -> {} | entries={} changed={} encoding={}->{} {:.2}ms",
                    it.action,
                    it.input,
                    it.output,
                    it.entries,
                    it.changed_entries,
                    it.encoding_in,
                    it.encoding_out,
                    it.elapsed_ms
                );
            } else {
                println!("[失败] {} {} | {}", it.action, it.input, it.reason);
            }
        }
        println!(
            "clean: files={} success={} failed={} changed_files={} changed_entries={} dry_run={} check={}",
            summary.total, summary.success, summary.failed, summary.changed_files,
            summary.changed_entries, dry, o.check
        );
    } else {
        for it in outcomes.iter().filter(|i| !i.ok) {
            eprintln!("[失败] {} {} | {}", it.action, it.input, it.reason);
        }
    }

    if summary.failed > 0 {
        return EXIT_IO;
    }
    if o.check && outcomes.iter().any(|i| i.modified) {
        return EXIT_NEEDS_CLEAN;
    }
    EXIT_OK
}

// ---------------------------------------------------------------- watch

pub struct WatchConfig {
    pub inputs: Vec<PathBuf>,
    pub out_mode: OutMode,
    pub rules: CleanRules,
    pub debounce_ms: u64,
    pub once: bool,
    pub log_file: Option<PathBuf>,
}

fn cmd_watch(o: &Options) -> i32 {
    if o.positional.is_empty() {
        eprintln!("{}", usage_text(Some(Cmd::Watch)));
        return EXIT_USAGE;
    }
    let rules = match build_rules(o) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{}", e);
            return EXIT_USAGE;
        }
    };
    let out_mode = match &o.out {
        Some(v) if v == "copy" => {
            if o.out_dir.is_some() {
                eprintln!("--out-dir 只能与 --out out-dir 搭配使用");
                return EXIT_USAGE;
            }
            OutMode::Copy
        }
        Some(v) if v == "out-dir" => match &o.out_dir {
            Some(d) => OutMode::OutDir(PathBuf::from(d)),
            None => {
                eprintln!("--out out-dir 必须同时提供 --out-dir <目录>");
                return EXIT_USAGE;
            }
        },
        Some(v) if v == "overwrite" => {
            eprintln!("watch 模式不允许 --out overwrite（守护模式默认不覆盖源文件）");
            return EXIT_USAGE;
        }
        Some(other) => {
            eprintln!("--out 取值非法: {}（watch 允许 copy | out-dir）", other);
            return EXIT_USAGE;
        }
        None => {
            eprintln!("watch 需要 --out <copy|out-dir>");
            return EXIT_USAGE;
        }
    };
    let cfg = WatchConfig {
        inputs: o.positional.iter().map(PathBuf::from).collect(),
        out_mode,
        rules,
        debounce_ms: o.debounce_ms,
        once: o.once,
        log_file: o.log_file.as_ref().map(PathBuf::from),
    };
    watch::run(cfg)
}

// ---------------------------------------------------------------- presets

fn builtin_list() -> Vec<String> {
    let mut ids = vec!["default".to_string()];
    ids.extend(presets::BUILTIN_IDS.iter().map(|s| s.to_string()));
    ids
}

fn cmd_presets(o: &Options) -> i32 {
    let sub = o.positional.first().map(|s| s.as_str()).unwrap_or("");
    match sub {
        "list" => {
            if o.positional.len() != 1 {
                eprintln!("{}", usage_text(Some(Cmd::Presets)));
                return EXIT_USAGE;
            }
            let ids = builtin_list();
            if o.json {
                println!("{}", serde_json::json!({ "presets": ids }));
            } else {
                for id in ids {
                    println!("{}", id);
                }
            }
            EXIT_OK
        }
        "show" => {
            let spec = o.positional.get(1).map(|s| s.as_str()).unwrap_or("");
            if spec.is_empty() {
                eprintln!("{}", usage_text(Some(Cmd::Presets)));
                return EXIT_USAGE;
            }
            match presets::show_preset(spec, VERSION) {
                Ok(text) => {
                    println!("{}", text);
                    EXIT_OK
                }
                Err(e) => {
                    eprintln!("预设错误 {}", e);
                    EXIT_USAGE
                }
            }
        }
        "validate" => {
            let file = match o.positional.get(1) {
                Some(f) => f.as_str(),
                None => {
                    eprintln!("{}", usage_text(Some(Cmd::Presets)));
                    return EXIT_USAGE;
                }
            };
            let bytes = match fs::read(file) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("[<file>] 读取预设文件失败 {}: {}", file, e);
                    return EXIT_USAGE;
                }
            };
            match srtkiller_core::preset::parse_preset_bytes(&bytes, VERSION) {
                Ok(p) => {
                    if o.json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "valid": true, "id": p.id, "version": p.version,
                                "minAppVersion": p.min_app_version, "rules": p.rules
                            })
                        );
                    } else {
                        println!(
                            "VALID: id={} version={} minAppVersion={} rules.keep_repeats={}",
                            p.id, p.version, p.min_app_version, p.rules.keep_repeats
                        );
                    }
                    EXIT_OK
                }
                Err(e) => {
                    eprintln!("预设校验失败 {}", e);
                    EXIT_USAGE
                }
            }
        }
        _ => {
            eprintln!("{}", usage_text(Some(Cmd::Presets)));
            EXIT_USAGE
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("{}", usage_text(None));
        std::process::exit(EXIT_USAGE);
    }
    let (sub, rest) = (args[0].as_str(), &args[1..]);
    if sub == "-h" || sub == "--help" || sub == "help" {
        println!("{}", usage_text(None));
        std::process::exit(EXIT_OK);
    }
    if sub == "-V" || sub == "--version" || sub == "version" {
        println!("{} {}", TOOL_NAME, VERSION);
        std::process::exit(EXIT_OK);
    }
    let cmd = match sub {
        "scan" => Cmd::Scan,
        "clean" => Cmd::Clean,
        "watch" => Cmd::Watch,
        "presets" => Cmd::Presets,
        other => {
            eprintln!("未知子命令: {}\n{}", other, usage_text(None));
            std::process::exit(EXIT_USAGE);
        }
    };
    let opts = match parse_args(rest, cmd) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("{}", e);
            std::process::exit(EXIT_USAGE);
        }
    };
    if opts.help {
        println!("{}", usage_text(Some(cmd)));
        std::process::exit(EXIT_OK);
    }
    if opts.version {
        println!("{} {}", TOOL_NAME, VERSION);
        std::process::exit(EXIT_OK);
    }
    let code = match cmd {
        Cmd::Scan => cmd_scan(&opts),
        Cmd::Clean => cmd_clean(&opts),
        Cmd::Watch => cmd_watch(&opts),
        Cmd::Presets => cmd_presets(&opts),
    };
    std::process::exit(code);
}

#[cfg(test)]
mod stage4_tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp(tag: &str) -> PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d = std::env::temp_dir().join(format!(
            "srtkiller_cli_unit_{}_{}_{}",
            tag,
            std::process::id(),
            n
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_all_subcommands_and_flags() {
        let o = parse_args(
            &args(&[
                "dir1",
                "--out=copy",
                "--jobs",
                "3",
                "--keep-repeats=1",
                "--encoding",
                "keep",
                "--no-time-overlap",
                "--no-symbols",
                "--no-append-spaces",
                "--check",
                "--json",
                "--quiet",
                "--report",
                "r.json",
                "--report-format",
                "csv",
                "--preset",
                "default",
                "--symbols",
                "s.txt",
            ]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(o.positional, vec!["dir1"]);
        assert_eq!(o.out.as_deref(), Some("copy"));
        assert_eq!(o.jobs, 3);
        assert_eq!(o.keep_repeats, Some(1));
        assert_eq!(o.encoding.as_deref(), Some("keep"));
        assert_eq!(o.time_overlap, Some(false));
        assert_eq!(o.symbols_enabled, Some(false));
        assert_eq!(o.append_spaces, Some(false));
        assert!(o.check && o.json && o.quiet);
        assert_eq!(o.report_format, "csv");
        assert_eq!(o.preset.as_deref(), Some("default"));
        let w = parse_args(
            &args(&[
                "d",
                "--out",
                "copy",
                "--debounce-ms",
                "250",
                "--once",
                "--no-recursive",
                "--no-char-repeat",
                "--no-consecutive",
                "--no-exact",
                "--recursive",
                "--log-file",
                "l.jsonl",
            ]),
            Cmd::Watch,
        )
        .unwrap();
        assert_eq!(w.debounce_ms, 250);
        assert!(w.once);
        assert_eq!(w.recursive, Some(true));
        assert_eq!(w.char_repeat, Some(false));
        assert_eq!(w.consecutive, Some(false));
        assert_eq!(w.exact, Some(false));
        assert_eq!(w.log_file.as_deref(), Some("l.jsonl"));
        let h = parse_args(&args(&["--help"]), Cmd::Scan).unwrap();
        assert!(h.help);
        let v = parse_args(&args(&["-V"]), Cmd::Scan).unwrap();
        assert!(v.version);
        assert!(parse_args(&args(&["--jobs", "0"]), Cmd::Clean).is_err());
        assert!(parse_args(&args(&["--keep-repeats", "11"]), Cmd::Clean).is_err());
        assert!(parse_args(&args(&["--debounce-ms", "abc"]), Cmd::Watch).is_err());
        assert!(parse_args(&args(&["--out"]), Cmd::Clean).is_err());
        assert!(parse_args(&args(&["--unknown"]), Cmd::Scan).is_err());
        assert!(usage_text(None).contains("srtkiller"));
        assert!(usage_text(Some(Cmd::Presets)).contains("presets"));
    }

    #[test]
    fn encoding_symbols_presets_and_exit_mapping() {
        let dir = tmp("rules");
        let sym = dir.join("syms.txt");
        fs::write(&sym, "# comment\n★\n★\n  \n（音效）\n").unwrap();
        let syms = load_symbols(sym.to_str().unwrap()).unwrap();
        assert_eq!(syms, vec!["★".to_string(), "（音效）".to_string()]);
        assert!(load_symbols(dir.join("missing.txt").to_str().unwrap()).is_err());
        let mut r = CleanRules::default();
        apply_encoding(&mut r, "auto").unwrap();
        assert!(r.force_utf8_no_bom);
        apply_encoding(&mut r, "keep").unwrap();
        assert!(!r.force_utf8_no_bom);
        apply_encoding(&mut r, "utf-8").unwrap();
        assert!(r.force_utf8_no_bom);
        apply_encoding(&mut r, "utf-8-bom").unwrap();
        assert_eq!(r.target_encoding, "utf8bom");
        assert!(apply_encoding(&mut r, "latin1").is_err());

        let o = parse_args(
            &args(&[
                "src",
                "--preset",
                "asr-repeat",
                "--keep-repeats",
                "3",
                "--no-time-overlap",
                "--encoding",
                "keep",
                "--symbols",
                sym.to_str().unwrap(),
            ]),
            Cmd::Clean,
        )
        .unwrap();
        let rules = build_rules(&o).unwrap();
        assert_eq!(rules.keep_repeats, 3);
        assert!(!rules.time_overlap);
        assert!(!rules.force_utf8_no_bom);
        assert!(rules.symbols_enabled);
        assert_eq!(rules.symbols, syms);
        // 显式参数覆盖预设；未知预设报错
        let o2 = parse_args(&args(&["src", "--preset", "short-drama"]), Cmd::Clean).unwrap();
        let r2 = build_rules(&o2).unwrap();
        assert!(r2.time_overlap);
        assert!(build_rules(
            &parse_args(&args(&["src", "--preset", "no-such"]), Cmd::Clean).unwrap()
        )
        .is_err());
        assert_eq!(exit_for_core(&CoreError::new("E_USAGE", "x")), EXIT_USAGE);
        assert_eq!(exit_for_core(&CoreError::new("E_FORMAT", "x")), EXIT_USAGE);
        assert_eq!(exit_for_core(&CoreError::new("E_IO", "x")), EXIT_IO);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn out_mode_report_csv_and_summarize() {
        let dir = tmp("report");
        assert_eq!(
            resolve_out_mode(&parse_args(&args(&["x", "--out", "copy"]), Cmd::Clean).unwrap())
                .unwrap(),
            OutMode::Copy
        );
        assert_eq!(
            resolve_out_mode(&parse_args(&args(&["x", "--out", "overwrite"]), Cmd::Clean).unwrap())
                .unwrap(),
            OutMode::Overwrite
        );
        let od = resolve_out_mode(
            &parse_args(
                &args(&["x", "--out", "out-dir", "--out-dir", dir.to_str().unwrap()]),
                Cmd::Clean,
            )
            .unwrap(),
        )
        .unwrap();
        assert!(matches!(od, OutMode::OutDir(_)));
        assert!(resolve_out_mode(
            &parse_args(&args(&["x", "--out", "copy", "--out-dir", "d"]), Cmd::Clean).unwrap()
        )
        .is_err());
        assert!(resolve_out_mode(
            &parse_args(&args(&["x", "--out", "out-dir"]), Cmd::Clean).unwrap()
        )
        .is_err());
        assert!(
            resolve_out_mode(&parse_args(&args(&["x", "--out", "bad"]), Cmd::Clean).unwrap())
                .is_err()
        );
        assert!(
            resolve_out_mode(&parse_args(&args(&["x", "--check"]), Cmd::Clean).unwrap()).is_ok()
        );

        assert_eq!(csv_cell("plain"), "plain");
        assert_eq!(csv_cell("a,b\"c"), "\"a,b\"\"c\"");
        assert_eq!(csv_cell("a\nb"), "\"a\nb\"");
        let outcome = CleanOutcome {
            input: "in,a.srt".into(),
            output: "out.srt".into(),
            action: "另存副本".into(),
            ok: true,
            reason: "成功".into(),
            format: "srt".into(),
            encoding_in: "UTF-8".into(),
            encoding_out: "UTF-8".into(),
            entries: 2,
            changed_entries: 1,
            changed_indices: vec![0],
            modified: true,
            overlaps: 0,
            consecutives: 0,
            bad_blocks: 0,
            long_line_skips: 0,
            elapsed_ms: 1.0,
            dry_run: false,
        };
        let failed = CleanOutcome {
            ok: false,
            reason: "失败原因".into(),
            modified: false,
            changed_entries: 0,
            ..outcome.clone()
        };
        let outcomes = vec![outcome, failed];
        let s = summarize(&outcomes);
        assert_eq!(
            (
                s.total,
                s.success,
                s.failed,
                s.changed_files,
                s.changed_entries
            ),
            (2, 1, 1, 1, 1)
        );
        assert_eq!(report_items(&outcomes)[1].ok, "失败");
        let o = parse_args(
            &args(&["x", "--out", "copy", "--report-format", "csv"]),
            Cmd::Clean,
        )
        .unwrap();
        let rc = dir.join("r.csv");
        write_report(rc.to_str().unwrap(), "csv", &outcomes, &o).unwrap();
        let bytes = fs::read(&rc).unwrap();
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
        let rj = dir.join("sub").join("r.json");
        write_report(rj.to_str().unwrap(), "json", &outcomes, &o).unwrap();
        let doc: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&rj).unwrap()).unwrap();
        assert_eq!(doc["summary"]["total"], 2);
        assert_eq!(doc["items"][0]["action"], "另存副本");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cmd_scan_clean_presets_in_process() {
        let dir = tmp("cmds");
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).unwrap();
        fs::write(
            sub.join("a.srt"),
            "1\n00:00:01,000 --> 00:00:02,000\n他说：好的好的好的好的！\n",
        )
        .unwrap();
        assert_eq!(
            cmd_scan(&parse_args(&args(&[]), Cmd::Scan).unwrap()),
            EXIT_USAGE
        );
        let scan_opts = parse_args(&args(&[dir.to_str().unwrap(), "--json"]), Cmd::Scan).unwrap();
        assert_eq!(cmd_scan(&scan_opts), EXIT_OK);
        let scan_text =
            parse_args(&args(&[dir.to_str().unwrap(), "--no-recursive"]), Cmd::Scan).unwrap();
        assert_eq!(cmd_scan(&scan_text), EXIT_OK);
        assert_eq!(
            cmd_scan(
                &parse_args(&args(&[dir.join("missing").to_str().unwrap()]), Cmd::Scan).unwrap()
            ),
            EXIT_IO
        );

        let out_copy = dir.join("copy");
        let o1 = parse_args(
            &args(&[
                sub.join("a.srt").to_str().unwrap(),
                "--out",
                "out-dir",
                "--out-dir",
                out_copy.to_str().unwrap(),
            ]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(cmd_clean(&o1), EXIT_OK);
        assert!(out_copy.join("a.srt").exists());
        let out_check = parse_args(
            &args(&[dir.to_str().unwrap(), "--out", "copy", "--check"]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(cmd_clean(&out_check), EXIT_NEEDS_CLEAN);
        let out_dry = parse_args(
            &args(&[
                dir.to_str().unwrap(),
                "--out",
                "copy",
                "--dry-run",
                "--json",
            ]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(cmd_clean(&out_dry), EXIT_OK);
        let out_quiet = parse_args(
            &args(&[dir.to_str().unwrap(), "--out", "copy", "--quiet"]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(cmd_clean(&out_quiet), EXIT_OK);
        let out_badrep = parse_args(
            &args(&[
                sub.join("a.srt").to_str().unwrap(),
                "--out",
                "copy",
                "--report-format",
                "xml",
            ]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(cmd_clean(&out_badrep), EXIT_USAGE);
        let out_missing = parse_args(
            &args(&[dir.join("missing.srt").to_str().unwrap(), "--out", "copy"]),
            Cmd::Clean,
        )
        .unwrap();
        assert_eq!(cmd_clean(&out_missing), EXIT_IO);
        assert_eq!(
            cmd_clean(&parse_args(&args(&[]), Cmd::Clean).unwrap()),
            EXIT_USAGE
        );

        assert_eq!(
            cmd_presets(&parse_args(&args(&["list"]), Cmd::Presets).unwrap()),
            EXIT_OK
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["list", "--json"]), Cmd::Presets).unwrap()),
            EXIT_OK
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["show", "default"]), Cmd::Presets).unwrap()),
            EXIT_OK
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["show", "asr-repeat"]), Cmd::Presets).unwrap()),
            EXIT_OK
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["show", "nope"]), Cmd::Presets).unwrap()),
            EXIT_USAGE
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["show"]), Cmd::Presets).unwrap()),
            EXIT_USAGE
        );
        // validate：合法预设（内置文件内容写入临时文件）通过；非法/缺失/未知子命令均退出 2
        let temp_ok = dir.join("ok.srtpreset.json");
        fs::write(
            &temp_ok,
            include_str!("../../../presets/asr-repeat.srtpreset.json"),
        )
        .unwrap();
        assert_eq!(
            cmd_presets(
                &parse_args(
                    &args(&["validate", temp_ok.to_str().unwrap()]),
                    Cmd::Presets
                )
                .unwrap()
            ),
            EXIT_OK
        );
        assert_eq!(
            cmd_presets(
                &parse_args(
                    &args(&["validate", "--json", temp_ok.to_str().unwrap()]),
                    Cmd::Presets
                )
                .unwrap()
            ),
            EXIT_OK
        );
        let temp_preset = dir.join("p.srtpreset.json");
        fs::write(&temp_preset, "{\"id\":\"x\"}").unwrap();
        assert_eq!(
            cmd_presets(
                &parse_args(
                    &args(&["validate", temp_preset.to_str().unwrap()]),
                    Cmd::Presets
                )
                .unwrap()
            ),
            EXIT_USAGE
        );
        assert_eq!(
            cmd_presets(
                &parse_args(
                    &args(&["validate", dir.join("missing.json").to_str().unwrap()]),
                    Cmd::Presets
                )
                .unwrap()
            ),
            EXIT_USAGE
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["validate"]), Cmd::Presets).unwrap()),
            EXIT_USAGE
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&["badsub"]), Cmd::Presets).unwrap()),
            EXIT_USAGE
        );
        assert_eq!(
            cmd_presets(&parse_args(&args(&[]), Cmd::Presets).unwrap()),
            EXIT_USAGE
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn watch_helpers_and_once_in_process() {
        use crate::watch::should_ignore;
        let dir = tmp("watch_once");
        assert!(should_ignore(&dir.join("note.txt"), None));
        assert!(should_ignore(&dir.join(".hidden.srt"), None));
        assert!(should_ignore(&dir.join("a.tmp"), None));
        assert!(should_ignore(&dir.join("a.part"), None));
        assert!(should_ignore(&dir.join("a.srt~"), None));
        assert!(should_ignore(&dir.join("a.srt.tmp_1_2"), None));
        assert!(should_ignore(&dir.join("a_clean.srt"), None));
        assert!(should_ignore(&dir.join("a_clean(2).srt"), None));
        let od = dir.join("out");
        assert!(should_ignore(&od.join("x.srt"), Some(&od)));
        assert!(!should_ignore(&dir.join("ok.srt"), Some(&od)));
        let _ = fs::remove_dir_all(&dir);

        let dir2 = tmp("watch_once2");
        fs::write(
            dir2.join("a.srt"),
            "1\n00:00:01,000 --> 00:00:02,000\n谢谢谢谢谢谢\n",
        )
        .unwrap();
        fs::write(dir2.join("skip.tmp"), "x").unwrap();
        let log = dir2.join("log.jsonl");
        let cfg = WatchConfig {
            inputs: vec![dir2.clone()],
            out_mode: OutMode::Copy,
            rules: CleanRules::default(),
            debounce_ms: 100,
            once: true,
            log_file: Some(log.clone()),
        };
        assert_eq!(crate::watch::run(cfg), EXIT_OK);
        assert!(dir2.join("a_clean.srt").exists());
        let log_text = fs::read_to_string(&log).unwrap();
        assert!(log_text.contains("\"event\":\"processed\""));
        assert!(log_text.contains("a.srt"));
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn watch_run_fatal_paths() {
        let dir = tmp("watch_fatal");
        let base = WatchConfig {
            inputs: vec![dir.join("definitely-missing-dir-xyz")],
            out_mode: OutMode::Copy,
            rules: CleanRules::default(),
            debounce_ms: 50,
            once: true,
            log_file: None,
        };
        assert_eq!(crate::watch::run(base), EXIT_WATCH_FATAL);
        let ow = WatchConfig {
            inputs: vec![dir.clone()],
            out_mode: OutMode::Overwrite,
            rules: CleanRules::default(),
            debounce_ms: 50,
            once: true,
            log_file: None,
        };
        assert_eq!(crate::watch::run(ow), EXIT_WATCH_FATAL);
        let blocker = dir.join("blocker.txt");
        fs::write(&blocker, "x").unwrap();
        let bad_out = WatchConfig {
            inputs: vec![dir.clone()],
            out_mode: OutMode::OutDir(blocker.join("out")),
            rules: CleanRules::default(),
            debounce_ms: 50,
            once: true,
            log_file: None,
        };
        assert_eq!(crate::watch::run(bad_out), EXIT_WATCH_FATAL);
        let _ = fs::remove_dir_all(&dir);
    }
}
