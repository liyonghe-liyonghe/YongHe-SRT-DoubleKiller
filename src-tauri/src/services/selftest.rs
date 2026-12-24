//! 后端自检（Ctrl+Shift+T 触发）：与前端自检合并输出；纯函数、无 IO
use crate::core::diff::compute;
use crate::core::duplicate::{
    compress_repeats, detect_consecutive, detect_time_overlap, DetectEntry,
};
use crate::core::encoding::detect_encoding;
use crate::core::health::{check_empty_entries, check_sequence, check_timeline_order};
use crate::core::parsers::{ms_to_srt, parse_srt, time_to_ms, SrtEntry};
use crate::services::config::Config;
use serde::Serialize;

#[derive(Clone, Debug, Serialize, Default)]
pub struct TestReport {
    pub passed: usize,
    pub failed: usize,
    pub results: Vec<String>,
}

fn mk_entry(index: &str, s: &str, e: &str, text: &str) -> SrtEntry {
    SrtEntry {
        index: index.into(),
        time_start: s.into(),
        time_end: e.into(),
        text: text.into(),
        raw_index: index.into(),
        raw_time: String::new(),
    }
}

pub fn run() -> TestReport {
    let mut report = TestReport::default();
    let mut t = |name: &str, f: &dyn Fn() -> Result<(), String>| {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        match res {
            Ok(Ok(())) => {
                report.passed += 1;
                report.results.push(format!("[PASS] {}", name));
            }
            Ok(Err(e)) => {
                report.failed += 1;
                report.results.push(format!("[FAIL] {} → {}", name, e));
            }
            Err(_) => {
                report.failed += 1;
                report.results.push(format!("[FAIL] {} → panic", name));
            }
        }
    };

    t("SRTParser.timeToMs 转换", &|| {
        if time_to_ms("00:00:01,000") == 1000 {
            Ok(())
        } else {
            Err("结果不符".into())
        }
    });
    t("SRTParser.msToTime 往返一致", &|| {
        let s = ms_to_srt(61234);
        if time_to_ms(&s) == 61234 {
            Ok(())
        } else {
            Err(format!("结果={}", s))
        }
    });
    t("parseSRT 单条解析", &|| {
        let (entries, _) = parse_srt("1\r\n00:00:01,000 --> 00:00:02,000\r\nTest");
        if entries.len() == 1 && entries[0].text == "Test" {
            Ok(())
        } else {
            Err(format!("条目数={}", entries.len()))
        }
    });
    t("parseSRT 正常3条目", &|| {
        let input = "1\n00:00:01,000 --> 00:00:02,000\nHello\n\n2\n00:00:03,000 --> 00:00:04,000\nWorld\n\n3\n00:00:05,000 --> 00:00:06,000\nTest";
        let (entries, _) = parse_srt(input);
        if entries.len() == 3
            && entries[0].text == "Hello"
            && entries[2].time_start == "00:00:05,000"
        {
            Ok(())
        } else {
            Err("解析结果不符".into())
        }
    });
    t("parseSRT 空文件返回空数组", &|| {
        let (entries, _) = parse_srt("");
        if entries.is_empty() {
            Ok(())
        } else {
            Err("空文件应有0条".into())
        }
    });
    t("parseSRT 畸形块跳过不崩溃", &|| {
        let (entries, meta) = parse_srt("abc\nxyz\n\n1\n00:00:01,000 --> 00:00:02,000\nOK");
        if entries.iter().any(|e| e.text == "OK") && meta.bad_blocks >= 1 {
            Ok(())
        } else {
            Err("未保留有效条目".into())
        }
    });
    t("DiffEngine.compute 字符级差异", &|| {
        let ops = compute("abc", "aXc", "char", 300).ok_or("无结果")?;
        let changes = ops.iter().filter(|o| o.t != "eq").count();
        if changes >= 2 {
            Ok(())
        } else {
            Err(format!("变更段={}", changes))
        }
    });
    t("DiffEngine.compute 完全相同返回全eq", &|| {
        let ops = compute("hello", "hello", "char", 300).ok_or("无结果")?;
        if ops.iter().all(|o| o.t == "eq") {
            Ok(())
        } else {
            Err("存在非eq".into())
        }
    });
    t("行内重复压缩 基本场景", &|| {
        let r = compress_repeats("哈哈哈哈哈哈", 2);
        if r == "哈哈" {
            Ok(())
        } else {
            Err(format!("实际: {}", r))
        }
    });
    t("行内重复压缩 不压缩策略", &|| {
        let r = compress_repeats("哈哈哈", 0);
        if r == "哈哈哈" {
            Ok(())
        } else {
            Err(format!("实际: {}", r))
        }
    });
    t("HealthChecker 序号断裂检测", &|| {
        let entries = vec![
            mk_entry("1", "00:00:01,000", "00:00:02,000", "a"),
            mk_entry("3", "00:00:03,000", "00:00:04,000", "b"),
        ];
        if check_sequence(&entries).contains(&1) {
            Ok(())
        } else {
            Err("未检测到断裂".into())
        }
    });
    t("HealthChecker 时间轴逆序检测", &|| {
        let entries = vec![
            mk_entry("1", "00:00:05,000", "00:00:06,000", "a"),
            mk_entry("2", "00:00:01,000", "00:00:02,000", "b"),
        ];
        if check_timeline_order(&entries).contains(&1) {
            Ok(())
        } else {
            Err("未检测到逆序".into())
        }
    });
    t("HealthChecker 空条目检测", &|| {
        let entries = vec![
            mk_entry("1", "00:00:01,000", "00:00:02,000", "a"),
            mk_entry("2", "00:00:03,000", "00:00:04,000", "  "),
        ];
        if check_empty_entries(&entries).contains(&1) {
            Ok(())
        } else {
            Err("未检测到空条目".into())
        }
    });
    t("detectTimeOverlap 相同文本重叠检测", &|| {
        let entries = vec![
            DetectEntry {
                time_start: "00:00:01,000".into(),
                time_end: "00:00:05,000".into(),
                text: "Hello".into(),
            },
            DetectEntry {
                time_start: "00:00:03,000".into(),
                time_end: "00:00:07,000".into(),
                text: "Hello".into(),
            },
        ];
        let ov = detect_time_overlap(&entries);
        if ov.len() == 1 {
            Ok(())
        } else {
            Err(format!("实际 {}", ov.len()))
        }
    });
    t("detectTimeOverlap 不重叠不误报", &|| {
        let entries = vec![
            DetectEntry {
                time_start: "00:00:01,000".into(),
                time_end: "00:00:02,000".into(),
                text: "Hello".into(),
            },
            DetectEntry {
                time_start: "00:00:03,000".into(),
                time_end: "00:00:04,000".into(),
                text: "Hello".into(),
            },
        ];
        if detect_time_overlap(&entries).is_empty() {
            Ok(())
        } else {
            Err("误报".into())
        }
    });
    t("detectConsecutiveRepeat 相邻相同", &|| {
        let entries = vec![
            DetectEntry {
                time_start: "00:00:01,000".into(),
                time_end: "00:00:02,000".into(),
                text: "A".into(),
            },
            DetectEntry {
                time_start: "00:00:03,000".into(),
                time_end: "00:00:04,000".into(),
                text: "A".into(),
            },
        ];
        let r = detect_consecutive(&entries);
        if r.len() == 1 && r[0].a == 0 && r[0].b == 1 {
            Ok(())
        } else {
            Err("未检测到连续重复".into())
        }
    });
    t("msToSrt 毫秒转时间", &|| {
        if ms_to_srt(3661001) == "01:01:01,001"
            && ms_to_srt(0) == "00:00:00,000"
            && ms_to_srt(-5) == "00:00:00,000"
        {
            Ok(())
        } else {
            Err("格式不符".into())
        }
    });
    t("编码检测 BOM 判定", &|| {
        let a = detect_encoding(&[0xFF, 0xFE, b'a', 0]).encoding;
        let b = detect_encoding(&[0xEF, 0xBB, 0xBF, b'a']).encoding;
        if a == "UTF-16LE" && b == "UTF-8-BOM" {
            Ok(())
        } else {
            Err(format!("{}/{}", a, b))
        }
    });
    t("migrateConfig/validateConfig 修复越界值", &|| {
        let mut cfg = Config::default();
        cfg.analysis_concurrency = 999;
        let repairs = cfg.normalize();
        if !repairs.is_empty() && (1..=8).contains(&cfg.analysis_concurrency) {
            Ok(())
        } else {
            Err("越界值未修复".into())
        }
    });
    report
}
