#!/usr/bin/env node
// 15 语缺键检查：以 src/i18n.ts 的 zh-CN 基准键集为全集，逐语言包核对缺失键；
// 同时核对基准包 en-US 与 zh-CN 键集一致、语言包无重复键。0 缺失输出 LOCALE-CHECK: PASS。
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const i18nPath = path.join(root, "src", "i18n.ts");
const src = fs.readFileSync(i18nPath, "utf8");

const keyRe = /^\s*"([^"]+)"\s*:/gm;
function keysOf(text) {
  const out = [];
  let m;
  keyRe.lastIndex = 0;
  while ((m = keyRe.exec(text))) out.push(m[1]);
  return out;
}

const zhStart = src.indexOf("const ZH: Record<string, string> = {");
const enStart = src.indexOf("const EN: Record<string, string> = {");
const zhEnd = src.indexOf("\n};", zhStart);
const enEnd = src.indexOf("\n};", enStart);
if (zhStart < 0 || enStart < 0 || zhEnd < 0 || enEnd < 0) {
  console.error("无法定位 ZH/EN 基准字典");
  process.exit(2);
}
const zhKeys = keysOf(src.slice(zhStart, zhEnd));
const enKeys = keysOf(src.slice(enStart, enEnd));
const baseSet = new Set(zhKeys);

function dupes(list) {
  const seen = new Set();
  const dup = new Set();
  for (const k of list) {
    if (seen.has(k)) dup.add(k);
    seen.add(k);
  }
  return [...dup];
}

let fail = 0;
const enMissing = [...baseSet].filter((k) => !new Set(enKeys).has(k));
if (enMissing.length) {
  console.error(`en-US 基准包缺失 ${enMissing.length} 键:`, enMissing.slice(0, 10));
  fail++;
}
const zhDup = dupes(zhKeys);
const enDup = dupes(enKeys);
if (zhDup.length || enDup.length) {
  console.error("基准包存在重复键:", { zhDup, enDup });
  fail++;
}

const localeDir = path.join(root, "src", "i18n_locales");
const files = fs.readdirSync(localeDir).filter((f) => f.endsWith(".ts")).sort();
const expectedLocales = [
  "zh-HK", "zh-TW", "fr-FR", "es-ES", "pt-BR", "ru-RU", "el-GR",
  "de-DE", "it-IT", "ja-JP", "ko-KR", "ar-SA", "th-TH",
];
console.log(`基准键集 zh-CN=${baseSet.size} en-US=${enKeys.length}；语言包 ${files.length} 个`);
for (const want of expectedLocales) {
  if (!files.includes(`${want}.ts`)) {
    console.error(`缺少语言包文件: ${want}.ts`);
    fail++;
  }
}
for (const f of files) {
  const text = fs.readFileSync(path.join(localeDir, f), "utf8");
  const ks = keysOf(text);
  const set = new Set(ks);
  const missing = [...baseSet].filter((k) => !set.has(k));
  const dup = dupes(ks);
  const extra = [...set].filter((k) => !baseSet.has(k));
  if (missing.length || dup.length) {
    console.error(`${f}: 缺失 ${missing.length} 键${missing.length ? " -> " + missing.slice(0, 8).join(", ") : ""}${dup.length ? "；重复键: " + dup.slice(0, 5).join(", ") : ""}`);
    fail++;
  } else {
    console.log(`${f}: ${ks.length} 键，缺 0${extra.length ? `（额外 ${extra.length} 键）` : ""}`);
  }
}
if (fail) {
  console.error(`LOCALE-CHECK: FAIL (${fail} 项)`);
  process.exit(1);
}
console.log("LOCALE-CHECK: PASS（15 语缺键 0）");
