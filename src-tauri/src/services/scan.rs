//! 扫描服务：递归枚举目录（确定性排序），扩展名过滤 {srt,ass,ssa,vtt,lrc}，排除系统目录
use crate::core::parsers::{format_from_path, SUPPORTED_FORMATS};
use crate::state::{fingerprint_of, AppState, FileEntry, FileMeta};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

#[cfg(windows)]
const EXCLUDE_DIRS_WIN: [&str; 4] = [
    "C:\\WINDOWS",
    "C:\\PROGRAM FILES",
    "C:\\PROGRAM FILES (X86)",
    "C:\\PROGRAMDATA",
];

fn is_system_or_internal_dir(path: &str) -> bool {
    let p = Path::new(path);
    if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
        if name.eq_ignore_ascii_case(".fmg_bak") || name.eq_ignore_ascii_case(".fmg_trash_hidden") {
            return true;
        }
    }
    #[cfg(windows)]
    {
        let up = path.to_uppercase();
        for ex in EXCLUDE_DIRS_WIN {
            if up == ex || up.starts_with(&format!("{}\\", ex)) {
                return true;
            }
        }
    }
    #[cfg(not(windows))]
    {
        for ex in ["/proc", "/sys", "/dev"] {
            if path == ex || path.starts_with(&format!("{}/", ex)) {
                return true;
            }
        }
    }
    false
}

/// 递归遍历子目录时的排除规则（非 Windows 额外跳过隐藏目录，避免误扫 ~/.cache 等）
pub fn should_exclude_dir(path: &str) -> bool {
    is_system_or_internal_dir(path) || is_hidden_dir(path)
}

#[cfg(not(windows))]
fn is_hidden_dir(path: &str) -> bool {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|name| name.starts_with('.'))
}

#[cfg(windows)]
fn is_hidden_dir(_path: &str) -> bool {
    false
}

/// 用户显式添加的顶层目录：仅排除系统目录与程序内部目录，不因点号前缀被忽略
pub fn should_exclude_root_dir(path: &str) -> bool {
    is_system_or_internal_dir(path)
}

fn mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn make_entry(path: &Path) -> Option<FileEntry> {
    let name = path.file_name()?.to_string_lossy().to_string();
    let ext = Path::new(&name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !SUPPORTED_FORMATS.contains(&ext.as_str()) {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let size = meta.len();
    let mt = mtime_ms(&meta);
    let clean_path = path.to_string_lossy().to_string();
    let dir = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let format = format_from_path(&clean_path);
    let fp = fingerprint_of(&clean_path, size, mt);
    Some(FileEntry {
        path: clean_path,
        name,
        dir,
        size,
        mtime_ms: mt,
        format,
        status: "pending".to_string(),
        status_detail: None,
        is_copy: false,
        orig_path: None,
        fingerprint: fp,
        encoding: None,
        enc_confidence: None,
        summary: None,
        review: HashMap::new(),
    })
}

fn walk_dir(
    dir: &Path,
    recursive: bool,
    out: &mut Vec<FileEntry>,
    cancelled: &dyn Fn() -> bool,
    on_file: &mut dyn FnMut(usize),
    found: &mut usize,
) {
    if cancelled() {
        return;
    }
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut files: Vec<std::path::PathBuf> = Vec::new();
    let mut subdirs: Vec<std::path::PathBuf> = Vec::new();
    for ent in rd.flatten() {
        let p = ent.path();
        let ft = match ent.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if ft.is_dir() {
            if recursive {
                let ps = p.to_string_lossy().to_string();
                if !should_exclude_dir(&ps) {
                    subdirs.push(p);
                }
            }
        } else if ft.is_file() {
            files.push(p);
        }
    }
    let key = |p: &std::path::PathBuf| {
        p.file_name()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    files.sort_by_key(key);
    subdirs.sort_by_key(key);
    for p in files {
        if cancelled() {
            return;
        }
        if let Some(entry) = make_entry(&p) {
            out.push(entry);
            *found += 1;
            on_file(*found);
        }
    }
    if recursive {
        for d in subdirs {
            if cancelled() {
                return;
            }
            walk_dir(&d, true, out, cancelled, on_file, found);
        }
    }
}

/// 扫描全部配置目录。is_cancelled 为取消检测；on_progress 返回 (done_dirs, total_dirs, found)
pub fn scan_dirs<F: FnMut(usize, usize, usize)>(
    dirs: &[String],
    recursive: bool,
    is_cancelled: &dyn Fn() -> bool,
    on_progress: &mut F,
    log_warn: &mut dyn FnMut(String),
) -> (Vec<FileEntry>, bool) {
    let mut entries: Vec<FileEntry> = Vec::new();
    let total_dirs = dirs.len();
    let mut found = 0usize;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    for (di, d) in dirs.iter().enumerate() {
        if is_cancelled() {
            return (entries, true);
        }
        if !Path::new(d).is_dir() {
            log_warn(format!("无法访问目录: {}", d));
            on_progress(di + 1, total_dirs, found);
            continue;
        }
        if should_exclude_root_dir(d) {
            on_progress(di + 1, total_dirs, found);
            continue;
        }
        let mut on_file = |f: usize| {
            if last_emit.elapsed() >= Duration::from_millis(100) {
                last_emit = Instant::now();
                on_progress(di, total_dirs, f);
            }
        };
        walk_dir(
            Path::new(d),
            recursive,
            &mut entries,
            is_cancelled,
            &mut on_file,
            &mut found,
        );
        on_progress(di + 1, total_dirs, found);
    }
    let cancelled = is_cancelled();
    (entries, cancelled)
}

#[derive(Clone, Serialize)]
struct ScanProgress {
    done_dirs: usize,
    total_dirs: usize,
    found: usize,
}

/// 扫描（供 scan_start 任务线程调用）：更新 state.files 并发出进度/完成事件
pub fn scan_all(
    app: &AppHandle,
    state: &Arc<AppState>,
    ctl: &crate::state::TaskCtl,
) -> (Vec<FileEntry>, bool) {
    let (dirs, recursive) = {
        let cfg = state.config.read();
        (cfg.dirs.clone(), cfg.recursive)
    };
    if dirs.is_empty() {
        return (Vec::new(), false);
    }
    let ctl2 = ctl.clone();
    let is_cancelled = move || ctl2.is_cancelled();
    let app2 = app.clone();
    let mut on_progress = |done: usize, total: usize, found: usize| {
        let _ = app2.emit(
            "scan://progress",
            ScanProgress {
                done_dirs: done,
                total_dirs: total,
                found,
            },
        );
    };
    let mut log_warn = |msg: String| {
        state.log_line(app, "WARN", &msg);
    };
    scan_dirs(
        &dirs,
        recursive,
        &is_cancelled,
        &mut on_progress,
        &mut log_warn,
    )
}

/// 静默扫描（不产生事件）：用于崩溃恢复时重建文件列表
pub fn silent_scan(state: &Arc<AppState>) -> Vec<FileEntry> {
    let (dirs, recursive) = {
        let cfg = state.config.read();
        (cfg.dirs.clone(), cfg.recursive)
    };
    let mut on_progress = |_a: usize, _b: usize, _c: usize| {};
    let mut log_warn = |_m: String| {};
    let (entries, _cancelled) =
        scan_dirs(&dirs, recursive, &|| false, &mut on_progress, &mut log_warn);
    entries
}

#[derive(Clone, Serialize)]
pub struct FilesChanged {
    pub updated: Vec<FileMeta>,
    pub added: Vec<FileMeta>,
    pub removed_paths: Vec<String>,
}

/// 监听回调用：对已扫描目录做差分刷新
/// - 文件删除 → 标记 Error(文件已不存在)
/// - mtime/size 变化 → 更新指纹并失效对应缓存，状态回到待分析
/// - 新增文件 → 追加到列表
pub fn refresh_files_diff(app: &AppHandle, state: &Arc<AppState>) {
    let scanned = silent_scan(state);
    let mut scanned_map: HashMap<String, FileEntry> = HashMap::new();
    for e in scanned {
        scanned_map.insert(e.path.clone(), e);
    }
    let mut updated: Vec<FileMeta> = Vec::new();
    let mut added: Vec<FileMeta> = Vec::new();
    let mut changed_fps: Vec<String> = Vec::new();
    {
        let mut files = state.files.write();
        let existed_paths: HashSet<String> = files.iter().map(|f| f.path.clone()).collect();
        for (idx, f) in files.iter_mut().enumerate() {
            if f.is_copy {
                // 副本文件由批量操作维护，若磁盘已不存在则同样标记异常
                if !Path::new(&f.path).exists() {
                    if f.status != "error" {
                        f.status = "error".into();
                        f.status_detail = Some("文件已不存在".into());
                        updated.push(f.to_meta(idx));
                    }
                }
                continue;
            }
            match scanned_map.get(&f.path) {
                Some(s) => {
                    if s.fingerprint != f.fingerprint {
                        changed_fps.push(f.fingerprint.clone());
                        f.size = s.size;
                        f.mtime_ms = s.mtime_ms;
                        f.fingerprint = s.fingerprint.clone();
                        f.status = "pending".into();
                        f.status_detail = None;
                        f.encoding = None;
                        f.enc_confidence = None;
                        f.summary = None;
                        f.review.clear();
                        updated.push(f.to_meta(idx));
                    }
                }
                None => {
                    if Path::new(&f.path).exists() {
                        // 仍存在（可能扫描目录已移除）——不改动
                    } else if f.status != "error"
                        || f.status_detail.as_deref() != Some("文件已不存在")
                    {
                        f.status = "error".into();
                        f.status_detail = Some("文件已不存在".into());
                        updated.push(f.to_meta(idx));
                    }
                }
            }
        }
        // 新增文件
        let new_paths: Vec<String> = scanned_map
            .keys()
            .filter(|p| !existed_paths.contains(*p))
            .cloned()
            .collect();
        let mut new_paths_sorted = new_paths;
        new_paths_sorted.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
        for p in new_paths_sorted {
            if let Some(entry) = scanned_map.remove(&p) {
                let idx = files.len();
                files.push(entry);
                added.push(files[idx].to_meta(idx));
            }
        }
    }
    if !changed_fps.is_empty() {
        let mut cache = state.cache.lock();
        for fp in changed_fps {
            cache.remove(&fp);
        }
    }
    if !updated.is_empty() || !added.is_empty() {
        state.log_line(app, "INFO", "检测到文件变化，已自动刷新列表");
        let _ = app.emit(
            "files://changed",
            FilesChanged {
                updated,
                added,
                removed_paths: Vec::new(),
            },
        );
    }
}
