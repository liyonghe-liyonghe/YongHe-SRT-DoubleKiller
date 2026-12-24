//! 清理规则（CleanRules）：从 GUI 配置中拆出的纯清理参数，CLI 与 GUI 共用同一份定义与默认值。
use crate::encoding::EncodeOptions;
use crate::process::{ProcessConfig, Review};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CleanRules {
    pub exact: bool,
    pub time_overlap: bool,
    pub consecutive: bool,
    pub char_repeat: bool,
    pub symbols_enabled: bool,
    pub symbols: Vec<String>,
    pub append_spaces: bool,
    pub keep_repeats: i64,
    pub keep_bom: bool,
    pub force_utf8_no_bom: bool,
    pub target_encoding: String,
    pub recursive: bool,
}

impl Default for CleanRules {
    fn default() -> Self {
        Self {
            exact: true,
            time_overlap: true,
            consecutive: true,
            char_repeat: true,
            symbols_enabled: true,
            symbols: Vec::new(),
            append_spaces: true,
            keep_repeats: 2,
            keep_bom: true,
            force_utf8_no_bom: true,
            target_encoding: String::new(),
            recursive: true,
        }
    }
}

impl CleanRules {
    /// 校验并修复越界/非法值（与 GUI Config::normalize 同源口径），返回修复项说明。
    pub fn normalize(&mut self) -> Vec<String> {
        let mut repairs: Vec<String> = Vec::new();
        if !(0..=10).contains(&self.keep_repeats) {
            let tag = if self.keep_repeats < 0 {
                "below_min"
            } else {
                "above_max"
            };
            repairs.push(format!("keep_repeats({})", tag));
            self.keep_repeats = self.keep_repeats.clamp(0, 10);
        }
        if !matches!(self.target_encoding.as_str(), "" | "utf8nobom" | "utf8bom") {
            repairs.push("target_encoding(enum_invalid)".into());
            self.target_encoding = String::new();
        }
        let mut seen = std::collections::HashSet::new();
        let mut symbols: Vec<String> = Vec::new();
        for s in self.symbols.drain(..) {
            let t = s.trim().to_string();
            if !t.is_empty() && seen.insert(t.clone()) {
                symbols.push(t);
            }
        }
        self.symbols = symbols;
        repairs
    }

    /// 严格校验（CLI 参数/预设文件校验用）：越界即报错，不静默修复。
    pub fn validate(&self) -> Result<(), String> {
        if !(0..=10).contains(&self.keep_repeats) {
            return Err(format!(
                "keep_repeats 必须在 0..=10 之间，实际为 {}",
                self.keep_repeats
            ));
        }
        if !matches!(self.target_encoding.as_str(), "" | "utf8nobom" | "utf8bom") {
            return Err(format!(
                "target_encoding 非法（允许 \"\" / utf8nobom / utf8bom）：{}",
                self.target_encoding
            ));
        }
        Ok(())
    }

    pub fn process_config(&self) -> ProcessConfig {
        ProcessConfig {
            symbols_enabled: self.symbols_enabled,
            symbols: self.symbols.clone(),
            append_spaces: self.append_spaces,
            char_repeat: self.char_repeat,
            keep_repeats: self.keep_repeats as i32,
            review: HashMap::new(),
        }
    }

    pub fn process_config_with_review(&self, review: HashMap<usize, Review>) -> ProcessConfig {
        let mut pc = self.process_config();
        pc.review = review;
        pc
    }

    pub fn encode_options<'a>(&'a self, orig_encoding: &'a str) -> EncodeOptions<'a> {
        EncodeOptions {
            target_encoding: &self.target_encoding,
            orig_encoding,
            keep_bom: self.keep_bom,
            force_utf8_no_bom: self.force_utf8_no_bom,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_gui() {
        let r = CleanRules::default();
        assert!(r.exact && r.time_overlap && r.consecutive && r.char_repeat);
        assert!(r.symbols_enabled && r.append_spaces && r.keep_bom && r.force_utf8_no_bom);
        assert_eq!(r.keep_repeats, 2);
        assert_eq!(r.target_encoding, "");
        assert!(r.recursive);
        assert!(r.symbols.is_empty());
    }

    #[test]
    fn normalize_and_validate_bounds() {
        let mut r = CleanRules::default();
        r.keep_repeats = 77;
        r.target_encoding = "bad".into();
        r.symbols = vec![" ★ ".into(), "★".into(), "".into()];
        let repairs = r.normalize();
        assert_eq!(r.keep_repeats, 10);
        assert_eq!(r.target_encoding, "");
        assert_eq!(r.symbols, vec!["★".to_string()]);
        assert_eq!(repairs.len(), 2);
        r.keep_repeats = -1;
        assert!(r.validate().is_err());
        r.keep_repeats = 2;
        assert!(r.validate().is_ok());
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn process_config_and_encode_options_mirror_fields() {
        let mut r = CleanRules::default();
        r.symbols = vec!["★".into()];
        r.keep_repeats = 1;
        r.append_spaces = false;
        let pc = r.process_config();
        assert_eq!(pc.keep_repeats, 1);
        assert_eq!(pc.symbols, vec!["★".to_string()]);
        assert!(!pc.append_spaces);
        assert!(pc.review.is_empty());
        let eo = r.encode_options("UTF-8-BOM");
        assert_eq!(eo.orig_encoding, "UTF-8-BOM");
        assert!(eo.force_utf8_no_bom);
        r.keep_repeats = 3;
        let pc2 = r.process_config_with_review(HashMap::from([(0, Review::Rejected)]));
        assert_eq!(pc2.keep_repeats, 3);
        assert_eq!(pc2.review.get(&0), Some(&Review::Rejected));
    }

    #[test]
    fn serialize_flat_shape_and_partial_deserialize_defaults() {
        let v = serde_json::to_value(CleanRules::default()).unwrap();
        assert_eq!(v["keep_repeats"], 2);
        assert!(v["exact"].as_bool().unwrap());
        assert!(v.get("rules").is_none());
        let parsed: CleanRules =
            serde_json::from_str(r#"{"keep_repeats":1,"time_overlap":false}"#).unwrap();
        assert_eq!(parsed.keep_repeats, 1);
        assert!(!parsed.time_overlap);
        assert!(parsed.char_repeat && parsed.append_spaces);
    }
}
