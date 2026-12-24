//! 删除与撤销服务：软删除（同盘隐藏目录 .fmg_trash_hidden，失败兜底系统回收站）
//! 撤销栈上限 20 级、30 分钟过期、批量删除为一个撤销单元、冲突三选（skip/overwrite/rename）
use crate::error::{AppError, AppResult};
use crate::state::{fingerprint_of, AppState, FileMeta};
use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
#[cfg(windows)]
use std::process::Command;
use std::sync::{Arc, LazyLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

pub const MAX_UNDO_HISTORY: usize = 20;
pub const UNDO_EXPIRE_MS: i64 = 30 * 60 * 1000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UndoItem {
    pub orig_path: String,
    pub trash_path: String,
}

#[derive(Clone, Debug)]
pub enum UndoOp {
    Delete { items: Vec<UndoItem> },
    Rename { orig_path: String, new_path: String },
}

pub struct UndoState {
    pub history: Vec<(UndoOp, i64)>,
    pub redo: Vec<UndoOp>,
    pub last_ts: i64,
}

impl Default for UndoState {
    fn default() -> Self {
        Self {
            history: Vec::new(),
            redo: Vec::new(),
            last_ts: 0,
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn push_undo(u: &mut UndoState, op: UndoOp) {
    let ts = now_ms();
    u.history.push((op, ts));
    while u.history.len() > MAX_UNDO_HISTORY {
        u.history.remove(0);
    }
    u.redo.clear();
    u.last_ts = ts;
}

fn pop_undo(u: &mut UndoState) -> Option<UndoOp> {
    let op = u.history.pop().map(|(o, _)| o);
    u.last_ts = u.history.last().map(|(_, t)| *t).unwrap_or(0);
    op
}

fn push_redo(u: &mut UndoState, op: UndoOp) {
    u.redo.push(op);
}

pub fn is_valid_file_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    static BAD_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[\\/:*?"<>|]"#).unwrap());
    if BAD_RE.is_match(name) {
        return false;
    }
    if name.chars().any(|c| (c as u32) < 0x20) {
        return false;
    }
    static RESERVED_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\..*)?$").unwrap());
    if RESERVED_RE.is_match(name) {
        return false;
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return false;
    }
    true
}

fn split_file_name(name: &str) -> (String, String) {
    match name.rfind('.') {
        Some(pos) if pos > 0 => (name[..pos].to_string(), name[pos + 1..].to_string()),
        _ => (name.to_string(), String::new()),
    }
}

fn join_ext(base: &str, ext: &str) -> String {
    if ext.is_empty() {
        base.to_string()
    } else {
        format!("{}.{}", base, ext)
    }
}

#[cfg(windows)]
fn drive_prefix(path: &str) -> Option<String> {
    let b = path.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
    {
        Some(format!("{}:", (b[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

#[cfg(windows)]
fn set_hidden_system(path: &Path) {
    let _ = Command::new("attrib")
        .arg("+h")
        .arg("+s")
        .arg(path)
        .status();
}

/// 软删除核心：返回 (ok, UndoItem 可选, fallback 是否走系统回收站)
fn soft_delete_core(
    app: &AppHandle,
    state: &Arc<AppState>,
    path: &str,
) -> (bool, Option<UndoItem>, bool) {
    #[cfg(windows)]
    {
        if let Some(drive) = drive_prefix(path) {
            let rel = &path[drive.len() + 1..];
            let rel_norm = rel.replace('/', "\\");
            let trash_root = PathBuf::from(format!("{}\\.fmg_trash_hidden", drive));
            if !trash_root.exists() {
                if fs::create_dir_all(&trash_root).is_ok() {
                    set_hidden_system(&trash_root);
                }
            }
            let mut trash_path = trash_root.join(&rel_norm);
            if let Some(parent) = trash_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if trash_path.exists() {
                let fname = trash_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("file")
                    .to_string();
                let (base, ext) = split_file_name(&fname);
                let parent = trash_path
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| trash_root.clone());
                let mut cnt = 0usize;
                loop {
                    cnt += 1;
                    let cand = parent.join(join_ext(&format!("{}_{}", base, cnt), &ext));
                    if !cand.exists() {
                        trash_path = cand;
                        break;
                    }
                }
            }
            match fs::rename(path, &trash_path) {
                Ok(_) => {
                    state.log_line(app, "SUCCESS", &format!("已删除(软): {}", path));
                    return (
                        true,
                        Some(UndoItem {
                            orig_path: path.to_string(),
                            trash_path: trash_path.to_string_lossy().to_string(),
                        }),
                        false,
                    );
                }
                Err(e) => {
                    state.log_line(app, "WARN", &format!("软删除失败→回收站: {} ({})", path, e));
                    return recycle_delete(app, state, path, &e.to_string());
                }
            }
        }
        return recycle_delete(app, state, path, "无法确定盘符");
    }
    #[cfg(not(windows))]
    {
        recycle_delete(app, state, path, "非 Windows 平台使用系统回收站")
    }
}

fn recycle_delete(
    app: &AppHandle,
    state: &Arc<AppState>,
    path: &str,
    reason: &str,
) -> (bool, Option<UndoItem>, bool) {
    match trash::delete(path) {
        Ok(_) => {
            state.log_line(
                app,
                "WARN",
                &format!("已移入回收站: {} 原因: {}", path, reason),
            );
            (true, None, true)
        }
        Err(e) => {
            state.log_line(app, "ERROR", &format!("删除失败: {} ({})", path, e));
            (false, None, true)
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutationOutcome {
    pub files: Vec<FileMeta>,
    pub toast: String,
    pub undo_available: bool,
    pub redo_available: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictInfo {
    pub orig_path: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoResult {
    pub files: Vec<FileMeta>,
    pub toast: String,
    pub conflict: Option<ConflictInfo>,
    pub undo_available: bool,
    pub redo_available: bool,
}

fn undo_flags(state: &Arc<AppState>) -> (bool, bool) {
    let u = state.undo.lock();
    (!u.history.is_empty(), !u.redo.is_empty())
}

/// 批量删除：作为单个撤销单元；仅成功软删除（可还原）的条目入撤销栈
pub fn delete_files(
    app: &AppHandle,
    state: &Arc<AppState>,
    mut idxs: Vec<usize>,
) -> MutationOutcome {
    idxs.sort_unstable();
    idxs.dedup();
    idxs.sort_unstable_by(|a, b| b.cmp(a));
    let mut undo_items: Vec<UndoItem> = Vec::new();
    let mut deleted = 0usize;
    for idx in idxs {
        let path = {
            let files = state.files.read();
            match files.get(idx) {
                Some(f) => f.path.clone(),
                None => continue,
            }
        };
        if !Path::new(&path).exists() {
            // 磁盘上已不存在：仍从列表移除并标记
            let mut files = state.files.write();
            if idx < files.len() {
                files.remove(idx);
                deleted += 1;
            }
            continue;
        }
        let (ok, item, _fallback) = soft_delete_core(app, state, &path);
        if ok {
            if let Some(it) = item {
                undo_items.push(it);
            }
            let mut files = state.files.write();
            if idx < files.len() {
                files.remove(idx);
                deleted += 1;
            }
        }
    }
    if !undo_items.is_empty() {
        let mut u = state.undo.lock();
        push_undo(&mut u, UndoOp::Delete { items: undo_items });
    }
    let (ua, ra) = undo_flags(state);
    MutationOutcome {
        files: state.files_meta(),
        toast: if deleted > 0 {
            format!("已删除 {} 个文件（Ctrl+Z 可整批撤销）", deleted)
        } else {
            String::new()
        },
        undo_available: ua,
        redo_available: ra,
    }
}

fn update_entry_path(state: &Arc<AppState>, old_path: &str, new_path: &str) -> bool {
    let mut files = state.files.write();
    for f in files.iter_mut() {
        if f.path == old_path {
            f.path = new_path.to_string();
            if let Some(name) = Path::new(new_path).file_name().and_then(|s| s.to_str()) {
                f.name = name.to_string();
            }
            if let Some(dir) = Path::new(new_path).parent() {
                f.dir = dir.to_string_lossy().to_string();
            }
            f.fingerprint = fingerprint_of(&f.path, f.size, f.mtime_ms);
            return true;
        }
    }
    false
}

pub fn rename_file(
    app: &AppHandle,
    state: &Arc<AppState>,
    idx: usize,
    new_name: &str,
) -> AppResult<MutationOutcome> {
    let (old_path, old_name) = {
        let files = state.files.read();
        let f = files
            .get(idx)
            .ok_or_else(|| AppError::recoverable("E_INDEX", "文件索引无效"))?;
        (f.path.clone(), f.name.clone())
    };
    if new_name.is_empty() || new_name == old_name {
        let (ua, ra) = undo_flags(state);
        return Ok(MutationOutcome {
            files: state.files_meta(),
            toast: String::new(),
            undo_available: ua,
            redo_available: ra,
        });
    }
    if !is_valid_file_name(new_name) {
        return Err(AppError::recoverable(
            "E_FILENAME",
            "文件名非法（含非法字符/保留名/结尾空格）",
        ));
    }
    let folder = Path::new(&old_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    let new_path = folder.join(new_name);
    if new_path.exists() {
        return Err(AppError::recoverable("E_EXISTS", "目标文件已存在"));
    }
    if let Err(e) = fs::rename(&old_path, &new_path) {
        state.log_line(app, "ERROR", &format!("重命名失败: {}", e));
        return Err(AppError::recoverable(
            "E_RENAME",
            format!("重命名失败: {}", e),
        ));
    }
    let new_path_s = new_path.to_string_lossy().to_string();
    update_entry_path(state, &old_path, &new_path_s);
    {
        let mut u = state.undo.lock();
        push_undo(
            &mut u,
            UndoOp::Rename {
                orig_path: old_path,
                new_path: new_path_s.clone(),
            },
        );
    }
    state.log_line(app, "SUCCESS", &format!("重命名: {}", new_path_s));
    let (ua, ra) = undo_flags(state);
    Ok(MutationOutcome {
        files: state.files_meta(),
        toast: String::new(),
        undo_available: ua,
        redo_available: ra,
    })
}

fn result_with(state: &Arc<AppState>, toast: String, conflict: Option<ConflictInfo>) -> UndoResult {
    let (ua, ra) = undo_flags(state);
    UndoResult {
        files: state.files_meta(),
        toast,
        conflict,
        undo_available: ua,
        redo_available: ra,
    }
}

pub fn undo_last(
    app: &AppHandle,
    state: &Arc<AppState>,
    conflict_resolution: Option<String>,
) -> UndoResult {
    let top = {
        let mut u = state.undo.lock();
        if u.history.is_empty() {
            drop(u);
            return result_with(state, "没有可撤销的操作".into(), None);
        }
        if now_ms() - u.last_ts > UNDO_EXPIRE_MS {
            u.history.clear();
            u.redo.clear();
            u.last_ts = 0;
            drop(u);
            return result_with(state, "撤销已过期(>30分钟)".into(), None);
        }
        u.history.last().unwrap().0.clone()
    };
    match top {
        UndoOp::Delete { items } => {
            if items.len() == 1 && Path::new(&items[0].orig_path).exists() {
                let item = items[0].clone();
                match conflict_resolution.as_deref() {
                    None => {
                        return result_with(
                            state,
                            String::new(),
                            Some(ConflictInfo {
                                orig_path: item.orig_path.clone(),
                                message: "原路径已存在文件".into(),
                            }),
                        );
                    }
                    Some("skip") => {
                        let mut u = state.undo.lock();
                        pop_undo(&mut u);
                        drop(u);
                        return result_with(state, String::new(), None);
                    }
                    Some("overwrite") => {
                        if Path::new(&item.orig_path).exists() {
                            let _ = fs::remove_file(&item.orig_path);
                        }
                        match fs::rename(&item.trash_path, &item.orig_path) {
                            Ok(_) => {
                                let mut u = state.undo.lock();
                                pop_undo(&mut u);
                                push_redo(
                                    &mut u,
                                    UndoOp::Delete {
                                        items: items.clone(),
                                    },
                                );
                                drop(u);
                                state.log_line(app, "SUCCESS", "撤销成功(覆盖)");
                                return result_with(state, "撤销成功 (Ctrl+Y 可重做)".into(), None);
                            }
                            Err(e) => {
                                state.log_line(app, "ERROR", &format!("撤销失败:{}", e));
                                return result_with(state, String::new(), None);
                            }
                        }
                    }
                    Some("rename") => {
                        let p = Path::new(&item.orig_path);
                        let folder = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
                        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                        let (base, ext) = split_file_name(name);
                        let np = folder.join(join_ext(&format!("{}_restored", base), &ext));
                        match fs::rename(&item.trash_path, &np) {
                            Ok(_) => {
                                let mut u = state.undo.lock();
                                pop_undo(&mut u);
                                push_redo(
                                    &mut u,
                                    UndoOp::Delete {
                                        items: items.clone(),
                                    },
                                );
                                drop(u);
                                state.log_line(app, "SUCCESS", "撤销成功(重命名)");
                                return result_with(state, "撤销成功 (Ctrl+Y 可重做)".into(), None);
                            }
                            Err(e) => {
                                state.log_line(app, "ERROR", &format!("撤销失败:{}", e));
                                return result_with(state, String::new(), None);
                            }
                        }
                    }
                    Some(_) => {
                        return result_with(state, String::new(), None);
                    }
                }
            }
            // 批量（或单文件无冲突）：逐条恢复，冲突自动改名 _restored
            let mut ok_cnt = 0usize;
            let mut fail_cnt = 0usize;
            for it in &items {
                if it.trash_path.is_empty() {
                    continue;
                }
                let mut dest = it.orig_path.clone();
                if Path::new(&dest).exists() {
                    let p = Path::new(&dest);
                    let folder = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                    let (base, ext) = split_file_name(name);
                    let mut cand = folder.join(join_ext(&format!("{}_restored", base), &ext));
                    let mut rc = 0usize;
                    while cand.exists() {
                        rc += 1;
                        cand = folder.join(join_ext(&format!("{}_restored_{}", base, rc), &ext));
                    }
                    dest = cand.to_string_lossy().to_string();
                }
                match fs::rename(&it.trash_path, &dest) {
                    Ok(_) => {
                        ok_cnt += 1;
                        state.log_line(app, "SUCCESS", &format!("撤销删除: {}", dest));
                    }
                    Err(e) => {
                        fail_cnt += 1;
                        state.log_line(
                            app,
                            "ERROR",
                            &format!("撤销失败: {} ({})", it.orig_path, e),
                        );
                    }
                }
            }
            {
                let mut u = state.undo.lock();
                pop_undo(&mut u);
                push_redo(
                    &mut u,
                    UndoOp::Delete {
                        items: items.clone(),
                    },
                );
            }
            let mut toast = format!("撤销完成: 恢复 {} 个", ok_cnt);
            if fail_cnt > 0 {
                toast.push_str(&format!("，失败 {} 个", fail_cnt));
            }
            toast.push_str(" (Ctrl+Y 可重做)");
            result_with(state, toast, None)
        }
        UndoOp::Rename {
            orig_path,
            new_path,
        } => match fs::rename(&new_path, &orig_path) {
            Ok(_) => {
                update_entry_path(state, &new_path, &orig_path);
                {
                    let mut u = state.undo.lock();
                    pop_undo(&mut u);
                    push_redo(
                        &mut u,
                        UndoOp::Rename {
                            orig_path,
                            new_path,
                        },
                    );
                }
                state.log_line(app, "SUCCESS", "撤销重命名成功");
                result_with(state, "撤销成功 (Ctrl+Y 可重做)".into(), None)
            }
            Err(e) => {
                state.log_line(app, "ERROR", &format!("撤销重命名失败: {}", e));
                result_with(state, String::new(), None)
            }
        },
    }
}

pub fn redo_last(app: &AppHandle, state: &Arc<AppState>) -> UndoResult {
    let op = {
        let mut u = state.undo.lock();
        u.redo.pop()
    };
    let Some(op) = op else {
        return result_with(state, "没有可重做的操作".into(), None);
    };
    match op {
        UndoOp::Delete { items } => {
            let mut ok_cnt = 0usize;
            let mut fail_cnt = 0usize;
            // 重做删除必须重新走软删除（同盘 .fmg_trash_hidden），并重建可再次撤销的新 trash_path；
            // 旧版直接 trash::delete 到系统回收站，导致重做后再次撤销因旧 trash_path 不存在而失败（E2E 实测缺陷）。
            let mut new_items: Vec<UndoItem> = Vec::new();
            let mut removed_paths: Vec<String> = Vec::new();
            for it in &items {
                let mut restore_path = it.orig_path.clone();
                if !Path::new(&restore_path).exists() {
                    let p = Path::new(&it.orig_path);
                    let folder = p.parent().map(|x| x.to_path_buf()).unwrap_or_default();
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("file");
                    let (base, ext) = split_file_name(name);
                    let try_path = folder.join(join_ext(&format!("{}_restored", base), &ext));
                    if try_path.exists() {
                        restore_path = try_path.to_string_lossy().to_string();
                    } else {
                        fail_cnt += 1;
                        continue;
                    }
                }
                let (ok, item_opt, _fallback) = soft_delete_core(app, state, &restore_path);
                if ok {
                    ok_cnt += 1;
                    removed_paths.push(restore_path.clone());
                    state.log_line(app, "SUCCESS", &format!("重做删除: {}", restore_path));
                    if let Some(item) = item_opt {
                        new_items.push(item);
                    }
                } else {
                    fail_cnt += 1;
                    state.log_line(app, "ERROR", &format!("重做删除失败: {}", restore_path));
                }
            }
            if !removed_paths.is_empty() {
                // 与 delete_files 一致：重做删除成功的文件同步从内存列表移除，避免列表残留已删条目（E2E CI 实测缺陷）
                let mut files = state.files.write();
                files.retain(|f| !removed_paths.iter().any(|p| p == &f.path));
            }
            {
                let mut u = state.undo.lock();
                if !new_items.is_empty() {
                    push_undo(&mut u, UndoOp::Delete { items: new_items });
                }
            }
            let mut toast = format!("重做完成: 删除 {} 个", ok_cnt);
            if fail_cnt > 0 {
                toast.push_str(&format!("，失败 {} 个", fail_cnt));
            }
            result_with(state, toast, None)
        }
        UndoOp::Rename {
            orig_path,
            new_path,
        } => {
            if !Path::new(&orig_path).exists() {
                return result_with(state, "原文件不存在，无法重做重命名".into(), None);
            }
            if Path::new(&new_path).exists() {
                return result_with(state, "目标路径已存在，无法重做重命名".into(), None);
            }
            match fs::rename(&orig_path, &new_path) {
                Ok(_) => {
                    update_entry_path(state, &orig_path, &new_path);
                    {
                        let mut u = state.undo.lock();
                        push_undo(
                            &mut u,
                            UndoOp::Rename {
                                orig_path,
                                new_path: new_path.clone(),
                            },
                        );
                    }
                    state.log_line(app, "SUCCESS", &format!("重做重命名成功: {}", new_path));
                    result_with(state, "重做成功".into(), None)
                }
                Err(e) => {
                    state.log_line(app, "ERROR", &format!("重做重命名失败: {}", e));
                    result_with(state, "重做失败".into(), None)
                }
            }
        }
    }
}

/// 供外部使用的时间格式化
pub fn now_text() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_file_names() {
        assert!(is_valid_file_name("abc.srt"));
        assert!(is_valid_file_name("字幕 01.ass"));
        assert!(!is_valid_file_name(""));
        assert!(!is_valid_file_name("a/b.srt"));
        assert!(!is_valid_file_name("a:b.srt"));
        assert!(!is_valid_file_name("CON"));
        assert!(!is_valid_file_name("con.txt"));
        assert!(!is_valid_file_name("COM1.srt"));
        assert!(!is_valid_file_name("abc."));
        assert!(!is_valid_file_name("abc "));
        assert!(!is_valid_file_name("a\tb.srt"));
        assert!(is_valid_file_name("console.srt"));
    }
}
