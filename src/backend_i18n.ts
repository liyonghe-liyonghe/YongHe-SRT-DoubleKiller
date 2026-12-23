// 后端消息本地化层：将 Rust 后端返回的中文固定文案 / 模板转换为当前界面语言。
// 交互类消息（toast / 错误 / 失败原因 / 状态等）走 15 语种词典；
// 原始诊断日志（后端 log_line / 自检结果等）仅提供英语版本，非中文界面统一回退英语诊断文案。
import { I18N, t } from "./i18n";

type Rule = { re: RegExp; key: string; vars?: string[] };

function escRe(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

// 由 zh-CN 模板生成正则：把 {x} 等占位符替换为捕获组，其余字面量转义
function rule(zhTemplate: string, key: string, vars?: string[]): Rule {
  const parts = zhTemplate.split(/\{[a-zA-Z0-9_]+\}/g).map(escRe);
  return { re: new RegExp("^" + parts.join("(.*?)") + "$", "s"), key, vars };
}

// 固定文案（整串精确匹配，走 15 语种词典）
const EXACT: Record<string, string> = {
  "请先添加目录": "toast.needDir",
  "没有可分析的文件": "toast.noAnalyzable",
  "任务不存在或已结束": "be.taskGone",
  "文件索引无效": "be.indexInvalid",
  "请先选择文件": "toast.needSelect",
  "缺少文件选择信息": "be.missingSel",
  "无法继续：未知操作类型": "be.unknownOp",
  "已放弃未完成任务": "batch.recoveryDiscarded",
  "所有设置已恢复为默认值": "cfg.resetDoneToast",
  "已恢复上一版配置": "cfg.restoredToast",
  "暂无批量操作报告": "be.noBatchReport",
  "无可用配置备份": "cfg.noBackup",
  "文件已不存在": "be.fileGone",
  "没有可撤销的操作": "be.undoNone",
  "撤销已过期(>30分钟)": "be.undoExpired",
  "没有可重做的操作": "be.redoNone",
  "原文件不存在，无法重做重命名": "be.redoRenameSrcGone",
  "目标路径已存在，无法重做重命名": "be.redoRenameDstExists",
  "重做成功": "be.redoDone",
  "重做失败": "be.redoFail",
  "文件名非法（含非法字符/保留名/结尾空格）": "be.badFilename",
  "目标文件已存在": "be.destExists",
  "备份失败": "be.backupFail",
  "生成副本失败（读取或写入异常）": "be.copyFailReason",
  "覆盖失败（读取、备份或写入异常）": "be.overwriteFailReason",
  "批量操作已停止，进度已保存": "batch.stoppedCopy",
  "批量覆盖已停止，进度已保存": "batch.stoppedOverwrite",
  "批量另存副本中...": "progress.batchCopy",
  "批量覆盖中...": "progress.batchOverwrite",
  "清理字幕备份中...": "progress.cleaning",
  "批量另存副本": "action.saveCopy",
  "批量覆盖原文件": "action.overwrite",
  "另存副本": "be.opCopyShort",
  "覆盖原文件": "be.opOverwriteShort",
  "恢复自动处理": "be.reviewRestore",
  "接受修改": "be.reviewAccept",
  "拒绝修改（保留原文）": "be.reviewReject",
  "文件超过 50MB，已跳过分析": "be.over50mb",
  "副本状态读取失败": "be.copyStatFail",
  "索引无效": "be.indexInvalidShort",
  "文件列表哈希不一致，可能有文件被增删或重命名": "be.hashMismatch",
  "原路径已存在文件": "be.conflictOrigExists",
  "成功": "batch.ok",
  "失败": "batch.fail",
  "跳过": "batch.skip",
  "配置校验修复": "be.cfgRepairs",
  "配置已加载": "be.cfgLoaded",
};

const TEMPLATES: Rule[] = [
  rule("文件索引无效: {idx}", "be.indexInvalidArg", ["idx"]),
  rule("批量报告已导出: {path}", "batch.reportExportedLog", ["path"]),
  rule("配置保存失败: {msg}", "log.configSaveFail", ["msg"]),
  rule("配置已保存（含 {n} 个符号）", "cfg.saved", ["n"]),
  rule("配置已导出: {path}（含 {n} 个符号）", "be.cfgExported", ["path", "n"]),
  rule("配置已导入并持久化（符号: {n} 个）", "be.cfgImported", ["n"]),
  rule("日志已导出: {path}", "log.exportDone", ["path"]),
  rule("读取符号文件失败: {msg}", "be.symbolReadFail", ["msg"]),
  rule("导出失败: {msg}", "toast.exportFail", ["msg"]),
  rule("符号导入完成: 新增 {added} 个，跳过已存在 {dup} 个（来源 {path}）", "be.symbolsImported", ["added", "dup", "path"]),
  rule("符号列表已导出: {path}（{n} 个）", "be.symbolsExported", ["path", "n"]),
  rule("Unicode 区块导入完成: 选择 {blocks} 个区块，新增 {added} 个符号，跳过已存在 {dup} 个", "be.blocksImported", ["blocks", "added", "dup"]),
  rule("清理失败: {path} ({err})", "be.cleanFail", ["path", "err"]),
  rule("备份清理完成: 成功 {ok} 个", "toast.cleanDone", ["ok"]),
  rule("打开失败: {err}", "be.openFail", ["err"]),
  rule("打开文件夹失败: {err}", "toast.openFolderFail", ["err"]),
  rule("索引越界或文件不存在(索引{idx})", "be.indexOutOfRange", ["idx"]),
  rule("写入失败({enc}): {path} ({err})", "be.writeFailEnc", ["enc", "path", "err"]),
  rule("写入失败: {path} ({err})", "be.writeFail", ["path", "err"]),
  rule("副本写入失败: {err}", "be.copyWriteFail", ["err"]),
  rule("覆盖写入失败: {err}", "be.overwriteWriteFail", ["err"]),
  rule("读取/解析失败: {msg}", "be.readParseFail", ["msg"]),
  rule("文件读取失败: {path} ({err})", "be.fileReadFail", ["path", "err"]),
  rule("重命名失败: {err}", "be.renameFail", ["err"]),
  rule("配置写入失败: {err}", "be.cfgWriteFail", ["err"]),
  rule("读取配置失败: {err}", "be.cfgReadFail", ["err"]),
  rule("配置解析失败: {err}", "be.cfgParseFail", ["err"]),
  rule("备份配置解析失败: {err}", "be.backupParseFailArg", ["err"]),
  rule("已有任务正在运行: {kind}", "be.taskRunning", ["kind"]),
  rule("已删除 {n} 个文件（Ctrl+Z 可整批撤销）", "be.deletedToast", ["n"]),
  rule("撤销成功 (Ctrl+Y 可重做)", "be.undoDoneRedo"),
  rule("撤销完成: 恢复 {ok} 个", "be.undoRestored", ["ok"]),
  rule("重做完成: 删除 {ok} 个", "be.redoDeleted", ["ok"]),
  rule("无法访问目录: {dir}", "be.dirUnreadable", ["dir"]),
  rule("删除失败: {path} ({err})", "be.deleteFailLog", ["path", "err"]),
  rule("配置校验修复: {msg}", "be.cfgRepairs", ["msg"]),
  rule("配置已加载（符号: {n} 个）", "be.cfgLoaded", ["n"]),
  rule("=== YongHe-SRT-DoubleKiller (泳和字幕内容重复清理) v{ver} 会话开始 {time} ===", "be.sessionStart", ["ver", "time"]),
];

// ============ 原始诊断日志：仅英语版本（非中文界面统一回退英语诊断文案） ============

type EnRule = { re: RegExp; parts: string[] };

function enRule(zhTemplate: string, enTemplate: string): EnRule {
  const zhParts = zhTemplate.split(/\{[a-zA-Z0-9_]+\}/g).map(escRe);
  const enParts = enTemplate.split(/\{[a-zA-Z0-9_]+\}/g);
  return { re: new RegExp("^" + zhParts.join("(.*?)") + "$", "s"), parts: enParts };
}

const EN_EXACT: Record<string, string> = {
  "清空目录列表": "Cleared directory list",
  "用户中断当前操作": "Current operation interrupted by user",
  "手动刷新文件列表...": "Manually refreshing file list...",
  "开始分析重复内容...": "Analyzing duplicate content...",
  "高": "High",
  "中": "Medium",
  "低": "Low",
  "副本文件": "Copy file",
  "未扫描/无需处理": "Not scanned / no processing needed",
  "检测到文件变化，已自动刷新列表": "File changes detected; list auto-refreshed",
  "已删除(软):": "Deleted (soft):",
  "无法确定盘符": "Cannot determine drive letter",
  "非 Windows 平台使用系统回收站": "Non-Windows platform uses system recycle bin",
  "撤销成功(覆盖)": "Undo succeeded (overwrite)",
  "撤销成功(重命名)": "Undo succeeded (rename)",
  "撤销重命名成功": "Undo rename succeeded",
  "重做重命名成功": "Redo rename succeeded",
  "进度已保存至 batch_snapshot.json，重新打开可继续": "Progress saved to batch_snapshot.json; reopen to continue",
  // 历史日志中旧版前端写入的中文日志（用于回显兼容）
  "浅色": "Light",
  "深色": "Dark",
  "简单": "Simple",
  "普通": "Normal",
  "高级": "Advanced",
  "中文": "Chinese",
  "简体中文": "Simplified Chinese",
  "繁體中文（香港）": "Traditional Chinese (Hong Kong)",
  "繁體中文（台灣）": "Traditional Chinese (Taiwan)",
  "日本語": "Japanese",
  "文件列表分组: 按目录": "File list grouping: by folder",
  "文件列表分组: 按状态": "File list grouping: by status",
};

const EN_RULES: EnRule[] = [
  // 历史日志中旧版前端日志格式兼容
  enRule("=== SrtCleaner v{ver} 会话开始 {time} ===", "=== SrtCleaner v{ver} session started {time} ==="),
  enRule("主题已切换为：{name}", "Theme switched to: {name}"),
  enRule("界面语言: {label}", "UI language: {label}"),
  enRule("界面模式: {mode}", "UI mode: {mode}"),
  enRule("界面缩放: {pct}%", "UI scale: {pct}%"),
  enRule("首次启动：系统区域 {locale} → 界面语言 {lang}", "First launch: system locale {locale} → UI language {lang}"),
  enRule("文件列表分组: 按目录", "File list grouping: by folder"),
  enRule("文件列表分组: 按状态", "File list grouping: by status"),
  // lib.rs / commands.rs
  enRule("配置文件: {path}", "Config file: {path}"),
  enRule("会话日志: {path}", "Session log: {path}"),
  enRule("目录不存在: {dir}", "Directory does not exist: {dir}"),
  enRule("添加目录: {dir}", "Added directory: {dir}"),
  enRule("移除目录: {dir}", "Removed directory: {dir}"),
  enRule("开始扫描，目录数: {n}", "Scan started, directories: {n}"),
  enRule("扫描完成，共 {n} 个字幕文件", "Scan complete: {n} subtitle file(s)"),
  enRule("刷新完成: {n} 个文件", "Refresh complete: {n} file(s)"),
  enRule("审阅条目 #{idx}: {action}", "Review entry #{idx}: {action}"),
  enRule("开始清理字幕备份: {n} 个目录", "Cleaning subtitle backups: {n} folder(s)"),
  enRule("已清理字幕备份: {path}", "Cleaned subtitle backups: {path}"),
  enRule("用户中断备份清理（已完成 {done}/{total}）", "Backup cleanup interrupted by user ({done}/{total})"),
  // analyze.rs
  enRule("文件索引无效: {idx}", "Invalid file index: {idx}"),
  enRule("指纹命中，复用缓存: {path}", "Fingerprint hit, reusing cache: {path}"),
  enRule("处理失败: {path} ({err})", "Processing failed: {path} ({err})"),
  enRule("[{code}] 检测到超大异常文本块(>5000行)，降级为兼容解析: {path}", "[{code}] Oversized abnormal text block (>5000 lines) detected; falling back to compatible parsing: {path}"),
  enRule("SRT解析跳过 {n} 个异常块: {path}", "SRT parsing skipped {n} malformed block(s): {path}"),
  enRule("已启用分析上限：仅分析前 {n} / {total} 个文件", "Analysis limit enabled: analyzing only the first {n} / {total} files"),
  enRule("分析完成: {mod} 个有重复, {err} 个异常", "Analysis complete: {mod} with duplicates, {err} errors"),
  enRule("分析完成: {mod} 个有重复, {err} 个异常（{p} 个未分析，受分析上限限制）", "Analysis complete: {mod} with duplicates, {err} errors ({p} not analyzed, limited by analysis cap)"),
  enRule("指纹缓存命中 {n} 个文件，已跳过读取与解析（指纹缓存当前 {cached} 份）", "Fingerprint cache hit for {n} files; read/parse skipped ({cached} cached)"),
  enRule("摘要: 共 {total} 条字幕，变更 {changed} 条，时间重叠重复 {overlap} 处，连续重复 {consec} 处", "Summary: {total} entries, {changed} changed, {overlap} time-overlap duplicates, {consec} consecutive duplicates"),
  enRule("有 {n} 行超长(>2000字符)已跳过行内重复检测", "{n} overlong lines (>2000 chars) skipped in-line repeat detection"),
  enRule("编码检测置信度较低({level}): {enc} - {path}", "Low encoding detection confidence ({level}): {enc} - {path}"),
  enRule("GB18030 编码文件启用了特定字符/串删除，部分符号可能存在编码兼容风险: {path}", "GB18030 file with specific char/string removal enabled; some symbols may have encoding compatibility risk: {path}"),
  enRule("跳过>50MB: {path}", "Skipped >50MB: {path}"),
  // batch.rs
  enRule("目标路径接近 Windows MAX_PATH 限制({n}字符): {path}", "Target path is close to Windows MAX_PATH limit ({n} chars): {path}"),
  enRule("备份路径过长(>{n}字符)已跳过: {path}", "Backup path too long (>{n} chars), skipped: {path}"),
  enRule("备份失败: {path} ({err})", "Backup failed: {path} ({err})"),
  enRule("已生成副本: {path}", "Copy created: {path}"),
  enRule("已跳过覆盖（原文件备份失败，安全起见不覆盖）: {path}", "Overwrite skipped (backup of original failed; not overwriting for safety): {path}"),
  enRule("已覆盖: {path}（原文件已备份至 .fmg_bak{transcode}）", "Overwritten: {path} (original backed up to .fmg_bak{transcode})"),
  enRule("，已转码为 {enc}", ", transcoded to {enc}"),
  enRule("覆盖失败: {path} ({err})", "Overwrite failed: {path} ({err})"),
  enRule("批量另存副本: {n} 个", "Save Copies: {n} file(s)"),
  enRule("批量覆盖原文件: {n} 个", "Overwrite Originals: {n} file(s)"),
  enRule("批量另存副本: {n} 个（续传，从 {from} 开始）", "Save Copies: {n} file(s) (resumed from {from})"),
  enRule("批量覆盖原文件: {n} 个（续传，从 {from} 开始）", "Overwrite Originals: {n} file(s) (resumed from {from})"),
  enRule("进度 {done}/{total}（{pct}%）已保存，重新打开工具可从中断处继续", "Progress {done}/{total} ({pct}%) saved; reopen the tool to continue from the interruption"),
  enRule("用户中断批量操作（{msg}）", "Batch operation interrupted by user ({msg})"),
  enRule("已清理 {n} 个残留临时文件", "Cleaned {n} leftover temporary file(s)"),
  // undo.rs
  enRule("已删除(软): {path}", "Deleted (soft): {path}"),
  enRule("软删除失败→回收站: {path} ({err})", "Soft delete failed → recycle bin: {path} ({err})"),
  enRule("已移入回收站: {path} 原因: {reason}", "Moved to recycle bin: {path} reason: {reason}"),
  enRule("重命名: {path}", "Renamed: {path}"),
  enRule("撤销失败:{err}", "Undo failed: {err}"),
  enRule("撤销删除: {path}", "Undo delete: {path}"),
  enRule("撤销失败: {path} ({err})", "Undo failed: {path} ({err})"),
  enRule("撤销重命名失败: {err}", "Undo rename failed: {err}"),
  enRule("重做删除: {path}", "Redo delete: {path}"),
  enRule("重做删除失败: {path} ({err})", "Redo delete failed: {path} ({err})"),
  enRule("重做重命名失败: {err}", "Redo rename failed: {err}"),
  enRule("重做重命名成功: {path}", "Redo rename succeeded: {path}"),
  // watch.rs
  enRule("[E_WATCH] 目录监听不可用，已回退轮询: {err}", "[E_WATCH] Directory watcher unavailable; falling back to polling: {err}"),
  enRule("[E_WATCH] 无法监听目录 {dir}（将回退轮询）: {err}", "[E_WATCH] Cannot watch directory {dir} (falling back to polling): {err}"),
];

// Rust 后端自检用例名（[PASS]/[FAIL] 结果行）
const EN_SELFTEST_NAMES: Record<string, string> = {
  "SRTParser.timeToMs 转换": "SRTParser.timeToMs conversion",
  "SRTParser.msToTime 往返一致": "SRTParser.msToTime round-trip",
  "parseSRT 单条解析": "parseSRT single entry",
  "parseSRT 正常3条目": "parseSRT normal 3 entries",
  "parseSRT 空文件返回空数组": "parseSRT empty file returns empty array",
  "parseSRT 畸形块跳过不崩溃": "parseSRT malformed blocks skipped without crash",
  "DiffEngine.compute 字符级差异": "DiffEngine.compute char-level diff",
  "DiffEngine.compute 完全相同返回全eq": "DiffEngine.compute identical input returns all eq",
  "行内重复压缩 基本场景": "In-line repeat compression basic case",
  "行内重复压缩 不压缩策略": "In-line repeat compression no-compression policy",
  "HealthChecker 序号断裂检测": "HealthChecker sequence break detection",
  "HealthChecker 时间轴逆序检测": "HealthChecker timeline reversal detection",
  "HealthChecker 空条目检测": "HealthChecker empty entry detection",
  "detectTimeOverlap 相同文本重叠检测": "detectTimeOverlap same-text overlap detection",
  "detectTimeOverlap 不重叠不误报": "detectTimeOverlap no-overlap no false positive",
  "detectConsecutiveRepeat 相邻相同": "detectConsecutiveRepeat adjacent identical",
  "msToSrt 毫秒转时间": "msToSrt milliseconds to timestamp",
  "编码检测 BOM 判定": "Encoding detection BOM check",
  "migrateConfig/validateConfig 修复越界值": "migrateConfig/validateConfig out-of-range repair",
};

const EN_SELFTEST_ERRORS: Record<string, string> = {
  "结果不符": "Result mismatch",
  "解析结果不符": "Parse result mismatch",
  "空文件应有0条": "Empty file should have 0 entries",
  "未保留有效条目": "Valid entry was not preserved",
  "无结果": "No result",
  "存在非eq": "Non-eq op found",
  "未检测到断裂": "Sequence break not detected",
  "未检测到逆序": "Timeline reversal not detected",
  "未检测到空条目": "Empty entry not detected",
  "误报": "False positive",
  "未检测到连续重复": "Consecutive repeat not detected",
  "格式不符": "Format mismatch",
  "越界值未修复": "Out-of-range value not repaired",
};

function enSelftestLine(text: string): string {
  const m = /^(\[(?:PASS|FAIL)\] )([^→]+?)( → .+)?$/.exec(text);
  if (!m) return text;
  let name = m[2];
  if (EN_SELFTEST_NAMES[name]) name = EN_SELFTEST_NAMES[name];
  let out = m[1] + name;
  if (m[3]) {
    const err = m[3].slice(3).trim();
    out += " → " + (CJK.test(err) ? localizeOne(err) : err);
  }
  return out;
}

function enLocalize(text: string): string {
  const hit = EN_EXACT[text];
  if (hit) return hit;
  const selfHit = enSelftestLine(text);
  if (selfHit !== text) return selfHit;
  // 自检错误明细（短句 / 带参数）
  const errExact = EN_SELFTEST_ERRORS[text];
  if (errExact) return errExact;
  const errSimple: [RegExp, (m: RegExpExecArray) => string][] = [
    [/^结果=(.*)$/s, (m) => `result=${m[1]}`],
    [/^条目数=(\d+)$/s, (m) => `entries=${m[1]}`],
    [/^变更段=(\d+)$/s, (m) => `changed segments=${m[1]}`],
    [/^实际: (.*)$/s, (m) => `actual: ${m[1]}`],
    [/^实际 (\d+)$/s, (m) => `actual ${m[1]}`],
  ];
  for (const [re, render] of errSimple) {
    const m = re.exec(text);
    if (m) return render(m);
  }
  for (const r of EN_RULES) {
    const m = r.re.exec(text);
    if (m) {
      let out = r.parts[0];
      for (let i = 1; i < r.parts.length; i++) {
        const raw = m[i] || "";
        out += CJK.test(raw) ? localizeOne(raw) : raw;
        out += r.parts[i];
      }
      return out;
    }
  }
  return text;
}

const LOG_PREFIX = /^(\[\d{2}:\d{2}:\d{2}\] \[[A-Z]+\] )([\s\S]*)$/;
const CJK = /[\u4e00-\u9fff]/;

function isChineseLang(): boolean {
  return I18N.lang === "zh-CN" || I18N.lang === "zh-HK" || I18N.lang === "zh-TW";
}

function localizeOne(text: string): string {
  // 组合后缀（撤销/重做/清理完成提示）：先翻译主体再拼后缀
  let sm = /^(.*)，失败 (\d+) 个$/.exec(text);
  if (sm) {
    const base = localizeOne(sm[1]);
    if (base !== sm[1]) return base + t("be.failedCountSuffix", { fail: sm[2] });
  }
  sm = /^(.*) \(Ctrl\+Y 可重做\)$/.exec(text);
  if (sm) {
    const base = localizeOne(sm[1]);
    if (base !== sm[1]) return base + t("be.redoHintSuffix");
  }
  const hit = EXACT[text];
  if (hit) return t(hit);
  for (const r of TEMPLATES) {
    const m = r.re.exec(text);
    if (m) {
      const vars: Record<string, string> = {};
      for (let i = 0; i < m.length - 1; i++) {
        const raw = m[i + 1];
        const name = r.vars ? r.vars[i] : String(i + 1);
        vars[name] = CJK.test(raw) ? localizeOne(raw) : raw;
      }
      return t(r.key, vars);
    }
  }
  // 原始诊断日志：非中文界面回退英语诊断文案
  if (!isChineseLang()) {
    const en = enLocalize(text);
    if (en !== text) return en;
  }
  return text;
}

export function localizeBackendText(text: string): string {
  if (!text || I18N.lang === "zh-CN") return text;
  const prefixed = LOG_PREFIX.exec(text);
  if (prefixed) return prefixed[1] + localizeOne(prefixed[2]);
  return localizeOne(text);
}
