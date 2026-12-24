//! 事件发射抽象：GUI 侧注入 Tauri 实现（保持 41 个命令与事件载荷不变），CLI 侧注入静默/自定义实现。
use serde_json::Value;

pub trait EventSink: Send + Sync {
    fn emit(&self, event: &str, payload: Value);
}

pub trait ProgressSink: Send + Sync {
    fn progress(&self, done: usize, total: usize, eta_ms: i64);
}

/// 静默实现：CLI 无事件消费方时使用。
#[derive(Default, Clone, Copy)]
pub struct SilentSink;

impl EventSink for SilentSink {
    fn emit(&self, _event: &str, _payload: Value) {}
}

impl ProgressSink for SilentSink {
    fn progress(&self, _done: usize, _total: usize, _eta_ms: i64) {}
}

/// 记录型实现：测试或 `--json` 汇总可用。
#[derive(Default)]
pub struct RecordSink {
    events: std::sync::Mutex<Vec<(String, Value)>>,
}

impl RecordSink {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn take(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.events.lock().unwrap())
    }
}

impl EventSink for RecordSink {
    fn emit(&self, event: &str, payload: Value) {
        self.events
            .lock()
            .unwrap()
            .push((event.to_string(), payload));
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn silent_sink_is_noop_and_record_sink_collects() {
        let silent = SilentSink;
        silent.emit("x://event", json!({"a": 1}));
        silent.progress(1, 2, 3);
        let rec = RecordSink::new();
        rec.emit("e1", json!({"n": 1}));
        rec.emit("e2", json!({"ok": true}));
        let events = rec.take();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].0, "e1");
        assert_eq!(events[1].1["ok"], true);
        assert!(rec.take().is_empty());
        // SilentSink 的默认/克隆可用于多线程共享
        let s2 = SilentSink;
        let handle = std::thread::spawn(move || s2.progress(0, 0, 0));
        handle.join().unwrap();
    }
}
