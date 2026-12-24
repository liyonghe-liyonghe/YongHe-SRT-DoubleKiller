//! 纯函数清理管线：scan_files / analyze_file / clean_file / apply_batch。
//! 不依赖 Tauri / WebView / GTK，GUI 薄壳、CLI 与 benchmark 无头入口共用同一实现。
use crate::duplicate::{detect_consecutive, detect_time_overlap, Overlap};
use crate::encoding::{decode_with_detection, encode_text};
use crate::parsers::{format_from_path, parse_srt, parse_subtitle_generic, SUPPORTED_FORMATS};
use crate::process::process_subtitle_text;
use crate::rules::CleanRules;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const MAX_FILE_SIZE_BYTES: u64 = 50 * 1024 * 1024;
pub const PATH_MAX_LEN_SAFE: usize = 240;

static TRAILING_WS_MULTILINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)[ \t]+$").unwrap());
static ATOMIC_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CoreError {
    pub code: String,
    pub message: String,
}

impl CoreError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for CoreError {}

/// 扫描产物：path 为字幕文件；root 为其顶层输入目录（或文件自身父目录），用于 out-dir 保持相对结构。
#[derive(Clone, Debug)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub root: PathBuf,
}

fn is_hidden_or_internal_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == ".fmg_bak"
        || lower == ".fmg_trash_hidden"
        || name.starts_with('.')
        || name.starts_with("~$")
}

fn has_subtitle_ext(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    SUPPORTED_FORMATS.contains(&ext.as_str())
}

/// 递归枚举输入（确定性排序）：支持文件与目录；目录过滤 5 种字幕扩展名，排除隐藏项与程序内部目录。
pub fn scan_files_detailed(
    inputs: &[PathBuf],
    recursive: bool,
) -> Result<Vec<ScannedFile>, CoreError> {
    let mut out: Vec<ScannedFile> = Vec::new();
    for input in inputs {
        if input.is_file() {
            if !has_subtitle_ext(input) {
                return Err(CoreError::new(
                    "E_FORMAT",
                    format!(
                        "不支持的字幕格式（仅支持 srt/ass/ssa/vtt/lrc）: {}",
                        input.display()
                    ),
                ));
            }
            let root = input
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
            out.push(ScannedFile {
                path: input.clone(),
                root,
            });
        } else if input.is_dir() {
            let mut stack: Vec<PathBuf> = vec![input.clone()];
            while let Some(dir) = stack.pop() {
                let rd = fs::read_dir(&dir).map_err(|e| {
                    CoreError::new("E_IO", format!("读取目录失败 {}: {}", dir.display(), e))
                })?;
                let mut children: Vec<PathBuf> = Vec::new();
                for ent in rd {
                    let ent = ent.map_err(|e| {
                        CoreError::new("E_IO", format!("遍历目录失败 {}: {}", dir.display(), e))
                    })?;
                    children.push(ent.path());
                }
                children.sort();
                for c in children.into_iter().rev() {
                    let name = c.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if is_hidden_or_internal_name(name) {
                        continue;
                    }
                    if c.is_dir() {
                        if recursive {
                            stack.push(c);
                        }
                    } else if c.is_file() && has_subtitle_ext(&c) {
                        out.push(ScannedFile {
                            path: c,
                            root: input.clone(),
                        });
                    }
                }
            }
        } else {
            return Err(CoreError::new(
                "E_IO",
                format!("输入不存在: {}", input.display()),
            ));
        }
    }
    out.sort_by(|a, b| a.path.to_string_lossy().cmp(&b.path.to_string_lossy()));
    out.dedup_by(|a, b| a.path == b.path);
    Ok(out)
}

pub fn scan_files(inputs: &[PathBuf], recursive: bool) -> Result<Vec<PathBuf>, CoreError> {
    Ok(scan_files_detailed(inputs, recursive)?
        .into_iter()
        .map(|s| s.path)
        .collect())
}

fn entry_texts(text: &str, fmt: &str) -> Vec<String> {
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

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct FileAnalysis {
    pub path: String,
    pub format: String,
    pub encoding: String,
    pub enc_confidence: f64,
    pub entries: usize,
    pub changed_entries: usize,
    pub changed_indices: Vec<usize>,
    pub modified: bool,
    pub overlaps: Vec<Overlap>,
    pub consecutives: Vec<Overlap>,
    pub bad_blocks: usize,
    pub fallback_used: bool,
    pub long_line_skips: usize,
    #[serde(skip)]
    pub text: String,
    #[serde(skip)]
    pub processed: String,
}

/// 单文件分析（读盘 → 编码识别 → 解析/清洗 → 可选重叠/连续检测 → 改动条目定位）。
pub fn analyze_file(path: &Path, rules: &CleanRules) -> Result<FileAnalysis, CoreError> {
    let path_s = path.to_string_lossy().to_string();
    let meta = fs::metadata(path)
        .map_err(|e| CoreError::new("E_IO", format!("读取文件信息失败 {}: {}", path_s, e)))?;
    if meta.len() > MAX_FILE_SIZE_BYTES {
        return Err(CoreError::new(
            "E_TOO_LARGE",
            format!("文件超过 50MB 上限，已跳过: {}", path_s),
        ));
    }
    let bytes = fs::read(path)
        .map_err(|e| CoreError::new("E_IO", format!("读取失败 {}: {}", path_s, e)))?;
    let fmt = format_from_path(&path_s);
    let (text, info) = decode_with_detection(&bytes);
    let pcfg = rules.process_config();
    let out = process_subtitle_text(&text, &fmt, &pcfg);
    let overlaps = if rules.time_overlap {
        detect_time_overlap(&out.entries)
    } else {
        Vec::new()
    };
    let consecutives = if rules.consecutive {
        detect_consecutive(&out.entries)
    } else {
        Vec::new()
    };
    // 与写入阶段一致：append_spaces 时先清除行尾空白，再据此判定变更条目（避免把补位空格计为改动）
    let normalized_out = if rules.append_spaces {
        TRAILING_WS_MULTILINE
            .replace_all(&out.text, "")
            .into_owned()
    } else {
        out.text.clone()
    };
    let after = entry_texts(&normalized_out, &fmt);
    let mut changed_indices = Vec::new();
    for (i, e) in out.entries.iter().enumerate() {
        let after_text = after.get(i).map(|s| s.as_str()).unwrap_or("");
        if after_text != e.text {
            changed_indices.push(i);
        }
    }
    let modified = !changed_indices.is_empty();
    Ok(FileAnalysis {
        path: path_s,
        format: fmt,
        encoding: info.encoding,
        enc_confidence: info.confidence,
        entries: out.entries.len(),
        changed_entries: changed_indices.len(),
        changed_indices,
        modified,
        overlaps,
        consecutives,
        bad_blocks: out.bad_blocks,
        fallback_used: out.fallback_used,
        long_line_skips: out.long_line_skips,
        text,
        processed: out.text,
    })
}

pub fn is_path_too_long(p: &str) -> bool {
    p.chars().count() > PATH_MAX_LEN_SAFE
}

/// 生成副本路径：basename_clean.ext，冲突追加 (n)；Windows 下完整路径 >240 字符预截断 basename（最少 8 字符）
pub fn generate_copy_path(orig_path: &str) -> String {
    let p = Path::new(orig_path);
    let folder = p
        .parent()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default();
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let suffix = "_clean";
    let mut base = stem;
    if cfg!(windows) {
        let folder_len = folder.chars().count();
        if folder_len + base.chars().count() + suffix.len() + ext.len() + 5 > PATH_MAX_LEN_SAFE {
            let keep = PATH_MAX_LEN_SAFE
                .saturating_sub(folder_len + suffix.len() + ext.len() + 5)
                .max(8);
            base = base.chars().take(keep).collect();
        }
    }
    let mut counter = 0usize;
    loop {
        let cnt_suffix = if counter == 0 {
            String::new()
        } else {
            format!("({})", counter)
        };
        let make_name = |b: &str| {
            if ext.is_empty() {
                format!("{}{}{}", b, suffix, cnt_suffix)
            } else {
                format!("{}{}{}.{}", b, suffix, cnt_suffix, ext)
            }
        };
        let mut np = Path::new(&folder)
            .join(make_name(&base))
            .to_string_lossy()
            .to_string();
        if cfg!(windows) && np.chars().count() > PATH_MAX_LEN_SAFE {
            let short: String = base.chars().take(8).collect();
            np = Path::new(&folder)
                .join(make_name(&short))
                .to_string_lossy()
                .to_string();
        }
        if !Path::new(&np).exists() {
            return np;
        }
        counter += 1;
    }
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 原子写：临时文件 → rename；Windows 下目标存在时先删后改名（与 GUI 批量写入语义一致）。
pub fn write_atomic_bytes(target: &Path, bytes: &[u8]) -> Result<(), CoreError> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                CoreError::new("E_IO", format!("创建目录失败 {}: {}", parent.display(), e))
            })?;
        }
    }
    let seq = ATOMIC_COUNTER.fetch_add(1, Ordering::SeqCst);
    let tmp = PathBuf::from(format!(
        "{}.tmp_{}_{}",
        target.to_string_lossy(),
        now_millis(),
        seq
    ));
    if let Err(e) = fs::write(&tmp, bytes) {
        let _ = fs::remove_file(&tmp);
        return Err(CoreError::new(
            "E_IO",
            format!("写入失败 {}: {}", tmp.display(), e),
        ));
    }
    if fs::rename(&tmp, target).is_err() {
        if target.exists() {
            let _ = fs::remove_file(target);
        }
        if let Err(e) = fs::rename(&tmp, target) {
            let _ = fs::remove_file(&tmp);
            return Err(CoreError::new(
                "E_IO",
                format!("写入失败 {}: {}", target.display(), e),
            ));
        }
    }
    Ok(())
}

/// 按规则编码并原子写入（append_spaces 时写入前清除行尾空白，与 GUI batch.rs 一致）。
pub fn write_output_text(
    target: &Path,
    processed: &str,
    orig_encoding: &str,
    rules: &CleanRules,
) -> Result<String, CoreError> {
    let out_text = if rules.append_spaces {
        TRAILING_WS_MULTILINE
            .replace_all(processed, "")
            .into_owned()
    } else {
        processed.to_string()
    };
    let opts = rules.encode_options(orig_encoding);
    let (bytes, out_enc) = encode_text(&out_text, &opts);
    write_atomic_bytes(target, &bytes)?;
    Ok(out_enc)
}

/// 覆盖前备份：写至同目录 `.fmg_bak/<文件名>`；已存在则跳过（与 GUI “备份已存在则跳过”一致）；备份失败拒绝覆盖。
pub fn backup_original(file: &Path) -> Result<PathBuf, CoreError> {
    let dir = file.parent().unwrap_or_else(|| Path::new("."));
    let name = file
        .file_name()
        .ok_or_else(|| CoreError::new("E_IO", "无法取得文件名"))?;
    let bak_dir = dir.join(".fmg_bak");
    let bak = bak_dir.join(name);
    if bak.exists() {
        return Ok(bak);
    }
    fs::create_dir_all(&bak_dir).map_err(|e| {
        CoreError::new(
            "E_IO",
            format!("创建备份目录失败 {}: {}", bak_dir.display(), e),
        )
    })?;
    fs::copy(file, &bak)
        .map_err(|e| CoreError::new("E_IO", format!("备份失败 {}: {}", file.display(), e)))?;
    Ok(bak)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutMode {
    Copy,
    Overwrite,
    OutDir(PathBuf),
}

impl OutMode {
    pub fn action_label(&self) -> &'static str {
        match self {
            OutMode::Overwrite => "覆盖原文件",
            _ => "另存副本",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanOutcome {
    pub input: String,
    pub output: String,
    pub action: String,
    pub ok: bool,
    pub reason: String,
    pub format: String,
    pub encoding_in: String,
    pub encoding_out: String,
    pub entries: usize,
    pub changed_entries: usize,
    pub changed_indices: Vec<usize>,
    pub modified: bool,
    pub overlaps: usize,
    pub consecutives: usize,
    pub bad_blocks: usize,
    pub long_line_skips: usize,
    pub elapsed_ms: f64,
    pub dry_run: bool,
}

fn elapsed_ms(start: Instant) -> f64 {
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    (ms * 100.0).round() / 100.0
}

fn failure_outcome(
    input: &Path,
    out: &OutMode,
    err: &CoreError,
    dry_run: bool,
    start: Instant,
) -> CleanOutcome {
    // 失败记录保持原动作标签与原因，供报告 CSV 与 JSON 使用
    CleanOutcome {
        input: input.to_string_lossy().to_string(),
        output: String::new(),
        action: out.action_label().to_string(),
        ok: false,
        reason: err.message.clone(),
        format: format_from_path(&input.to_string_lossy()),
        encoding_in: String::new(),
        encoding_out: String::new(),
        entries: 0,
        changed_entries: 0,
        changed_indices: Vec::new(),
        modified: false,
        overlaps: 0,
        consecutives: 0,
        bad_blocks: 0,
        long_line_skips: 0,
        elapsed_ms: elapsed_ms(start),
        dry_run,
    }
}

fn resolve_output_path(input: &Path, base_root: Option<&Path>, out: &OutMode) -> PathBuf {
    match out {
        OutMode::Copy => PathBuf::from(generate_copy_path(&input.to_string_lossy())),
        OutMode::Overwrite => input.to_path_buf(),
        OutMode::OutDir(dir) => {
            let rel: PathBuf = match base_root.and_then(|r| input.strip_prefix(r).ok()) {
                Some(r) if !r.as_os_str().is_empty() => r.to_path_buf(),
                _ => PathBuf::from(input.file_name().unwrap_or_default()),
            };
            dir.join(rel)
        }
    }
}

/// 单文件清理：分析 → 计算输出路径 →（非 dry-run）备份/原子写。
pub fn clean_file(
    input: &Path,
    base_root: Option<&Path>,
    out: &OutMode,
    rules: &CleanRules,
    dry_run: bool,
) -> Result<CleanOutcome, CoreError> {
    let start = Instant::now();
    let analysis = analyze_file(input, rules)?;
    let target = resolve_output_path(input, base_root, out);
    let action = out.action_label().to_string();
    if dry_run {
        return Ok(CleanOutcome {
            input: analysis.path,
            output: target.to_string_lossy().to_string(),
            action,
            ok: true,
            reason: "dry-run（未写入）".into(),
            format: analysis.format,
            encoding_in: analysis.encoding,
            encoding_out: String::new(),
            entries: analysis.entries,
            changed_entries: analysis.changed_entries,
            changed_indices: analysis.changed_indices,
            modified: analysis.modified,
            overlaps: analysis.overlaps.len(),
            consecutives: analysis.consecutives.len(),
            bad_blocks: analysis.bad_blocks,
            long_line_skips: analysis.long_line_skips,
            elapsed_ms: elapsed_ms(start),
            dry_run: true,
        });
    }
    if *out == OutMode::Overwrite {
        backup_original(input)?;
    }
    let out_enc = write_output_text(&target, &analysis.processed, &analysis.encoding, rules)?;
    let reason = match out {
        OutMode::Overwrite => "成功（原文件已备份至 .fmg_bak）".to_string(),
        _ => "成功".to_string(),
    };
    Ok(CleanOutcome {
        input: analysis.path,
        output: target.to_string_lossy().to_string(),
        action,
        ok: true,
        reason,
        format: analysis.format,
        encoding_in: analysis.encoding,
        encoding_out: out_enc,
        entries: analysis.entries,
        changed_entries: analysis.changed_entries,
        changed_indices: analysis.changed_indices,
        modified: analysis.modified,
        overlaps: analysis.overlaps.len(),
        consecutives: analysis.consecutives.len(),
        bad_blocks: analysis.bad_blocks,
        long_line_skips: analysis.long_line_skips,
        elapsed_ms: elapsed_ms(start),
        dry_run: false,
    })
}

/// 批量执行：单文件失败记录后继续；`jobs > 1` 时按连续分片多线程执行并保持结果顺序。
pub fn apply_batch(
    items: &[ScannedFile],
    rules: &CleanRules,
    out: &OutMode,
    dry_run: bool,
    jobs: usize,
) -> Vec<CleanOutcome> {
    let workers = jobs.max(1).min(items.len().max(1));
    if workers <= 1 || items.len() < 2 {
        return items
            .iter()
            .map(|it| run_chunk_one(it, rules, out, dry_run))
            .collect();
    }
    let chunk_size = (items.len() + workers - 1) / workers;
    let mut results: Vec<CleanOutcome> = Vec::with_capacity(items.len());
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for chunk in items.chunks(chunk_size) {
            handles.push(scope.spawn(move || {
                chunk
                    .iter()
                    .map(|it| run_chunk_one(it, rules, out, dry_run))
                    .collect::<Vec<_>>()
            }));
        }
        for h in handles {
            results.extend(h.join().unwrap_or_default());
        }
    });
    results
}

fn run_chunk_one(
    item: &ScannedFile,
    rules: &CleanRules,
    out: &OutMode,
    dry_run: bool,
) -> CleanOutcome {
    let start = Instant::now();
    match clean_file(&item.path, Some(&item.root), out, rules, dry_run) {
        Ok(o) => o,
        Err(e) => failure_outcome(&item.path, out, &e, dry_run, start),
    }
}

/// 轻量哈希（FNV-1a 64 位十六进制），用于 watch JSONL 日志记录文件指纹。
pub fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
    }
    format!("{:016x}", h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "srtkiller_core_test_{}_{}_{}",
            tag,
            std::process::id(),
            now_millis()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn copy_path_conflict_naming() {
        let dir = tmp_dir("copy");
        let orig = dir.join("字幕.srt");
        fs::write(&orig, "x").unwrap();
        let c1 = generate_copy_path(orig.to_str().unwrap());
        assert_eq!(
            Path::new(&c1).file_name().unwrap().to_str().unwrap(),
            "字幕_clean.srt"
        );
        fs::write(&c1, "x").unwrap();
        let c2 = generate_copy_path(orig.to_str().unwrap());
        assert!(c2.ends_with("字幕_clean(1).srt"), "{}", c2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_and_clean_copy_outdir_overwrite() {
        let dir = tmp_dir("clean");
        let src = dir.join("a.srt");
        let body = "1\n00:00:01,000 --> 00:00:02,000\n他说：好的好的好的好的！\n\n2\n00:00:03,000 --> 00:00:04,000\n普通字幕。\n";
        fs::write(&src, body).unwrap();
        let rules = CleanRules::default();
        let a = analyze_file(&src, &rules).unwrap();
        assert_eq!(a.entries, 2);
        assert_eq!(a.changed_entries, 1);
        assert_eq!(a.changed_indices, vec![0]);

        // copy 模式
        let out = clean_file(&src, Some(&dir), &OutMode::Copy, &rules, false).unwrap();
        assert!(out.ok);
        assert!(out.output.ends_with("a_clean.srt"));
        let cleaned = fs::read_to_string(&out.output).unwrap();
        assert!(cleaned.contains("他说：好的好的！"));
        assert!(!cleaned.contains("好的好的好的"));

        // out-dir 保持相对结构
        let out_dir = dir.join("out");
        let out2 = clean_file(
            &src,
            Some(&dir),
            &OutMode::OutDir(out_dir.clone()),
            &rules,
            false,
        )
        .unwrap();
        assert_eq!(PathBuf::from(&out2.output), out_dir.join("a.srt"));
        assert!(PathBuf::from(&out2.output).exists());

        // overwrite 生成 .fmg_bak 备份
        let out3 = clean_file(&src, Some(&dir), &OutMode::Overwrite, &rules, false).unwrap();
        assert!(out3.ok);
        assert!(dir.join(".fmg_bak").join("a.srt").exists());
        assert_eq!(
            fs::read_to_string(dir.join(".fmg_bak").join("a.srt")).unwrap(),
            body
        );

        // dry-run 零写入
        let before = fs::read(&src).unwrap();
        let out4 = clean_file(&src, Some(&dir), &OutMode::Copy, &rules, true).unwrap();
        assert!(out4.dry_run);
        assert_eq!(fs::read(&src).unwrap(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_filters_and_recurses() {
        let dir = tmp_dir("scan");
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::create_dir_all(dir.join(".fmg_bak")).unwrap();
        fs::write(dir.join("b.srt"), "1\n00:00:01,000 --> 00:00:02,000\nx\n").unwrap();
        fs::write(
            dir.join("a.vtt"),
            "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nx",
        )
        .unwrap();
        fs::write(dir.join("note.txt"), "x").unwrap();
        fs::write(dir.join(".hidden.srt"), "x").unwrap();
        fs::write(dir.join("sub").join("c.ass"), "[Events]\n").unwrap();
        fs::write(dir.join(".fmg_bak").join("d.srt"), "x").unwrap();
        let flat = scan_files(&[dir.clone()], false).unwrap();
        assert_eq!(flat.len(), 2);
        let deep = scan_files(&[dir.clone()], true).unwrap();
        assert_eq!(deep.len(), 3);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hash_is_deterministic() {
        assert_eq!(fnv1a64_hex(b"abc"), fnv1a64_hex(b"abc"));
        assert_ne!(fnv1a64_hex(b"abc"), fnv1a64_hex(b"abd"));
        assert_eq!(fnv1a64_hex(b""), "cbf29ce484222325");
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;
    use crate::rules::CleanRules;

    fn tmp_dir4(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "srtkiller_core_s4_{}_{}_{}",
            tag,
            std::process::id(),
            now_millis()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_atomic_and_overwrite_backup_idempotent() {
        let dir = tmp_dir4("atomic");
        let f = dir.join("a.srt");
        let body = "1\n00:00:01,000 --> 00:00:02,000\n原文\n";
        fs::write(&f, body).unwrap();
        write_atomic_bytes(&f, b"new-content").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"new-content");
        // 备份已存在则跳过（不覆盖首次备份）
        fs::write(&f, body).unwrap();
        let bak1 = backup_original(&f).unwrap();
        assert_eq!(fs::read(&bak1).unwrap(), body.as_bytes());
        fs::write(&f, b"changed-again").unwrap();
        let bak2 = backup_original(&f).unwrap();
        assert_eq!(bak1, bak2);
        assert_eq!(fs::read(&bak2).unwrap(), body.as_bytes());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_errors_for_missing_and_too_large() {
        let dir = tmp_dir4("errors");
        let missing = dir.join("nope.srt");
        let e = analyze_file(&missing, &CleanRules::default()).unwrap_err();
        assert_eq!(e.code, "E_IO");
        let big = dir.join("big.srt");
        fs::write(&big, vec![0u8; (MAX_FILE_SIZE_BYTES + 1) as usize]).unwrap();
        let e2 = analyze_file(&big, &CleanRules::default()).unwrap_err();
        assert_eq!(e2.code, "E_TOO_LARGE");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn doubled_chars_are_not_modified_with_keep_two() {
        let dir = tmp_dir4("control");
        let f = dir.join("c.srt");
        fs::write(&f, "1\n00:00:01,000 --> 00:00:02,000\n慢慢来，看看书。\n\n2\n00:00:03,000 --> 00:00:04,000\n一步一步走。\n").unwrap();
        let a = analyze_file(&f, &CleanRules::default()).unwrap();
        assert_eq!(a.entries, 2);
        assert!(!a.modified, "自然叠字不应被 keep=2 改动");
        assert_eq!(a.changed_entries, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn apply_batch_parallel_keeps_order_and_reports_failures() {
        let dir = tmp_dir4("batch");
        let f1 = dir.join("1.srt");
        let f2 = dir.join("2.srt");
        let f3 = dir.join("3.srt");
        let body = "1\n00:00:01,000 --> 00:00:02,000\n谢谢谢谢谢谢\n";
        fs::write(&f1, body).unwrap();
        fs::write(&f3, body).unwrap();
        let missing = dir.join("missing.srt");
        let items = vec![
            ScannedFile {
                path: f1.clone(),
                root: dir.clone(),
            },
            ScannedFile {
                path: missing.clone(),
                root: dir.clone(),
            },
            ScannedFile {
                path: f2,
                root: dir.clone(),
            },
            ScannedFile {
                path: f3.clone(),
                root: dir.clone(),
            },
        ];
        let rules = CleanRules::default();
        let out = OutMode::OutDir(dir.join("out"));
        let res = apply_batch(&items, &rules, &out, false, 2);
        assert_eq!(res.len(), 4);
        assert!(res[0].ok && res[3].ok);
        assert!(!res[1].ok);
        assert_eq!(res[1].input, missing.to_string_lossy());
        assert!(res[0].output.ends_with("1.srt"));
        assert!(res[3].output.ends_with("3.srt"));
        assert!(dir.join("out").join("1.srt").exists());
        assert!(dir.join("out").join("3.srt").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn encoding_policy_keep_bom_and_bom_output() {
        let dir = tmp_dir4("enc");
        let f = dir.join("bom.srt");
        let body = "1\n00:00:01,000 --> 00:00:02,000\n谢谢谢谢谢谢\n";
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(body.as_bytes());
        fs::write(&f, &bytes).unwrap();
        let mut keep = CleanRules::default();
        keep.force_utf8_no_bom = false;
        keep.keep_bom = true;
        let out = clean_file(&f, Some(&dir), &OutMode::Copy, &keep, false).unwrap();
        let out_bytes = fs::read(&out.output).unwrap();
        assert_eq!(&out_bytes[..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(out.encoding_out, "UTF-8-BOM");
        let mut default_rules = CleanRules::default();
        default_rules.target_encoding = String::new();
        let dir2 = tmp_dir4("enc2");
        let f2 = dir2.join("bom2.srt");
        fs::write(&f2, &bytes).unwrap();
        let out2 = clean_file(&f2, Some(&dir2), &OutMode::Copy, &default_rules, false).unwrap();
        let b2 = fs::read(&out2.output).unwrap();
        assert_ne!(&b2[..3], &[0xEF, 0xBB, 0xBF]);
        assert_eq!(out2.encoding_out, "UTF-8");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn scan_detailed_roots_and_unsupported_file_error() {
        let dir = tmp_dir4("roots");
        let sub = dir.join("sub");
        fs::create_dir_all(&sub).unwrap();
        let f = dir.join("a.srt");
        let g = sub.join("b.vtt");
        fs::write(&f, "x").unwrap();
        fs::write(&g, "x").unwrap();
        let items = scan_files_detailed(&[dir.clone(), f.clone()], true).unwrap();
        assert_eq!(items.len(), 2);
        let a = items.iter().find(|i| i.path == f).unwrap();
        assert_eq!(a.root, dir);
        let bad = dir.join("note.txt");
        fs::write(&bad, "x").unwrap();
        let err = scan_files_detailed(&[bad], false).unwrap_err();
        assert_eq!(err.code, "E_FORMAT");
        let err2 = scan_files_detailed(&[dir.join("missing")], false).unwrap_err();
        assert_eq!(err2.code, "E_IO");
        let _ = fs::remove_dir_all(&dir);
    }
}
