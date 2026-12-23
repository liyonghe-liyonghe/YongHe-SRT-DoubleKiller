use serde::{Deserialize, Serialize};
use std::fmt;

/// 结构化错误（与原版 {code, message, recoverable} 口径对齐）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub recoverable: bool,
}

impl AppError {
    pub fn new(code: &str, message: impl Into<String>, recoverable: bool) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            recoverable,
        }
    }
    pub fn recoverable(code: &str, message: impl Into<String>) -> Self {
        Self::new(code, message, true)
    }
    pub fn fatal(code: &str, message: impl Into<String>) -> Self {
        Self::new(code, message, false)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::fatal("E_IO", e.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::fatal("E_JSON", e.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// 错误码常量（沿用原版错误码表，E_COM 退役，新增 E_WATCH / E_IPC）
pub mod codes {
    pub const READ_FAIL: &str = "E_READ";
    pub const WRITE_FAIL: &str = "E_WRITE";
    pub const PARSE_FALLBACK: &str = "E_PARSE_FB";
    pub const PARSE_EMPTY: &str = "E_PARSE_EMPTY";
    pub const BACKUP_FAIL: &str = "E_BACKUP";
    pub const DELETE_FAIL: &str = "E_DELETE";
    pub const ENCODING_LOW: &str = "E_ENC_LOW";
    pub const WATCH: &str = "E_WATCH";
    pub const IPC: &str = "E_IPC";
}
