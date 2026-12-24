//! 泳和字幕内容重复清理（YongHe-SRT-DoubleKiller） · Tauri v2 后端入口
pub mod commands;
/// 核心纯逻辑库由 srtkiller-core 提供（阶段二 Cargo workspace 化）；
/// 这里以同名模块别名导出，保持既有 `crate::core::*` 路径与 41 个 Tauri 命令签名不变。
pub mod core {
    pub use srtkiller_core::*;
}
pub mod error;
pub mod services;
pub mod state;

use state::{AppDirs, AppState};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init());
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }
    let builder = builder
        .setup(|app| {
            let handle = app.handle().clone();
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("YongHe-SRT-DoubleKiller"));
            let log_dir = app
                .path()
                .app_log_dir()
                .unwrap_or_else(|_| config_dir.join("logs"));
            let state = AppState::new(AppDirs {
                config_dir,
                log_dir,
            });
            app.manage(state.clone());

            // 会话头日志（7 天轮转）、配置路径明示
            state.log.rotate();
            state.log_line(
                &handle,
                "INFO",
                &format!(
                    "=== YongHe-SRT-DoubleKiller (泳和字幕内容重复清理) v{} 会话开始 {} ===",
                    state::APP_VERSION,
                    chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
                ),
            );
            let cfg_path = state.dirs_info.config_dir.join("config.json");
            state.log_line(
                &handle,
                "INFO",
                &format!("配置文件: {}", cfg_path.to_string_lossy()),
            );
            state.log_line(
                &handle,
                "INFO",
                &format!("会话日志: {}", state.log.log_path().to_string_lossy()),
            );
            if !state.config_repairs.is_empty() {
                state.log_line(
                    &handle,
                    "WARN",
                    &format!("配置校验修复: {}", state.config_repairs.join(", ")),
                );
            }
            state.log_line(
                &handle,
                "INFO",
                &format!(
                    "配置已加载（符号: {} 个）",
                    state.config.read().symbols.len()
                ),
            );

            // 日志缓冲 1.5s 定时落盘
            {
                let log = state.log.clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    log.tick();
                });
            }

            // 目录监听（notify + 防抖，失败回退轮询）
            services::watch::start_watch(handle.clone(), state.clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::dirs_add,
            commands::dirs_remove,
            commands::dirs_clear,
            commands::scan_start,
            commands::analyze_start,
            commands::task_pause,
            commands::task_resume,
            commands::task_stop,
            commands::files_list,
            commands::files_refresh,
            commands::preview_get,
            commands::review_set,
            commands::batch_save_copy,
            commands::batch_overwrite,
            commands::batch_resume,
            commands::snapshot_check,
            commands::snapshot_discard,
            commands::batch_report_export,
            commands::file_delete,
            commands::file_rename,
            commands::undo,
            commands::redo,
            commands::config_get,
            commands::config_save,
            commands::config_reset,
            commands::config_restore,
            commands::config_backup_info,
            commands::config_export,
            commands::config_import,
            commands::symbols_import,
            commands::symbols_export,
            commands::symbols_add_block,
            commands::backups_scan,
            commands::backups_clean,
            commands::log_history,
            commands::log_export,
            commands::open_file,
            commands::reveal_in_folder,
            commands::app_info,
            commands::selftest_run,
            commands::preset_validate_file,
            commands::preset_save_file,
            commands::js_log,
        ]);
    // 使用 build + run(callback)：在 RunEvent::Exit 时可选落盘 LLVM 覆盖率（仅 coverage-hook feature，
    // 供 E2E 覆盖率合并使用；默认构建不启用该 feature，不引入任何额外符号）。
    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building YongHe-SRT-DoubleKiller");
    app.run(|_app_handle, event| {
        #[cfg(feature = "coverage-hook")]
        {
            if matches!(event, tauri::RunEvent::Exit) {
                extern "C" {
                    fn __llvm_profile_write_file() -> i32;
                }
                unsafe {
                    __llvm_profile_write_file();
                }
            }
        }
        #[cfg(not(feature = "coverage-hook"))]
        {
            let _ = &event;
        }
    });
}
