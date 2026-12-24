#!/usr/bin/env node
// 抬版单一入口（阶段四）：一处修改全部版本位置；--check 校验所有版本位置一致无遗漏。
// 用法：
//   node scripts/bump_version.mjs 0.13.0     # 抬版：从 package.json 当前版本 → 新版本
//   node scripts/bump_version.mjs --check    # 自检：所有版本位置必须等于 package.json 版本
//
// 覆盖位置：package.json、package-lock.json（顶层 + packages[""]）、
//   crates/srtkiller-core/Cargo.toml、crates/srtkiller-cli/Cargo.toml、src-tauri/Cargo.toml、
//   Cargo.lock（三个 workspace 成员）、src-tauri/tauri.conf.json（version + 标题）、index.html 标题、
//   src/i18n.ts APP_VERSION、src-tauri/src/state.rs APP_VERSION、src/generated/help_i18n.ts（15 语帮助版本串）、
//   README.md / README.zh.md（版本/标签/发行包名）。
// 不修改：CHANGELOG（人工写版本节）、presets/*.json 的 minAppVersion（最低兼容版本，不随抬版变化）、历史文档与语料。
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => fs.readFileSync(path.join(ROOT, rel), "utf8");
const write = (rel, text) => fs.writeFileSync(path.join(ROOT, rel), text, "utf8");
const readJson = (rel) => JSON.parse(read(rel));

function pkgVersion() {
  return readJson("package.json").version;
}

function replaceNth(text, oldStr, newStr, expected) {
  const parts = text.split(oldStr);
  const n = parts.length - 1;
  if (typeof expected === "number" && n !== expected) {
    throw new Error(`期望 ${oldStr} 出现 ${expected} 次，实际 ${n} 次`);
  }
  if (n === 0) throw new Error(`未找到待替换内容: ${oldStr}`);
  return parts.join(newStr);
}

function bump(oldV, newV) {
  const changes = [];
  const pending = new Map(); // 先在内存完成全部替换，全部成功后再统一落盘（避免半抬版）
  const cur = (rel) => (pending.has(rel) ? pending.get(rel) : read(rel));
  const bumpFile = (rel, oldStr, newStr, expected) => {
    const t = cur(rel);
    const t2 = replaceNth(t, oldStr, newStr, expected);
    pending.set(rel, t2);
    changes.push(`${rel}: ${oldStr.replace(/\r?\n/g, "\\n")} -> ${newStr.replace(/\r?\n/g, "\\n")} (x${t.split(oldStr).length - 1})`);
  };
  // package.json / package-lock.json
  bumpFile("package.json", `"version": "${oldV}"`, `"version": "${newV}"`, 1);
  {
    const rel = "package-lock.json";
    const lines = cur(rel).split("\n");
    let c = 0;
    for (let i = 0; i < Math.min(12, lines.length); i++) {
      if (lines[i].includes(`"version": "${oldV}"`)) {
        lines[i] = lines[i].replace(`"version": "${oldV}"`, `"version": "${newV}"`);
        c++;
      }
    }
    if (c !== 2) throw new Error(`package-lock.json 顶层版本出现 ${c} 次（期望 2）`);
    pending.set(rel, lines.join("\n"));
    changes.push(`${rel}: 顶层版本 -> ${newV} (x${c})`);
  }
  // 三个 crate Cargo.toml
  bumpFile("crates/srtkiller-core/Cargo.toml", `version = "${oldV}"`, `version = "${newV}"`, 1);
  bumpFile("crates/srtkiller-cli/Cargo.toml", `version = "${oldV}"`, `version = "${newV}"`, 1);
  bumpFile("src-tauri/Cargo.toml", `version = "${oldV}"`, `version = "${newV}"`, 1);
  // Cargo.lock 三个成员（兼容 LF / CRLF）
  {
    const pre = "name = \"";
    for (const name of ["yonghe-srt-doublekiller", "srtkiller-core", "srtkiller-cli"]) {
      const t = cur("Cargo.lock");
      const eol = t.includes("\r\n") ? "\r\n" : "\n";
      const oldStr = `${pre}${name}"${eol}version = "${oldV}"`;
      const newStr = `${pre}${name}"${eol}version = "${newV}"`;
      const t2 = replaceNth(t, oldStr, newStr, 1);
      pending.set("Cargo.lock", t2);
      changes.push(`Cargo.lock: ${name} ${oldV} -> ${newV}`);
    }
  }
  // tauri.conf.json（version + 标题）
  bumpFile("src-tauri/tauri.conf.json", `"version": "${oldV}"`, `"version": "${newV}"`, 1);
  bumpFile("src-tauri/tauri.conf.json", `v${oldV}`, `v${newV}`, 1);
  // index.html 标题
  bumpFile("index.html", `v${oldV}`, `v${newV}`, 1);
  // 前端/后端版本常量
  bumpFile("src/i18n.ts", `APP_VERSION = "${oldV}"`, `APP_VERSION = "${newV}"`, 1);
  bumpFile("src-tauri/src/state.rs", `APP_VERSION: &str = "${oldV}"`, `APP_VERSION: &str = "${newV}"`, 1);
  // 帮助中心 15 语（每语 2 处 = 30）
  bumpFile("src/generated/help_i18n.ts", `v${oldV}`, `v${newV}`, 30);
  // README 双语（版本行/发布标签/发行包名）
  for (const f of ["README.md", "README.zh.md"]) {
    const t = cur(f);
    const n = t.split(oldV).length - 1;
    if (n < 4) throw new Error(`${f} 中旧版本 ${oldV} 出现 ${n} 次（期望 >=4）`);
    pending.set(f, t.split(oldV).join(newV));
    changes.push(`${f}: ${oldV} -> ${newV} (x${n})`);
  }
  for (const [rel, text] of pending.entries()) write(rel, text);
  return changes;
}

// 每个版本位置：文件 + 是否包含当前版本（校验用）
function checkPositions(ver) {
  const errors = [];
  const ok = [];
  const expectOne = (rel, needle) => {
    const t = read(rel);
    if (t.includes(needle)) ok.push(`${rel}: ${needle}`);
    else errors.push(`${rel}: 缺少 ${needle}`);
  };
  const pj = readJson("package.json");
  if (pj.version === ver) ok.push(`package.json version=${ver}`);
  else errors.push(`package.json version=${pj.version} != ${ver}`);
  const pl = read("package-lock.json").split("\n").slice(0, 12).join("\n");
  const plCount = (pl.match(new RegExp(`"version": "${ver.replace(/\./g, "\\.")}"`, "g")) || []).length;
  if (plCount === 2) ok.push(`package-lock.json 顶层 x2`);
  else errors.push(`package-lock.json 顶层版本匹配 ${plCount} != 2`);
  for (const rel of ["crates/srtkiller-core/Cargo.toml", "crates/srtkiller-cli/Cargo.toml", "src-tauri/Cargo.toml"]) {
    expectOne(rel, `version = "${ver}"`);
  }
  const lock = read("Cargo.lock").replace(/\r\n/g, "\n");
  for (const name of ["yonghe-srt-doublekiller", "srtkiller-core", "srtkiller-cli"]) {
    if (lock.includes(`name = "${name}"\nversion = "${ver}"`)) ok.push(`Cargo.lock ${name}=${ver}`);
    else errors.push(`Cargo.lock 成员 ${name} 不是 ${ver}`);
  }
  const tc = readJson("src-tauri/tauri.conf.json");
  if (tc.version === ver) ok.push(`tauri.conf.json version=${ver}`);
  else errors.push(`tauri.conf.json version=${tc.version}`);
  if (JSON.stringify(tc).includes(`v${ver}`)) ok.push(`tauri.conf.json title v${ver}`);
  else errors.push(`tauri.conf.json 标题缺 v${ver}`);
  expectOne("index.html", `v${ver}`);
  expectOne("src/i18n.ts", `APP_VERSION = "${ver}"`);
  expectOne("src-tauri/src/state.rs", `APP_VERSION: &str = "${ver}"`);
  const help = read("src/generated/help_i18n.ts");
  const helpN = help.split(`v${ver}`).length - 1;
  if (helpN === 30) ok.push(`help_i18n.ts v${ver} x30`);
  else errors.push(`help_i18n.ts 中 v${ver} 出现 ${helpN} 次（期望 30）`);
  for (const f of ["README.md", "README.zh.md"]) {
    const n = read(f).split(ver).length - 1;
    if (n >= 4) ok.push(`${f} 版本出现 x${n}`);
    else errors.push(`${f} 中 ${ver} 出现 ${n} 次（期望 >=4）`);
  }
  return { ok, errors };
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === "--check") {
  const ver = pkgVersion();
  const { ok, errors } = checkPositions(ver);
  for (const line of ok) console.log(`  OK   ${line}`);
  for (const line of errors) console.error(`  FAIL ${line}`);
  if (errors.length) {
    console.error(`BUMP-VERSION-CHECK: FAIL（${errors.length} 处不一致，版本 ${ver}）`);
    process.exit(1);
  }
  console.log(`BUMP-VERSION-CHECK: PASS（版本 ${ver}，${ok.length} 处一致）`);
  process.exit(0);
}
if (args.length !== 1 || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(args[0])) {
  console.error("用法: node scripts/bump_version.mjs <newVersion | --check>");
  process.exit(2);
}
const oldV = pkgVersion();
const newV = args[0];
if (oldV === newV) {
  console.error(`当前版本已是 ${newV}，无需抬版`);
  process.exit(2);
}
try {
  const changes = bump(oldV, newV);
  for (const c of changes) console.log(`  BUMP ${c}`);
  const { ok, errors } = checkPositions(newV);
  if (errors.length) {
    for (const e of errors) console.error(`  FAIL ${e}`);
    console.error("BUMP-VERSION: FAIL（抬版后仍有一致性问题）");
    process.exit(1);
  }
  console.log(`BUMP-VERSION: PASS（${oldV} -> ${newV}，${ok.length} 处位置一致）`);
  console.log("提醒：请同步手写 CHANGELOG.md / CHANGELOG.zh.md 新版本节（本脚本不改变更日志）。");
} catch (e) {
  console.error(`BUMP-VERSION: FAIL（${e.message}）`);
  process.exit(1);
}
