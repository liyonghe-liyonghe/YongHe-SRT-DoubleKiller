//! Tauri 事件发射适配器：把 core 的 EventSink 抽象落到 Tauri 的 `app.emit` 上。
//! GUI 侧注入本实现，事件名与 JSON 载荷和 0.9.0/0.10.0 保持逐字段一致（事件接收方无需改动）。
use serde::Serialize;
use serde_json::Value;
use srtkiller_core::events::{EventSink, ProgressSink};
use tauri::{AppHandle, Emitter};

#[derive(Clone)]
pub struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    pub fn new(app: &AppHandle) -> Self {
        Self { app: app.clone() }
    }

    /// 便捷方法：先把载荷序列化为 JSON Value，再走 EventSink 统一出口。
    pub fn emit_ser<T: Serialize>(&self, event: &str, payload: &T) {
        if let Ok(v) = serde_json::to_value(payload) {
            self.emit(event, v);
        }
    }
}

impl EventSink for TauriEventSink {
    fn emit(&self, event: &str, payload: Value) {
        let _ = self.app.emit(event, payload);
    }
}

impl ProgressSink for TauriEventSink {
    fn progress(&self, done: usize, total: usize, eta_ms: i64) {
        let _ = self.app.emit(
            "analyze://progress",
            serde_json::json!({ "done": done, "total": total, "etaMs": eta_ms }),
        );
    }
}

/// 纯描述性标记，方便调用方显式区分“事件发射”与“日志/状态更新”。
pub fn event_names() -> [&'static str; 8] {
    [
        "analyze://file_status",
        "analyze://progress",
        "analyze://done",
        "batch://progress",
        "batch://item",
        "batch://done",
        "scan://progress",
        "files://changed",
    ]
}
