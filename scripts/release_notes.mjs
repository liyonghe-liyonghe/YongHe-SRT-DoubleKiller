#!/usr/bin/env node
// 从双语 CHANGELOG 抽取当前版本节，生成双语 Release 说明（含附件清单与校验入口）。
// 用法：node scripts/release_notes.mjs [输出路径，默认 release-notes.md] [--check]
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const checkOnly = args.includes("--check");
const outArg = args.find((a) => !a.startsWith("--"));
const outFile = path.resolve(ROOT, outArg || "release-notes.md");
const version = JSON.parse(fs.readFileSync(path.join(ROOT, "package.json"), "utf8")).version;

function extractSection(rel, ver) {
  const text = fs.readFileSync(path.join(ROOT, rel), "utf8").replace(/\r\n/g, "\n");
  const lines = text.split("\n");
  const start = lines.findIndex((l) => new RegExp(`^## v${ver.replace(/\./g, "\\.")}(\\s|$)`).test(l));
  if (start < 0) throw new Error(`${rel} 缺少 v${ver} 版本节（## v${ver}）`);
  let end = lines.length;
  for (let i = start + 1; i < lines.length; i++) {
    if (/^## /.test(lines[i])) {
      end = i;
      break;
    }
  }
  const body = lines.slice(start + 1, end).join("\n").trim();
  if (!body) throw new Error(`${rel} 的 v${ver} 版本节为空`);
  return { heading: lines[start].replace(/^##\s+/, ""), body, chars: body.length };
}

const en = extractSection("CHANGELOG.md", version);
const zh = extractSection("CHANGELOG.zh.md", version);

const notes = `# YongHe-SRT-DoubleKiller ${en.heading}

## English

${en.body}

## 中文

${zh.body}

---

## Release Assets / 发布附件

| Asset | Platform / 用途 |
| --- | --- |
| \`YongHe-SRT-DoubleKiller_${version}_x64-setup.exe\` | Windows installer (NSIS) |
| \`yonghe-srt-doublekiller.exe\` | Windows portable executable |
| \`YongHe-SRT-DoubleKiller_${version}_amd64.deb\` | Linux Debian/Ubuntu package |
| \`YongHe-SRT-DoubleKiller_${version}_amd64.AppImage\` | Linux portable AppImage |
| \`srtkiller-v${version}-windows-x64.zip\` | Windows CLI (srtkiller + built-in presets) |
| \`srtkiller-v${version}-linux-x64.tar.gz\` | Linux CLI (srtkiller + built-in presets) |
| \`YongHe-SRT-DoubleKiller-presets-v${version}.tar.gz\` | Built-in scene presets bundle |
| \`SHA256SUMS\` | SHA-256 checksums of all assets |
| \`sbom.cdx.json\` | CycloneDX 1.5 SBOM (Rust crates + npm packages) |

## Verify / 校验

- Checksums: \`sha256sum -c SHA256SUMS\` (Linux) or compare against \`Get-FileHash -Algorithm SHA256\` (Windows).
- GitHub build provenance: \`gh attestation verify <file> -R liyonghe-liyonghe/YongHe-SRT-DoubleKiller\`.
- Code signing policy / 代码签名政策: \`CODE_SIGNING_POLICY.md\` / \`CODE_SIGNING_POLICY.zh.md\` (free code signing provided by SignPath.io, certificate by SignPath Foundation once approved; SignPath Foundation application submitted 2026-12-24, pending review).
- Windows builds are currently **unsigned** (SignPath Foundation open-source signing application submitted 2026-12-24, awaiting review / not yet approved); see \`docs/VERIFYING_RELEASES.md\` for SmartScreen guidance and full verification steps.
- 详细校验步骤（含签名状态说明）见仓库 \`docs/VERIFYING_RELEASES.md\`。
`;

if (checkOnly) {
  console.log(`RELEASE-NOTES: PASS（v${version}，EN ${en.chars} 字 / ZH ${zh.chars} 字）`);
  process.exit(0);
}
fs.writeFileSync(outFile, notes, "utf8");
console.log(`RELEASE-NOTES: PASS（v${version}，EN ${en.chars} 字 / ZH ${zh.chars} 字 -> ${outFile}）`);
