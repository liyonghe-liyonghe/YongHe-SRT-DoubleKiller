//! 全局状态与 DTO 定义
use crate::core::process::Review;
use crate::error::AppError;
use crate::services::batch::BatchReport;
use crate::services::cache::AnalysisCache;
use crate::services::config::{Config, ConfigService};
use crate::services::log::LogService;
use crate::services::undo::UndoState;
use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

pub const APP_VERSION: &str = "0.13.0";

/// 读取系统区域与语言设置（BCP-47 形式，如 zh-CN / fr-FR），用于首次启动自动选择界面语言
/// 优先读取 Windows「首选显示语言」列表的第一项，失败时回退到区域格式（用户区域设置）
#[cfg(target_os = "windows")]
fn system_locale_opt() -> Option<String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserPreferredUILanguages(
            dw_flags: u32,
            pul_num_languages: *mut u32,
            pwsz_languages_buffer: *mut u16,
            pcch_languages_buffer: *mut u32,
        ) -> i32;
        fn GetUserDefaultLocaleName(lp_locale_name: *mut u16, cch_locale_name: i32) -> i32;
    }
    const MUI_LANGUAGE_NAME: u32 = 0x8;
    let mut num: u32 = 0;
    let mut size: u32 = 0;
    unsafe {
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut num, std::ptr::null_mut(), &mut size);
    }
    if size > 0 {
        let mut buf = vec![0u16; size as usize];
        let ok = unsafe {
            GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut num, buf.as_mut_ptr(), &mut size)
        };
        if ok != 0 {
            if let Some(end) = buf.iter().position(|&c| c == 0) {
                if end > 0 {
                    return Some(String::from_utf16_lossy(&buf[..end]));
                }
            }
        }
    }
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 {
        Some(String::from_utf16_lossy(&buf[..(n as usize - 1)]))
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
fn system_locale_opt() -> Option<String> {
    for key in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG", "LC_CTYPE"] {
        if let Ok(raw) = std::env::var(key) {
            for item in raw.split(':') {
                let v = item
                    .split('.')
                    .next()
                    .unwrap_or("")
                    .split('@')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .replace('_', "-");
                if !v.is_empty() && v != "C" && v != "POSIX" {
                    return Some(v);
                }
            }
        }
    }
    None
}

pub struct AppDirs {
    pub config_dir: PathBuf,
    pub log_dir: PathBuf,
}

#[derive(Clone, Debug, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub total: usize,
    pub changed: usize,
    pub overlaps: usize,
    pub consecutives: usize,
}

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: String,
    pub name: String,
    pub dir: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub format: String,
    pub status: String,
    pub status_detail: Option<String>,
    pub is_copy: bool,
    pub orig_path: Option<String>,
    pub fingerprint: String,
    pub encoding: Option<String>,
    pub enc_confidence: Option<f64>,
    pub summary: Option<Summary>,
    pub review: HashMap<usize, Review>,
}

impl FileEntry {
    pub fn to_meta(&self, idx: usize) -> FileMeta {
        FileMeta {
            idx,
            path: self.path.clone(),
            name: self.name.clone(),
            dir: self.dir.clone(),
            size: self.size,
            mtime_ms: self.mtime_ms,
            format: self.format.clone(),
            status: self.status.clone(),
            status_detail: self.status_detail.clone(),
            is_copy: self.is_copy,
            orig_path: self.orig_path.clone(),
            fingerprint: self.fingerprint.clone(),
            encoding: self.encoding.clone(),
            enc_confidence: self.enc_confidence,
            summary: self.summary.clone(),
        }
    }
    pub fn is_scanned(&self) -> bool {
        self.status == "scanned_modified"
            || self.status == "scanned_clean"
            || self.status == "processed"
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMeta {
    pub idx: usize,
    pub path: String,
    pub name: String,
    pub dir: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub format: String,
    pub status: String,
    pub status_detail: Option<String>,
    pub is_copy: bool,
    pub orig_path: Option<String>,
    pub fingerprint: String,
    pub encoding: Option<String>,
    pub enc_confidence: Option<f64>,
    pub summary: Option<Summary>,
}

pub fn fingerprint_of(path: &str, size: u64, mtime_ms: i64) -> String {
    format!("{}|{}|{}", path, size, mtime_ms)
}

#[derive(Clone)]
pub struct TaskCtl {
    pub id: u64,
    pub kind: String,
    pub cancel: Arc<AtomicBool>,
    pub pause: Arc<AtomicBool>,
}

impl TaskCtl {
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
    pub fn is_paused(&self) -> bool {
        self.pause.load(Ordering::SeqCst)
    }
}

pub struct TaskRegistry {
    pub next_id: u64,
    pub current: Option<TaskCtl>,
}

pub struct AppState {
    pub dirs_info: AppDirs,
    pub files: RwLock<Vec<FileEntry>>,
    pub config: RwLock<Config>,
    pub tasks: Mutex<TaskRegistry>,
    pub cache: Mutex<AnalysisCache>,
    pub log: LogService,
    pub undo: Mutex<UndoState>,
    pub last_batch_report: Mutex<Option<BatchReport>>,
    pub stop_all: AtomicBool,
    pub config_repairs: Vec<String>,
    pub system_locale: String,
    pub first_run: bool,
}

impl AppState {
    pub fn new(dirs_info: AppDirs) -> Arc<Self> {
        let first_run = !dirs_info.config_dir.join("config.json").exists();
        let system_locale = system_locale_opt().unwrap_or_default();
        let (cfg, repairs) = ConfigService::load(&dirs_info.config_dir);
        let log = LogService::new(dirs_info.log_dir.clone());
        Arc::new(Self {
            dirs_info,
            files: RwLock::new(Vec::new()),
            config: RwLock::new(cfg),
            tasks: Mutex::new(TaskRegistry {
                next_id: 0,
                current: None,
            }),
            cache: Mutex::new(AnalysisCache::default()),
            log,
            undo: Mutex::new(UndoState::default()),
            last_batch_report: Mutex::new(None),
            stop_all: AtomicBool::new(false),
            config_repairs: repairs,
            system_locale,
            first_run,
        })
    }

    pub fn log_line(&self, app: &AppHandle, level: &str, msg: &str) {
        let entry = self.log.append(level, msg);
        let _ = app.emit("log://entry", &entry);
    }

    pub fn emit_task_state(&self, app: &AppHandle, task_id: u64, state: &str) {
        #[derive(Serialize, Clone)]
        struct Payload {
            task_id: u64,
            state: String,
        }
        let _ = app.emit(
            "task://state",
            Payload {
                task_id,
                state: state.to_string(),
            },
        );
    }

    pub fn begin_task(&self, app: &AppHandle, kind: &str) -> Result<TaskCtl, AppError> {
        let mut reg = self.tasks.lock();
        if let Some(cur) = &reg.current {
            return Err(AppError::recoverable(
                "E_BUSY",
                format!("已有任务正在运行: {}", cur.kind),
            ));
        }
        reg.next_id += 1;
        let id = reg.next_id;
        let ctl = TaskCtl {
            id,
            kind: kind.to_string(),
            cancel: Arc::new(AtomicBool::new(false)),
            pause: Arc::new(AtomicBool::new(false)),
        };
        reg.current = Some(ctl.clone());
        drop(reg);
        self.emit_task_state(app, id, "running");
        Ok(ctl)
    }

    pub fn finish_task(&self, app: &AppHandle, task_id: u64) {
        let matched = {
            let mut reg = self.tasks.lock();
            let matched = reg
                .current
                .as_ref()
                .map(|c| c.id == task_id)
                .unwrap_or(false);
            if matched {
                reg.current = None;
            }
            matched
        };
        if matched {
            self.emit_task_state(app, task_id, "idle");
        }
    }

    pub fn task_ctl(&self, task_id: u64) -> Option<TaskCtl> {
        let reg = self.tasks.lock();
        reg.current.as_ref().filter(|c| c.id == task_id).cloned()
    }

    pub fn task_active(&self) -> bool {
        self.tasks.lock().current.is_some()
    }

    pub fn files_meta(&self) -> Vec<FileMeta> {
        let files = self.files.read();
        files
            .iter()
            .enumerate()
            .map(|(i, f)| f.to_meta(i))
            .collect()
    }

    pub fn file_meta_at(&self, idx: usize) -> Option<FileMeta> {
        let files = self.files.read();
        files.get(idx).map(|f| f.to_meta(idx))
    }
}
