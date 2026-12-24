#!/usr/bin/env node
// 阶段五发布元数据机械闸门：许可证、第三方声明、README 截图、帮助致谢、发布文档与流水线接入位。
// 用法：node scripts/check_release_meta.mjs   → 末行 RELEASE-META: PASS / FAIL
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const read = (rel) => fs.readFileSync(path.join(ROOT, rel), "utf8").replace(/\r\n/g, "\n");
const exists = (rel) => fs.existsSync(path.join(ROOT, rel));
const errors = [];
const oks = [];

function ok(msg) {
  oks.push(msg);
}
function fail(msg) {
  errors.push(msg);
}
function check(cond, okMsg, failMsg) {
  if (cond) ok(okMsg);
  else fail(failMsg);
}

// 1) LICENSE：标准 MIT 正文，不含第三方清单
const lic = read("LICENSE");
check(/^MIT License\n/.test(lic), "LICENSE 以 MIT License 开头", "LICENSE 缺标准 MIT 标题");
check(
  /Copyright \(c\) 2026 liyonghe-liyonghe/.test(lic) &&
    /Permission is hereby granted, free of charge/.test(lic) &&
    /THE SOFTWARE IS PROVIDED "AS IS"/.test(lic) && /SOFTWARE\.\n?$/.test(lic.trimEnd() + "\n"),
  "LICENSE 含标准 MIT 授权与免责声明",
  "LICENSE 正文不符合标准 MIT",
);
check(!/Third-party|Third-Party|第三方/i.test(lic), "LICENSE 未混入第三方清单", "LICENSE 仍含第三方清单（须迁至 THIRD_PARTY_NOTICES.md）");
check(lic.length < 2500, "LICENSE 为标准单篇长度", "LICENSE 过长（疑混入附加内容）");

// 2) 清单字段与三处许可一致
const pkg = JSON.parse(read("package.json"));
check(pkg.license === "MIT", "package.json license=MIT", `package.json license=${pkg.license}`);
for (const rel of ["Cargo.toml", "src-tauri/Cargo.toml", "crates/srtkiller-core/Cargo.toml", "crates/srtkiller-cli/Cargo.toml"]) {
  const t = read(rel);
  check(/license\s*=\s*"MIT"/.test(t), `${rel} license=MIT`, `${rel} 缺 license = "MIT"`);
}

// 3) THIRD_PARTY_NOTICES.md 与 licenses/ 25 项逐一对齐
const notice = read("THIRD_PARTY_NOTICES.md");
const licenseFiles = fs
  .readdirSync(path.join(ROOT, "licenses"))
  .filter((f) => f.endsWith(".txt"))
  .sort();
const referenced = [...new Set([...notice.matchAll(/licenses\/([A-Za-z0-9_.-]+\.txt)/g)].map((m) => m[1]))].sort();
check(referenced.length === 25, `THIRD_PARTY_NOTICES 引用 25 份许可归档（${referenced.length}）`, `第三方声明引用许可文件数 ${referenced.length} != 25`);
check(
  licenseFiles.length === referenced.length && licenseFiles.every((f, i) => f === referenced[i]),
  "THIRD_PARTY_NOTICES 与 licenses/ 清单一一对应",
  `licenses/（${licenseFiles.length}）与 THIRD_PARTY_NOTICES（${referenced.length}）不一致`,
);
const rows = notice.split("\n").filter((l) => /^\|.+\|\s*`licenses\//.test(l)).length;
check(rows === 25, "THIRD_PARTY_NOTICES 组件表 25 行", `THIRD_PARTY_NOTICES 组件表行数 ${rows} != 25`);

// 4) README 双语：第三方清单指向、未签名明示、截图引用与文件
const readmeZh = read("README.zh.md");
const readmeEn = read("README.md");
for (const [name, t] of [
  ["README.zh.md", readmeZh],
  ["README.md", readmeEn],
]) {
  check(t.includes("THIRD_PARTY_NOTICES.md"), `${name} 指向 THIRD_PARTY_NOTICES.md`, `${name} 缺 THIRD_PARTY_NOTICES.md 引用`);
  check(t.includes("docs/VERIFYING_RELEASES.md"), `${name} 指向 VERIFYING_RELEASES.md`, `${name} 缺 docs/VERIFYING_RELEASES.md 引用`);
  check(t.includes("SHA256SUMS") && t.includes("sbom.cdx.json"), `${name} 明示校验和与 SBOM`, `${name} 缺 SHA256SUMS / sbom.cdx.json 说明`);
  check(/未进行代码签名|not code-signed|unsigned/i.test(t), `${name} 明示未签名状态`, `${name} 未明示未签名状态`);
  check(/SmartScreen/i.test(t), `${name} 明示 SmartScreen 提示`, `${name} 缺 SmartScreen 提示`);
  check(!/LICENSE` 的 `Third-party components`|Third-party components` section of `LICENSE`|的 `Third-party components` 小节/.test(t), `${name} 无旧 LICENSE 清单指向`, `${name} 仍指向旧 LICENSE 清单`);
}
const imgRefs = (t) => [...t.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)].map((m) => m[1]);
const zhImgs = imgRefs(readmeZh);
const enImgs = imgRefs(readmeEn);
const zhExpect = ["程序主页.png", "批量处理.png", "浅色主题与ASS样式渲染.png", "帮助中心.png"].map((f) => `README-resource/${f}`);
const enExpect = ["main-window.png", "batch-processing.png", "light-theme-ass-rendering.png", "help-center.png"].map((f) => `README-resource/${f}`);
check(JSON.stringify(zhImgs) === JSON.stringify(zhExpect), "README.zh.md 引用 4 张中文界面截图", `README.zh.md 截图引用不符：${zhImgs.join(", ")}`);
check(JSON.stringify(enImgs) === JSON.stringify(enExpect), "README.md 引用 4 张英文界面截图", `README.md 截图引用不符：${enImgs.join(", ")}`);
check(!zhImgs.some((x) => enImgs.includes(x)), "中英截图不复用", "中英 README 复用了同一张截图");
for (const rel of [...zhExpect, ...enExpect]) {
  if (!exists(rel)) {
    fail(`截图缺失：${rel}`);
    continue;
  }
  const buf = fs.readFileSync(path.join(ROOT, rel));
  const isPng = buf.length > 24 && buf[0] === 0x89 && buf[1] === 0x50 && buf[2] === 0x4e && buf[3] === 0x47;
  check(isPng && buf.length > 30000, `截图有效：${rel}（${buf.length}B）`, `截图无效或过小：${rel}（${buf.length}B）`);
}
for (const [name, t] of [
  ["README.zh.md", readmeZh],
  ["README.md", readmeEn],
]) {
  check(!/[A-Za-z]:\\/.test(t.replace(/`[A-Za-z]:\\[^`]*`/g, (m) => m)), `${name} 无绝对盘符路径`, `${name} 出现绝对盘符路径`);
}

// 4b) SignPath Foundation 要求的公开代码签名政策（仓库侧前置件）
for (const rel of ["CODE_SIGNING_POLICY.md", "CODE_SIGNING_POLICY.zh.md"]) {
  check(exists(rel), `存在 ${rel}`, `缺少 ${rel}`);
}
if (exists("CODE_SIGNING_POLICY.md")) {
  const csp = read("CODE_SIGNING_POLICY.md");
  for (const [needle, desc] of [
    ["Code signing policy", "Code signing policy 标题用词"],
    ["Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)", "SignPath 规定声明原文"],
    ["Authors", "Authors 角色"],
    ["Reviewers", "Reviewers 角色"],
    ["Approvers", "Approvers 角色"],
    ["multi-factor authentication", "MFA 要求"],
    ["This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.", "规定的隐私声明原文"],
  ]) {
    check(csp.includes(needle), `CODE_SIGNING_POLICY 含 ${desc}`, `CODE_SIGNING_POLICY 缺 ${needle}`);
  }
}
check(readmeEn.includes("CODE_SIGNING_POLICY.md"), "README.md 链接代码签名政策", "README.md 缺 CODE_SIGNING_POLICY.md 链接");
check(readmeZh.includes("CODE_SIGNING_POLICY"), "README.zh.md 链接代码签名政策", "README.zh.md 缺 CODE_SIGNING_POLICY 链接");
if (exists("docs/VERIFYING_RELEASES.md")) {
  check(read("docs/VERIFYING_RELEASES.md").includes("CODE_SIGNING_POLICY.md"), "VERIFYING_RELEASES 链接代码签名政策", "VERIFYING_RELEASES 缺 CODE_SIGNING_POLICY.md 链接");
}

// 5) 帮助中心 15 语致谢/许可表述
const help = read("src/generated/help_i18n.ts");
const noticeMentions = help.split("THIRD_PARTY_NOTICES.md").length - 1;
check(noticeMentions === 30, "帮助中心 15 语 × 2 视图含 THIRD_PARTY_NOTICES 许可行（30）", `帮助中心 THIRD_PARTY_NOTICES 出现 ${noticeMentions} 次 != 30`);
const localeCount = (help.match(/^  "[a-zA-Z-]+": \{$/gm) || []).length;
check(localeCount === 15, "帮助中心 15 语块完整", `帮助中心语言块 ${localeCount} != 15`);

// 6) 发布文档与脚本
for (const rel of [
  "docs/VERIFYING_RELEASES.md",
  "docs/RELEASING.md",
  ".github/workflows/release.yml",
  "scripts/make_demo_fixtures.mjs",
  "scripts/make_sbom.mjs",
  "scripts/release_notes.mjs",
  "scripts/release_tauri_config.mjs",
  "scripts/capture_screenshots.mjs",
]) {
  check(exists(rel), `存在 ${rel}`, `缺少 ${rel}`);
}
if (exists("docs/VERIFYING_RELEASES.md")) {
  const v = read("docs/VERIFYING_RELEASES.md");
  for (const [needle, desc] of [
    ["SHA256SUMS", "校验和步骤"],
    ["gh attestation verify", "来源证明验证命令"],
    ["signtool verify /pa", "签名验证命令"],
    ["SmartScreen", "SmartScreen 说明"],
    ["sbom.cdx.json", "SBOM 说明"],
  ]) {
    check(v.includes(needle), `VERIFYING_RELEASES 含 ${desc}`, `VERIFYING_RELEASES 缺 ${needle}`);
  }
  check(/未签名|unsigned/i.test(v), "VERIFYING_RELEASES 明示当前未签名状态", "VERIFYING_RELEASES 未明示未签名状态");
}
if (exists("docs/RELEASING.md")) {
  const r = read("docs/RELEASING.md");
  for (const [needle, desc] of [
    ["release.yml", "发布流水线说明"],
    ["VERIFYING_RELEASES.md", "校验文档引用"],
    ["make_demo_fixtures.mjs", "演示素材脚本说明"],
    ["capture_screenshots", "截图脚本说明"],
    ["winget", "winget 前置条件"],
    ["AUR", "AUR 前置条件"],
    ["Flathub", "Flathub 前置条件"],
    ["com.srtcleaner.tauri", "AppID 记录"],
    ["SHA256SUMS", "校验和产物"],
  ]) {
    check(r.includes(needle), `RELEASING 含 ${desc}`, `RELEASING 缺 ${needle}`);
  }
  check(/未执行|不注册|本阶段不做/.test(r), "RELEASING 记录三渠道本阶段不执行", "RELEASING 未记录三渠道不执行裁决");
}
if (exists(".github/workflows/release.yml")) {
  const wf = read(".github/workflows/release.yml");
  for (const [needle, desc] of [
    ["workflow_dispatch", "干跑触发"],
    ["tags:", "标签触发"],
    ["windows-latest", "Windows 构建"],
    ["ubuntu-22.04", "Ubuntu 22.04 构建"],
    ["ubuntu-24.04", "Ubuntu 24.04 验证"],
    ["SHA256SUMS", "校验和生成"],
    ["attest-build-provenance", "来源证明"],
    ["make_sbom.mjs", "SBOM 生成"],
    ["release_notes.mjs", "双语发布说明"],
    ["signtool verify /pa", "签名验证位"],
    ["WINDOWS_SIGN_COMMAND", "签名接入位"],
    ["srtkiller", "CLI 打包"],
  ]) {
    check(wf.includes(needle), `release.yml 含 ${desc}`, `release.yml 缺 ${needle}`);
  }
}

if (errors.length) {
  for (const e of errors) console.error(`  FAIL ${e}`);
  console.error(`RELEASE-META: FAIL（${errors.length} 项不通过）`);
  process.exit(1);
}
console.log(`RELEASE-META: PASS（${oks.length} 项）`);
process.exit(0);
