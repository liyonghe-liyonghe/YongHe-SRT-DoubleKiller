#!/usr/bin/env node
// 生成发行用 CycloneDX 1.5 SBOM（JSON）：覆盖 Cargo workspace（含全部传递依赖，带 Cargo.lock SHA-256）
// 与 package-lock.json 中的 npm 包（带 integrity SHA-512）。
// 用法：node scripts/make_sbom.mjs [输出路径，默认 sbom.cdx.json] [--offline]
import fs from "node:fs";
import path from "node:path";
import crypto from "node:crypto";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const offline = args.includes("--offline");
const outArg = args.find((a) => !a.startsWith("--"));
const outFile = path.resolve(ROOT, outArg || "sbom.cdx.json");

const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, "package.json"), "utf8"));
const version = pkg.version;

// 1) Cargo.lock 校验和表（name@version -> sha256）
const lockText = fs.readFileSync(path.join(ROOT, "Cargo.lock"), "utf8");
const cargoHashes = new Map();
for (const block of lockText.split("[[package]]").slice(1)) {
  const name = /^name = "(.+)"$/m.exec(block)?.[1];
  const ver = /^version = "(.+)"$/m.exec(block)?.[1];
  const sum = /^checksum = "(.+)"$/m.exec(block)?.[1];
  if (name && ver && sum) cargoHashes.set(`${name}@${ver}`, sum);
}

// 2) cargo metadata（--locked 保证与 Cargo.lock 一致）
const metaArgs = ["metadata", "--format-version", "1", "--locked"];
if (offline) metaArgs.push("--offline");
const md = spawnSync("cargo", metaArgs, { cwd: ROOT, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
if (md.status !== 0) {
  console.error("cargo metadata 失败：", (md.stderr || "").slice(-1500));
  process.exit(1);
}
const meta = JSON.parse(md.stdout);

function licenseEntry(raw) {
  const s = (raw || "").trim();
  if (!s) return undefined;
  // 简单判定：含 "/" 或 "Unlicense/MIT" 等非 SPDX 写法用 name，其余用 SPDX expression
  if (s.includes("/") || !/[A-Za-z0-9-]/.test(s)) return [{ license: { name: s } }];
  return [{ expression: s }];
}

const cargoComps = new Map();
for (const p of meta.packages) {
  if (p.name === "yonghe-srt-doublekiller") continue; // 主组件在 metadata.component
  const key = `${p.name}@${p.version}`;
  if (cargoComps.has(key)) continue;
  const comp = {
    type: "library",
    "bom-ref": `pkg:cargo/${p.name}@${p.version}`,
    name: p.name,
    version: p.version,
    purl: `pkg:cargo/${p.name}@${p.version}`,
  };
  const lic = licenseEntry(p.license);
  if (lic) comp.licenses = lic;
  const sum = cargoHashes.get(key);
  if (sum) comp.hashes = [{ alg: "SHA-256", content: sum }];
  cargoComps.set(key, comp);
}

// 3) npm 包（package-lock.json v3 packages）
const lock = JSON.parse(fs.readFileSync(path.join(ROOT, "package-lock.json"), "utf8"));
const npmComps = new Map();
for (const [key, entry] of Object.entries(lock.packages || {})) {
  if (!key) continue; // 根项目本身
  if (!entry || entry.link || !entry.version) continue;
  const idx = key.lastIndexOf("node_modules/");
  const name = idx >= 0 ? key.slice(idx + "node_modules/".length) : key;
  if (!name || name.startsWith(".")) continue;
  const id = `${name}@${entry.version}`;
  if (npmComps.has(id)) continue;
  let purlName = name;
  if (name.startsWith("@")) {
    const [scope, pkgName] = name.split("/");
    purlName = `${encodeURIComponent(scope)}/${encodeURIComponent(pkgName || "")}`;
  } else {
    purlName = encodeURIComponent(name);
  }
  const comp = {
    type: "library",
    "bom-ref": `pkg:npm/${id}`,
    name,
    version: entry.version,
    purl: `pkg:npm/${purlName}@${entry.version}`,
  };
  if (typeof entry.integrity === "string" && entry.integrity.startsWith("sha512-")) {
    try {
      const hex = Buffer.from(entry.integrity.slice("sha512-".length), "base64").toString("hex");
      comp.hashes = [{ alg: "SHA-512", content: hex }];
    } catch {
      /* ignore malformed integrity */
    }
  }
  if (entry.dev) comp.properties = [{ name: "cdx:npm:dev", value: "true" }];
  npmComps.set(id, comp);
}

const components = [...cargoComps.values(), ...npmComps.values()].sort((a, b) =>
  a["bom-ref"].localeCompare(b["bom-ref"], "en"),
);

const bom = {
  bomFormat: "CycloneDX",
  specVersion: "1.5",
  serialNumber: `urn:uuid:${crypto.randomUUID()}`,
  version: 1,
  metadata: {
    timestamp: new Date().toISOString(),
    tools: [{ vendor: "YongHe-SRT-DoubleKiller", name: "make_sbom.mjs", version: "1.0.0" }],
    component: {
      type: "application",
      "bom-ref": `pkg:cargo/yonghe-srt-doublekiller@${version}`,
      name: "yonghe-srt-doublekiller",
      version,
      licenses: [{ license: { id: "MIT" } }],
      purl: `pkg:cargo/yonghe-srt-doublekiller@${version}`,
    },
  },
  components,
};

fs.writeFileSync(outFile, JSON.stringify(bom, null, 2) + "\n", "utf8");
const size = fs.statSync(outFile).size;
console.log(
  `SBOM: PASS（CycloneDX 1.5，cargo ${cargoComps.size} 组件 + npm ${npmComps.size} 组件 = ${components.length}，${size}B -> ${outFile}）`,
);
