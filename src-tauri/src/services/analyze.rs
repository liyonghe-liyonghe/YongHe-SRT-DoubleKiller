//! 分析服务：并发读取→解析→清洗→(可选)重叠/连续检测→摘要→缓存；进度节流 ≥200ms
use crate::core::duplicate::{detect_consecutive, detect_time_overlap};
use crate::core::encoding::{decode_with_detection, EncInfo};
use crate::core::process::{process_subtitle_text, ProcessConfig, Review};
use crate::error::{codes, AppError, AppResult};
use crate::services::cache::CachedAnalysis;
use crate::services::config::Config;
use crate::services::events::TauriEventSink;
use crate::state::{AppState, FileEntry, FileMeta, Summary, TaskCtl};
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::AppHandle;

pub const MAX_FILE_SIZE_BYTES: u64 = 50 * 1024 * 1024;

pub fn enc_conf_label(conf: f64) -> &'static str {
    if conf >= 0.9 {
        "高"
    } else if conf >= 0.5 {
        "中"
    } else {
        "低"
    }
}

pub fn log_enc_warnings(
    app: &AppHandle,
    state: &Arc<AppState>,
    path: &str,
    info: &EncInfo,
    symbols_enabled: bool,
) {
    if info.confidence < 0.9 {
        state.log_line(
            app,
            "WARN",
            &format!(
                "编码检测置信度较低({}): {} - {}",
                enc_conf_label(info.confidence),
                info.encoding,
                path
            ),
        );
    }
    if info.encoding == "GB18030" && symbols_enabled {
        state.log_line(
            app,
            "WARN",
            &format!(
                "GB18030 编码文件启用了特定字符/串删除，部分符号可能存在编码兼容风险: {}",
                path
            ),
        );
    }
}

pub fn make_process_config(cfg: &Config, review: HashMap<usize, Review>) -> ProcessConfig {
    ProcessConfig {
        symbols_enabled: cfg.symbols_enabled,
        symbols: cfg.symbols.clone(),
        append_spaces: cfg.append_spaces,
        char_repeat: cfg.char_repeat,
        keep_repeats: cfg.keep_repeats as i32,
        review,
    }
}

fn apply_cached(entry: &mut FileEntry, cached: &CachedAnalysis) {
    entry.encoding = Some(cached.encoding.clone());
    entry.enc_confidence = Some(cached.enc_confidence);
    entry.summary = Some(cached.summary.clone());
    entry.status = if cached.modified {
        "scanned_modified".into()
    } else {
        "scanned_clean".into()
    };
    entry.status_detail = None;
}

fn mark_error(state: &Arc<AppState>, idx: usize, detail: String) {
    if let Some(f) = state.files.write().get_mut(idx) {
        f.status = "error".into();
        f.status_detail = Some(detail);
    }
}

/// 分析单个文件
pub fn analyze_one(
    app: &AppHandle,
    state: &Arc<AppState>,
    idx: usize,
    cfg: &Config,
    cache_hits: &AtomicUsize,
    long_line_skips: &AtomicUsize,
) {
    let (path, size, fp, format) = {
        let files = state.files.read();
        match files.get(idx) {
            Some(f) => (
                f.path.clone(),
                f.size,
                f.fingerprint.clone(),
                f.format.clone(),
            ),
            None => return,
        }
    };
    if size > MAX_FILE_SIZE_BYTES {
        mark_error(state, idx, "文件超过 50MB，已跳过分析".into());
        state.log_line(app, "WARN", &format!("跳过>50MB: {}", path));
        return;
    }
    // 指纹缓存命中：直接复用，跳过读盘与解析
    let cached_hit = state.cache.lock().get(&fp);
    if let Some(cached) = cached_hit {
        if let Some(f) = state.files.write().get_mut(idx) {
            apply_cached(f, &cached);
        }
        cache_hits.fetch_add(1, Ordering::SeqCst);
        state.log_line(app, "DEBUG", &format!("指纹命中，复用缓存: {}", path));
        return;
    }
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            let msg = format!("文件读取失败: {} ({})", path, e);
            mark_error(state, idx, format!("读取/解析失败: {}", msg));
            state.log_line(app, "ERROR", &format!("处理失败: {} ({})", path, msg));
            return;
        }
    };
    let (text, info) = decode_with_detection(&bytes);
    log_enc_warnings(app, state, &path, &info, cfg.symbols_enabled);
    let pcfg = make_process_config(cfg, HashMap::new());
    let out = process_subtitle_text(&text, &format, &pcfg);
    if out.fallback_used {
        state.log_line(
            app,
            "WARN",
            &format!(
                "[{}] 检测到超大异常文本块(>5000行)，降级为兼容解析: {}",
                codes::PARSE_FALLBACK,
                path
            ),
        );
    }
    if out.bad_blocks > 0 {
        state.log_line(
            app,
            "WARN",
            &format!("SRT解析跳过 {} 个异常块: {}", out.bad_blocks, path),
        );
    }
    let overlaps = if cfg.time_overlap {
        detect_time_overlap(&out.entries)
    } else {
        Vec::new()
    };
    let consecutives = if cfg.consecutive {
        detect_consecutive(&out.entries)
    } else {
        Vec::new()
    };
    let summary = Summary {
        total: out.entries.len(),
        changed: out.changed_count,
        overlaps: overlaps.len(),
        consecutives: consecutives.len(),
    };
    let cached = CachedAnalysis {
        content: text,
        processed: out.text.clone(),
        encoding: info.encoding.clone(),
        enc_confidence: info.confidence,
        modified: out.modified,
        overlaps,
        consecutives,
        summary,
    };
    state.cache.lock().put(&fp, cached.clone());
    long_line_skips.fetch_add(out.long_line_skips, Ordering::SeqCst);
    if let Some(f) = state.files.write().get_mut(idx) {
        apply_cached(f, &cached);
    }
}

#[derive(Clone, Serialize, Default)]
pub struct AnalyzeProgress {
    pub done: usize,
    pub total: usize,
    pub eta_ms: i64,
}

#[derive(Clone, Serialize, Default)]
pub struct AnalyzeDone {
    pub modified: usize,
    pub errors: usize,
    pub pending: usize,
    pub cache_hits: usize,
    pub cached: usize,
    pub total_entries: usize,
    pub total_changed: usize,
    pub total_overlaps: usize,
    pub total_consecutives: usize,
    pub long_line_skips: usize,
}

/// 运行分析任务（阻塞当前线程直到分析完成/取消），进度事件节流 ≥200ms，状态批量更新
pub fn run_analyze(
    app: &AppHandle,
    state: &Arc<AppState>,
    ctl: &TaskCtl,
    concurrency: usize,
    limit: usize,
) -> AnalyzeDone {
    let total_all = state.files.read().len();
    let mut total = total_all;
    if limit > 0 && limit < total_all {
        total = limit;
        state.log_line(
            app,
            "INFO",
            &format!("已启用分析上限：仅分析前 {} / {} 个文件", limit, total_all),
        );
    }
    if total == 0 {
        return AnalyzeDone::default();
    }
    state.log_line(app, "INFO", "开始分析重复内容...");
    let cfg = state.config.read().clone();
    let workers = concurrency.clamp(1, 8).min(total.max(1));
    let queue: Arc<Mutex<VecDeque<usize>>> = Arc::new(Mutex::new((0..total).collect()));
    let pending: Arc<Mutex<Vec<FileMeta>>> = Arc::new(Mutex::new(Vec::new()));
    let done = Arc::new(AtomicUsize::new(0));
    let finished_workers = Arc::new(AtomicUsize::new(0));
    let cache_hits = Arc::new(AtomicUsize::new(0));
    let long_line_skips = Arc::new(AtomicUsize::new(0));

    let start = Instant::now();
    let sink = TauriEventSink::new(app);
    let mut handles = Vec::new();
    for _ in 0..workers {
        let app_c = app.clone();
        let state_c = state.clone();
        let ctl_c = ctl.clone();
        let queue_c = queue.clone();
        let pending_c = pending.clone();
        let done_c = done.clone();
        let fin_c = finished_workers.clone();
        let ch_c = cache_hits.clone();
        let ll_c = long_line_skips.clone();
        let cfg_c = cfg.clone();
        handles.push(thread::spawn(move || {
            loop {
                if ctl_c.is_cancelled() {
                    break;
                }
                if ctl_c.is_paused() {
                    thread::sleep(Duration::from_millis(30));
                    continue;
                }
                let idx = { queue_c.lock().pop_front() };
                let idx = match idx {
                    Some(i) => i,
                    None => break,
                };
                analyze_one(&app_c, &state_c, idx, &cfg_c, &ch_c, &ll_c);
                done_c.fetch_add(1, Ordering::SeqCst);
                if let Some(meta) = state_c.file_meta_at(idx) {
                    pending_c.lock().push(meta);
                }
            }
            fin_c.fetch_add(1, Ordering::SeqCst);
        }));
    }

    let mut last_emit = Instant::now() - Duration::from_secs(1);
    let mut last_status_emit = Instant::now() - Duration::from_secs(1);
    let mut status_buf: Vec<FileMeta> = Vec::new();
    loop {
        let all_finished = finished_workers.load(Ordering::SeqCst) >= workers;
        // 收集待发出的状态
        {
            let mut p = pending.lock();
            if !p.is_empty() {
                status_buf.append(&mut p);
            }
        }
        let now = Instant::now();
        if !status_buf.is_empty()
            && (status_buf.len() >= 200
                || last_status_emit.elapsed() >= Duration::from_millis(200)
                || all_finished)
        {
            sink.emit_ser("analyze://file_status", &status_buf);
            status_buf.clear();
            last_status_emit = now;
        }
        let done_now = done.load(Ordering::SeqCst);
        if last_emit.elapsed() >= Duration::from_millis(200) || all_finished {
            let elapsed_ms = start.elapsed().as_millis() as i64;
            let eta = if done_now > 0 {
                (elapsed_ms / done_now as i64) * (total - done_now.min(total)) as i64
            } else {
                0
            };
            sink.emit_ser(
                "analyze://progress",
                &AnalyzeProgress {
                    done: done_now,
                    total,
                    eta_ms: eta.max(0),
                },
            );
            last_emit = now;
        }
        if all_finished {
            break;
        }
        thread::sleep(Duration::from_millis(25));
    }
    for h in handles {
        let _ = h.join();
    }
    // 最后一批状态
    {
        let mut p = pending.lock();
        if !p.is_empty() {
            status_buf.append(&mut p);
        }
    }
    if !status_buf.is_empty() {
        sink.emit_ser("analyze://file_status", &status_buf);
    }
    let done_now = done.load(Ordering::SeqCst);
    sink.emit_ser(
        "analyze://progress",
        &AnalyzeProgress {
            done: done_now,
            total,
            eta_ms: 0,
        },
    );

    let mut result = AnalyzeDone::default();
    {
        let files = state.files.read();
        for f in files.iter() {
            match f.status.as_str() {
                "scanned_modified" => result.modified += 1,
                "error" => result.errors += 1,
                "pending" => result.pending += 1,
                _ => {}
            }
            if let Some(s) = &f.summary {
                result.total_entries += s.total;
                result.total_changed += s.changed;
                result.total_overlaps += s.overlaps;
                result.total_consecutives += s.consecutives;
            }
        }
    }
    result.cache_hits = cache_hits.load(Ordering::SeqCst);
    result.cached = state.cache.lock().stats().entries;
    result.long_line_skips = long_line_skips.load(Ordering::SeqCst);

    let mut msg = format!(
        "分析完成: {} 个有重复, {} 个异常",
        result.modified, result.errors
    );
    if result.pending > 0 {
        msg.push_str(&format!("（{} 个未分析，受分析上限限制）", result.pending));
    }
    state.log_line(app, "SUCCESS", &msg);
    if result.cache_hits > 0 {
        state.log_line(
            app,
            "INFO",
            &format!(
                "指纹缓存命中 {} 个文件，已跳过读取与解析（指纹缓存当前 {} 份）",
                result.cache_hits, result.cached
            ),
        );
    }
    state.log_line(
        app,
        "INFO",
        &format!(
            "摘要: 共 {} 条字幕，变更 {} 条，时间重叠重复 {} 处，连续重复 {} 处",
            result.total_entries,
            result.total_changed,
            result.total_overlaps,
            result.total_consecutives
        ),
    );
    if result.long_line_skips > 0 {
        state.log_line(
            app,
            "WARN",
            &format!(
                "有 {} 行超长(>2000字符)已跳过行内重复检测",
                result.long_line_skips
            ),
        );
    }
    sink.emit_ser("analyze://done", &result);
    result
}

/// 确保文件分析结果在缓存中（LRU 驱逐后按需重建），并应用当前审阅状态
pub fn ensure_processed(
    app: &AppHandle,
    state: &Arc<AppState>,
    idx: usize,
) -> AppResult<CachedAnalysis> {
    let (path, fp, format, review) = {
        let files = state.files.read();
        let f = files
            .get(idx)
            .ok_or_else(|| AppError::recoverable("E_INDEX", format!("文件索引无效: {}", idx)))?;
        (
            f.path.clone(),
            f.fingerprint.clone(),
            f.format.clone(),
            f.review.clone(),
        )
    };
    let cfg = state.config.read().clone();
    // 注意：先在独立语句中取缓存并释放锁，避免 match  scrutinee 的临时锁守卫存活到分支内造成自锁
    let cached_opt = { state.cache.lock().get(&fp) };
    let base = match cached_opt {
        Some(c) => c,
        None => {
            let bytes = fs::read(&path).map_err(|e| {
                AppError::fatal(codes::READ_FAIL, format!("文件读取失败: {} ({})", path, e))
            })?;
            let (text, info) = decode_with_detection(&bytes);
            log_enc_warnings(app, state, &path, &info, cfg.symbols_enabled);
            let pcfg = make_process_config(&cfg, HashMap::new());
            let out = process_subtitle_text(&text, &format, &pcfg);
            let overlaps = if cfg.time_overlap {
                detect_time_overlap(&out.entries)
            } else {
                Vec::new()
            };
            let consecutives = if cfg.consecutive {
                detect_consecutive(&out.entries)
            } else {
                Vec::new()
            };
            let summary = Summary {
                total: out.entries.len(),
                changed: out.changed_count,
                overlaps: overlaps.len(),
                consecutives: consecutives.len(),
            };
            let cached = CachedAnalysis {
                content: text,
                processed: out.text,
                encoding: info.encoding.clone(),
                enc_confidence: info.confidence,
                modified: out.modified,
                overlaps,
                consecutives,
                summary,
            };
            state.cache.lock().put(&fp, cached.clone());
            if let Some(f) = state.files.write().get_mut(idx) {
                f.encoding = Some(cached.encoding.clone());
                f.enc_confidence = Some(cached.enc_confidence);
                if f.summary.is_none() {
                    f.summary = Some(cached.summary.clone());
                }
            }
            cached
        }
    };
    if review.is_empty() {
        return Ok(base);
    }
    let pcfg = make_process_config(&cfg, review);
    let out = process_subtitle_text(&base.content, &format, &pcfg);
    let mut eff = base;
    eff.processed = out.text;
    eff.modified = out.modified;
    eff.summary.changed = out.changed_count;
    Ok(eff)
}
