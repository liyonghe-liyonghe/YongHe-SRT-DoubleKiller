//! 目录监听服务：notify 监听已添加目录，500ms 防抖合并事件，替代轮询；
//! 批量/分析/扫描期间挂起变更消费，任务结束后合并回放；平台不支持时回退低频轮询
use crate::services::scan::refresh_files_diff;
use crate::state::AppState;
use notify::{recommended_watcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::AppHandle;

pub fn start_watch(app: AppHandle, state: Arc<AppState>) {
    thread::spawn(move || {
        watch_loop(app, state);
    });
}

fn watch_loop(app: AppHandle, state: Arc<AppState>) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let watcher_res = recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok() {
            let _ = tx.send(());
        }
    });
    let mut watcher = match watcher_res {
        Ok(w) => Some(w),
        Err(e) => {
            state.log_line(
                &app,
                "WARN",
                &format!("[E_WATCH] 目录监听不可用，已回退轮询: {}", e),
            );
            None
        }
    };
    let mut watched: Vec<(String, bool)> = Vec::new();
    let mut last_reconcile = Instant::now() - Duration::from_secs(10);
    let mut pending = false;
    let mut last_event = Instant::now();
    let mut last_poll = Instant::now();
    let mut watch_err_logged = false;

    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(_) => {
                pending = true;
                last_event = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                thread::sleep(Duration::from_millis(250));
                if watcher.is_none() {
                    pending = true;
                }
            }
        }
        if last_reconcile.elapsed() >= Duration::from_millis(1000) {
            last_reconcile = Instant::now();
            let (dirs, recursive) = {
                let cfg = state.config.read();
                (cfg.dirs.clone(), cfg.recursive)
            };
            watched.retain(|(d, _)| {
                if dirs.iter().any(|x| x == d) {
                    true
                } else {
                    if let Some(w) = watcher.as_mut() {
                        let _ = w.unwatch(Path::new(d));
                    }
                    false
                }
            });
            if let Some(w) = watcher.as_mut() {
                // 递归模式变化时重建监听
                watched.retain(|(d, r)| {
                    if *r == recursive {
                        true
                    } else {
                        let _ = w.unwatch(Path::new(d));
                        false
                    }
                });
                for d in &dirs {
                    if watched.iter().any(|(x, _)| x == d) {
                        continue;
                    }
                    if !Path::new(d).is_dir() {
                        continue;
                    }
                    let mode = if recursive {
                        RecursiveMode::Recursive
                    } else {
                        RecursiveMode::NonRecursive
                    };
                    match w.watch(Path::new(d), mode) {
                        Ok(_) => watched.push((d.clone(), recursive)),
                        Err(e) => {
                            if !watch_err_logged {
                                watch_err_logged = true;
                                state.log_line(
                                    &app,
                                    "WARN",
                                    &format!("[E_WATCH] 无法监听目录 {}（将回退轮询）: {}", d, e),
                                );
                            }
                        }
                    }
                }
            } else if !dirs.is_empty() && last_poll.elapsed() >= Duration::from_secs(3) {
                // 监听不可用：低频轮询兜底
                last_poll = Instant::now();
                pending = true;
                last_event = Instant::now() - Duration::from_millis(600);
            }
        }
        if pending && last_event.elapsed() >= Duration::from_millis(500) {
            if state.task_active() {
                // 长任务期间挂起消费，任务结束后回放
                continue;
            }
            pending = false;
            refresh_files_diff(&app, &state);
        }
    }
}
