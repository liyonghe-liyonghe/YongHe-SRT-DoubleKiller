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
