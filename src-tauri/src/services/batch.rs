//! 批量写入服务：统一管道（另存副本 / 覆盖原文件）
//! 原子写 + 备份(.fmg_bak) + 暂停/继续/停止 + 进度快照(batch_snapshot.json) + 断点续传 + 结果报告/CSV
use crate::core::encoding::{encode_text, EncodeOptions};
use crate::error::{codes, AppError, AppResult};
use crate::services::analyze::ensure_processed;
use crate::services::events::TauriEventSink;
use crate::services::scan::make_entry;
use crate::state::{AppState, FileEntry, TaskCtl};
use chrono::Local;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
#[cfg(windows)]
use std::process::Command;
use std::sync::{Arc, LazyLock};
use std::thread;
use std::time::{Duration, Instant};
use tauri::AppHandle;

pub use srtkiller_core::pipeline::{generate_copy_path, is_path_too_long, PATH_MAX_LEN_SAFE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchOp {
    SaveCopy,
    Overwrite,
}

impl BatchOp {
    pub fn snap_label(&self) -> &'static str {
        match self {
            BatchOp::SaveCopy => "批量另存副本",
            BatchOp::Overwrite => "批量覆盖原文件",
        }
    }
    pub fn action_label(&self) -> &'static str {
        match self {
            BatchOp::SaveCopy => "另存副本",
            BatchOp::Overwrite => "覆盖原文件",
        }
    }
    pub fn reason_fail(&self) -> &'static str {
        match self {
            BatchOp::SaveCopy => "生成副本失败（读取或写入异常）",
            BatchOp::Overwrite => "覆盖失败（读取、备份或写入异常）",
        }
    }
    pub fn toast_stop(&self) -> &'static str {
        match self {
            BatchOp::SaveCopy => "批量操作已停止，进度已保存",
            BatchOp::Overwrite => "批量覆盖已停止，进度已保存",
        }
    }
    pub fn progress_msg(&self) -> &'static str {
        match self {
            BatchOp::SaveCopy => "批量另存副本中...",
            BatchOp::Overwrite => "批量覆盖中...",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BatchResultItem {
    pub path: String,
    pub action: String,
    pub ok: String,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BatchReport {
    pub title: String,
    pub time: String,
    pub items: Vec<BatchResultItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub op: String,
    pub time: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub version: String,
    #[serde(rename = "sel")]
    pub sel: Vec<usize>,
    #[serde(rename = "selHash")]
    pub sel_hash: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotView {
    pub op: String,
    pub time: String,
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub version: String,
    pub sel_hash: String,
    pub valid: bool,
    pub invalid_reason: Option<String>,
}

#[derive(Clone, Serialize)]
struct BatchProgress {
    done: usize,
    total: usize,
    eta_ms: i64,
    paused: bool,
}

#[derive(Clone, Serialize)]
struct BatchItemEvent {
    name: String,
    status: String,
    elapsed_ms: Option<u64>,
    reason: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Failure {
    pub path: String,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct BatchDone {
    pub ok: usize,
    pub fail: usize,
    pub skip: usize,
    pub failures: Vec<Failure>,
    pub title: String,
    pub action: String,
    pub stopped: bool,
}

fn snapshot_path(state: &Arc<AppState>) -> std::path::PathBuf {
    state.log.dir().join("batch_snapshot.json")
}

pub fn read_snapshot(state: &Arc<AppState>) -> Option<Snapshot> {
    let p = snapshot_path(state);
    let raw = fs::read_to_string(&p).ok()?;
    if raw.trim().is_empty() {
        return None;
    }
    serde_json::from_str::<Snapshot>(&raw).ok()
}

pub fn clear_snapshot(state: &Arc<AppState>) {
    let _ = fs::remove_file(snapshot_path(state));
}

fn compute_sel_hash(files: &[FileEntry], sel: &[usize]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for &fi in sel {
        if let Some(f) = files.get(fi) {
            parts.push(format!("{}:{}", fi, f.path.replace('\\', "/")));
        }
    }
    let joined = parts.join("|");
    let mut hash_val: i32 = 0;
    for u in joined.encode_utf16() {
        hash_val = hash_val
            .wrapping_shl(5)
            .wrapping_sub(hash_val)
            .wrapping_add(u as i32);
    }
    format!("{:x}", (hash_val as i64).abs())
}

fn write_snapshot(
    state: &Arc<AppState>,
    op: &str,
    done: usize,
    total: usize,
    cur_path: &str,
    sel: &[usize],
) {
    let sel_hash = {
        let files = state.files.read();
        compute_sel_hash(&files, sel)
    };
    let snap = Snapshot {
        op: op.to_string(),
        time: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
        done,
        total,
        current: cur_path.to_string(),
        version: crate::state::APP_VERSION.to_string(),
        sel: sel.to_vec(),
        sel_hash,
    };
    if let Ok(s) = serde_json::to_string(&snap) {
        let _ = fs::create_dir_all(state.log.dir());
        let _ = fs::write(snapshot_path(state), s);
    }
}

/// 校验快照与当前文件列表一致性：返回 Err(原因)
pub fn validate_snapshot(state: &Arc<AppState>, snap: &Snapshot) -> Result<(), String> {
    if snap.sel.is_empty() {
        return Err("缺少文件选择信息".into());
    }
    let files = state.files.read();
    for &fi in &snap.sel {
        if fi >= files.len() {
            return Err(format!("索引越界或文件不存在(索引{})", fi));
        }
    }
    if !snap.sel_hash.is_empty() {
        let cur = compute_sel_hash(&files, &snap.sel);
        if cur != snap.sel_hash {
            return Err("文件列表哈希不一致，可能有文件被增删或重命名".into());
        }
    }
    Ok(())
}

/// 启动时崩溃恢复检测：若残留快照且文件列表为空则静默扫描重建列表，再校验一致性
pub fn snapshot_check(app: &AppHandle, state: &Arc<AppState>) -> Option<SnapshotView> {
    let _ = app;
    let snap = read_snapshot(state)?;
    let need_scan = state.files.read().is_empty() && !state.config.read().dirs.is_empty();
    if need_scan {
        let entries = crate::services::scan::silent_scan(state);
        *state.files.write() = entries;
    }
    let valid = validate_snapshot(state, &snap);
    let (ok, reason) = match valid {
        Ok(_) => (true, None),
        Err(r) => (false, Some(r)),
    };
    Some(SnapshotView {
        op: snap.op,
        time: snap.time,
        done: snap.done,
        total: snap.total,
        current: snap.current,
        version: snap.version,
        sel_hash: snap.sel_hash,
        valid: ok,
        invalid_reason: reason,
    })
}

static TRAILING_WS_MULTILINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)[ \t]+$").unwrap());

fn write_with_target(
    app: &AppHandle,
    state: &Arc<AppState>,
    path: &str,
    text: &str,
    orig_enc: &str,
    cfg: &crate::services::config::Config,
) -> AppResult<String> {
    let mut out_text = text.to_string();
    if cfg.append_spaces {
        // 检测阶段追加了行尾空格，写入时统一清除所有行尾空白 [ \t]+$
        out_text = TRAILING_WS_MULTILINE
            .replace_all(&out_text, "")
            .into_owned();
    }
    if cfg!(windows) && is_path_too_long(path) {
        state.log_line(
            app,
            "WARN",
            &format!(
                "目标路径接近 Windows MAX_PATH 限制({}字符): {}",
                path.chars().count(),
                path
            ),
        );
    }
    let opts = EncodeOptions {
        target_encoding: &cfg.target_encoding,
        orig_encoding: orig_enc,
        keep_bom: cfg.keep_bom,
        force_utf8_no_bom: cfg.force_utf8_no_bom,
    };
    let (bytes, out_enc) = encode_text(&out_text, &opts);
    fs::write(path, &bytes).map_err(|e| {
        AppError::fatal(
            codes::WRITE_FAIL,
            format!("写入失败({}): {} ({})", out_enc, path, e),
        )
    })?;
    Ok(out_enc)
}

fn write_file_atomic(
    app: &AppHandle,
    state: &Arc<AppState>,
    path: &str,
    text: &str,
    orig_enc: &str,
    cfg: &crate::services::config::Config,
) -> AppResult<String> {
    let tmp = format!(
        "{}.tmp_{}_{}",
        path,
        Local::now().timestamp_millis(),
        rand::random::<u32>() % 1000
    );
    let out_enc = match write_with_target(app, state, &tmp, text, orig_enc, cfg) {
        Ok(e) => e,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    };
    if fs::rename(&tmp, path).is_err() {
        if Path::new(path).exists() {
            let _ = fs::remove_file(path);
        }
        if let Err(e) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(AppError::fatal(
                codes::WRITE_FAIL,
                format!("写入失败({}): {} ({})", out_enc, path, e),
            ));
        }
    }
    Ok(out_enc)
}

fn ensure_folder(path: &Path) {
    if path.exists() {
        return;
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            ensure_folder(parent);
        }
    }
    let _ = fs::create_dir_all(path);
}

/// 覆盖前备份到扫描根目录下 .fmg_bak/相对路径；备份已存在则跳过；备份失败返回 false（拒绝覆盖）
pub fn backup_original(app: &AppHandle, state: &Arc<AppState>, file_path: &str) -> bool {
    if !Path::new(file_path).exists() {
        return true;
    }
    let dirs = state.config.read().dirs.clone();
    let mut root_dir: Option<String> = None;
    let fp_cmp = if cfg!(windows) {
        file_path.to_lowercase()
    } else {
        file_path.to_string()
    };
    for d in &dirs {
        let d_cmp = if cfg!(windows) {
            d.to_lowercase()
        } else {
            d.clone()
        };
        let prefix = if d_cmp.ends_with('\\') || d_cmp.ends_with('/') {
            d_cmp.clone()
        } else {
            format!("{}{}", d_cmp, if cfg!(windows) { '\\' } else { '/' })
        };
        if fp_cmp.starts_with(&prefix) {
            root_dir = Some(d.clone());
            break;
        }
    }
    let file_name = Path::new(file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let rel = match &root_dir {
        Some(root) => file_path[root.len()..].to_string(),
        None => format!("{}{}", std::path::MAIN_SEPARATOR, file_name),
    };
    let root_base = match &root_dir {
        Some(root) => root.clone(),
        None => Path::new(file_path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
    };
    let bak_root = Path::new(&root_base).join(".fmg_bak");
    let bak_path = format!("{}{}", bak_root.to_string_lossy(), rel);
    if cfg!(windows) && bak_path.chars().count() > PATH_MAX_LEN_SAFE {
        state.log_line(
            app,
            "WARN",
            &format!(
                "备份路径过长(>{}字符)已跳过: {}",
                bak_path.chars().count(),
                bak_path
            ),
        );
        return true;
    }
    let bak_path_obj = Path::new(&bak_path);
    if let Some(parent) = bak_path_obj.parent() {
        ensure_folder(parent);
    }
    #[cfg(windows)]
    {
        let _ = Command::new("attrib").arg("+h").arg(&bak_root).status();
    }
    if bak_path_obj.exists() {
        return true;
    }
    match fs::copy(file_path, bak_path_obj) {
        Ok(_) => true,
        Err(e) => {
            state.log_line(app, "ERROR", &format!("备份失败: {} ({})", file_path, e));
            false
        }
    }
}

fn save_copy_item(app: &AppHandle, state: &Arc<AppState>, idx: usize) -> Result<(), String> {
    let eff = ensure_processed(app, state, idx).map_err(|e| e.message.clone())?;
    let (orig_path, format) = {
        let files = state.files.read();
        let f = files.get(idx).ok_or_else(|| "索引无效".to_string())?;
        (f.path.clone(), f.format.clone())
    };
    let cfg = state.config.read().clone();
    let copy_path = generate_copy_path(&orig_path);
    match write_file_atomic(app, state, &copy_path, &eff.processed, &eff.encoding, &cfg) {
        Ok(out_enc) => {
            let mut entry =
                make_entry(Path::new(&copy_path)).ok_or_else(|| "副本状态读取失败".to_string())?;
            entry.is_copy = true;
            entry.orig_path = Some(orig_path.clone());
            entry.status = "processed".into();
            entry.format = format;
            entry.encoding = Some(out_enc);
            {
                let mut files = state.files.write();
                files.push(entry);
                if let Some(f) = files.get_mut(idx) {
                    f.status = "processed".into();
                    f.status_detail = None;
                }
            }
            state.log_line(app, "SUCCESS", &format!("已生成副本: {}", copy_path));
            Ok(())
        }
        Err(e) => {
            {
                let mut files = state.files.write();
                if let Some(f) = files.get_mut(idx) {
                    f.status = "error".into();
                    f.status_detail = Some(format!("副本写入失败: {}", e.message));
                }
            }
            state.log_line(
                app,
                "ERROR",
                &format!("写入失败: {} ({})", orig_path, e.message),
            );
            Err(e.message)
        }
    }
}

fn overwrite_item(app: &AppHandle, state: &Arc<AppState>, idx: usize) -> Result<(), String> {
    let eff = ensure_processed(app, state, idx).map_err(|e| e.message.clone())?;
    let orig_path = {
        let files = state.files.read();
        files
            .get(idx)
            .ok_or_else(|| "索引无效".to_string())?
            .path
            .clone()
    };
    if !backup_original(app, state, &orig_path) {
        state.log_line(
            app,
            "WARN",
            &format!(
                "已跳过覆盖（原文件备份失败，安全起见不覆盖）: {}",
                orig_path
            ),
        );
        return Err("备份失败".into());
    }
    let cfg = state.config.read().clone();
    match write_file_atomic(app, state, &orig_path, &eff.processed, &eff.encoding, &cfg) {
        Ok(out_enc) => {
            {
                let meta = fs::metadata(&orig_path).ok();
                let mut files = state.files.write();
                if let Some(f) = files.get_mut(idx) {
                    f.status = "processed".into();
                    f.status_detail = None;
                    f.encoding = Some(out_enc.clone());
                    if let Some(m) = meta {
                        let mt = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(f.mtime_ms);
                        f.size = m.len();
                        f.mtime_ms = mt;
                        f.fingerprint = crate::state::fingerprint_of(&f.path, f.size, f.mtime_ms);
                    }
                }
            }
            let transcode = if !cfg.target_encoding.is_empty() {
                format!("，已转码为 {}", out_enc)
            } else {
                String::new()
            };
            state.log_line(
                app,
                "SUCCESS",
                &format!(
                    "已覆盖: {}（原文件已备份至 .fmg_bak{}）",
                    orig_path, transcode
                ),
            );
            Ok(())
        }
        Err(e) => {
            {
                let mut files = state.files.write();
                if let Some(f) = files.get_mut(idx) {
                    f.status = "error".into();
                    f.status_detail = Some(format!("覆盖写入失败: {}", e.message));
                }
            }
            state.log_line(
                app,
                "ERROR",
                &format!("覆盖失败: {} ({})", orig_path, e.message),
            );
            Err(e.message)
        }
    }
}

fn cleanup_tmp_files(state: &Arc<AppState>) -> usize {
    let dirs: Vec<String> = {
        let files = state.files.read();
        let mut set: HashSet<String> = HashSet::new();
        for f in files.iter() {
            if !f.dir.is_empty() {
                set.insert(f.dir.clone());
            }
        }
        set.into_iter().collect()
    };
    static TMP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.tmp_\d+_\d+$").unwrap());
    let mut cnt = 0usize;
    for d in dirs {
        if let Ok(rd) = fs::read_dir(&d) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_string();
                if TMP_RE.is_match(&name) {
                    if fs::remove_file(ent.path()).is_ok() {
                        cnt += 1;
                    }
                }
            }
        }
    }
    cnt
}

/// 执行批量操作（阻塞当前线程直到完成/停止），返回完成汇总
pub fn run_batch(
    app: &AppHandle,
    state: &Arc<AppState>,
    ctl: &TaskCtl,
    op: BatchOp,
    sel: Vec<usize>,
    start_idx: usize,
    resumed: bool,
) -> BatchDone {
    let total = sel.len();
    let title = op.snap_label().to_string();
    let action = op.action_label().to_string();
    state.log_line(
        app,
        "INFO",
        &format!(
            "{}: {} 个{}",
            title,
            total,
            if start_idx > 0 {
                format!("（续传，从 {} 开始）", start_idx + 1)
            } else {
                String::new()
            }
        ),
    );
    write_snapshot(state, &title, start_idx, total, "", &sel);
    let mut results: Vec<BatchResultItem> = Vec::new();
    let mut idx = start_idx;
    let started = Instant::now();
    let mut last_progress = Instant::now() - Duration::from_secs(1);
    let mut last_snap = Instant::now();
    let mut paused_emitted = false;
    let mut stopped = false;
    let mut last_path = String::new();
    let sink = TauriEventSink::new(app);

    loop {
        if ctl.is_cancelled() {
            stopped = true;
            break;
        }
        if ctl.is_paused() {
            if !paused_emitted {
                paused_emitted = true;
                sink.emit_ser(
                    "batch://progress",
                    &BatchProgress {
                        done: idx,
                        total,
                        eta_ms: 0,
                        paused: true,
                    },
                );
            }
            thread::sleep(Duration::from_millis(50));
            continue;
        }
        paused_emitted = false;
        if idx >= total {
            break;
        }
        let fi = sel[idx];
        let info = {
            let files = state.files.read();
            files.get(fi).map(|f| {
                (
                    f.path.clone(),
                    f.name.clone(),
                    f.is_copy,
                    f.status.clone(),
                    f.is_scanned(),
                )
            })
        };
        match info {
            Some((path, name, is_copy, status, scanned)) => {
                let eligible = !is_copy && (scanned || (resumed && status == "pending"));
                if eligible {
                    let t0 = Instant::now();
                    let r = if op == BatchOp::SaveCopy {
                        save_copy_item(app, state, fi)
                    } else {
                        overwrite_item(app, state, fi)
                    };
                    let elapsed = t0.elapsed().as_millis() as u64;
                    match r {
                        Ok(_) => {
                            results.push(BatchResultItem {
                                path: path.clone(),
                                action: action.clone(),
                                ok: "成功".into(),
                                reason: String::new(),
                            });
                            sink.emit_ser(
                                "batch://item",
                                &BatchItemEvent {
                                    name,
                                    status: "ok".into(),
                                    elapsed_ms: Some(elapsed),
                                    reason: None,
                                },
                            );
                        }
                        Err(msg) => {
                            results.push(BatchResultItem {
                                path: path.clone(),
                                action: action.clone(),
                                ok: "失败".into(),
                                reason: op.reason_fail().to_string(),
                            });
                            sink.emit_ser(
                                "batch://item",
                                &BatchItemEvent {
                                    name,
                                    status: "fail".into(),
                                    elapsed_ms: Some(elapsed),
                                    reason: Some(if msg.is_empty() {
                                        op.reason_fail().to_string()
                                    } else {
                                        msg
                                    }),
                                },
                            );
                        }
                    }
                } else {
                    let reason = if is_copy {
                        "副本文件".to_string()
                    } else {
                        "未扫描/无需处理".to_string()
                    };
                    results.push(BatchResultItem {
                        path: path.clone(),
                        action: action.clone(),
                        ok: "跳过".into(),
                        reason: reason.clone(),
                    });
                    sink.emit_ser(
                        "batch://item",
                        &BatchItemEvent {
                            name,
                            status: "skip".into(),
                            elapsed_ms: None,
                            reason: Some(reason),
                        },
                    );
                }
                last_path = path;
            }
            None => {
                sink.emit_ser(
                    "batch://item",
                    &BatchItemEvent {
                        name: format!("#{}", fi),
                        status: "skip".into(),
                        elapsed_ms: None,
                        reason: Some("索引无效".into()),
                    },
                );
            }
        }
        idx += 1;
        let now = Instant::now();
        if last_progress.elapsed() >= Duration::from_millis(200) || idx >= total {
            let elapsed_ms = started.elapsed().as_millis() as i64;
            let done_cnt = idx - start_idx;
            let eta = if done_cnt > 0 {
                (elapsed_ms / done_cnt as i64) * (total - idx) as i64
            } else {
                0
            };
            sink.emit_ser(
                "batch://progress",
                &BatchProgress {
                    done: idx,
                    total,
                    eta_ms: eta.max(0),
                    paused: false,
                },
            );
            last_progress = now;
        }
        if last_snap.elapsed() >= Duration::from_millis(500) {
            write_snapshot(state, &title, idx, total, &last_path, &sel);
            last_snap = now;
        }
    }

    let ok = results.iter().filter(|r| r.ok == "成功").count();
    let fail = results.iter().filter(|r| r.ok == "失败").count();
    let skip = results.len() - ok - fail;
    let failures: Vec<Failure> = results
        .iter()
        .filter(|r| r.ok == "失败")
        .take(10)
        .map(|r| Failure {
            path: r.path.clone(),
            reason: r.reason.clone(),
        })
        .collect();

    if stopped {
        // 停止：保存进度快照并清理残留临时文件
        write_snapshot(state, &title, idx, total, &last_path, &sel);
        let pct = if total > 0 {
            (idx as f64 / total as f64 * 100.0).round() as i64
        } else {
            0
        };
        let snap_msg = if total > 0 {
            format!(
                "进度 {}/{}（{}%）已保存，重新打开工具可从中断处继续",
                idx, total, pct
            )
        } else {
            "进度已保存至 batch_snapshot.json，重新打开可继续".to_string()
        };
        state.log_line(app, "WARN", &format!("用户中断批量操作（{}）", snap_msg));
        let cleaned = cleanup_tmp_files(state);
        if cleaned > 0 {
            state.log_line(app, "INFO", &format!("已清理 {} 个残留临时文件", cleaned));
        }
    } else {
        clear_snapshot(state);
        let report = BatchReport {
            title: title.clone(),
            time: Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            items: results.clone(),
        };
        *state.last_batch_report.lock() = Some(report);
    }

    let done = BatchDone {
        ok,
        fail,
        skip,
        failures,
        title: title.clone(),
        action: action.clone(),
        stopped,
    };
    sink.emit_ser("batch://done", &done);
    done
}

/// 执行批量导出 CSV：UTF-8 带 BOM，字段：文件路径/操作/结果/说明，标准 CSV 引号转义
pub fn export_report_csv(state: &Arc<AppState>, path: &str) -> AppResult<()> {
    let report = state.last_batch_report.lock().clone();
    let rep = match report {
        Some(r) if !r.items.is_empty() => r,
        _ => return Err(AppError::recoverable("E_REPORT", "暂无批量操作报告")),
    };
    fn csv_cell(s: &str) -> String {
        if s.contains(',') || s.contains('"') || s.contains('\r') || s.contains('\n') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    }
    let mut lines: Vec<String> = vec!["文件路径,操作,结果,说明".to_string()];
    for it in &rep.items {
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
    fs::write(path, &bytes)
        .map_err(|e| AppError::fatal(codes::WRITE_FAIL, format!("导出失败: {}", e)))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_path_naming_and_conflict() {
        let dir =
            std::env::temp_dir().join(format!("srtcleaner_batch_test_{}", rand::random::<u32>()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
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
        fs::write(&c2, "x").unwrap();
        let c3 = generate_copy_path(orig.to_str().unwrap());
        assert!(c3.ends_with("字幕_clean(2).srt"), "{}", c3);
        let _ = fs::remove_dir_all(&dir);
    }

    fn mk_entry(path: &str) -> crate::state::FileEntry {
        crate::state::FileEntry {
            path: path.into(),
            name: "a.srt".into(),
            dir: "D:\\subs".into(),
            size: 1,
            mtime_ms: 1,
            format: "srt".into(),
            status: "pending".into(),
            status_detail: None,
            is_copy: false,
            orig_path: None,
            fingerprint: crate::state::fingerprint_of(path, 1, 1),
            encoding: None,
            enc_confidence: None,
            summary: None,
            review: Default::default(),
        }
    }

    #[test]
    fn snapshot_roundtrip_and_validation() {
        let dir =
            std::env::temp_dir().join(format!("srtcleaner_snap_test_{}", rand::random::<u32>()));
        let st = crate::state::AppState::new(crate::state::AppDirs {
            config_dir: dir.join("cfg"),
            log_dir: dir.join("log"),
        });
        *st.files.write() = vec![mk_entry("D:\\subs\\a.srt"), mk_entry("D:\\subs\\b.srt")];
        let sel = vec![0usize, 1usize];
        write_snapshot(&st, "批量另存副本", 1, 2, "D:\\subs\\a.srt", &sel);
        let snap = read_snapshot(&st).expect("snapshot");
        assert_eq!(snap.op, "批量另存副本");
        assert_eq!(snap.done, 1);
        assert_eq!(snap.total, 2);
        assert_eq!(snap.sel, sel);
        assert!(!snap.sel_hash.is_empty());
        assert!(validate_snapshot(&st, &snap).is_ok());
        // 列表路径变化后哈希不一致 → 拒绝续传
        st.files.write()[0].path = "D:\\subs\\changed.srt".into();
        let err = validate_snapshot(&st, &snap).unwrap_err();
        assert!(err.contains("哈希不一致"), "{}", err);
        // 索引越界
        let mut bad = snap.clone();
        bad.sel = vec![9];
        assert!(validate_snapshot(&st, &bad).is_err());
        clear_snapshot(&st);
        assert!(read_snapshot(&st).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn encoding_write_matrix() {
        let cfg = crate::services::config::Config::default();
        let opts = EncodeOptions {
            target_encoding: &cfg.target_encoding,
            orig_encoding: "GB18030",
            keep_bom: cfg.keep_bom,
            force_utf8_no_bom: cfg.force_utf8_no_bom,
        };
        let text = "你好  \n世界\t\n";
        let stripped = TRAILING_WS_MULTILINE.replace_all(text, "").into_owned();
        assert_eq!(stripped, "你好\n世界\n");
        let (bytes, out_enc) = encode_text(&stripped, &opts);
        assert_eq!(out_enc, "UTF-8");
        assert_eq!(std::str::from_utf8(&bytes).unwrap(), stripped);
    }
}
