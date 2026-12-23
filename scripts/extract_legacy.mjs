// 从旧版 HTA 源文件抽取：主题样式令牌、帮助 Markdown、静态样式，生成前端 TS 资源。
// 仅做机械抽取，不改变内容语义。
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";

const srcPath = process.argv[2];
const outDir = process.argv[3];
if (!srcPath || !outDir) {
  console.error("usage: node extract_legacy.mjs <source.txt> <outDir>");
  process.exit(1);
}
const raw = fs.readFileSync(srcPath, "utf8");
const lines = raw.split(/\r?\n/);

// 1) 顶层静态 <style> 块
const styleStart = lines.findIndex((l) => l.includes("<style type="));
const styleEnd = lines.findIndex((l, i) => i > styleStart && l.includes("</style>"));
const baseCss = lines.slice(styleStart + 1, styleEnd).join("\n");

// 2) 用 vm 求值纯字面量声明（HELP_MD / HELP_DETAIL_MD / THEME_PALETTE / STYLE_CONFIG）
function evalDecl(declName) {
  const re = new RegExp(`^var ${declName} =`);
  const startLine = lines.findIndex((l) => re.test(l));
  if (startLine < 0) throw new Error("not found: " + declName);
  // 从声明行起点扫描，按 JS 字面量规则（跳过字符串/注释）找到配对结束的分号
  const text = lines.slice(startLine).join("\n");
  let i = text.indexOf("=") + 1;
  let depth = 0;
  let inStr = null;
  let ended = false;
  for (; i < text.length; i++) {
    const ch = text[i];
    if (inStr) {
      if (ch === "\\") { i++; continue; }
      if (ch === inStr) inStr = null;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") { inStr = ch; continue; }
    if (ch === "/" && text[i + 1] === "/") { while (i < text.length && text[i] !== "\n") i++; continue; }
    if (ch === "/" && text[i + 1] === "*") { i = text.indexOf("*/", i + 2) + 1; continue; }
    if (ch === "{" || ch === "[" || ch === "(") depth++;
    else if (ch === "}" || ch === "]" || ch === ")") depth--;
    else if (ch === ";" && depth === 0) { ended = true; break; }
  }
  if (!ended) throw new Error("unterminated decl: " + declName);
  const code = text.slice(0, i + 1);
  const ctx = { APP_VERSION: "0.0.1", SCHEMA_VERSION: "1.1.1" };
  vm.createContext(ctx);
  vm.runInContext(code + `\n;this.__out = ${declName};`, ctx);
  return ctx.__out;
}

const HELP_MD = evalDecl("HELP_MD");
const HELP_DETAIL_MD = evalDecl("HELP_DETAIL_MD");
const THEME_PALETTE = evalDecl("THEME_PALETTE");
const STYLE_CONFIG = evalDecl("STYLE_CONFIG");
// 默认配置也从旧版抽取以确保字段命名一致
const DEFAULT_CONFIG = evalDecl("DEFAULT_CONFIG");
const UNICODE_BLOCKS = evalDecl("UNICODE_BLOCKS");
const I18N = evalDecl("I18N");

fs.mkdirSync(outDir, { recursive: true });
const j = (v) => JSON.stringify(v, null, 2);

fs.writeFileSync(
  path.join(outDir, "help_content.ts"),
  `// 由 scripts/extract_legacy.mjs 从旧版 v0.1.124 帮助内容机械抽取\n` +
    `export const HELP_MD_ZH: string = ${j(HELP_MD)};\n\n` +
    `export const HELP_DETAIL_MD_ZH: string = ${j(HELP_DETAIL_MD)};\n`
);

fs.writeFileSync(
  path.join(outDir, "theme_config.ts"),
  `// 由 scripts/extract_legacy.mjs 从旧版 v0.1.124 主题样式表机械抽取\n` +
    `export const THEME_PALETTE: Record<string, Record<string, string>> = ${j(THEME_PALETTE)};\n\n` +
    `export const STYLE_CONFIG: Record<string, { dark: string; light: string }> = ${j(STYLE_CONFIG)};\n`
);

fs.writeFileSync(path.join(outDir, "legacy_base.css"), baseCss + "\n");
fs.writeFileSync(
  path.join(outDir, "legacy_meta.json"),
  j({ DEFAULT_CONFIG, UNICODE_BLOCKS, I18N })
);
console.log("extracted", {
  baseCssLen: baseCss.length,
  help: HELP_MD.length,
  helpDetail: HELP_DETAIL_MD.length,
  styleSelectors: Object.keys(STYLE_CONFIG).length,
  blocks: UNICODE_BLOCKS.length,
});
