//! watch-folder 守护：notify 事件 + 防抖 + 写入稳定判定 + 忽略规则 + JSONL 日志 + 优雅退出。
use crate::{WatchConfig, EXIT_OK, EXIT_WATCH_FATAL, TOOL_NAME, VERSION};
use notify::{Event, EventKind, Watcher};
use srtkiller_core::pipeline::{
    clean_file, fnv1a64_hex, scan_files_detailed, CleanOutcome, OutMode,
};
use srtkiller_core::rules::CleanRules;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

const MAX_RETRIES: usize = 3;
static STOP: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn install_signal_handler() {
    #[link(name = "kernel32")]
    extern "system" {
        fn SetConsoleCtrlHandler(
            handler: Option<unsafe extern "system" fn(u32) -> i32>,
            add: i32,
        ) -> i32;
    }
    unsafe extern "system" fn ctrl_handler(_ctrl_type: u32) -> i32 {
        STOP.store(true, Ordering::SeqCst);
        1
    }
    unsafe {
        SetConsoleCtrlHandler(Some(ctrl_handler), 1);
    }
}

#[cfg(unix)]
fn install_signal_handler() {
    extern "C" fn on_sig(_sig: i32) {
        STOP.store(true, Ordering::SeqCst);
    }
    unsafe {
        libc::signal(libc::SIGINT, on_sig as *const () as usize);
        libc::signal(libc::SIGTERM, on_sig as *const () as usize);
    }
}

#[cfg(not(any(windows, unix)))]
fn install_signal_handler() {}

fn has_subtitle_ext(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "srt" | "ass" | "ssa" | "vtt" | "lrc")
}

fn is_temp_name(name: &str) -> bool {
    name.ends_with('~')
        || name.ends_with(".tmp")
        || name.ends_with(".part")
        || name.contains(".tmp_")
        || name.ends_with(".swp")
        || name.starts_with("~$")
}

/// `a_clean.srt` 与 `a_clean(1).srt` 均视为本工具产物（自身产物不触发递归清理）。
fn is_clean_copy_name(name: &str) -> bool {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if stem.ends_with("_clean") {
        return true;
    }
    if let Some(pos) = stem.rfind("_clean(") {
        let rest = &stem[pos + 7..];
        if let Some(inner) = rest.strip_suffix(')') {
            if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

fn has_hidden_or_internal_component(path: &Path) -> bool {
    for comp in path.components() {
        if let Component::Normal(os) = comp {
            let s = os.to_string_lossy();
            let lower = s.to_ascii_lowercase();
            if lower == ".fmg_bak"
                || lower == ".fmg_trash_hidden"
                || s.starts_with('.')
                || s.starts_with("~$")
            {
                return true;
            }
        }
    }
    false
}

/// 忽略规则：隐藏项/程序内部目录、临时后缀、自身产物名、非字幕扩展名、输出目录内文件。
pub fn should_ignore(path: &Path, out_dir: Option<&Path>) -> bool {
    if !has_subtitle_ext(path) {
        return true;
    }
    if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
        if is_temp_name(name) || is_clean_copy_name(name) {
            return true;
        }
    }
    if has_hidden_or_internal_component(path) {
        return true;
    }
    if let Some(od) = out_dir {
        if path.starts_with(od) {
            return true;
        }
    }
    false
}

fn enqueue_pending(pending: &mut HashMap<PathBuf, Pending>, path: &Path) {
    pending
        .entry(path.to_path_buf())
        .or_insert_with(|| Pending {
            first_seen: Instant::now(),
            last_sig: None,
            stable_polls: 0,
        });
}

/// 新目录出现时（Linux inotify 下目录与其内文件可能几乎同时创建，监听器来不及为新目录注册监视），
/// 直接扫描该目录下的字幕文件补入待处理队列，避免丢失事件。
fn enqueue_dir_files(dir: &Path, pending: &mut HashMap<PathBuf, Pending>, out_dir: Option<&Path>) {
    if let Some(od) = out_dir {
        if dir.starts_with(od) {
            return;
        }
    }
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            enqueue_dir_files(&p, pending, out_dir);
        } else if p.is_file() && !should_ignore(&p, out_dir) {
            enqueue_pending(pending, &p);
        }
    }
}

struct Logger {
    file: Option<File>,
}

impl Logger {
    fn open(path: Option<&PathBuf>) -> Result<Self, String> {
        let file = match path {
            Some(p) => {
                if let Some(par) = p.parent() {
                    if !par.as_os_str().is_empty() {
                        fs::create_dir_all(par)
                            .map_err(|e| format!("无法创建日志目录 {}: {}", par.display(), e))?;
                    }
                }
                Some(
                    OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(p)
                        .map_err(|e| format!("无法打开日志文件 {}: {}", p.display(), e))?,
                )
            }
            None => None,
        };
        Ok(Self { file })
    }

    fn write_line(&mut self, v: &serde_json::Value) {
        if let Some(f) = self.file.as_mut() {
            let line = format!("{}\n", v);
            let _ = f.write_all(line.as_bytes());
            let _ = f.flush();
        }
    }

    fn log_processed(&mut self, path: &Path, o: &CleanOutcome, hash: &str, size: u64) {
        let v = serde_json::json!({
            "ts": chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
            "tool": TOOL_NAME,
            "version": VERSION,
            "event": "processed",
            "file": path.to_string_lossy(),
            "hash": hash,
            "size": size,
            "changed": o.modified,
            "entries": o.entries,
            "changed_entries": o.changed_entries,
            "output": o.output,
            "action": o.action,
            "elapsed_ms": o.elapsed_ms,
        });
        self.write_line(&v);
    }

    fn log_error(&mut self, path: &Path, reason: &str, hash: &str, size: u64) {
        let v = serde_json::json!({
            "ts": chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
            "tool": TOOL_NAME,
            "version": VERSION,
            "event": "error",
            "file": path.to_string_lossy(),
            "hash": hash,
            "size": size,
            "reason": reason,
        });
        self.write_line(&v);
    }
}

fn process_with_retry(
    path: &Path,
    base_root: Option<&Path>,
    out_mode: &OutMode,
    rules: &CleanRules,
    logger: &mut Logger,
    hash: &str,
    size: u64,
) -> Option<CleanOutcome> {
    let mut attempt = 0usize;
    loop {
        match clean_file(path, base_root, out_mode, rules, false) {
            Ok(o) => {
                logger.log_processed(path, &o, hash, size);
                println!(
                    "[processed] {} -> {} changed={} entries={}",
                    path.display(),
                    o.output,
                    o.changed_entries,
                    o.entries
                );
                return Some(o);
            }
            Err(e) => {
                let retryable = e.code == "E_IO";
                if retryable && attempt + 1 < MAX_RETRIES {
                    attempt += 1;
                    std::thread::sleep(Duration::from_millis(80 * (1u64 << attempt)));
                    continue;
                }
                logger.log_error(path, &e.message, hash, size);
                eprintln!("[error] {} | {}", path.display(), e.message);
                return None;
            }
        }
    }
}

fn base_root_for(path: &Path, inputs: &[PathBuf]) -> Option<PathBuf> {
    inputs.iter().find(|r| path.starts_with(r)).cloned()
}

#[derive(Clone)]
struct Pending {
    first_seen: Instant,
    last_sig: Option<(u64, SystemTime)>,
    stable_polls: u32,
}

pub fn run(cfg: WatchConfig) -> i32 {
    STOP.store(false, Ordering::SeqCst);
    let mut inputs_abs: Vec<PathBuf> = Vec::new();
    for p in &cfg.inputs {
        let abs = match std::path::absolute(p) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("watch: 无法解析监听目录 {}: {}", p.display(), e);
                return EXIT_WATCH_FATAL;
            }
        };
        if !abs.is_dir() {
            eprintln!("watch: 监听目录不存在或不是目录: {}", p.display());
            return EXIT_WATCH_FATAL;
        }
        inputs_abs.push(abs);
    }
    let out_mode = match &cfg.out_mode {
        OutMode::Copy => OutMode::Copy,
        OutMode::OutDir(d) => {
            let abs = match std::path::absolute(d) {
                Ok(a) => a,
                Err(e) => {
                    eprintln!("watch: 无法解析输出目录 {}: {}", d.display(), e);
                    return EXIT_WATCH_FATAL;
                }
            };
            if let Err(e) = fs::create_dir_all(&abs) {
                eprintln!("watch: 无法创建输出目录 {}: {}", abs.display(), e);
                return EXIT_WATCH_FATAL;
            }
            OutMode::OutDir(abs)
        }
        OutMode::Overwrite => {
            eprintln!("watch: 不支持 overwrite 输出（守护模式默认不覆盖源文件）");
            return EXIT_WATCH_FATAL;
        }
    };
    let out_dir_ignore = match &out_mode {
        OutMode::OutDir(d) => Some(d.clone()),
        _ => None,
    };
    let mut logger = match Logger::open(cfg.log_file.as_ref()) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("watch: {}", e);
            return EXIT_WATCH_FATAL;
        }
    };

    if cfg.once {
        let scanned = match scan_files_detailed(&inputs_abs, true) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("watch: 扫描失败: {}", e.message);
                return EXIT_WATCH_FATAL;
            }
        };
        let mut processed = 0usize;
        for it in &scanned {
            if should_ignore(&it.path, out_dir_ignore.as_deref()) {
                continue;
            }
            let (hash, size) = match fs::read(&it.path) {
                Ok(b) => (fnv1a64_hex(&b), b.len() as u64),
                Err(e) => {
                    eprintln!("[error] {} | 读取失败: {}", it.path.display(), e);
                    continue;
                }
            };
            if process_with_retry(
                &it.path,
                Some(&it.root),
                &out_mode,
                &cfg.rules,
                &mut logger,
                &hash,
                size,
            )
            .is_some()
            {
                processed += 1;
            }
        }
        println!("watch --once: processed={} files", processed);
        return EXIT_OK;
    }

    let (tx, rx) = std::sync::mpsc::channel::<notify::Result<Event>>();
    let mut watcher = match notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    }) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("watch: 无法创建文件监听器: {}", e);
            return EXIT_WATCH_FATAL;
        }
    };
    for d in &inputs_abs {
        if let Err(e) = watcher.watch(d, notify::RecursiveMode::Recursive) {
            eprintln!("watch: 监听目录失败 {}: {}", d.display(), e);
            return EXIT_WATCH_FATAL;
        }
    }
    install_signal_handler();
    println!(
        "{} {} watch: dirs={} out={} debounce_ms={}",
        TOOL_NAME,
        VERSION,
        inputs_abs.len(),
        match &out_mode {
            OutMode::OutDir(d) => d.display().to_string(),
            _ => "copy".to_string(),
        },
        cfg.debounce_ms
    );

    let mut pending: HashMap<PathBuf, Pending> = HashMap::new();
    let mut pending_dirs: HashSet<PathBuf> = HashSet::new();
    // 已处理指纹（路径 → (大小, mtime, 内容哈希)）：同一状态重复事件不重复处理，内容变化后可再次处理。
    let mut processed_sigs: HashMap<PathBuf, (u64, SystemTime, String)> = HashMap::new();
    while !STOP.load(Ordering::SeqCst) {
        // 1) 收取事件（最多 64 条，避免事件洪泛饿死稳定轮询）
        for _ in 0..64 {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(Ok(event)) => match event.kind {
                    EventKind::Remove(_) => {
                        for p in &event.paths {
                            pending.remove(p);
                        }
                    }
                    _ => {
                        for p in &event.paths {
                            if p.is_dir() {
                                pending_dirs.insert(p.clone());
                                continue;
                            }
                            if !p.is_file() || should_ignore(p, out_dir_ignore.as_deref()) {
                                continue;
                            }
                            enqueue_pending(&mut pending, p);
                        }
                    }
                },
                Ok(Err(_)) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        // 2) 新目录事件：补扫其内部字幕文件
        for d in pending_dirs.drain() {
            enqueue_dir_files(&d, &mut pending, out_dir_ignore.as_deref());
        }
        // 3) 写入稳定判定：大小与 mtime 连续两次轮询不变且可成功读取才处理；满足防抖时长。
        let now_paths: Vec<PathBuf> = pending.keys().cloned().collect();
        for path in now_paths {
            let (due, _first_seen) = match pending.get_mut(&path) {
                Some(p) => {
                    let meta = match fs::metadata(&path) {
                        Ok(m) if m.is_file() => m,
                        _ => {
                            pending.remove(&path);
                            continue;
                        }
                    };
                    let sig = (
                        meta.len(),
                        meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    );
                    if p.last_sig == Some(sig) {
                        p.stable_polls = p.stable_polls.saturating_add(1);
                    } else {
                        p.last_sig = Some(sig);
                        p.stable_polls = 0;
                    }
                    let due = p.first_seen.elapsed()
                        >= Duration::from_millis(cfg.debounce_ms.max(1))
                        && p.stable_polls >= 1;
                    (due, p.first_seen)
                }
                None => continue,
            };
            if !due {
                continue;
            }
            let bytes = match fs::read(&path) {
                Ok(b) => b,
                Err(_) => continue,
            };
            // 读取后复核：若期间又被改写，等待下一轮稳定
            let meta_after = fs::metadata(&path).ok();
            let sig_before = pending.get(&path).and_then(|p| p.last_sig);
            let sig_after = meta_after
                .as_ref()
                .map(|m| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            if sig_before.is_some() && sig_before != sig_after {
                continue;
            }
            pending.remove(&path);
            let hash = fnv1a64_hex(&bytes);
            let size = bytes.len() as u64;
            let sig_now = sig_before.unwrap_or((size, SystemTime::UNIX_EPOCH));
            if let Some((ps, pm, ph)) = processed_sigs.get(&path) {
                if *ps == size && *pm == sig_now.1 && *ph == hash {
                    continue; // 同一文件状态已处理，忽略重复事件
                }
            }
            processed_sigs.insert(path.clone(), (size, sig_now.1, hash.clone()));
            let base_root = base_root_for(&path, &inputs_abs);
            let _ = process_with_retry(
                &path,
                base_root.as_deref(),
                &out_mode,
                &cfg.rules,
                &mut logger,
                &hash,
                size,
            );
        }
    }
    eprintln!("watch: 收到终止信号，已优雅退出");
    EXIT_OK
}
