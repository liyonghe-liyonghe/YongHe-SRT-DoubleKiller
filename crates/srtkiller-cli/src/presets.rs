//! 内置预设（编译期内嵌，与仓库 presets/*.srtpreset.json 同源）+ 外部预设文件解析。
use srtkiller_core::preset::{parse_preset_bytes, parse_preset_str, Preset, PresetError};
use std::fs;
use std::path::Path;

pub const BUILTIN_IDS: [&str; 4] = ["safe-clean", "asr-repeat", "bilingual-merge", "short-drama"];

const BUILTIN_JSON: [(&str, &str); 4] = [
    (
        "safe-clean",
        include_str!("../../../presets/safe-clean.srtpreset.json"),
    ),
    (
        "asr-repeat",
        include_str!("../../../presets/asr-repeat.srtpreset.json"),
    ),
    (
        "bilingual-merge",
        include_str!("../../../presets/bilingual-merge.srtpreset.json"),
    ),
    (
        "short-drama",
        include_str!("../../../presets/short-drama.srtpreset.json"),
    ),
];

pub fn builtin_preset(id: &str, current_version: &str) -> Option<Result<Preset, PresetError>> {
    BUILTIN_JSON
        .iter()
        .find(|(pid, _)| *pid == id)
        .map(|(_, text)| parse_preset_str(text.trim_end_matches('\n'), current_version))
}

/// 解析 `<名称|文件>`：内置 id 优先；否则按文件路径读取 `.srtpreset.json`。
pub fn resolve_preset(spec: &str, current_version: &str) -> Result<Preset, PresetError> {
    if let Some(res) = builtin_preset(spec, current_version) {
        return res;
    }
    let p = Path::new(spec);
    if !p.is_file() {
        return Err(PresetError::new(
            "preset",
            format!(
                "未知预设或预设文件不存在: {}（内置: {}；或提供 *.srtpreset.json 文件路径）",
                spec,
                BUILTIN_IDS.join(", ")
            ),
        ));
    }
    let bytes = fs::read(p).map_err(|e| {
        PresetError::new("<file>", format!("读取预设文件失败 {}: {}", p.display(), e))
    })?;
    parse_preset_bytes(&bytes, current_version)
}

/// `presets show`：返回可打印文本（default 打印 CleanRules 默认值；其余打印预设 JSON）。
pub fn show_preset(spec: &str, current_version: &str) -> Result<String, PresetError> {
    if spec == "default" {
        let rules = srtkiller_core::rules::CleanRules::default();
        return serde_json::to_string_pretty(&rules)
            .map_err(|e| PresetError::new("<json>", format!("序列化失败: {}", e)));
    }
    let preset = resolve_preset(spec, current_version)?;
    preset.to_json_pretty()
}
