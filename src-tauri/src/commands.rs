//! IPC 命令层：参数校验 → 调服务 → 结构化返回
use crate::core::encoding::decode_with_detection;
use crate::core::process::Review;
use crate::error::{AppError, AppResult};
use crate::services::analyze::run_analyze;
use crate::services::batch::{self, BatchOp, SnapshotView};
use crate::services::config::{Config, ConfigService};
use crate::services::log::LogEntry;
use crate::services::preview::{build_preview, PreviewModel};
use crate::services::scan::silent_scan;
use crate::services::selftest::{self, TestReport};
use crate::services::undo::{self, MutationOutcome, UndoResult};
use crate::state::{AppState, FileMeta, APP_VERSION};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::thread;
use tauri::{AppHandle, Emitter, State};

fn persist_config(app: &AppHandle, state: &Arc<AppState>) -> AppResult<Config> {
    let cfg = state.config.read().clone();
    match ConfigService::save(&state.dirs_info.config_dir, &cfg) {
        Ok(saved) => {
            *state.config.write() = saved.clone();
            Ok(saved)
        }
        Err(e) => {
            state.log_line(app, "ERROR", &format!("配置保存失败: {}", e.message));
            Err(e)
        }
    }
}

// ============================== 目录管理 ==============================

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirAddResult {
    pub dirs: Vec<String>,
    pub added: usize,
    pub skipped: usize,
    pub errors: usize,
}

#[tauri::command]
pub fn dirs_add(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paths: Vec<String>,
) -> DirAddResult {
    let mut added = 0usize;
    let mut skipped = 0usize;
    let mut errors = 0usize;
    {
        let mut cfg = state.config.write();
        for raw in paths {
            let d = raw.trim().trim_end_matches(['\\', '/']).to_string();
            if d.is_empty() {
                errors += 1;
                continue;
            }
            let dup = cfg.dirs.iter().any(|x| {
                if cfg!(windows) {
                    x.to_lowercase() == d.to_lowercase()
                } else {
                    *x == d
                }
            });
            if dup {
                skipped += 1;
                continue;
            }
            if !Path::new(&d).is_dir() {
                errors += 1;
                state.log_line(&app, "WARN", &format!("目录不存在: {}", d));
                continue;
            }
            cfg.dirs.push(d.clone());
            added += 1;
            state.log_line(&app, "INFO", &format!("添加目录: {}", d));
        }
    }
    if added > 0 {
        let _ = persist_config(&app, &state);
    }
    DirAddResult {
        dirs: state.config.read().dirs.clone(),
        added,
        skipped,
        errors,
    }
}

#[tauri::command]
pub fn dirs_remove(app: AppHandle, state: State<'_, Arc<AppState>>, index: usize) -> Vec<String> {
    let removed = {
        let mut cfg = state.config.write();
        if index < cfg.dirs.len() {
            Some(cfg.dirs.remove(index))
        } else {
            None
        }
    };
    if let Some(r) = removed {
        state.log_line(&app, "INFO", &format!("移除目录: {}", r));
        let _ = persist_config(&app, &state);
    }
    state.config.read().dirs.clone()
}

#[tauri::command]
pub fn dirs_clear(app: AppHandle, state: State<'_, Arc<AppState>>) -> Vec<String> {
    let had = {
        let mut cfg = state.config.write();
        let had = !cfg.dirs.is_empty();
        cfg.dirs.clear();
        had
    };
    if had {
        state.log_line(&app, "INFO", "清空目录列表");
        let _ = persist_config(&app, &state);
    }
    Vec::new()
}

// ============================== 扫描 / 分析 / 任务控制 ==============================

#[derive(Clone, Serialize)]
struct ScanDone {
    count: usize,
}

#[tauri::command]
pub fn scan_start(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<u64> {
    let dirs_len = state.config.read().dirs.len();
    if dirs_len == 0 {
        return Err(AppError::recoverable("E_NODIR", "请先添加目录"));
    }
    let ctl = state.begin_task(&app, "scan")?;
    let task_id = ctl.id;
    let app2 = app.clone();
    let st2 = state.inner().clone();
    thread::spawn(move || {
        st2.log_line(&app2, "INFO", &format!("开始扫描，目录数: {}", dirs_len));
        let (entries, cancelled) = crate::services::scan::scan_all(&app2, &st2, &ctl);
        let count = entries.len();
        *st2.files.write() = entries;
        let _ = app2.emit("scan://done", ScanDone { count });
        if cancelled {
            st2.log_line(&app2, "WARN", "用户中断当前操作");
            st2.finish_task(&app2, ctl.id);
            return;
        }
        st2.log_line(
            &app2,
            "SUCCESS",
            &format!("扫描完成，共 {} 个字幕文件", count),
        );
        if count > 0 {
            let (concurrency, limit) = {
                let cfg = st2.config.read();
                (
                    cfg.analysis_concurrency.clamp(1, 8) as usize,
                    cfg.analyze_limit.max(0) as usize,
                )
            };
            run_analyze(&app2, &st2, &ctl, concurrency, limit);
        }
        st2.finish_task(&app2, ctl.id);
    });
    Ok(task_id)
}

#[tauri::command]
pub fn analyze_start(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    concurrency: Option<i64>,
    limit: Option<i64>,
) -> AppResult<u64> {
    if state.files.read().is_empty() {
        return Err(AppError::recoverable("E_EMPTY", "没有可分析的文件"));
    }
    {
        let mut cfg = state.config.write();
        if let Some(c) = concurrency {
            cfg.analysis_concurrency = c;
        }
        if let Some(l) = limit {
            cfg.analyze_limit = l;
        }
        cfg.normalize();
    }
    let (c, l) = {
        let cfg = state.config.read();
        (
            cfg.analysis_concurrency.clamp(1, 8) as usize,
            cfg.analyze_limit.max(0) as usize,
        )
    };
    let ctl = state.begin_task(&app, "analyze")?;
    let task_id = ctl.id;
    let app2 = app.clone();
    let st2 = state.inner().clone();
    thread::spawn(move || {
        run_analyze(&app2, &st2, &ctl, c, l);
        st2.finish_task(&app2, ctl.id);
    });
    Ok(task_id)
}

#[tauri::command]
pub fn task_pause(app: AppHandle, state: State<'_, Arc<AppState>>, task_id: u64) -> AppResult<()> {
    if let Some(ctl) = state.task_ctl(task_id) {
        ctl.pause.store(true, Ordering::SeqCst);
        state.emit_task_state(&app, task_id, "paused");
        Ok(())
    } else {
        Err(AppError::recoverable("E_TASK", "任务不存在或已结束"))
    }
}

#[tauri::command]
pub fn task_resume(app: AppHandle, state: State<'_, Arc<AppState>>, task_id: u64) -> AppResult<()> {
    if let Some(ctl) = state.task_ctl(task_id) {
        ctl.pause.store(false, Ordering::SeqCst);
        state.emit_task_state(&app, task_id, "running");
        Ok(())
    } else {
        Err(AppError::recoverable("E_TASK", "任务不存在或已结束"))
    }
}

#[tauri::command]
pub fn task_stop(app: AppHandle, state: State<'_, Arc<AppState>>, task_id: u64) -> AppResult<()> {
    if let Some(ctl) = state.task_ctl(task_id) {
        ctl.cancel.store(true, Ordering::SeqCst);
        ctl.pause.store(false, Ordering::SeqCst);
        state.emit_task_state(&app, task_id, "stopped");
        Ok(())
    } else {
        Err(AppError::recoverable("E_TASK", "任务不存在或已结束"))
    }
}

// ============================== 文件列表 ==============================

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilesListResult {
    pub files: Vec<FileMeta>,
    pub total: usize,
    pub modified: usize,
    pub errors: usize,
}

#[tauri::command]
pub fn files_list(
    state: State<'_, Arc<AppState>>,
    keyword: Option<String>,
    quick: Option<String>,
    fmt_filters: Option<HashMap<String, bool>>,
    sort_key: Option<String>,
    sort_dir: Option<i32>,
) -> FilesListResult {
    let files = state.files.read();
    let total = files.len();
    let modified = files
        .iter()
        .filter(|f| f.status == "scanned_modified")
        .count();
    let errors = files.iter().filter(|f| f.status == "error").count();
    let kw = keyword.unwrap_or_default().to_lowercase();
    let qf = quick.unwrap_or_default();
    let mut list: Vec<FileMeta> = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if !kw.is_empty() {
            let hay = format!(
                "{} {} {}",
                f.name.to_lowercase(),
                f.dir.to_lowercase(),
                f.path.to_lowercase()
            );
            if !hay.contains(&kw) {
                continue;
            }
        }
        if qf == "modified" && f.status != "scanned_modified" {
            continue;
        }
        if qf == "error" && f.status != "error" {
            continue;
        }
        if qf == "copy" && !f.is_copy {
            continue;
        }
        if let Some(ff) = &fmt_filters {
            if ff.get(&f.format) == Some(&false) {
                continue;
            }
        }
        list.push(f.to_meta(i));
    }
    let sk = sort_key.unwrap_or_default();
    let sd = sort_dir.unwrap_or(1);
    list.sort_by(|a, b| {
        let r = match sk.as_str() {
            "size" => a.size.cmp(&b.size),
            "mtime" => a.mtime_ms.cmp(&b.mtime_ms),
            "status" => {
                let rank = |s: &str| match s {
                    "error" => 0,
                    "scanned_modified" => 1,
                    "scanned_clean" => 2,
                    "processed" => 3,
                    _ => 9,
                };
                rank(&a.status).cmp(&rank(&b.status))
            }
            "dir" => a.dir.to_lowercase().cmp(&b.dir.to_lowercase()),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if sd < 0 {
            r.reverse()
        } else {
            r
        }
    });
    FilesListResult {
        files: list,
        total,
        modified,
        errors,
    }
}

#[tauri::command]
pub fn files_refresh(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<Vec<FileMeta>> {
    let dirs = state.config.read().dirs.clone();
    if dirs.is_empty() {
        return Err(AppError::recoverable("E_NODIR", "请先添加目录"));
    }
    state.log_line(&app, "INFO", "手动刷新文件列表...");
    state.cache.lock().clear();
    let mut new_files = silent_scan(&state);
    {
        let old = state.files.read();
        for f in old.iter() {
            if f.is_copy {
                new_files.push(f.clone());
            }
        }
    }
    let count = new_files.len();
    *state.files.write() = new_files;
    state.log_line(&app, "SUCCESS", &format!("刷新完成: {} 个文件", count));
    Ok(state.files_meta())
}

// ============================== 预览 / 审阅 ==============================

#[tauri::command]
pub fn preview_get(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    idx: usize,
) -> AppResult<PreviewModel> {
    build_preview(&app, state.inner(), idx)
}

#[tauri::command]
pub fn review_set(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    idx: usize,
    sub_idx: usize,
    action: String,
) -> AppResult<PreviewModel> {
    let mut action_label = "恢复自动处理";
    {
        let mut files = state.files.write();
        let f = files
            .get_mut(idx)
            .ok_or_else(|| AppError::recoverable("E_INDEX", "文件索引无效"))?;
        let cur = f.review.get(&sub_idx).cloned();
        let act = action.as_str();
        if act == "toggle-off"
            || (act == "approve" && cur == Some(Review::Approved))
            || (act == "reject" && cur == Some(Review::Rejected))
        {
            f.review.remove(&sub_idx);
            action_label = "恢复自动处理";
        } else if act == "approve" {
            f.review.insert(sub_idx, Review::Approved);
            action_label = "接受修改";
        } else if act == "reject" {
            f.review.insert(sub_idx, Review::Rejected);
            action_label = "拒绝修改（保留原文）";
        }
    }
    let st = state.inner().clone();
    let model = build_preview(&app, &st, idx)?;
    st.log_line(
        &app,
        "INFO",
        &format!("审阅条目 #{}: {}", sub_idx + 1, action_label),
    );
    Ok(model)
}

// ============================== 批量写入 ==============================

fn spawn_batch(
    app: &AppHandle,
    state: &Arc<AppState>,
    op: BatchOp,
    sel: Vec<usize>,
    start_idx: usize,
    resumed: bool,
) -> AppResult<u64> {
    let ctl = state.begin_task(app, "batch")?;
    let task_id = ctl.id;
    let app2 = app.clone();
    let st2 = state.clone();
    thread::spawn(move || {
        let _ = batch::run_batch(&app2, &st2, &ctl, op, sel, start_idx, resumed);
        st2.finish_task(&app2, ctl.id);
    });
    Ok(task_id)
}

#[tauri::command]
pub fn batch_save_copy(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paths: Vec<usize>,
    start_index: Option<usize>,
) -> AppResult<u64> {
    if paths.is_empty() {
        return Err(AppError::recoverable("E_EMPTY", "请先选择文件"));
    }
    spawn_batch(
        &app,
        state.inner(),
        BatchOp::SaveCopy,
        paths,
        start_index.unwrap_or(0),
        false,
    )
}

#[tauri::command]
pub fn batch_overwrite(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    paths: Vec<usize>,
    start_index: Option<usize>,
) -> AppResult<u64> {
    if paths.is_empty() {
        return Err(AppError::recoverable("E_EMPTY", "请先选择文件"));
    }
    spawn_batch(
        &app,
        state.inner(),
        BatchOp::Overwrite,
        paths,
        start_index.unwrap_or(0),
        false,
    )
}

#[tauri::command]
pub fn batch_resume(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<u64> {
    let snap = batch::read_snapshot(&state)
        .ok_or_else(|| AppError::recoverable("E_SNAP", "缺少文件选择信息"))?;
    if let Err(reason) = batch::validate_snapshot(&state, &snap) {
        return Err(AppError::recoverable("E_SNAP_MISMATCH", reason));
    }
    let op = match snap.op.as_str() {
        "批量另存副本" => BatchOp::SaveCopy,
        "批量覆盖原文件" => BatchOp::Overwrite,
        _ => {
            batch::clear_snapshot(&state);
            return Err(AppError::recoverable("E_SNAP", "无法继续：未知操作类型"));
        }
    };
    spawn_batch(&app, state.inner(), op, snap.sel.clone(), snap.done, true)
}

#[tauri::command]
pub fn snapshot_check(state: State<'_, Arc<AppState>>, app: AppHandle) -> Option<SnapshotView> {
    batch::snapshot_check(&app, state.inner())
}

#[tauri::command]
pub fn snapshot_discard(app: AppHandle, state: State<'_, Arc<AppState>>) {
    batch::clear_snapshot(&state);
    state.log_line(&app, "INFO", "已放弃未完成任务");
}

#[tauri::command]
pub fn batch_report_export(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> AppResult<()> {
    batch::export_report_csv(state.inner(), &path)?;
    state.log_line(&app, "SUCCESS", &format!("批量报告已导出: {}", path));
    Ok(())
}

// ============================== 删除 / 重命名 / 撤销重做 ==============================

#[tauri::command]
pub fn file_delete(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    idxs: Vec<usize>,
) -> MutationOutcome {
    undo::delete_files(&app, state.inner(), idxs)
}

#[tauri::command]
pub fn file_rename(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    idx: usize,
    new_name: String,
) -> AppResult<MutationOutcome> {
    undo::rename_file(&app, state.inner(), idx, &new_name)
}

#[tauri::command]
pub fn undo(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    conflict: Option<String>,
) -> UndoResult {
    undo::undo_last(&app, state.inner(), conflict)
}

#[tauri::command]
pub fn redo(app: AppHandle, state: State<'_, Arc<AppState>>) -> UndoResult {
    undo::redo_last(&app, state.inner())
}

// ============================== 配置管理 ==============================

#[tauri::command]
pub fn config_get(state: State<'_, Arc<AppState>>) -> Config {
    state.config.read().clone()
}

#[tauri::command]
pub fn config_save(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    cfg: Config,
    quiet: Option<bool>,
) -> AppResult<Config> {
    let saved = ConfigService::save(&state.dirs_info.config_dir, &cfg)?;
    *state.config.write() = saved.clone();
    if !quiet.unwrap_or(false) {
        state.log_line(
            &app,
            "SUCCESS",
            &format!("配置已保存（含 {} 个符号）", saved.symbols.len()),
        );
    }
    Ok(saved)
}

/// 前端日志透传（业务消息统一经后端环形缓冲与事件通道输出）
#[tauri::command]
pub fn js_log(app: AppHandle, state: State<'_, Arc<AppState>>, level: String, msg: String) {
    state.log_line(&app, &level, &msg);
}

#[tauri::command]
pub fn config_reset(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<Config> {
    let cfg = ConfigService::reset(&state.dirs_info.config_dir)?;
    *state.config.write() = cfg.clone();
    state.log_line(&app, "SUCCESS", "所有设置已恢复为默认值");
    Ok(cfg)
}

#[tauri::command]
pub fn config_restore(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<Config> {
    let cfg = ConfigService::restore_last_backup(&state.dirs_info.config_dir)?;
    *state.config.write() = cfg.clone();
    state.log_line(&app, "SUCCESS", "已恢复上一版配置");
    Ok(cfg)
}

#[tauri::command]
pub fn config_backup_info(state: State<'_, Arc<AppState>>) -> Option<String> {
    ConfigService::last_backup_info(&state.dirs_info.config_dir)
}

#[tauri::command]
pub fn config_export(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
    cfg: Config,
) -> AppResult<()> {
    ConfigService::export(&path, &cfg)?;
    let n = cfg.symbols.len();
    state.log_line(
        &app,
        "SUCCESS",
        &format!("配置已导出: {}（含 {} 个符号）", path, n),
    );
    Ok(())
}

#[tauri::command]
pub fn config_import(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> AppResult<Config> {
    let cfg = ConfigService::import(&state.dirs_info.config_dir, &path)?;
    *state.config.write() = cfg.clone();
    state.log_line(
        &app,
        "SUCCESS",
        &format!("配置已导入并持久化（符号: {} 个）", cfg.symbols.len()),
    );
    Ok(cfg)
}

// ============================== 特定字符/串 ==============================

pub const UNICODE_BLOCKS: [(&str, u32, u32); 8] = [
    ("箭头 (Arrows)", 0x2190, 0x21FF),
    ("数学运算符 (Math)", 0x2200, 0x22FF),
    ("制表符 (Box Drawing)", 0x2500, 0x257F),
    ("方块元素 (Block Elements)", 0x2580, 0x259F),
    ("几何图形 (Geometric)", 0x25A0, 0x25FF),
    ("杂项符号 (Misc Symbols)", 0x2600, 0x26FF),
    ("装饰符号 (Dingbats)", 0x2700, 0x27BF),
    ("CJK 符号和标点", 0x3000, 0x303F),
];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolResult {
    pub symbols: Vec<String>,
    pub added: usize,
    pub dup: usize,
}

#[tauri::command]
pub fn symbols_import(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> AppResult<SymbolResult> {
    let bytes = fs::read(&path)
        .map_err(|e| AppError::fatal("E_READ", format!("读取符号文件失败: {}", e)))?;
    let (text, _info) = decode_with_detection(&bytes);
    let norm = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut added = 0usize;
    let mut dup = 0usize;
    let symbols = {
        let mut cfg = state.config.write();
        let mut exist: std::collections::HashSet<String> = cfg.symbols.iter().cloned().collect();
        for line in norm.split('\n') {
            let s = line.trim();
            if s.is_empty() {
                continue;
            }
            if exist.contains(s) {
                dup += 1;
                continue;
            }
            exist.insert(s.to_string());
            cfg.symbols.push(s.to_string());
            added += 1;
        }
        cfg.symbols.clone()
    };
    state.log_line(
        &app,
        "SUCCESS",
        &format!(
            "符号导入完成: 新增 {} 个，跳过已存在 {} 个（来源 {}）",
            added, dup, path
        ),
    );
    Ok(SymbolResult {
        symbols,
        added,
        dup,
    })
}

#[tauri::command]
pub fn symbols_export(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    path: String,
) -> AppResult<()> {
    let symbols = state.config.read().symbols.clone();
    let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    if !symbols.is_empty() {
        let body = format!("{}\r\n", symbols.join("\r\n"));
        bytes.extend_from_slice(body.as_bytes());
    }
    fs::write(&path, &bytes).map_err(|e| AppError::fatal("E_WRITE", format!("导出失败: {}", e)))?;
    state.log_line(
        &app,
        "SUCCESS",
        &format!("符号列表已导出: {}（{} 个）", path, symbols.len()),
    );
    Ok(())
}

#[tauri::command]
pub fn symbols_add_block(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    block_ids: Vec<usize>,
) -> SymbolResult {
    let mut added = 0usize;
    let mut dup = 0usize;
    let mut blocks = 0usize;
    let symbols = {
        let mut cfg = state.config.write();
        let mut exist: std::collections::HashSet<String> = cfg.symbols.iter().cloned().collect();
        for &bid in &block_ids {
            if bid >= UNICODE_BLOCKS.len() {
                continue;
            }
            blocks += 1;
            let (_, from, to) = UNICODE_BLOCKS[bid];
            for cp in from..=to {
                if let Some(ch) = char::from_u32(cp) {
                    let s = ch.to_string();
                    if exist.contains(&s) {
                        dup += 1;
                        continue;
                    }
                    exist.insert(s.clone());
                    cfg.symbols.push(s);
                    added += 1;
                }
            }
        }
        cfg.symbols.clone()
    };
    state.log_line(
        &app,
        "SUCCESS",
        &format!(
            "Unicode 区块导入完成: 选择 {} 个区块，新增 {} 个符号，跳过已存在 {} 个",
            blocks, added, dup
        ),
    );
    SymbolResult {
        symbols,
        added,
        dup,
    }
}

// ============================== 备份清理 / 内存释放 ==============================

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupDir {
    pub path: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupScan {
    pub dirs: Vec<BackupDir>,
    pub total_size: u64,
}

fn dir_size(path: &Path) -> u64 {
    walkdir::WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

#[tauri::command]
pub fn backups_scan(state: State<'_, Arc<AppState>>) -> BackupScan {
    let dirs = state.config.read().dirs.clone();
    let mut out = BackupScan::default();
    for d in dirs {
        let bd = Path::new(&d).join(".fmg_bak");
        if bd.exists() {
            let sz = dir_size(&bd);
            out.total_size += sz;
            out.dirs.push(BackupDir {
                path: bd.to_string_lossy().to_string(),
                size: sz,
            });
        }
    }
    out
}

#[derive(Clone, Serialize)]
struct TaskProgress {
    done: usize,
    total: usize,
    title: String,
}

#[derive(Clone, Serialize)]
struct CleanDone {
    ok: usize,
    fail: usize,
    stopped: bool,
}

#[tauri::command]
pub fn backups_clean(app: AppHandle, state: State<'_, Arc<AppState>>) -> AppResult<u64> {
    let targets: Vec<String> = {
        let dirs = state.config.read().dirs.clone();
        dirs.iter()
            .map(|d| Path::new(d).join(".fmg_bak").to_string_lossy().to_string())
            .filter(|p| Path::new(p).exists())
            .collect()
    };
    let ctl = state.begin_task(&app, "clean")?;
    let task_id = ctl.id;
    let app2 = app.clone();
    let st2 = state.inner().clone();
    thread::spawn(move || {
        let total = targets.len();
        st2.log_line(
            &app2,
            "INFO",
            &format!("开始清理字幕备份: {} 个目录", total),
        );
        let mut ok = 0usize;
        let mut fail = 0usize;
        let mut stopped = false;
        for (i, t) in targets.iter().enumerate() {
            if ctl.is_cancelled() {
                stopped = true;
                break;
            }
            let _ = app2.emit(
                "task://progress",
                TaskProgress {
                    done: i,
                    total,
                    title: "清理字幕备份中...".into(),
                },
            );
            match fs::remove_dir_all(t) {
                Ok(_) => {
                    ok += 1;
                    st2.log_line(&app2, "SUCCESS", &format!("已清理字幕备份: {}", t));
                }
                Err(e) => {
                    fail += 1;
                    st2.log_line(&app2, "ERROR", &format!("清理失败: {} ({})", t, e));
                }
            }
        }
        let _ = app2.emit(
            "task://progress",
            TaskProgress {
                done: ok + fail,
                total,
                title: "清理字幕备份中...".into(),
            },
        );
        if stopped {
            st2.log_line(
                &app2,
                "WARN",
                &format!("用户中断备份清理（已完成 {}/{}）", ok + fail, total),
            );
        } else {
            let mut msg = format!("备份清理完成: 成功 {} 个", ok);
            if fail > 0 {
                msg.push_str(&format!("，失败 {} 个", fail));
            }
            st2.log_line(&app2, "SUCCESS", &msg);
        }
        let _ = app2.emit("clean://done", CleanDone { ok, fail, stopped });
        st2.finish_task(&app2, ctl.id);
    });
    Ok(task_id)
}

// ============================== 日志 / 报告 / 系统 ==============================

#[tauri::command]
pub fn log_history(state: State<'_, Arc<AppState>>, limit: Option<usize>) -> Vec<LogEntry> {
    state.log.recent(limit.unwrap_or(0))
}

#[tauri::command]
pub fn log_export(app: AppHandle, state: State<'_, Arc<AppState>>, path: String) -> AppResult<()> {
    let lines = state.log.all_lines();
    let mut bytes: Vec<u8> = vec![0xEF, 0xBB, 0xBF];
    if !lines.is_empty() {
        bytes.extend_from_slice(format!("{}\r\n", lines.join("\r\n")).as_bytes());
    }
    fs::write(&path, &bytes).map_err(|e| AppError::fatal("E_WRITE", format!("导出失败: {}", e)))?;
    state.log_line(&app, "SUCCESS", &format!("日志已导出: {}", path));
    Ok(())
}

#[tauri::command]
pub fn open_file(path: String) -> AppResult<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &path])
            .spawn()
            .map_err(|e| AppError::recoverable("E_OPEN", format!("打开失败: {}", e)))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&path)
            .spawn()
            .map_err(|e| AppError::recoverable("E_OPEN", format!("打开失败: {}", e)))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Err(e) = std::process::Command::new("xdg-open").arg(&path).spawn() {
            std::process::Command::new("gio")
                .args(["open", &path])
                .spawn()
                .map_err(|e2| {
                    AppError::recoverable("E_OPEN", format!("打开失败: {} ({})", e, e2))
                })?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn reveal_in_folder(path: String) -> AppResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path))
            .spawn()
            .map_err(|e| AppError::recoverable("E_OPEN", format!("打开文件夹失败: {}", e)))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .args(["-R", &path])
            .spawn()
            .map_err(|e| AppError::recoverable("E_OPEN", format!("打开文件夹失败: {}", e)))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let parent = Path::new(&path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let target = if parent.is_empty() {
            path.clone()
        } else {
            parent
        };
        if let Err(e) = std::process::Command::new("xdg-open").arg(&target).spawn() {
            std::process::Command::new("gio")
                .args(["open", &target])
                .spawn()
                .map_err(|e2| {
                    AppError::recoverable("E_OPEN", format!("打开文件夹失败: {} ({})", e, e2))
                })?;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub config_dir: String,
    pub log_dir: String,
    pub session_log: String,
    pub first_run: bool,
    pub system_locale: String,
}

#[tauri::command]
pub fn app_info(state: State<'_, Arc<AppState>>) -> AppInfo {
    AppInfo {
        version: APP_VERSION.to_string(),
        config_dir: state.dirs_info.config_dir.to_string_lossy().to_string(),
        log_dir: state.dirs_info.log_dir.to_string_lossy().to_string(),
        session_log: state.log.log_path().to_string_lossy().to_string(),
        first_run: state.first_run,
        system_locale: state.system_locale.clone(),
    }
}

#[tauri::command]
pub fn selftest_run() -> TestReport {
    selftest::run()
}

#[derive(Serialize)]
pub struct PresetLoadResult {
    pub ok: bool,
    pub preset: Option<srtkiller_core::preset::Preset>,
    pub error: Option<srtkiller_core::preset::PresetError>,
}

/// 读取并校验 `*.srtpreset.json`（规则包导入/校验共用；错误按字段定位）。
#[tauri::command]
pub fn preset_validate_file(path: String) -> PresetLoadResult {
    match fs::read(&path) {
        Ok(bytes) => match srtkiller_core::preset::parse_preset_bytes(&bytes, APP_VERSION) {
            Ok(p) => PresetLoadResult {
                ok: true,
                preset: Some(p),
                error: None,
            },
            Err(e) => PresetLoadResult {
                ok: false,
                preset: None,
                error: Some(e),
            },
        },
        Err(e) => PresetLoadResult {
            ok: false,
            preset: None,
            error: Some(srtkiller_core::preset::PresetError::new(
                "<file>",
                format!("读取预设文件失败 {}: {}", path, e),
            )),
        },
    }
}

/// 校验后写出预设文件（GUI“导出当前为预设”走同一校验口径，保证导出即可被 CLI `presets validate` 接受）。
#[tauri::command]
pub fn preset_save_file(path: String, preset_json: String) -> Result<(), String> {
    let p = srtkiller_core::preset::parse_preset_str(&preset_json, APP_VERSION)
        .map_err(|e| e.to_string())?;
    let mut text = p.to_json_pretty().map_err(|e| e.to_string())?;
    text.push('\n');
    fs::write(&path, text.as_bytes()).map_err(|e| format!("写入预设文件失败 {}: {}", path, e))
}
