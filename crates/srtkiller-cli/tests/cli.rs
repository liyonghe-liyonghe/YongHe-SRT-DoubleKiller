//! srtkiller CLI 集成测试：退出码契约、--dry-run 零写入、overwrite 备份、报告结构、scan JSON、watch 场景。
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_srtkiller")
}

fn tmp_dir(tag: &str) -> PathBuf {
    let n = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = std::env::temp_dir().join(format!(
        "srtkiller_cli_test_{}_{}_{}",
        tag,
        std::process::id(),
        n
    ));
    fs::create_dir_all(&d).unwrap();
    d
}

fn write_file(path: &Path, content: &str) {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("spawn srtkiller")
}

fn code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

const DIRTY_SRT: &str = "1\n00:00:01,000 --> 00:00:02,000\n他说：好的好的好的好的！\n\n2\n00:00:03,000 --> 00:00:04,000\n普通字幕。\n";
const CLEAN_SRT: &str = "1\n00:00:01,000 --> 00:00:02,000\n普通字幕。\n\n2\n00:00:03,000 --> 00:00:04,000\n今天天气不错。\n";
const CLEANED_SRT: &str = "1\n00:00:01,000 --> 00:00:02,000\n他说：好的好的！\n\n2\n00:00:03,000 --> 00:00:04,000\n普通字幕。";

#[test]
fn check_dry_run_copy_golden() {
    let dir = tmp_dir("check");
    let dirty = dir.join("dirty.srt");
    let clean = dir.join("clean.srt");
    write_file(&dirty, DIRTY_SRT);
    write_file(&clean, CLEAN_SRT);

    // --check：需清理 → 退出码 1，且零写入
    let o = run(&["clean", dirty.to_str().unwrap(), "--out", "copy", "--check"]);
    assert_eq!(code(&o), 1, "stderr={}", String::from_utf8_lossy(&o.stderr));
    assert!(!dir.join("dirty_clean.srt").exists());

    // --check：无需清理 → 退出码 0
    let o = run(&["clean", clean.to_str().unwrap(), "--out", "copy", "--check"]);
    assert_eq!(code(&o), 0);

    // --dry-run：零写入
    let o = run(&[
        "clean",
        dirty.to_str().unwrap(),
        "--out",
        "copy",
        "--dry-run",
    ]);
    assert_eq!(code(&o), 0);
    assert!(!dir.join("dirty_clean.srt").exists());
    assert_eq!(fs::read_to_string(&dirty).unwrap(), DIRTY_SRT);

    // copy：输出逐字节等于 golden，原文件不动
    let o = run(&["clean", dirty.to_str().unwrap(), "--out", "copy"]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    let out_path = dir.join("dirty_clean.srt");
    assert!(out_path.exists());
    assert_eq!(fs::read_to_string(&out_path).unwrap(), CLEANED_SRT);
    assert_eq!(fs::read_to_string(&dirty).unwrap(), DIRTY_SRT);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn overwrite_creates_backup_and_out_dir_keeps_structure() {
    let dir = tmp_dir("overwrite");
    let f = dir.join("a.srt");
    write_file(&f, DIRTY_SRT);
    let o = run(&["clean", f.to_str().unwrap(), "--out", "overwrite"]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read_to_string(&f).unwrap(), CLEANED_SRT);
    let bak = dir.join(".fmg_bak").join("a.srt");
    assert!(bak.exists());
    assert_eq!(fs::read_to_string(&bak).unwrap(), DIRTY_SRT);

    let root = dir.join("subs");
    write_file(&root.join("sub").join("b.srt"), DIRTY_SRT);
    let out_dir = dir.join("out");
    let o = run(&[
        "clean",
        root.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_dir.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    let nested = out_dir.join("sub").join("b.srt");
    assert!(nested.exists());
    assert_eq!(fs::read_to_string(&nested).unwrap(), CLEANED_SRT);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_json_and_csv_structures() {
    let dir = tmp_dir("report");
    let f = dir.join("a.srt");
    write_file(&f, DIRTY_SRT);
    let rj = dir.join("report.json");
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "copy",
        "--report",
        rj.to_str().unwrap(),
        "--report-format",
        "json",
        "--json",
    ]);
    assert_eq!(code(&o), 0);
    let stdout: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(stdout["tool"], "srtkiller");
    assert_eq!(stdout["command"], "clean");
    assert_eq!(stdout["summary"]["total"], 1);
    assert_eq!(stdout["summary"]["changed_entries"], 1);
    assert_eq!(stdout["items"][0]["ok"], true);

    let rep: serde_json::Value = serde_json::from_str(&fs::read_to_string(&rj).unwrap()).unwrap();
    assert_eq!(rep["summary"]["success"], 1);
    assert_eq!(rep["items"][0]["ok"], "成功");
    assert_eq!(rep["items"][0]["action"], "另存副本");
    assert!(rep["items"][0]["path"].as_str().unwrap().ends_with("a.srt"));
    assert!(rep["items"][0]["entries"].as_u64().unwrap() == 2);

    let rc = dir.join("report.csv");
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "copy",
        "--report",
        rc.to_str().unwrap(),
        "--report-format",
        "csv",
    ]);
    assert_eq!(code(&o), 0);
    let bytes = fs::read(&rc).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    assert!(text.starts_with("文件路径,操作,结果,说明\r\n"), "{}", text);
    assert!(text.contains("另存副本,成功"), "{}", text);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn usage_and_io_exit_codes() {
    let dir = tmp_dir("exitcodes");
    let f = dir.join("a.srt");
    write_file(&f, DIRTY_SRT);

    // 未知参数 → 2
    let o = run(&["clean", f.to_str().unwrap(), "--bogus"]);
    assert_eq!(code(&o), 2);
    // --out 非法 → 2
    let o = run(&["clean", f.to_str().unwrap(), "--out", "nope"]);
    assert_eq!(code(&o), 2);
    // out-dir 缺 --out-dir → 2
    let o = run(&["clean", f.to_str().unwrap(), "--out", "out-dir"]);
    assert_eq!(code(&o), 2);
    // 预设 ID 不存在 → 2
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "copy",
        "--preset",
        "no-such-preset",
    ]);
    assert_eq!(code(&o), 2);
    // 输入不存在 → 3（I/O）
    let missing = dir.join("missing.srt");
    let o = run(&["clean", missing.to_str().unwrap(), "--out", "copy"]);
    assert_eq!(code(&o), 3);
    // 不支持的扩展名 → 2（用法/格式）
    let txt = dir.join("note.txt");
    write_file(&txt, "x");
    let o = run(&["clean", txt.to_str().unwrap(), "--out", "copy"]);
    assert_eq!(code(&o), 2);
    // watch 不允许 overwrite → 2
    let o = run(&["watch", dir.to_str().unwrap(), "--out", "overwrite"]);
    assert_eq!(code(&o), 2);
    // --keep-repeats 越界 → 2
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "copy",
        "--keep-repeats",
        "11",
    ]);
    assert_eq!(code(&o), 2);
    // 缺失输入参数 → 2
    let o = run(&["scan"]);
    assert_eq!(code(&o), 2);
    // presets list 内置 default + 4 个场景预设
    let o = run(&["presets", "list"]);
    assert_eq!(code(&o), 0);
    let listed: Vec<String> = String::from_utf8_lossy(&o.stdout)
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    for id in [
        "default",
        "safe-clean",
        "asr-repeat",
        "bilingual-merge",
        "short-drama",
    ] {
        assert!(
            listed.contains(&id.to_string()),
            "缺失预设 {}，实际 {:?}",
            id,
            listed
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn preset_commands_and_clean_with_preset() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let preset_dir = repo_root.join("presets");
    let dir = tmp_dir("presets");
    let f = dir.join("a.srt");
    write_file(&f, DIRTY_SRT);

    // presets list --json
    let o = run(&["presets", "list", "--json"]);
    assert_eq!(code(&o), 0);
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc["presets"].as_array().unwrap().len(), 5);

    // presets show 内置
    let o = run(&["presets", "show", "asr-repeat"]);
    assert_eq!(code(&o), 0);
    let p: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(p["id"], "asr-repeat");
    assert_eq!(p["rules"]["time_overlap"], false);
    assert_eq!(p["rules"]["keep_repeats"], 2);

    // 四个内置预设文件 validate 全部通过
    for id in ["safe-clean", "asr-repeat", "bilingual-merge", "short-drama"] {
        let path = preset_dir.join(format!("{}.srtpreset.json", id));
        let o = run(&["presets", "validate", path.to_str().unwrap()]);
        assert_eq!(
            code(&o),
            0,
            "id={} stderr={}",
            id,
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(String::from_utf8_lossy(&o.stdout).contains("VALID:"));
    }

    // 非法预设：越界字段 → 退出码 2 且错误定位到字段
    let bad = dir.join("bad.srtpreset.json");
    let mut v: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(preset_dir.join("asr-repeat.srtpreset.json")).unwrap(),
    )
    .unwrap();
    v["rules"]["keep_repeats"] = serde_json::json!(99);
    write_file(&bad, &v.to_string());
    let o = run(&["presets", "validate", bad.to_str().unwrap()]);
    assert_eq!(code(&o), 2);
    assert!(String::from_utf8_lossy(&o.stderr).contains("rules.keep_repeats"));

    // 未知字段 → 2 且定位字段
    let bad2 = dir.join("bad2.srtpreset.json");
    let mut v2: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(preset_dir.join("asr-repeat.srtpreset.json")).unwrap(),
    )
    .unwrap();
    v2["rules"]["ui_mode"] = serde_json::json!("advanced");
    write_file(&bad2, &v2.to_string());
    let o = run(&["presets", "validate", bad2.to_str().unwrap()]);
    assert_eq!(code(&o), 2);
    assert!(String::from_utf8_lossy(&o.stderr).contains("rules.ui_mode"));

    // 用内置预设与预设文件清理：退出码 0 且输出一致（同一预设两种来源等价）
    let out_builtin = dir.join("out_builtin");
    let out_file = dir.join("out_file");
    let o1 = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_builtin.to_str().unwrap(),
        "--preset",
        "short-drama",
        "--json",
    ]);
    assert_eq!(
        code(&o1),
        0,
        "stderr={}",
        String::from_utf8_lossy(&o1.stderr)
    );
    let o2 = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_file.to_str().unwrap(),
        "--preset",
        preset_dir
            .join("short-drama.srtpreset.json")
            .to_str()
            .unwrap(),
        "--json",
    ]);
    assert_eq!(
        code(&o2),
        0,
        "stderr={}",
        String::from_utf8_lossy(&o2.stderr)
    );
    let b1 = fs::read(dir.join("out_builtin").join("a.srt")).unwrap();
    let b2 = fs::read(dir.join("out_file").join("a.srt")).unwrap();
    assert_eq!(b1, b2);
    assert_eq!(String::from_utf8(b1).unwrap(), CLEANED_SRT);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scan_json_and_symbols_and_keep_repeats_flags() {
    let dir = tmp_dir("scan");
    let f = dir.join("a.srt");
    write_file(&f, DIRTY_SRT);
    let o = run(&["scan", f.to_str().unwrap(), "--json"]);
    assert_eq!(code(&o), 0);
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc["summary"]["files"], 1);
    assert_eq!(doc["summary"]["changed_entries"], 1);
    assert_eq!(doc["summary"]["modified_files"], 1);
    assert_eq!(doc["files"][0]["modified"], true);
    assert_eq!(doc["files"][0]["format"], "srt");

    // --keep-repeats 0 关闭行内压缩
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "copy",
        "--keep-repeats",
        "0",
        "--json",
    ]);
    assert_eq!(code(&o), 0);
    let doc2: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc2["summary"]["changed_entries"], 0);

    // --symbols 文件删除指定字符
    let sym_file = dir.join("symbols.txt");
    write_file(&sym_file, "# comment\n★\n");
    let f2 = dir.join("star.srt");
    write_file(&f2, "1\n00:00:01,000 --> 00:00:02,000\n★你好★\n");
    let o = run(&[
        "clean",
        f2.to_str().unwrap(),
        "--out",
        "copy",
        "--symbols",
        sym_file.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 0);
    let cleaned = fs::read_to_string(dir.join("star_clean.srt")).unwrap();
    assert!(cleaned.ends_with("你好"), "{}", cleaned);
    let _ = fs::remove_dir_all(&dir);
}

fn read_log_events(log: &Path) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    if let Ok(s) = fs::read_to_string(log) {
        for line in s.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(line) {
                out.push(v);
            }
        }
    }
    out
}

fn count_processed_for(log: &Path, name: &str) -> usize {
    read_log_events(log)
        .iter()
        .filter(|v| {
            v["event"] == "processed"
                && v["file"]
                    .as_str()
                    .map(|s| s.replace('\\', "/").ends_with(&format!("/{}", name)))
                    .unwrap_or(false)
        })
        .count()
}

fn wait_until<F: FnMut() -> bool>(timeout_ms: u64, mut f: F) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(timeout_ms) {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    f()
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn spawn_watch(args: &[&str]) -> ChildGuard {
    let child = Command::new(bin())
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn watch");
    ChildGuard(child)
}

#[test]
fn watch_once_and_live_scenarios() {
    // ---- A. --once：处理存量，忽略自身产物/临时文件，写 JSONL 日志
    let dir = tmp_dir("watch_once");
    write_file(&dir.join("a.srt"), DIRTY_SRT);
    write_file(&dir.join("b_clean.srt"), DIRTY_SRT); // 自身产物命名 → 忽略
    write_file(&dir.join("c.tmp"), DIRTY_SRT); // 临时后缀 → 忽略
    let log = dir.join("log.jsonl");
    let o = run(&[
        "watch",
        dir.to_str().unwrap(),
        "--out",
        "copy",
        "--once",
        "--log-file",
        log.to_str().unwrap(),
    ]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        fs::read_to_string(dir.join("a_clean.srt")).unwrap(),
        CLEANED_SRT
    );
    assert!(!dir.join("b_clean_clean.srt").exists());
    assert_eq!(count_processed_for(&log, "a.srt"), 1);
    assert_eq!(count_processed_for(&log, "b_clean.srt"), 0);
    assert_eq!(count_processed_for(&log, "c.tmp"), 0);
    let _ = fs::remove_dir_all(&dir);

    // ---- B. live watch：慢写只处理一次 / 原子重命名 / 忽略临时与自身产物 / 删除事件不崩溃
    let dir = tmp_dir("watch_live");
    let log = dir.join("log.jsonl");
    let _guard = spawn_watch(&[
        "watch",
        dir.to_str().unwrap(),
        "--out",
        "copy",
        "--debounce-ms",
        "250",
        "--log-file",
        log.to_str().unwrap(),
    ]);
    assert!(wait_until(3000, || {
        let _ = read_log_events(&log);
        true
    }));
    std::thread::sleep(Duration::from_millis(500)); // 等待 watcher 完成初始化（避免事件早于监听注册）

    // 1) 分块慢写：只处理一次，输出为完整清理结果
    let slow = dir.join("slow.srt");
    let mut fh = fs::File::create(&slow).unwrap();
    let parts = [
        "1\n00:00:01,000 --> 00:00:02,000\n",
        "他说：好的好的",
        "好的好的！\n\n2\n00:00:03,000 --> 00:00:04,000\n",
        "普通字幕。\n",
    ];
    for part in parts {
        fh.write_all(part.as_bytes()).unwrap();
        fh.flush().unwrap();
        std::thread::sleep(Duration::from_millis(25));
    }
    drop(fh);
    assert!(
        wait_until(6000, || count_processed_for(&log, "slow.srt") >= 1),
        "slow.srt 未被处理"
    );
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(
        count_processed_for(&log, "slow.srt"),
        1,
        "慢写文件应只处理一次"
    );
    assert_eq!(
        fs::read_to_string(dir.join("slow_clean.srt")).unwrap(),
        CLEANED_SRT
    );

    // 2) 原子重命名：.part → .srt
    let part_path = dir.join("renamed.part");
    write_file(&part_path, DIRTY_SRT);
    let renamed = dir.join("renamed.srt");
    fs::rename(&part_path, &renamed).unwrap();
    assert!(
        wait_until(6000, || count_processed_for(&log, "renamed.srt") >= 1),
        "原子重命名未处理"
    );
    assert!(dir.join("renamed_clean.srt").exists());

    // 3) 忽略临时文件与自身产物命名
    write_file(&dir.join("temp.tmp"), DIRTY_SRT);
    write_file(&dir.join("temp2.part"), DIRTY_SRT);
    write_file(&dir.join("tilde.srt~"), DIRTY_SRT);
    write_file(&dir.join("guarded.srt.tmp_1_2"), DIRTY_SRT);
    write_file(&dir.join("pre_clean.srt"), DIRTY_SRT);
    std::thread::sleep(Duration::from_millis(900));
    let events = read_log_events(&log);
    for name in [
        "temp.tmp",
        "temp2.part",
        "tilde.srt~",
        "guarded.srt.tmp_1_2",
        "pre_clean.srt",
    ] {
        assert!(
            !events.iter().any(|v| v["file"]
                .as_str()
                .map(|s| s.ends_with(name))
                .unwrap_or(false)),
            "应忽略: {}",
            name
        );
    }

    // 4) 删除事件不崩溃：创建后立刻删除，进程仍存活且后续文件可处理
    let del = dir.join("del.srt");
    write_file(&del, DIRTY_SRT);
    let _ = fs::remove_file(&del);
    std::thread::sleep(Duration::from_millis(400));
    write_file(&dir.join("after.srt"), DIRTY_SRT);
    assert!(
        wait_until(6000, || count_processed_for(&log, "after.srt") >= 1),
        "删除事件后进程异常或后续文件未处理"
    );
    let _ = fs::remove_dir_all(&dir);
    drop(_guard);

    // ---- C. --out out-dir 放在监听目录内部：输出目录防回环（输出不触发再次清理）
    let dir2 = tmp_dir("watch_outdir");
    let out_dir = dir2.join("cleaned");
    let log2 = dir2.join("log.jsonl");
    let _guard2 = spawn_watch(&[
        "watch",
        dir2.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_dir.to_str().unwrap(),
        "--debounce-ms",
        "100",
        "--log-file",
        log2.to_str().unwrap(),
    ]);
    std::thread::sleep(Duration::from_millis(500)); // 等待 watcher 初始化
    write_file(&dir2.join("src").join("in.srt"), DIRTY_SRT);
    assert!(
        wait_until(6000, || count_processed_for(&log2, "in.srt") >= 1),
        "out-dir 模式未处理输入"
    );
    let out_file = out_dir.join("src").join("in.srt");
    assert!(out_file.exists(), "应保持相对目录结构");
    assert_eq!(fs::read_to_string(&out_file).unwrap(), CLEANED_SRT);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(
        count_processed_for(&log2, "in.srt"),
        1,
        "输出目录回环应被阻止"
    );
    let events2 = read_log_events(&log2);
    let bad_loop = events2.iter().any(|v| {
        v["event"] == "processed"
            && v["file"]
                .as_str()
                .map(|s| s.replace('\\', "/").contains("/cleaned/"))
                .unwrap_or(false)
    });
    assert!(!bad_loop, "输出目录内文件不应被再次清理");
    drop(_guard2);
    let _ = fs::remove_dir_all(&dir2);
}

#[test]
fn gui_exported_preset_roundtrip_and_byte_equivalence() {
    let dir = tmp_dir("preset_roundtrip");
    let corpus = dir.join("samples");
    write_file(&corpus.join("a.srt"), DIRTY_SRT);
    write_file(&corpus.join("b.srt"), DIRTY_SRT);
    // 模拟 GUI 导出（buildExportPreset 形状）：id=custom-export，仅 CleanRules 字段
    let exported = serde_json::json!({
        "$schema": "../schema/srtpreset.schema.json",
        "id": "custom-export",
        "name": {"zh": "当前规则导出", "en": "Exported current rules"},
        "description": {"zh": "GUI 导出测试", "en": "GUI export test"},
        "version": "1.0.0",
        "author": "YongHe",
        "license": "MIT",
        "minAppVersion": "0.12.0",
        "tags": ["custom"],
        "rules": {
            "exact": true, "time_overlap": false, "consecutive": true, "char_repeat": true,
            "symbols_enabled": false, "symbols": [], "append_spaces": false, "keep_repeats": 2,
            "keep_bom": true, "force_utf8_no_bom": true, "target_encoding": "", "recursive": true
        },
        "notes": "GUI export"
    });
    let pf = dir.join("exported.srtpreset.json");
    write_file(&pf, &serde_json::to_string_pretty(&exported).unwrap());
    let o = run(&["presets", "validate", pf.to_str().unwrap()]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("VALID: id=custom-export"));

    // CLI 用导出预设
    let out_preset = dir.join("out_preset");
    let o = run(&[
        "clean",
        corpus.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_preset.to_str().unwrap(),
        "--preset",
        pf.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    // CLI 用等价显式参数（GUI 套用同一预设后的配置效果）→ 输出逐字节一致
    let out_flags = dir.join("out_flags");
    let o = run(&[
        "clean",
        corpus.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_flags.to_str().unwrap(),
        "--no-time-overlap",
        "--no-symbols",
        "--no-append-spaces",
        "--json",
    ]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    for n in ["a.srt", "b.srt"] {
        let b1 = fs::read(out_preset.join(n)).unwrap();
        let b2 = fs::read(out_flags.join(n)).unwrap();
        assert_eq!(b1, b2, "preset vs equivalent flags differ for {}", n);
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn encoding_flags_keep_and_bom_variants() {
    let dir = tmp_dir("encoding_flags");
    let f = dir.join("bom.srt");
    let body = "1\n00:00:01,000 --> 00:00:02,000\n谢谢谢谢谢谢\n";
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(body.as_bytes());
    fs::write(&f, &bytes).unwrap();

    let out_keep = dir.join("keep");
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_keep.to_str().unwrap(),
        "--encoding",
        "keep",
        "--json",
    ]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    let b = fs::read(out_keep.join("bom.srt")).unwrap();
    assert_eq!(&b[..3], &[0xEF, 0xBB, 0xBF]);
    let doc: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc["items"][0]["encoding_out"], "UTF-8-BOM");

    let out_utf8 = dir.join("utf8");
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_utf8.to_str().unwrap(),
        "--encoding",
        "utf-8",
        "--json",
    ]);
    assert_eq!(code(&o), 0);
    let b2 = fs::read(out_utf8.join("bom.srt")).unwrap();
    assert_ne!(&b2[..3], &[0xEF, 0xBB, 0xBF]);
    let doc2: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(doc2["items"][0]["encoding_out"], "UTF-8");

    let out_bom = dir.join("bom_out");
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out_bom.to_str().unwrap(),
        "--encoding",
        "utf-8-bom",
        "--json",
    ]);
    assert_eq!(code(&o), 0);
    let b3 = fs::read(out_bom.join("bom.srt")).unwrap();
    assert_eq!(&b3[..3], &[0xEF, 0xBB, 0xBF]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn jobs_parallel_matches_sequential() {
    let dir = tmp_dir("jobs");
    let src = dir.join("src");
    for i in 0..8 {
        write_file(&src.join(format!("f{}.srt", i)), DIRTY_SRT);
    }
    let out1 = dir.join("out1");
    let out4 = dir.join("out4");
    let o1 = run(&[
        "clean",
        src.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out1.to_str().unwrap(),
        "--jobs",
        "1",
        "--json",
    ]);
    assert_eq!(code(&o1), 0);
    let o4 = run(&[
        "clean",
        src.to_str().unwrap(),
        "--out",
        "out-dir",
        "--out-dir",
        out4.to_str().unwrap(),
        "--jobs",
        "4",
        "--json",
    ]);
    assert_eq!(code(&o4), 0);
    let d4: serde_json::Value = serde_json::from_slice(&o4.stdout).unwrap();
    assert_eq!(d4["summary"]["total"], 8);
    assert_eq!(d4["summary"]["failed"], 0);
    let mut names1: Vec<String> = fs::read_dir(&out1)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    let mut names4: Vec<String> = fs::read_dir(&out4)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .collect();
    names1.sort();
    names4.sort();
    assert_eq!(names1, names4);
    for n in &names1 {
        assert_eq!(
            fs::read(out1.join(n)).unwrap(),
            fs::read(out4.join(n)).unwrap()
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn quiet_suppresses_stdout_but_keeps_failure_on_stderr() {
    let dir = tmp_dir("quiet");
    let missing = dir.join("missing.srt");
    let o = run(&[
        "clean",
        missing.to_str().unwrap(),
        "--out",
        "copy",
        "--quiet",
    ]);
    assert_eq!(code(&o), 3);
    assert!(
        o.stdout.is_empty(),
        "stdout should be empty: {}",
        String::from_utf8_lossy(&o.stdout)
    );
    assert!(!o.stderr.is_empty());
    let ok_file = dir.join("a.srt");
    write_file(&ok_file, DIRTY_SRT);
    let o2 = run(&[
        "clean",
        ok_file.to_str().unwrap(),
        "--out",
        "copy",
        "--quiet",
    ]);
    assert_eq!(code(&o2), 0);
    assert!(o2.stdout.is_empty());
    assert!(dir.join("a_clean.srt").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scan_directory_recursive_and_non_recursive() {
    let dir = tmp_dir("scan_dir");
    write_file(&dir.join("a.srt"), DIRTY_SRT);
    write_file(
        &dir.join("sub").join("b.vtt"),
        "WEBVTT\n\n00:00:01.000 --> 00:00:02.000\nplain",
    );
    let o_flat = run(&["scan", dir.to_str().unwrap(), "--no-recursive", "--json"]);
    assert_eq!(code(&o_flat), 0);
    let d_flat: serde_json::Value = serde_json::from_slice(&o_flat.stdout).unwrap();
    assert_eq!(d_flat["summary"]["files"], 1);
    let o_deep = run(&["scan", dir.to_str().unwrap(), "--json"]);
    assert_eq!(code(&o_deep), 0);
    let d_deep: serde_json::Value = serde_json::from_slice(&o_deep.stdout).unwrap();
    assert_eq!(d_deep["summary"]["files"], 2);
    assert_eq!(d_deep["summary"]["errors"], 0);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_csv_quotes_comma_paths() {
    let dir = tmp_dir("csv");
    let f = dir.join("a,b.srt");
    write_file(&f, DIRTY_SRT);
    let rc = dir.join("r.csv");
    let o = run(&[
        "clean",
        f.to_str().unwrap(),
        "--out",
        "copy",
        "--report",
        rc.to_str().unwrap(),
        "--report-format",
        "csv",
    ]);
    assert_eq!(code(&o), 0, "stderr={}", String::from_utf8_lossy(&o.stderr));
    let bytes = fs::read(&rc).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    assert!(text.contains("文件路径,操作,结果,说明\r\n"), "{}", text);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    // 含逗号路径必须按 CSV 规则加引号包裹
    assert!(
        lines[1].starts_with('"'),
        "row should be quoted: {}",
        lines[1]
    );
    assert!(lines[1].contains("a,b.srt"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn misc_usage_errors_and_presets_show_default() {
    let dir = tmp_dir("misc_usage");
    let f = dir.join("a.srt");
    write_file(&f, DIRTY_SRT);
    let o = run(&["presets", "show", "default"]);
    assert_eq!(code(&o), 0);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["keep_repeats"], 2);
    assert_eq!(v["exact"], true);
    assert_eq!(code(&run(&["presets", "validate"])), 2);
    assert_eq!(
        code(&run(&[
            "clean",
            f.to_str().unwrap(),
            "--out",
            "copy",
            "--report-format",
            "xml"
        ])),
        2
    );
    assert_eq!(
        code(&run(&[
            "clean",
            f.to_str().unwrap(),
            "--out",
            "copy",
            "--jobs",
            "0"
        ])),
        2
    );
    assert_eq!(
        code(&run(&[
            "clean",
            f.to_str().unwrap(),
            "--out",
            "copy",
            "--encoding",
            "latin1"
        ])),
        2
    );
    assert_eq!(
        code(&run(&["scan", f.to_str().unwrap(), "--debounce-ms", "abc"])),
        2
    );
    assert_eq!(code(&run(&["unknown-subcommand"])), 2);
    let _ = fs::remove_dir_all(&dir);
}
