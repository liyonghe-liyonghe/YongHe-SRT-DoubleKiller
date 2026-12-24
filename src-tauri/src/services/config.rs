//! 配置服务：app_config_dir/config.json，schema_version 独立于应用版本
//! （3.0.0：清理规则 CleanRules 与界面参数 UiConfig 语义拆分，序列化仍为扁平字段以兼容前端 API）
//! 迁移补默认 + 健康校验 + 环形备份(5 份) + 导出/导入（导入即持久化）
use crate::core::encoding::decode_with_detection;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use srtkiller_core::rules::CleanRules;
use std::collections::HashMap;
use std::fs;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: &str = "3.0.0";
pub const MAX_CFG_BACKUP: usize = 5;
/// 界面语言白名单（与前端 i18n.ts 的 Lang 联合类型保持一致）
pub const SUPPORTED_LANGS: [&str; 15] = [
    "zh-CN", "zh-HK", "zh-TW", "en-US", "fr-FR", "es-ES", "pt-BR", "ru-RU", "el-GR", "de-DE",
    "it-IT", "ja-JP", "ko-KR", "ar-SA", "th-TH",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub schema_version: String,
    /// 清理规则：CleanRules 单源定义（srtkiller-core），serde flatten 后 JSON 字段名与 2.0.0 完全一致。
    #[serde(flatten)]
    pub rules: CleanRules,
    /// 当前启用的场景预设 id（空字符串 = 自定义/未套用预设；旧配置缺省迁移为 ""）。
    pub active_preset: String,
    // ---- 界面参数（UiConfig 语义；为保持前端 API 与配置导入导出兼容，仍平铺在 Config 上）----
    pub analysis_concurrency: i64,
    pub analyze_limit: i64,
    pub diff_strategy: String,
    pub render_ass: bool,
    pub sync_scroll: bool,
    pub show_diff_only: bool,
    pub ui_mode: String,
    pub group_strategy: String,
    pub adv_collapsed: bool,
    pub pv_set_collapsed: bool,
    pub ui_scale: f64,
    pub theme: String,
    pub lang: String,
    pub col_widths: HashMap<String, f64>,
    pub col_wrap: HashMap<String, bool>,
    pub dir_item_width: f64,
    pub dir_item_wrap: bool,
    pub split_left_pct: f64,
    pub split_right_pct: f64,
    pub dirs: Vec<String>,
    pub fmt_filters: HashMap<String, bool>,
}

impl Default for Config {
    fn default() -> Self {
        let mut fmt_filters = HashMap::new();
        for f in ["srt", "ass", "ssa", "vtt", "lrc"] {
            fmt_filters.insert(f.to_string(), true);
        }
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            rules: CleanRules::default(),
            active_preset: String::new(),
            analysis_concurrency: 3,
            analyze_limit: 0,
            diff_strategy: "char".to_string(),
            render_ass: true,
            sync_scroll: true,
            show_diff_only: true,
            ui_mode: "normal".to_string(),
            group_strategy: "dir".to_string(),
            adv_collapsed: true,
            pv_set_collapsed: true,
            ui_scale: 1.0,
            theme: "dark".to_string(),
            lang: "zh-CN".to_string(),
            col_widths: HashMap::new(),
            col_wrap: HashMap::new(),
            dir_item_width: 0.0,
            dir_item_wrap: false,
            split_left_pct: 0.0,
            split_right_pct: 0.0,
            dirs: Vec::new(),
            fmt_filters,
        }
    }
}

impl Deref for Config {
    type Target = CleanRules;
    fn deref(&self) -> &CleanRules {
        &self.rules
    }
}

impl DerefMut for Config {
    fn deref_mut(&mut self) -> &mut CleanRules {
        &mut self.rules
    }
}

impl Config {
    /// 取出纯清理规则（CLI / 无头入口共用口径）。
    pub fn clean_rules(&self) -> CleanRules {
        self.rules.clone()
    }

    /// 校验并修复越界/非法值，返回修复项说明（与原版 validateConfig 口径对齐）。
    /// 3.0.0 起 schema_version 2.0.0 → 3.0.0 迁移无损（字段值全保留），并以修复项记录迁移事件。
    pub fn normalize(&mut self) -> Vec<String> {
        let mut repairs: Vec<String> = Vec::new();
        if self.schema_version != SCHEMA_VERSION {
            if self.schema_version == "2.0.0" {
                repairs.push("schema_version(2.0.0->3.0.0)".into());
            } else if !self.schema_version.is_empty() {
                repairs.push(format!(
                    "schema_version({}->{})",
                    self.schema_version, SCHEMA_VERSION
                ));
            }
            self.schema_version = SCHEMA_VERSION.to_string();
        }
        repairs.extend(self.rules.normalize());
        // active_preset：空字符串 = 自定义；非空须为安全 id（小写字母/数字/连字符/下划线，长度 ≤ 64）
        {
            let trimmed = self.active_preset.trim().to_string();
            let valid = trimmed.is_empty()
                || (trimmed.chars().count() <= 64
                    && trimmed.chars().all(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_'
                    }));
            if !valid {
                repairs.push("active_preset(invalid)".into());
                self.active_preset = String::new();
            } else {
                self.active_preset = trimmed;
            }
        }
        let fix_num = |name: &str, v: &mut f64, min: f64, max: f64, repairs: &mut Vec<String>| {
            if !v.is_finite() || *v < min {
                repairs.push(format!("{}(below_min)", name));
                *v = min;
            } else if *v > max {
                repairs.push(format!("{}(above_max)", name));
                *v = max;
            }
        };
        {
            let mut concurrency = self.analysis_concurrency as f64;
            fix_num(
                "analysis_concurrency",
                &mut concurrency,
                1.0,
                8.0,
                &mut repairs,
            );
            self.analysis_concurrency = concurrency.round() as i64;
        }
        {
            let mut lim = self.analyze_limit as f64;
            fix_num("analyze_limit", &mut lim, 0.0, 10000.0, &mut repairs);
            self.analyze_limit = lim.round() as i64;
        }
        fix_num("ui_scale", &mut self.ui_scale, 1.0, 2.0, &mut repairs);
        self.ui_scale = (self.ui_scale * 100.0).round() / 100.0;
        fix_num(
            "split_left_pct",
            &mut self.split_left_pct,
            0.0,
            100.0,
            &mut repairs,
        );
        fix_num(
            "split_right_pct",
            &mut self.split_right_pct,
            0.0,
            100.0,
            &mut repairs,
        );
        fix_num(
            "dir_item_width",
            &mut self.dir_item_width,
            0.0,
            2000.0,
            &mut repairs,
        );
        self.dir_item_width = if self.dir_item_width > 0.0 {
            self.dir_item_width.clamp(60.0, 1000.0).round()
        } else {
            0.0
        };
        for v in self.col_widths.values_mut() {
            if !v.is_finite() {
                *v = 0.0;
            } else {
                *v = v.clamp(12.0, 2000.0).round();
            }
        }
        self.col_widths.retain(|_, v| *v > 0.0);
        if !matches!(self.theme.as_str(), "dark" | "light") {
            repairs.push("theme(enum_invalid)".into());
            self.theme = "dark".into();
        }
        if !matches!(self.ui_mode.as_str(), "simple" | "normal" | "advanced") {
            repairs.push("ui_mode(enum_invalid)".into());
            self.ui_mode = "normal".into();
        }
        if !matches!(self.diff_strategy.as_str(), "char" | "token" | "line") {
            repairs.push("diff_strategy(enum_invalid)".into());
            self.diff_strategy = "char".into();
        }
        if !matches!(self.group_strategy.as_str(), "dir" | "status") {
            repairs.push("group_strategy(enum_invalid)".into());
            self.group_strategy = "dir".into();
        }
        if !SUPPORTED_LANGS.contains(&self.lang.as_str()) {
            repairs.push("lang(enum_invalid)".into());
            self.lang = "zh-CN".into();
        }
        for f in ["srt", "ass", "ssa", "vtt", "lrc"] {
            self.fmt_filters.entry(f.to_string()).or_insert(true);
        }
        // 目录去重去尾斜杠
        let mut seen_dirs = std::collections::HashSet::new();
        let mut dirs: Vec<String> = Vec::new();
        for d in self.dirs.drain(..) {
            let norm = d.trim_end_matches(['\\', '/']).to_string();
            if norm.is_empty() {
                continue;
            }
            let key = if cfg!(windows) {
                norm.to_lowercase()
            } else {
                norm.clone()
            };
            if seen_dirs.insert(key) {
                dirs.push(norm);
            }
        }
        self.dirs = dirs;
        repairs
    }
}

pub struct ConfigService;

fn config_path(dir: &Path) -> PathBuf {
    dir.join("config.json")
}
fn backup_dir(dir: &Path) -> PathBuf {
    dir.join("config_backups")
}
fn backup_state_path(dir: &Path) -> PathBuf {
    backup_dir(dir).join("backup_state.json")
}

impl ConfigService {
    pub fn load(dir: &Path) -> (Config, Vec<String>) {
        let p = config_path(dir);
        if let Ok(s) = fs::read_to_string(&p) {
            if let Ok(mut cfg) = serde_json::from_str::<Config>(&s) {
                let repairs = cfg.normalize();
                return (cfg, repairs);
            }
        }
        (Config::default(), Vec::new())
    }

    /// 保存配置：覆写前先把旧配置写入环形备份槽（保留最近 5 份）
    pub fn save(dir: &Path, cfg: &Config) -> AppResult<Config> {
        let _ = fs::create_dir_all(dir);
        let backup = Self::backup_current(dir);
        let mut normalized = cfg.clone();
        normalized.normalize();
        let p = config_path(dir);
        let tmp = dir.join(format!(
            "config.json.tmp_{}_{}",
            chrono::Local::now().timestamp_millis(),
            rand::random::<u32>() % 100000
        ));
        let data = serde_json::to_string_pretty(&normalized)?;
        fs::write(&tmp, data.as_bytes())
            .map_err(|e| AppError::fatal("E_WRITE", format!("配置写入失败: {}", e)))?;
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
        fs::rename(&tmp, &p).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            AppError::fatal("E_WRITE", format!("配置写入失败: {}", e))
        })?;
        if let Some((idx, _time)) = backup {
            let _ = idx;
        }
        Ok(normalized)
    }

    /// 覆写前备份旧配置到环形槽，返回 (slot, time)
    pub fn backup_current(dir: &Path) -> Option<(usize, String)> {
        let cur = config_path(dir);
        let raw = fs::read_to_string(&cur).ok()?;
        let val: Value = serde_json::from_str(&raw).ok()?;
        let bdir = backup_dir(dir);
        fs::create_dir_all(&bdir).ok()?;
        let state_path = backup_state_path(dir);
        let mut next = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("next").and_then(|n| n.as_u64()))
            .unwrap_or(0) as usize;
        if next >= MAX_CFG_BACKUP {
            next = 0;
        }
        let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let envelope = json!({ "time": time, "config": val });
        let slot_path = bdir.join(format!("slot_{}.json", next));
        fs::write(&slot_path, serde_json::to_string_pretty(&envelope).ok()?).ok()?;
        let next_state = json!({ "next": (next + 1) % MAX_CFG_BACKUP });
        let _ = fs::write(&state_path, next_state.to_string());
        Some((next, time))
    }

    pub fn last_backup_info(dir: &Path) -> Option<String> {
        let bdir = backup_dir(dir);
        let state_path = backup_state_path(dir);
        let next = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("next").and_then(|n| n.as_u64()))
            .unwrap_or(0) as usize;
        if next == 0 && !bdir.join("slot_0.json").exists() {
            return None;
        }
        let last = (next + MAX_CFG_BACKUP - 1) % MAX_CFG_BACKUP;
        let raw = fs::read_to_string(bdir.join(format!("slot_{}.json", last))).ok()?;
        let v: Value = serde_json::from_str(&raw).ok()?;
        v.get("time")
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
    }

    /// 从最近一次自动备份恢复配置并持久化
    pub fn restore_last_backup(dir: &Path) -> AppResult<Config> {
        let bdir = backup_dir(dir);
        let state_path = backup_state_path(dir);
        let next = fs::read_to_string(&state_path)
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("next").and_then(|n| n.as_u64()))
            .unwrap_or(0) as usize;
        let last = (next + MAX_CFG_BACKUP - 1) % MAX_CFG_BACKUP;
        let raw = fs::read_to_string(bdir.join(format!("slot_{}.json", last)))
            .map_err(|_| AppError::recoverable("E_CONFIG", "无可用配置备份"))?;
        let envelope: Value = serde_json::from_str(&raw)?;
        let cfg_val = envelope.get("config").cloned().unwrap_or(Value::Null);
        let mut cfg: Config = serde_json::from_value(cfg_val)
            .map_err(|e| AppError::recoverable("E_CONFIG", format!("备份配置解析失败: {}", e)))?;
        cfg.normalize();
        Self::write_direct(dir, &cfg)?;
        Ok(cfg)
    }

    fn write_direct(dir: &Path, cfg: &Config) -> AppResult<()> {
        let _ = fs::create_dir_all(dir);
        let data = serde_json::to_string_pretty(cfg)?;
        fs::write(config_path(dir), data.as_bytes())
            .map_err(|e| AppError::fatal("E_WRITE", format!("配置写入失败: {}", e)))?;
        Ok(())
    }

    pub fn reset(dir: &Path) -> AppResult<Config> {
        let cfg = Config::default();
        Self::save(dir, &cfg)
    }

    pub fn export(path: &str, cfg: &Config) -> AppResult<()> {
        let mut c = cfg.clone();
        c.normalize();
        let data = serde_json::to_string_pretty(&c)?;
        fs::write(path, data.as_bytes())
            .map_err(|e| AppError::fatal("E_WRITE", format!("导出失败: {}", e)))
    }

    /// 导入：兼容扁平 snake_case / camelCase 与旧版 {version, schemaVersion, directories, recursive, rules:{...}} 结构；
    /// 统一走 migrate + validate，成功后立即持久化
    pub fn import(dir: &Path, path: &str) -> AppResult<Config> {
        let bytes = fs::read(path)
            .map_err(|e| AppError::fatal("E_READ", format!("读取配置失败: {}", e)))?;
        let (text, _enc) = decode_with_detection(&bytes);
        let val: Value = serde_json::from_str(&text)
            .map_err(|e| AppError::recoverable("E_CONFIG", format!("配置解析失败: {}", e)))?;
        let mut cfg = Config::default();
        apply_value(&mut cfg, &val);
        cfg.normalize();
        let saved = Self::save(dir, &cfg)?;
        Ok(saved)
    }
}

fn pick<'a>(obj: &'a Map<String, Value>, names: &[&str]) -> Option<&'a Value> {
    for n in names {
        if let Some(v) = obj.get(*n) {
            if !v.is_null() {
                return Some(v);
            }
        }
    }
    None
}

fn as_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_i64().map(|x| x != 0),
        Value::String(s) => match s.to_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    }
}

fn apply_value(cfg: &mut Config, val: &Value) {
    let root = match val.as_object() {
        Some(o) => o,
        None => return,
    };
    let rules = root.get("rules").and_then(|r| r.as_object());
    let get = |names: &[&str]| -> Option<&Value> {
        if let Some(r) = rules {
            if let Some(v) = pick(r, names) {
                return Some(v);
            }
        }
        pick(root, names)
    };
    if let Some(v) = pick(root, &["directories", "dirs"]).and_then(|v| v.as_array()) {
        cfg.dirs = v
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.to_string()))
            .collect();
    }
    if let Some(v) = get(&["recursive"]).and_then(as_bool) {
        cfg.recursive = v;
    }
    macro_rules! set_bool {
        ($field:ident, $names:expr) => {
            if let Some(v) = get($names).and_then(as_bool) {
                cfg.$field = v;
            }
        };
    }
    macro_rules! set_num {
        ($field:ident, $names:expr) => {
            if let Some(v) = get($names).and_then(as_f64) {
                cfg.$field = v;
            }
        };
    }
    macro_rules! set_i64 {
        ($field:ident, $names:expr) => {
            if let Some(v) = get($names).and_then(as_f64) {
                cfg.$field = v.round() as i64;
            }
        };
    }
    set_bool!(exact, &["exact"]);
    set_bool!(time_overlap, &["time_overlap", "timeOverlap"]);
    set_bool!(consecutive, &["consecutive"]);
    set_bool!(char_repeat, &["char_repeat", "charRepeat"]);
    set_bool!(
        symbols_enabled,
        &["symbols_enabled", "symbolsEnabled", "removeSymbols"]
    );
    set_bool!(append_spaces, &["append_spaces", "appendSpaces"]);
    set_i64!(keep_repeats, &["keep_repeats", "keepRepeats"]);
    set_bool!(keep_bom, &["keep_bom", "keepBOM"]);
    set_bool!(force_utf8_no_bom, &["force_utf8_no_bom", "forceUtf8NoBom"]);
    if let Some(v) = get(&["target_encoding", "targetEncoding"]).and_then(|v| v.as_str()) {
        cfg.target_encoding = v.to_string();
    }
    if let Some(v) = get(&["active_preset", "activePreset"]).and_then(|v| v.as_str()) {
        cfg.active_preset = v.to_string();
    }
    set_i64!(
        analysis_concurrency,
        &["analysis_concurrency", "analysisConcurrency"]
    );
    set_i64!(analyze_limit, &["analyze_limit", "analyzeLimit"]);
    if let Some(v) = get(&["diff_strategy", "diffStrategy"]).and_then(|v| v.as_str()) {
        cfg.diff_strategy = v.to_string();
    }
    set_bool!(render_ass, &["render_ass", "renderASS"]);
    set_bool!(sync_scroll, &["sync_scroll", "syncScroll"]);
    set_bool!(show_diff_only, &["show_diff_only", "showDiffOnly"]);
    if let Some(v) = get(&["ui_mode", "uiMode"]).and_then(|v| v.as_str()) {
        cfg.ui_mode = v.to_string();
    }
    if let Some(v) = get(&["group_strategy", "groupStrategy"]).and_then(|v| v.as_str()) {
        cfg.group_strategy = v.to_string();
    }
    set_bool!(adv_collapsed, &["adv_collapsed", "advCollapsed"]);
    set_bool!(pv_set_collapsed, &["pv_set_collapsed", "pvSetCollapsed"]);
    set_num!(ui_scale, &["ui_scale", "uiScale"]);
    if let Some(v) = get(&["theme"]).and_then(|v| v.as_str()) {
        cfg.theme = v.to_string();
    }
    if let Some(v) = get(&["lang"]).and_then(|v| v.as_str()) {
        cfg.lang = v.to_string();
    }
    if let Some(v) = get(&["symbols"]).and_then(|v| v.as_array()) {
        cfg.symbols = v
            .iter()
            .filter_map(|x| x.as_str().map(|s| s.to_string()))
            .collect();
    }
    set_num!(split_left_pct, &["split_left_pct", "splitLeftPct"]);
    set_num!(split_right_pct, &["split_right_pct", "splitRightPct"]);
    if let Some(v) = get(&["col_widths", "colWidths"]).and_then(|v| v.as_object()) {
        let mut m = HashMap::new();
        for (k, val) in v {
            if let Some(n) = val.as_f64() {
                m.insert(k.clone(), n);
            }
        }
        cfg.col_widths = m;
    }
    if let Some(v) = get(&["col_wrap", "colWrap"]).and_then(|v| v.as_object()) {
        let mut m = HashMap::new();
        for (k, val) in v {
            if let Some(b) = as_bool(val) {
                m.insert(k.clone(), b);
            }
        }
        cfg.col_wrap = m;
    }
    if let Some(v) = get(&["dir_item_width", "dirItemWidth"]).and_then(as_f64) {
        cfg.dir_item_width = v;
    }
    if let Some(v) = get(&["dir_item_wrap", "dirItemWrap"]).and_then(as_bool) {
        cfg.dir_item_wrap = v;
    }
    if let Some(v) = get(&["fmt_filters", "fmtFilters"]).and_then(|v| v.as_object()) {
        for (k, val) in v {
            if let Some(b) = as_bool(val) {
                cfg.fmt_filters.insert(k.clone(), b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_backup_restore_export_import_cycle() {
        let dir =
            std::env::temp_dir().join(format!("srtcleaner_cfg_test_{}", rand::random::<u32>()));
        let _ = fs::remove_dir_all(&dir);
        let mut c = Config::default();
        c.symbols = vec!["★".into(), "★".into(), "".into()];
        c.analysis_concurrency = 99;
        c.keep_repeats = 77;
        c.col_widths.insert("name".into(), 236.0);
        c.col_widths.insert("bad".into(), 3.0);
        c.col_wrap.insert("name".into(), true);
        c.col_wrap.insert("dir".into(), false);
        c.dir_item_width = 300.0;
        c.dir_item_wrap = true;
        let saved = ConfigService::save(&dir, &c).unwrap();
        assert_eq!(saved.analysis_concurrency, 8);
        assert_eq!(saved.keep_repeats, 10);
        assert_eq!(saved.symbols, vec!["★".to_string()]);
        assert_eq!(saved.col_widths.get("name"), Some(&236.0));
        assert_eq!(saved.col_widths.get("bad"), Some(&12.0));
        assert_eq!(saved.col_wrap.get("name"), Some(&true));
        assert_eq!(saved.col_wrap.get("dir"), Some(&false));
        assert_eq!(saved.dir_item_width, 300.0);
        assert!(saved.dir_item_wrap);
        assert!(config_path(&dir).exists());

        // 第二次保存前自动备份上一版（dark）
        let mut c2 = saved.clone();
        c2.theme = "light".into();
        ConfigService::save(&dir, &c2).unwrap();
        assert!(ConfigService::last_backup_info(&dir).is_some());
        let restored = ConfigService::restore_last_backup(&dir).unwrap();
        assert_eq!(restored.theme, "dark");

        // 导出 / 导入（扁平格式）
        let exp = dir.join("exp.config");
        ConfigService::export(exp.to_str().unwrap(), &restored).unwrap();
        let imported = ConfigService::import(&dir, exp.to_str().unwrap()).unwrap();
        assert_eq!(imported.schema_version, SCHEMA_VERSION);
        assert_eq!(imported.theme, "dark");

        // 旧版双轨格式导入：迁移 + 校验修复 + 立即持久化
        let legacy = dir.join("legacy.json");
        fs::write(
            &legacy,
            r#"{"version":"0.1.124","schemaVersion":"1.1.1","directories":["C:\\Subs","C:\\Subs\\"],"recursive":false,"rules":{"exact":false,"timeOverlap":true,"charRepeat":false,"keepRepeats":1,"symbols":["★","★",""],"theme":"light","uiMode":"advanced","analysisConcurrency":12}}"#,
        )
        .unwrap();
        let lc = ConfigService::import(&dir, legacy.to_str().unwrap()).unwrap();
        assert_eq!(lc.dirs, vec!["C:\\Subs".to_string()]);
        assert!(!lc.recursive);
        assert!(!lc.exact);
        assert!(!lc.char_repeat);
        assert_eq!(lc.keep_repeats, 1);
        assert_eq!(lc.symbols, vec!["★".to_string()]);
        assert_eq!(lc.theme, "light");
        assert_eq!(lc.ui_mode, "advanced");
        assert_eq!(lc.analysis_concurrency, 8);
        // 导入即持久化
        let reloaded = ConfigService::load(&dir).0;
        assert_eq!(reloaded.theme, "light");
        assert_eq!(reloaded.dirs, vec!["C:\\Subs".to_string()]);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_repairs_invalid_values() {
        let mut c = Config::default();
        c.theme = "neon".into();
        c.diff_strategy = "foo".into();
        c.ui_scale = 9.0;
        c.keep_repeats = -3;
        c.lang = "fr-FR".into();
        let repairs = c.normalize();
        assert_eq!(c.lang, "fr-FR");
        assert!(!repairs.is_empty());
        assert_eq!(c.theme, "dark");
        assert_eq!(c.diff_strategy, "char");
        assert_eq!(c.ui_scale, 2.0);
        assert_eq!(c.keep_repeats, 0);
    }

    #[test]
    fn migrate_schema_2_to_3_lossless() {
        let dir =
            std::env::temp_dir().join(format!("srtcleaner_cfg_migrate_{}", rand::random::<u32>()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // v0.10.0（schema 2.0.0）扁平配置样例：全部字段取非默认值，验证迁移无损
        let raw = r#"{"schema_version":"2.0.0","exact":false,"time_overlap":false,"consecutive":true,"char_repeat":false,"symbols_enabled":true,"symbols":["★"],"append_spaces":false,"keep_repeats":1,"keep_bom":false,"force_utf8_no_bom":true,"target_encoding":"utf8bom","recursive":false,"analysis_concurrency":4,"analyze_limit":0,"diff_strategy":"token","render_ass":false,"sync_scroll":true,"show_diff_only":false,"ui_mode":"advanced","group_strategy":"status","adv_collapsed":false,"pv_set_collapsed":true,"ui_scale":1.25,"theme":"light","lang":"en-US","col_widths":{},"col_wrap":{},"dir_item_width":0.0,"dir_item_wrap":false,"split_left_pct":0.0,"split_right_pct":0.0,"dirs":["D:\\Subs"],"fmt_filters":{"srt":true,"ass":true,"ssa":true,"vtt":true,"lrc":true}}"#;
        fs::write(config_path(&dir), raw).unwrap();
        let (cfg, repairs) = ConfigService::load(&dir);
        assert_eq!(SCHEMA_VERSION, "3.0.0");
        assert_eq!(cfg.schema_version, "3.0.0");
        assert!(
            repairs
                .iter()
                .any(|r| r.contains("schema_version(2.0.0->3.0.0)")),
            "{:?}",
            repairs
        );
        // 清理规则全字段无损
        assert!(!cfg.exact);
        assert!(!cfg.time_overlap);
        assert!(cfg.consecutive);
        assert!(!cfg.char_repeat);
        assert!(cfg.symbols_enabled);
        assert_eq!(cfg.symbols, vec!["★".to_string()]);
        assert!(!cfg.append_spaces);
        assert_eq!(cfg.keep_repeats, 1);
        assert!(!cfg.keep_bom);
        assert!(cfg.force_utf8_no_bom);
        assert_eq!(cfg.target_encoding, "utf8bom");
        assert!(!cfg.recursive);
        assert!(!cfg.rules.recursive);
        // 界面参数无损
        assert_eq!(cfg.analysis_concurrency, 4);
        assert_eq!(cfg.diff_strategy, "token");
        assert_eq!(cfg.ui_mode, "advanced");
        assert_eq!(cfg.group_strategy, "status");
        assert_eq!(cfg.theme, "light");
        assert_eq!(cfg.lang, "en-US");
        assert_eq!(cfg.dirs, vec!["D:\\Subs".to_string()]);
        // 保存后再次读取：已是 3.0.0，无迁移修复项，字段保持
        ConfigService::save(&dir, &cfg).unwrap();
        let (cfg2, repairs2) = ConfigService::load(&dir);
        assert_eq!(cfg2.schema_version, "3.0.0");
        assert!(repairs2.is_empty(), "{:?}", repairs2);
        assert_eq!(cfg2.clean_rules(), cfg.rules);
        // 旧配置缺 active_preset → 迁移为 ""（自定义）；写入合法 id 后可往返
        assert_eq!(cfg.active_preset, "");
        let mut c3 = cfg2.clone();
        c3.active_preset = "asr-repeat".into();
        ConfigService::save(&dir, &c3).unwrap();
        let (cfg3, _) = ConfigService::load(&dir);
        assert_eq!(cfg3.active_preset, "asr-repeat");
        // 非法 active_preset 被修复为空
        let mut c4 = cfg3.clone();
        c4.active_preset = "../bad path".into();
        let rep = c4.normalize();
        assert!(rep.iter().any(|r| r.contains("active_preset")));
        assert_eq!(c4.active_preset, "");
        // 旧版 2.0.0 缺 active_preset 时同样无损迁移为 ""
        assert_eq!(cfg2.active_preset, "");
        let _ = fs::remove_dir_all(&dir);
    }
}
