// 场景预设（规则包）前端支持：内置预设来自仓库 presets/*.srtpreset.json（构建期 JSON 导入，单一真源），
// 校验逻辑与 Rust srtkiller-core::preset 同口径（字段定位、边界、minAppVersion 门槛）。
import safeClean from "../presets/safe-clean.srtpreset.json";
import asrRepeat from "../presets/asr-repeat.srtpreset.json";
import bilingualMerge from "../presets/bilingual-merge.srtpreset.json";
import shortDrama from "../presets/short-drama.srtpreset.json";
import { APP_VERSION, I18N } from "./i18n";
import type { Config, Preset, PresetError, PresetLoadResult, PresetRules } from "./api";

export const BUILTIN_PRESETS: Preset[] = [
  safeClean as unknown as Preset,
  asrRepeat as unknown as Preset,
  bilingualMerge as unknown as Preset,
  shortDrama as unknown as Preset,
];

/** CleanRules 默认值（与 Rust CleanRules::default / GUI 默认 Config 一致） */
export const DEFAULT_CLEAN_RULES: PresetRules = {
  exact: true,
  time_overlap: true,
  consecutive: true,
  char_repeat: true,
  symbols_enabled: true,
  symbols: [],
  append_spaces: true,
  keep_repeats: 2,
  keep_bom: true,
  force_utf8_no_bom: true,
  target_encoding: "",
  recursive: true,
};

export const RULE_FIELDS: (keyof PresetRules)[] = [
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

const TOP_KEYS = ["$schema", "id", "name", "description", "version", "author", "license", "minAppVersion", "tags", "rules", "notes"];
const REQUIRED_KEYS = ["id", "name", "description", "version", "author", "license", "minAppVersion", "tags", "rules"];

export function getPreset(id: string | null | undefined): Preset | undefined {
  if (!id) return undefined;
  return BUILTIN_PRESETS.find((p) => p.id === id);
}

export function presetName(p: Preset): string {
  return I18N.lang.startsWith("zh") ? p.name.zh : p.name.en;
}

export function presetDescription(p: Preset): string {
  return I18N.lang.startsWith("zh") ? p.description.zh : p.description.en;
}

export function applyRulesToConfig(cfg: Config, rules: PresetRules): void {
  cfg.exact = rules.exact;
  cfg.time_overlap = rules.time_overlap;
  cfg.consecutive = rules.consecutive;
  cfg.char_repeat = rules.char_repeat;
  cfg.symbols_enabled = rules.symbols_enabled;
  cfg.symbols = Array.isArray(rules.symbols) ? rules.symbols.slice() : [];
  cfg.append_spaces = rules.append_spaces;
  cfg.keep_repeats = rules.keep_repeats;
  cfg.keep_bom = rules.keep_bom;
  cfg.force_utf8_no_bom = rules.force_utf8_no_bom;
  cfg.target_encoding = rules.target_encoding;
  cfg.recursive = rules.recursive;
}

export function extractRulesFromConfig(cfg: Config): PresetRules {
  return {
    exact: !!cfg.exact,
    time_overlap: !!cfg.time_overlap,
    consecutive: !!cfg.consecutive,
    char_repeat: !!cfg.char_repeat,
    symbols_enabled: !!cfg.symbols_enabled,
    symbols: Array.isArray(cfg.symbols) ? cfg.symbols.slice() : [],
    append_spaces: !!cfg.append_spaces,
    keep_repeats: cfg.keep_repeats,
    keep_bom: !!cfg.keep_bom,
    force_utf8_no_bom: !!cfg.force_utf8_no_bom,
    target_encoding: cfg.target_encoding || "",
    recursive: !!cfg.recursive,
  };
}

export interface RuleDiffRow {
  field: string;
  preset: string;
  current: string;
}

export function rulesDiff(base: PresetRules, cfg: Config): RuleDiffRow[] {
  const cur = extractRulesFromConfig(cfg);
  const rows: RuleDiffRow[] = [];
  for (const f of RULE_FIELDS) {
    const a = JSON.stringify(base[f]);
    const b = JSON.stringify(cur[f]);
    if (a !== b) rows.push({ field: f, preset: a, current: b });
  }
  return rows;
}

function isSemver(v: string): boolean {
  return /^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?(\+[0-9A-Za-z.-]+)?$/.test(v.trim());
}

function coreVersion(v: string): number[] | null {
  const m = /^(\d+)\.(\d+)\.(\d+)/.exec(v.trim());
  if (!m) return null;
  return [parseInt(m[1], 10), parseInt(m[2], 10), parseInt(m[3], 10)];
}

export function compareSemver(a: string, b: string): number | null {
  const pa = coreVersion(a);
  const pb = coreVersion(b);
  if (!pa || !pb) return null;
  for (let i = 0; i < 3; i++) {
    if (pa[i] !== pb[i]) return pa[i] > pb[i] ? 1 : -1;
  }
  const preA = a.includes("-");
  const preB = b.includes("-");
  if (preA !== preB) return preA ? -1 : 1;
  return 0;
}

export function validatePresetObject(obj: unknown, currentVersion = APP_VERSION): PresetLoadResult {
  const fail = (field: string, message: string): PresetLoadResult => ({
    ok: false,
    preset: null,
    error: { field, message } as PresetError,
  });
  if (typeof obj !== "object" || obj === null || Array.isArray(obj)) {
    return fail("<root>", "预设根必须为 JSON 对象");
  }
  const root = obj as Record<string, unknown>;
  for (const k of Object.keys(root)) {
    if (!TOP_KEYS.includes(k)) return fail(k, `未知字段: ${k}`);
  }
  for (const req of REQUIRED_KEYS) {
    if (!(req in root)) return fail(req, `缺少必填字段: ${req}`);
  }
  const rules = root["rules"];
  if (typeof rules !== "object" || rules === null || Array.isArray(rules)) {
    return fail("rules", "rules 必须为 JSON 对象");
  }
  for (const k of Object.keys(rules as Record<string, unknown>)) {
    if (!(RULE_FIELDS as string[]).includes(k)) {
      return fail(`rules.${k}`, `rules 中出现未知字段（预设只允许 CleanRules 字段，不含界面/分析参数）: rules.${k}`);
    }
  }
  const id = root["id"];
  if (typeof id !== "string" || !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(id)) {
    return fail("id", `id 必须为小写连字符形式（^[a-z0-9]+(-[a-z0-9]+)*$）: ${String(id)}`);
  }
  for (const key of ["name", "description"] as const) {
    const val = root[key];
    if (typeof val !== "object" || val === null || Array.isArray(val)) {
      return fail(key, `${key} 必须为 {zh, en} 对象`);
    }
    const loc = val as Record<string, unknown>;
    for (const lk of Object.keys(loc)) {
      if (lk !== "zh" && lk !== "en") return fail(`${key}.${lk}`, `未知字段: ${key}.${lk}`);
    }
    for (const lang of ["zh", "en"]) {
      if (typeof loc[lang] !== "string" || !(loc[lang] as string).trim()) {
        return fail(`${key}.${lang}`, `${key}.${lang} 不能为空`);
      }
    }
  }
  for (const f of ["version", "minAppVersion"]) {
    const val = root[f];
    if (typeof val !== "string" || !isSemver(val)) {
      return fail(f, `${f} 不是合法语义化版本: ${String(val)}`);
    }
  }
  const cmp = compareSemver(root["minAppVersion"] as string, currentVersion);
  if (cmp !== null && cmp > 0) {
    return fail("minAppVersion", `预设要求最低应用版本 ${root["minAppVersion"]}，当前应用版本为 ${currentVersion}，已拒绝加载`);
  }
  const tags = root["tags"];
  if (!Array.isArray(tags) || tags.some((t) => typeof t !== "string" || !t.trim())) {
    return fail("tags", "tags 必须为非空字符串数组");
  }
  for (const f of ["author", "license"] as const) {
    if (typeof root[f] !== "string" || !(root[f] as string).trim()) return fail(f, `${f} 不能为空`);
  }
  const r = rules as Record<string, unknown>;
  const kr = r["keep_repeats"];
  if (typeof kr !== "number" || !Number.isInteger(kr) || kr < 0 || kr > 10) {
    return fail("rules.keep_repeats", `越界: keep_repeats 必须在 0..=10 之间，实际为 ${String(kr)}`);
  }
  const enc = r["target_encoding"];
  if (typeof enc !== "string" || !["", "utf8nobom", "utf8bom"].includes(enc)) {
    return fail("rules.target_encoding", `枚举非法: target_encoding 只允许 "" / utf8nobom / utf8bom，实际为 ${String(enc)}`);
  }
  if (r["symbols"] !== undefined) {
    const syms = r["symbols"];
    if (!Array.isArray(syms) || syms.some((s) => typeof s !== "string" || !s.trim())) {
      return fail("rules.symbols", "symbols 必须为非空字符串数组");
    }
  }
  const merged: PresetRules = { ...DEFAULT_CLEAN_RULES, ...(r as Partial<PresetRules>) };
  const preset: Preset = {
    $schema: typeof root["$schema"] === "string" ? (root["$schema"] as string) : undefined,
    id: id as string,
    name: root["name"] as Preset["name"],
    description: root["description"] as Preset["description"],
    version: root["version"] as string,
    author: root["author"] as string,
    license: root["license"] as string,
    minAppVersion: root["minAppVersion"] as string,
    tags: (tags as string[]).slice(),
    rules: merged,
    notes: typeof root["notes"] === "string" ? (root["notes"] as string) : undefined,
  };
  return { ok: true, preset, error: null };
}

export function parsePresetText(text: string, currentVersion = APP_VERSION): PresetLoadResult {
  let obj: unknown;
  try {
    obj = JSON.parse(text.replace(/^\uFEFF/, ""));
  } catch (e) {
    return { ok: false, preset: null, error: { field: "<json>", message: `JSON 解析失败: ${String(e)}` } };
  }
  return validatePresetObject(obj, currentVersion);
}

/** GUI“导出当前为预设”：只导出 CleanRules 字段（与 CLI `presets validate` 同一校验口径）。 */
export function buildExportPreset(cfg: Config): Preset {
  return {
    $schema: "../schema/srtpreset.schema.json",
    id: "custom-export",
    name: { zh: "当前规则导出", en: "Exported current rules" },
    description: {
      zh: "由 GUI 导出当前清理规则生成的预设（仅含 CleanRules 字段）。",
      en: "Preset exported from the current GUI cleaning rules (CleanRules fields only).",
    },
    version: "1.0.0",
    author: "YongHe",
    license: "MIT",
    minAppVersion: APP_VERSION,
    tags: ["custom"],
    rules: extractRulesFromConfig(cfg),
    notes: "GUI export",
  };
}
