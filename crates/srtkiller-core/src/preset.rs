//! 场景预设（`*.srtpreset.json`，schema v1）：解析、校验、版本门槛与字段级错误定位。
//! 只映射 CleanRules 字段（不含任何 UI 字段）；数值边界与 `CleanRules::normalize` / `Config::normalize` 同源。
use crate::rules::CleanRules;
use serde::{Deserialize, Serialize};

pub const PRESET_EXT: &str = "srtpreset.json";
pub const TOP_LEVEL_KEYS: [&str; 11] = [
    "$schema",
    "id",
    "name",
    "description",
    "version",
    "author",
    "license",
    "minAppVersion",
    "tags",
    "rules",
    "notes",
];
pub const RULES_KEYS: [&str; 12] = [
    "exact",
    "time_overlap",
    "consecutive",
    "char_repeat",
    "symbols_enabled",
    "symbols",
    "append_spaces",
    "keep_repeats",
    "keep_bom",
    "force_utf8_no_bom",
    "target_encoding",
    "recursive",
];
pub const REQUIRED_KEYS: [&str; 9] = [
    "id",
    "name",
    "description",
    "version",
    "author",
    "license",
    "minAppVersion",
    "tags",
    "rules",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LocalizedText {
    pub zh: String,
    pub en: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    pub id: String,
    pub name: LocalizedText,
    pub description: LocalizedText,
    pub version: String,
    pub author: String,
    pub license: String,
    #[serde(rename = "minAppVersion")]
    pub min_app_version: String,
    pub tags: Vec<String>,
    pub rules: CleanRules,
    #[serde(default)]
    pub notes: Option<String>,
}

/// 字段级错误：`field` 指向出错的 JSON 字段（如 `rules.keep_repeats`、`minAppVersion`、`<encoding>`）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct PresetError {
    pub field: String,
    pub message: String,
}

impl PresetError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for PresetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.field, self.message)
    }
}

impl std::error::Error for PresetError {}

pub fn is_valid_id(id: &str) -> bool {
    fn seg_ok(s: &str) -> bool {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    }
    !id.is_empty() && id.split('-').all(seg_ok)
}

/// 语义化版本（简化）：`major.minor.patch[-prerelease][+build]`，主版本三段必须为非负整数。
pub fn parse_semver(v: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let core_and_pre = v.trim();
    let core = core_and_pre.split('+').next().unwrap_or("");
    let (num_part, pre) = match core.split_once('-') {
        Some((n, p)) => (n, Some(p.to_string())),
        None => (core, None),
    };
    let mut it = num_part.split('.');
    let major = it.next()?.parse::<u64>().ok()?;
    let minor = it.next()?.parse::<u64>().ok()?;
    let patch = it.next()?.parse::<u64>().ok()?;
    if it.next().is_some() {
        return None;
    }
    if let Some(p) = &pre {
        if p.is_empty()
            || !p
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return None;
        }
    }
    Some((major, minor, patch, pre))
}

/// 版本比较：返回 Some(std::cmp::Ordering)；非法版本返回 None。
pub fn compare_semver(a: &str, b: &str) -> Option<std::cmp::Ordering> {
    let pa = parse_semver(a)?;
    let pb = parse_semver(b)?;
    let core = (pa.0, pa.1, pa.2).cmp(&(pb.0, pb.1, pb.2));
    if core != std::cmp::Ordering::Equal {
        return Some(core);
    }
    // 同核心版本：正式版 > 预发布版（简化，不逐段比较预发布标识）
    match (&pa.3, &pb.3) {
        (None, None) => Some(std::cmp::Ordering::Equal),
        (None, Some(_)) => Some(std::cmp::Ordering::Greater),
        (Some(_), None) => Some(std::cmp::Ordering::Less),
        (Some(x), Some(y)) => Some(x.cmp(y)),
    }
}

fn field_from_serde_error(err: &serde_json::Error) -> String {
    let msg = err.to_string();
    if let Some(start) = msg.find("missing field `") {
        let rest = &msg[start + "missing field `".len()..];
        if let Some(end) = rest.find('`') {
            return rest[..end].to_string();
        }
    }
    if let Some(start) = msg.find("unknown field `") {
        let rest = &msg[start + "unknown field `".len()..];
        if let Some(end) = rest.find('`') {
            return rest[..end].to_string();
        }
    }
    "<json>".to_string()
}

/// 从字节解析（严格 UTF-8；允许开头 UTF-8 BOM）。
pub fn parse_preset_bytes(bytes: &[u8], current_version: &str) -> Result<Preset, PresetError> {
    let text = std::str::from_utf8(bytes).map_err(|e| {
        PresetError::new(
            "<encoding>",
            format!(
                "预设文件不是合法 UTF-8 编码（第 {} 字节）: {}",
                e.valid_up_to(),
                e
            ),
        )
    })?;
    parse_preset_str(text.trim_start_matches('\u{feff}'), current_version)
}

/// 从文本解析并校验：未知字段（顶层与 rules 内）→ 必填缺失 → 反序列化 → 语义/边界/版本门槛。
pub fn parse_preset_str(text: &str, current_version: &str) -> Result<Preset, PresetError> {
    let val: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| PresetError::new("<json>", format!("JSON 解析失败: {}", e)))?;
    let obj = val
        .as_object()
        .ok_or_else(|| PresetError::new("<root>", "预设根必须为 JSON 对象"))?;
    // 1) 顶层未知字段
    for k in obj.keys() {
        if !TOP_LEVEL_KEYS.contains(&k.as_str()) {
            return Err(PresetError::new(k.clone(), format!("未知字段: {}", k)));
        }
    }
    // 2) 必填字段
    for req in REQUIRED_KEYS {
        if !obj.contains_key(req) {
            return Err(PresetError::new(req, format!("缺少必填字段: {}", req)));
        }
    }
    // 3) rules 白名单（只允许 CleanRules 字段，拒绝界面字段/分析参数）
    let rules_obj = obj
        .get("rules")
        .and_then(|r| r.as_object())
        .ok_or_else(|| PresetError::new("rules", "rules 必须为 JSON 对象"))?;
    for k in rules_obj.keys() {
        if !RULES_KEYS.contains(&k.as_str()) {
            return Err(PresetError::new(
                format!("rules.{}", k),
                format!("rules 中出现未知字段（预设只允许 CleanRules 字段，不含界面/分析参数）: rules.{}", k),
            ));
        }
    }
    // 4) 反序列化（name/description 结构、类型错误等）
    let preset: Preset = serde_json::from_value(val).map_err(|e| {
        PresetError::new(
            field_from_serde_error(&e),
            format!("字段类型/结构错误: {}", e),
        )
    })?;
    // 5) 语义校验
    preset.validate(current_version)?;
    Ok(preset)
}

impl Preset {
    pub fn validate(&self, current_version: &str) -> Result<(), PresetError> {
        if !is_valid_id(&self.id) {
            return Err(PresetError::new(
                "id",
                format!(
                    "id 必须为小写连字符形式（^[a-z0-9]+(-[a-z0-9]+)*$）: {}",
                    self.id
                ),
            ));
        }
        if self.name.zh.trim().is_empty() {
            return Err(PresetError::new("name.zh", "name.zh 不能为空"));
        }
        if self.name.en.trim().is_empty() {
            return Err(PresetError::new("name.en", "name.en 不能为空"));
        }
        if self.description.zh.trim().is_empty() {
            return Err(PresetError::new(
                "description.zh",
                "description.zh 不能为空",
            ));
        }
        if self.description.en.trim().is_empty() {
            return Err(PresetError::new(
                "description.en",
                "description.en 不能为空",
            ));
        }
        if parse_semver(&self.version).is_none() {
            return Err(PresetError::new(
                "version",
                format!("version 不是合法语义化版本: {}", self.version),
            ));
        }
        if parse_semver(&self.min_app_version).is_none() {
            return Err(PresetError::new(
                "minAppVersion",
                format!("minAppVersion 不是合法语义化版本: {}", self.min_app_version),
            ));
        }
        if let Some(std::cmp::Ordering::Greater) =
            compare_semver(&self.min_app_version, current_version)
        {
            return Err(PresetError::new(
                "minAppVersion",
                format!(
                    "预设要求最低应用版本 {}，当前应用版本为 {}，已拒绝加载",
                    self.min_app_version, current_version
                ),
            ));
        }
        if self.tags.iter().any(|t| t.trim().is_empty()) {
            return Err(PresetError::new("tags", "tags 不允许包含空字符串"));
        }
        // 数值边界与 CleanRules::normalize / Config::normalize 同源
        if !(0..=10).contains(&self.rules.keep_repeats) {
            return Err(PresetError::new(
                "rules.keep_repeats",
                format!(
                    "越界: keep_repeats 必须在 0..=10 之间，实际为 {}",
                    self.rules.keep_repeats
                ),
            ));
        }
        if !matches!(
            self.rules.target_encoding.as_str(),
            "" | "utf8nobom" | "utf8bom"
        ) {
            return Err(PresetError::new(
                "rules.target_encoding",
                format!(
                    "枚举非法: target_encoding 只允许 \"\" / utf8nobom / utf8bom，实际为 {}",
                    self.rules.target_encoding
                ),
            ));
        }
        if self.rules.symbols.iter().any(|s| s.trim().is_empty()) {
            return Err(PresetError::new(
                "rules.symbols",
                "symbols 不允许包含空字符串",
            ));
        }
        Ok(())
    }

    /// 规范化后的规则副本（与 GUI 配置加载同源）。
    pub fn normalized_rules(&self) -> CleanRules {
        let mut r = self.rules.clone();
        r.normalize();
        r
    }

    pub fn to_json_pretty(&self) -> Result<String, PresetError> {
        serde_json::to_string_pretty(self)
            .map_err(|e| PresetError::new("<json>", format!("序列化失败: {}", e)))
    }
}

/// 便捷构造（GUI 导出当前参数为预设时使用同一结构）。
pub fn build_preset(
    id: &str,
    name: LocalizedText,
    description: LocalizedText,
    version: &str,
    author: &str,
    license: &str,
    min_app_version: &str,
    tags: Vec<String>,
    rules: CleanRules,
    notes: Option<String>,
) -> Preset {
    Preset {
        schema: Some("https://example.invalid/srtkiller/srtpreset.schema.json".to_string()),
        id: id.to_string(),
        name,
        description,
        version: version.to_string(),
        author: author.to_string(),
        license: license.to_string(),
        min_app_version: min_app_version.to_string(),
        tags,
        rules,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CUR: &str = "0.12.0";

    fn valid_json() -> String {
        r#"{
          "$schema": "https://example.invalid/srtkiller/srtpreset.schema.json",
          "id": "asr-repeat",
          "name": {"zh": "ASR 复读清理", "en": "ASR repeat cleanup"},
          "description": {"zh": "测试", "en": "test description"},
          "version": "1.0.0",
          "author": "YongHe",
          "license": "MIT",
          "minAppVersion": "0.12.0",
          "tags": ["asr", "srt"],
          "rules": {
            "exact": true,
            "time_overlap": false,
            "consecutive": true,
            "char_repeat": true,
            "symbols_enabled": true,
            "symbols": [],
            "append_spaces": true,
            "keep_repeats": 2,
            "keep_bom": true,
            "force_utf8_no_bom": true,
            "target_encoding": "",
            "recursive": true
          }
        }"#
        .to_string()
    }

    #[test]
    fn valid_and_roundtrip() {
        let p = parse_preset_str(&valid_json(), CUR).unwrap();
        assert_eq!(p.id, "asr-repeat");
        assert!(!p.rules.time_overlap);
        assert_eq!(p.rules.keep_repeats, 2);
        assert_eq!(p.normalized_rules(), p.rules);
        let text = p.to_json_pretty().unwrap();
        let p2 = parse_preset_str(&text, CUR).unwrap();
        assert_eq!(p, p2);
        // UTF-8 BOM 可接受
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(valid_json().as_bytes());
        assert!(parse_preset_bytes(&bytes, CUR).is_ok());
    }

    #[test]
    fn invalid_encoding_and_json() {
        let e1 = parse_preset_bytes(&[0xFF, 0xFE, 0x00, 0x7B], CUR).unwrap_err();
        assert_eq!(e1.field, "<encoding>");
        let e2 = parse_preset_bytes(&[0x7B, 0xFF, 0xFE], CUR).unwrap_err();
        assert_eq!(e2.field, "<encoding>");
        let e3 = parse_preset_str("{not json", CUR).unwrap_err();
        assert_eq!(e3.field, "<json>");
        let e4 = parse_preset_str("[1,2,3]", CUR).unwrap_err();
        assert_eq!(e4.field, "<root>");
    }

    #[test]
    fn unknown_fields_top_and_rules() {
        let v: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        for bad in ["uiMode", "foo"] {
            let mut o = v.clone();
            o.as_object_mut()
                .unwrap()
                .insert(bad.to_string(), serde_json::json!(1));
            let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
            assert_eq!(e.field, bad);
        }
        for bad in ["analysis_concurrency", "ui_scale", "keepRepeatsX"] {
            let mut o = v.clone();
            o["rules"]
                .as_object_mut()
                .unwrap()
                .insert(bad.to_string(), serde_json::json!(1));
            let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
            assert_eq!(e.field, format!("rules.{}", bad));
        }
        let mut o = v.clone();
        o["name"]
            .as_object_mut()
            .unwrap()
            .insert("extra".to_string(), serde_json::json!("x"));
        assert!(parse_preset_str(&o.to_string(), CUR).is_err());
    }

    #[test]
    fn bounds_and_enums_match_config_normalize() {
        let v: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        for bad in [-1i64, 11, 99] {
            let mut o = v.clone();
            o["rules"]["keep_repeats"] = serde_json::json!(bad);
            let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
            assert_eq!(e.field, "rules.keep_repeats");
        }
        for bad in ["utf16", "UTF8", "bom"] {
            let mut o = v.clone();
            o["rules"]["target_encoding"] = serde_json::json!(bad);
            let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
            assert_eq!(e.field, "rules.target_encoding");
        }
        let mut o = v.clone();
        o["rules"]["symbols"] = serde_json::json!(["★", " "]);
        let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
        assert_eq!(e.field, "rules.symbols");
    }

    #[test]
    fn min_app_version_gate() {
        let v: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        let mut high = v.clone();
        high["minAppVersion"] = serde_json::json!("0.13.0");
        let e = parse_preset_str(&high.to_string(), CUR).unwrap_err();
        assert_eq!(e.field, "minAppVersion");
        assert!(e.message.contains("0.13.0") && e.message.contains("0.12.0"));
        let mut high_major = v.clone();
        high_major["minAppVersion"] = serde_json::json!("99.0.0");
        assert_eq!(
            parse_preset_str(&high_major.to_string(), CUR)
                .unwrap_err()
                .field,
            "minAppVersion"
        );
        let mut low = v.clone();
        low["minAppVersion"] = serde_json::json!("0.11.0");
        assert!(parse_preset_str(&low.to_string(), CUR).is_ok());
        let mut bad = v.clone();
        bad["minAppVersion"] = serde_json::json!("v0.12");
        assert_eq!(
            parse_preset_str(&bad.to_string(), CUR).unwrap_err().field,
            "minAppVersion"
        );
    }

    #[test]
    fn id_version_name_and_required_fields() {
        let v: serde_json::Value = serde_json::from_str(&valid_json()).unwrap();
        for bad in ["ASR", "asr_repeat", "-asr", "asr-", "asr--repeat", ""] {
            let mut o = v.clone();
            o["id"] = serde_json::json!(bad);
            let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
            assert_eq!(e.field, "id", "bad id: {}", bad);
        }
        for bad in ["1.0", "v1.0.0", "1.0.0.0", "abc"] {
            let mut o = v.clone();
            o["version"] = serde_json::json!(bad);
            assert_eq!(
                parse_preset_str(&o.to_string(), CUR).unwrap_err().field,
                "version"
            );
        }
        let mut o = v.clone();
        o["name"]["zh"] = serde_json::json!("   ");
        assert_eq!(
            parse_preset_str(&o.to_string(), CUR).unwrap_err().field,
            "name.zh"
        );
        // 缺必填（≥2 例）
        for miss in ["id", "rules", "name", "tags"] {
            let mut o = v.clone();
            o.as_object_mut().unwrap().remove(miss);
            let e = parse_preset_str(&o.to_string(), CUR).unwrap_err();
            assert_eq!(e.field, miss);
        }
    }

    #[test]
    fn semver_compare_basics() {
        use std::cmp::Ordering;
        assert_eq!(compare_semver("0.12.0", "0.12.0"), Some(Ordering::Equal));
        assert_eq!(compare_semver("0.13.0", "0.12.0"), Some(Ordering::Greater));
        assert_eq!(compare_semver("0.11.9", "0.12.0"), Some(Ordering::Less));
        assert_eq!(compare_semver("1.0.0", "0.12.0"), Some(Ordering::Greater));
        assert_eq!(
            compare_semver("0.12.0-beta", "0.12.0"),
            Some(Ordering::Less)
        );
        assert_eq!(compare_semver("bad", "0.12.0"), None);
    }
}
