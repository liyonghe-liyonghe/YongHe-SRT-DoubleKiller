//! 日志服务：内存环形 2000 条 + session_YYYYMMDD.log 持久化（缓冲 50 条或 1.5s 落盘，7 天轮转）
use parking_lot::Mutex;
use serde::Serialize;
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const MAX_LOG_ENTRIES: usize = 2000;
const MAX_BUF: usize = 50;
const KEEP_DAYS: i64 = 7;

#[derive(Clone, Debug, Serialize)]
pub struct LogEntry {
    pub ts: String,
    pub level: String,
    pub line: String,
}

struct Inner {
    entries: VecDeque<LogEntry>,
    buf: Vec<String>,
    file: Option<File>,
    file_checked: bool,
    fail_cnt: u32,
    disabled: bool,
}

#[derive(Clone)]
pub struct LogService {
    inner: Arc<Mutex<Inner>>,
    dir: Arc<PathBuf>,
}

fn today_log_path(dir: &Path) -> PathBuf {
    dir.join(format!(
        "session_{}.log",
        chrono::Local::now().format("%Y%m%d")
    ))
}

impl LogService {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                entries: VecDeque::new(),
                buf: Vec::new(),
                file: None,
                file_checked: false,
                fail_cnt: 0,
                disabled: false,
            })),
            dir: Arc::new(dir),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn log_path(&self) -> PathBuf {
        today_log_path(&self.dir)
    }

    /// 7 天轮转：删除 7 天前的 session_*.log
    pub fn rotate(&self) {
        let dir = &*self.dir;
        let cutoff = std::time::SystemTime::now()
            - std::time::Duration::from_secs((KEEP_DAYS * 86400) as u64);
        if let Ok(rd) = fs::read_dir(dir) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_lowercase();
                if name.starts_with("session_") && name.ends_with(".log") {
                    if let Ok(meta) = ent.metadata() {
                        if let Ok(mtime) = meta.modified() {
                            if mtime < cutoff {
                                let _ = fs::remove_file(ent.path());
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn append(&self, level: &str, msg: &str) -> LogEntry {
        let ts = chrono::Local::now().format("%H:%M:%S").to_string();
        let line = format!("[{}] [{}] {}", ts, level, msg);
        {
            let mut g = self.inner.lock();
            let entry = LogEntry {
                ts: ts.clone(),
                level: level.to_string(),
                line: line.clone(),
            };
            g.entries.push_back(entry.clone());
            while g.entries.len() > MAX_LOG_ENTRIES {
                g.entries.pop_front();
            }
            if !g.disabled {
                g.buf.push(line);
                if g.buf.len() >= MAX_BUF {
                    Self::flush_locked(&self.dir, &mut g);
                }
            }
            entry
        }
    }

    /// 1.5s 定时刷盘（由后台线程周期调用）
    pub fn tick(&self) {
        let mut g = self.inner.lock();
        if !g.disabled && !g.buf.is_empty() {
            Self::flush_locked(&self.dir, &mut g);
        }
    }

    pub fn flush(&self) {
        let mut g = self.inner.lock();
        if !g.disabled && !g.buf.is_empty() {
            Self::flush_locked(&self.dir, &mut g);
        }
    }

    fn flush_locked(dir: &Path, g: &mut Inner) {
        if g.buf.is_empty() || g.disabled {
            return;
        }
        if !g.file_checked {
            g.file_checked = true;
            let _ = fs::create_dir_all(dir);
        }
        if g.file.is_none() {
            match OpenOptions::new()
                .create(true)
                .append(true)
                .open(today_log_path(dir))
            {
                Ok(f) => g.file = Some(f),
                Err(_) => {
                    g.fail_cnt += 1;
                    if g.fail_cnt >= 3 {
                        g.disabled = true;
                        g.buf.clear();
                    }
                    return;
                }
            }
        }
        let payload = format!("{}\r\n", g.buf.join("\r\n"));
        let ok = g
            .file
            .as_mut()
            .map(|f| f.write_all(payload.as_bytes()).is_ok() && f.flush().is_ok())
            .unwrap_or(false);
        if ok {
            g.buf.clear();
            g.fail_cnt = 0;
        } else {
            g.file = None;
            g.fail_cnt += 1;
            if g.fail_cnt >= 3 {
                g.disabled = true;
                g.buf.clear();
            }
        }
    }

    pub fn recent(&self, limit: usize) -> Vec<LogEntry> {
        let g = self.inner.lock();
        let n = g.entries.len();
        let skip = if limit == 0 || limit >= n {
            0
        } else {
            n - limit
        };
        g.entries.iter().skip(skip).cloned().collect()
    }

    pub fn all_lines(&self) -> Vec<String> {
        let g = self.inner.lock();
        g.entries.iter().map(|e| e.line.clone()).collect()
    }

    pub fn count(&self) -> usize {
        self.inner.lock().entries.len()
    }
}
