# 第三方组件声明（THIRD-PARTY NOTICES）

YongHe-SRT-DoubleKiller（泳和字幕内容重复清理）以 MIT 许可发布（见 `LICENSE`）。本项目在构建或运行期使用了下列第三方开源组件；各组件的原始许可全文归档于 `licenses/` 目录（25 个文件，每个组件一份）。版本号为 `src-tauri/Cargo.lock` 与 `package-lock.json` 的锁定版本（核对日期：2026-12-24）；内置帮助中心 15 种语言的「开源组件致谢」表与本清单逐项一致（Rust 18 项 + npm 7 项，共 25 项）。

## Rust 直接依赖（18 项）

声明于 `src-tauri/Cargo.toml`（tauri-build 仅构建期使用）：

| 组件 | 版本 | 许可 | 许可全文归档 |
|---|---|---|---|
| tauri | 2.13.1 | MIT OR Apache-2.0 | `licenses/tauri-LICENSE.txt` |
| tauri-build | 2.8.1 | MIT OR Apache-2.0 | `licenses/tauri-build-LICENSE.txt` |
| tauri-plugin-dialog | 2.9.0 | MIT OR Apache-2.0 | `licenses/tauri-plugin-dialog-LICENSE.txt` |
| tauri-plugin-opener | 2.7.3 | MIT OR Apache-2.0 | `licenses/tauri-plugin-opener-LICENSE.txt` |
| tauri-plugin-clipboard-manager | 2.5.0 | MIT OR Apache-2.0 | `licenses/tauri-plugin-clipboard-manager-LICENSE.txt` |
| tauri-plugin-single-instance | 2.5.5 | MIT OR Apache-2.0 | `licenses/tauri-plugin-single-instance-LICENSE.txt` |
| serde | 1.0.230 | MIT OR Apache-2.0 | `licenses/serde-LICENSE.txt` |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | `licenses/serde_json-LICENSE.txt` |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | `licenses/encoding_rs-LICENSE.txt` |
| chardetng | 0.1.17 | Apache-2.0 OR MIT | `licenses/chardetng-LICENSE.txt` |
| walkdir | 2.5.1 | Unlicense/MIT | `licenses/walkdir-LICENSE.txt` |
| rayon | 1.12.0 | MIT OR Apache-2.0 | `licenses/rayon-LICENSE.txt` |
| trash | 5.4.2 | MIT | `licenses/trash-LICENSE.txt` |
| notify | 6.1.1 | CC0-1.0 | `licenses/notify-LICENSE.txt` |
| regex | 1.13.2 | MIT OR Apache-2.0 | `licenses/regex-LICENSE.txt` |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | `licenses/parking_lot-LICENSE.txt` |
| chrono | 0.4.46 | MIT OR Apache-2.0 | `licenses/chrono-LICENSE.txt` |
| rand | 0.8.8 | MIT OR Apache-2.0 | `licenses/rand-LICENSE.txt` |

## 前端 npm 直接依赖（7 项）

声明于 `package.json`（@tauri-apps/cli、typescript、vite 为开发/构建期依赖，同样随源码分发）：

| 组件 | 版本 | 许可 | 许可全文归档 |
|---|---|---|---|
| @tauri-apps/api | 2.13.0 | Apache-2.0 OR MIT | `licenses/tauri-apps-api-LICENSE.txt` |
| @tauri-apps/plugin-clipboard-manager | 2.5.0 | MIT OR Apache-2.0 | `licenses/tauri-apps-plugin-clipboard-manager-LICENSE.txt` |
| @tauri-apps/plugin-dialog | 2.9.0 | MIT OR Apache-2.0 | `licenses/tauri-apps-plugin-dialog-LICENSE.txt` |
| @tauri-apps/plugin-opener | 2.7.3 | MIT OR Apache-2.0 | `licenses/tauri-apps-plugin-opener-LICENSE.txt` |
| @tauri-apps/cli | 2.13.1 | Apache-2.0 OR MIT | `licenses/tauri-apps-cli-LICENSE.txt` |
| typescript | 5.9.3 | Apache-2.0 | `licenses/typescript-LICENSE.txt` |
| vite | 6.4.6 | MIT | `licenses/vite-LICENSE.txt` |

## 特别说明

- **encoding_rs** 包含 BSD-3-Clause 附加条款，详见 `licenses/encoding_rs-LICENSE.txt`。
- **notify** 采用 CC0-1.0，详见 `licenses/notify-LICENSE.txt`。
- **walkdir** 采用 Unlicense/MIT 双许可，详见 `licenses/walkdir-LICENSE.txt`。

## 维护约定

- 新增、升级或移除直接依赖时，须同步更新本文件、`licenses/` 目录（每个组件一份许可全文）与 `src/generated/help_i18n.ts` 中 15 种语言的「开源组件致谢」表，并运行 `node scripts/check_release_meta.mjs` 校验（要求 `RELEASE-META: PASS`）。
- 本清单仅列出直接依赖；传递依赖的许可信息见发行附件 `sbom.cdx.json`（CycloneDX SBOM，由 `scripts/make_sbom.mjs` 生成）。
