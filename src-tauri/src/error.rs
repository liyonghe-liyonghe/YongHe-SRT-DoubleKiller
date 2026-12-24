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

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn constructors_display_and_serde_roundtrip() {
        let a = AppError::recoverable(codes::READ_FAIL, "读取失败");
        assert!(a.recoverable);
        assert_eq!(a.code, "E_READ");
        assert_eq!(format!("{}", a), "[E_READ] 读取失败");
        let b = AppError::fatal(codes::WRITE_FAIL, "写入失败");
        assert!(!b.recoverable);
        let v = serde_json::to_value(&b).unwrap();
        assert_eq!(v["code"], "E_WRITE");
        let back: AppError = serde_json::from_value(v).unwrap();
        assert_eq!(back.message, "写入失败");
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
        let from_io: AppError = io_err.into();
        assert_eq!(from_io.code, "E_IO");
        assert!(!from_io.recoverable);
        let json_err = serde_json::from_str::<serde_json::Value>("{bad").unwrap_err();
        let from_json: AppError = json_err.into();
        assert_eq!(from_json.code, "E_JSON");
        let err: Box<dyn std::error::Error> = Box::new(AppError::fatal("E_X", "x"));
        assert!(err.to_string().contains("E_X"));
        assert_eq!(codes::PARSE_FALLBACK, "E_PARSE_FB");
        assert_eq!(codes::PARSE_EMPTY, "E_PARSE_EMPTY");
        assert_eq!(codes::BACKUP_FAIL, "E_BACKUP");
        assert_eq!(codes::DELETE_FAIL, "E_DELETE");
        assert_eq!(codes::ENCODING_LOW, "E_ENC_LOW");
        assert_eq!(codes::WATCH, "E_WATCH");
        assert_eq!(codes::IPC, "E_IPC");
    }
}
