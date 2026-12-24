#!/usr/bin/env node
// Windows 代码签名接入位（阶段五 · 路径 B 降级不签名，获批/购证后无需改业务代码即可开启）：
//   - 若环境变量 WINDOWS_SIGN_COMMAND 非空：写入 bundle.windows.signCommand（外部签名命令/服务）。
//   - 否则若 WINDOWS_CERTIFICATE_THUMBPRINT 非空：写入 certificateThumbprint（可选 digestAlgorithm / timestampUrl）。
//   - 两者皆空：移除输出文件并输出降级提示（未签名路径），退出码 0。
// 用法：node scripts/release_tauri_config.mjs [输出路径，默认 release/signing.conf.json]
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outArg = process.argv[2] || path.join("release", "signing.conf.json");
const outFile = path.resolve(ROOT, outArg);

const signCommand = (process.env.WINDOWS_SIGN_COMMAND || "").trim();
const thumbprint = (process.env.WINDOWS_CERTIFICATE_THUMBPRINT || "").trim();

if (signCommand) {
  const override = { bundle: { windows: { signCommand } } };
  fs.mkdirSync(path.dirname(outFile), { recursive: true });
  fs.writeFileSync(outFile, JSON.stringify(override, null, 2) + "\n", "utf8");
  console.log(`SIGNING-HOOK: signCommand configured -> ${outFile}`);
  process.exit(0);
}
if (thumbprint) {
  const override = {
    bundle: {
      windows: {
        certificateThumbprint: thumbprint,
        digestAlgorithm: (process.env.WINDOWS_CERT_DIGEST || "sha256").trim(),
        timestampUrl: (process.env.WINDOWS_TIMESTAMP_URL || "http://timestamp.digicert.com").trim(),
      },
    },
  };
  fs.mkdirSync(path.dirname(outFile), { recursive: true });
  fs.writeFileSync(outFile, JSON.stringify(override, null, 2) + "\n", "utf8");
  console.log(`SIGNING-HOOK: certificateThumbprint configured -> ${outFile}`);
  process.exit(0);
}
if (fs.existsSync(outFile)) fs.rmSync(outFile, { force: true });
console.log("SIGNING-HOOK: not configured — fallback unsigned path (SHA256SUMS + provenance + SBOM)");
process.exit(0);
