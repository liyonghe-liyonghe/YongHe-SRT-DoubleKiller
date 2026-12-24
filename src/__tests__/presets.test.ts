import { describe, expect, it } from "vitest";
import {
  applyRulesToConfig,
  buildExportPreset,
  compareSemver,
  extractRulesFromConfig,
  getPreset,
  parsePresetText,
  rulesDiff,
  validatePresetObject,
  BUILTIN_PRESETS,
  DEFAULT_CLEAN_RULES,
} from "../presets";
import type { Config } from "../api";
import { APP_VERSION } from "../i18n";

function baseConfig(): Config {
  return {
    schema_version: "3.0.0",
    active_preset: "",
    ...DEFAULT_CLEAN_RULES,
    analysis_concurrency: 3,
    analyze_limit: 0,
    diff_strategy: "char",
    render_ass: true,
    sync_scroll: true,
    show_diff_only: true,
    ui_mode: "normal",
    group_strategy: "dir",
    adv_collapsed: true,
    pv_set_collapsed: true,
    ui_scale: 1,
    theme: "dark",
    lang: "zh-CN",
    col_widths: {},
    col_wrap: {},
    dir_item_width: 0,
    dir_item_wrap: false,
    split_left_pct: 0,
    split_right_pct: 0,
    dirs: [],
    fmt_filters: {},
  } as unknown as Config;
}

describe("preset schema validation (TS, 与 Rust 同口径)", () => {
  it("内置 4 个预设全部通过校验", () => {
    for (const p of BUILTIN_PRESETS) {
      const res = validatePresetObject(p, APP_VERSION);
      expect(res.ok, p.id + " 应通过").toBe(true);
      expect(res.preset?.id).toBe(p.id);
    }
  });
  it("未知顶层字段与 rules 内界面字段被拒绝并定位字段", () => {
    const p = JSON.parse(JSON.stringify(BUILTIN_PRESETS[1]));
    p.uiMode = "advanced";
    expect(validatePresetObject(p, APP_VERSION)).toMatchObject({ ok: false, error: { field: "uiMode" } });
    const p2 = JSON.parse(JSON.stringify(BUILTIN_PRESETS[1]));
    p2.rules.analysis_concurrency = 4;
    expect(validatePresetObject(p2, APP_VERSION)).toMatchObject({ ok: false, error: { field: "rules.analysis_concurrency" } });
  });
  it("越界 keep_repeats 与非法 target_encoding 被拒绝", () => {
    const p = JSON.parse(JSON.stringify(BUILTIN_PRESETS[0]));
    p.rules.keep_repeats = 11;
    expect(validatePresetObject(p, APP_VERSION)).toMatchObject({ ok: false, error: { field: "rules.keep_repeats" } });
    const p2 = JSON.parse(JSON.stringify(BUILTIN_PRESETS[0]));
    p2.rules.target_encoding = "utf16";
    expect(validatePresetObject(p2, APP_VERSION)).toMatchObject({ ok: false, error: { field: "rules.target_encoding" } });
  });
  it("minAppVersion 高于当前版本拒绝加载；缺必填字段定位字段；非法 JSON 报 <json>", () => {
    const p = JSON.parse(JSON.stringify(BUILTIN_PRESETS[1]));
    p.minAppVersion = "9.9.9";
    expect(validatePresetObject(p, APP_VERSION)).toMatchObject({ ok: false, error: { field: "minAppVersion" } });
    const p2 = JSON.parse(JSON.stringify(BUILTIN_PRESETS[1]));
    delete p2.tags;
    expect(validatePresetObject(p2, APP_VERSION)).toMatchObject({ ok: false, error: { field: "tags" } });
    expect(parsePresetText("{bad", APP_VERSION)).toMatchObject({ ok: false, error: { field: "<json>" } });
  });
  it("语义化版本比较", () => {
    expect(compareSemver("0.13.0", "0.13.0")).toBe(0);
    expect(compareSemver("0.14.0", "0.13.0")).toBe(1);
    expect(compareSemver("0.12.9", "0.13.0")).toBe(-1);
    expect(compareSemver("bad", "0.13.0")).toBeNull();
  });
});

describe("preset 应用 / 导出 / 差异", () => {
  it("应用内置预设写入 12 项 CleanRules 字段且不触碰界面字段", () => {
    const cfg = baseConfig();
    const p = getPreset("asr-repeat")!;
    applyRulesToConfig(cfg, p.rules);
    expect(cfg.time_overlap).toBe(false);
    expect(cfg.keep_repeats).toBe(2);
    expect(cfg.theme).toBe("dark");
    expect(extractRulesFromConfig(cfg)).toEqual(p.rules);
  });
  it("rulesDiff 仅列出差异字段", () => {
    const cfg = baseConfig();
    const p = getPreset("short-drama")!;
    applyRulesToConfig(cfg, p.rules);
    expect(rulesDiff(p.rules, cfg)).toEqual([]);
    cfg.keep_repeats = 1;
    cfg.append_spaces = false;
    const diff = rulesDiff(p.rules, cfg).map((r) => r.field);
    expect(diff).toEqual(["append_spaces", "keep_repeats"]);
  });
  it("GUI 导出预设可被同一校验口径接受（往返一致）", () => {
    const cfg = baseConfig();
    applyRulesToConfig(cfg, getPreset("bilingual-merge")!.rules);
    const exported = buildExportPreset(cfg);
    const res = validatePresetObject(exported, APP_VERSION);
    expect(res.ok).toBe(true);
    expect(res.preset?.rules).toEqual(getPreset("bilingual-merge")!.rules);
    const again = parsePresetText(JSON.stringify(exported), APP_VERSION);
    expect(again.ok).toBe(true);
  });
});
