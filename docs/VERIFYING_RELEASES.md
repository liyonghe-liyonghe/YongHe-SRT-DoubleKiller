# 发布产物校验手册（VERIFYING RELEASES）

本手册说明如何校验 YongHe-SRT-DoubleKiller（泳和字幕内容重复清理）GitHub Release 附件的完整性、构建来源与签名状态。应用运行期零联网、不上传任何文件；下文校验步骤由用户在校验时主动联网执行（GitHub 附件下载与来源证明查询）。

## 1. 当前签名状态（v0.14.0，2026-12-24）

- **Windows 构建当前未签名**。按方案 §7.4：首选向 SignPath Foundation 申请开源项目免费代码签名；仓库侧 SignPath 要求的公开 [Code signing policy](../CODE_SIGNING_POLICY.md)（角色职责、MFA 要求、隐私政策、`Free code signing provided by SignPath.io, certificate by SignPath Foundation` 声明）已就绪；SignPath 官网申请表已于 2026-12-24 由维护者本人完成 reCAPTCHA、MFA 与条款确认并提交（页面回执：Form submitted / Thank you, we'll be in touch soon），目前等待 SignPath Foundation 人工审核（尚未获批）。因此本版本按**降级路径（路径 B）**发布：不接证书、不阻塞发布，以 `SHA256SUMS` + GitHub 构建来源证明 + SBOM 作为完整性信任锚。
- 代码签名政策详情见 [CODE_SIGNING_POLICY.md](../CODE_SIGNING_POLICY.md)（中文：[CODE_SIGNING_POLICY.zh.md](../CODE_SIGNING_POLICY.zh.md)）。
- **SmartScreen 提示**：未签名 exe / 安装包在 Windows 首次运行时可能被 SmartScreen 拦截，显示“Windows 已保护你的电脑”。请在确认下载来源为官方 GitHub Release 后点击“更多信息 → 仍要运行”，并按 §3、§4 核对校验和与来源证明后再运行。
- **签名接入位已保留**：`.github/workflows/release.yml` 内置签名接入步骤；维护者获批 SignPath Foundation 或接入商业证书后，在仓库 Secrets 配置 `WINDOWS_SIGN_COMMAND`（外部签名命令/服务）或 `WINDOWS_CERTIFICATE_THUMBPRINT`（证书指纹，可配 `WINDOWS_CERT_DIGEST` / `WINDOWS_TIMESTAMP_URL`），即可在后续标签构建中自动启用签名与 `signtool verify /pa` 断言，无需改动业务代码。启用后请同步更新本节与 README 的未签名说明。

## 2. 发布附件清单

下方 `<ver>` 为当前版本号（v0.14.0 示例，实际以 Release 页面与 `SHA256SUMS` 为准）：

| 附件 | 平台 / 用途 |
|---|---|
| `YongHe-SRT-DoubleKiller_<ver>_x64-setup.exe` | Windows NSIS 安装包（当前用户安装） |
| `yonghe-srt-doublekiller.exe` | Windows 绿色版（免安装） |
| `YongHe-SRT-DoubleKiller_<ver>_amd64.deb` | Linux Debian/Ubuntu 安装包（ubuntu-22.04 构建） |
| `YongHe-SRT-DoubleKiller_<ver>_amd64.AppImage` | Linux 便携 AppImage（ubuntu-22.04 构建） |
| `srtkiller-v<ver>-windows-x64.zip` | Windows CLI（`srtkiller.exe` + 内置预设 `presets/`） |
| `srtkiller-v<ver>-linux-x64.tar.gz` | Linux CLI（`srtkiller` + 内置预设 `presets/`） |
| `YongHe-SRT-DoubleKiller-presets-v<ver>.tar.gz` | 内置场景预设包（`presets/` 全量） |
| `SHA256SUMS` | 以上全部附件的 SHA-256 校验和 |
| `sbom.cdx.json` | CycloneDX 1.5 软件物料清单（Cargo 组件 + npm 包） |

另：`.github/workflows/release.yml` 在匹配 `v*` 标签推送时还会向 GitHub Artifact Attestations 服务登记每个附件的构建来源证明（不产生额外下载文件，见 §4）。

## 3. SHA-256 校验

先下载 `SHA256SUMS` 与待校验附件到同一目录，再执行：

**Linux**

```bash
sha256sum -c SHA256SUMS
# 仅校验单个文件：
sha256sum -c SHA256SUMS --ignore-missing
```

**macOS**

```bash
shasum -a 256 -c SHA256SUMS
```

**Windows（PowerShell）**

```powershell
Get-FileHash .\YongHe-SRT-DoubleKiller_0.14.0_x64-setup.exe -Algorithm SHA256
# 或逐个比对（示例：安装包）：
(Get-FileHash .\YongHe-SRT-DoubleKiller_0.14.0_x64-setup.exe -Algorithm SHA256).Hash.ToLower()
# 对照 SHA256SUMS 中同文件行的哈希值
```

- 每个下载附件计算出的 SHA-256 十六进制值必须与 `SHA256SUMS` 对应行完全一致；不一致时请勿运行并重新下载/反馈。
- `SHA256SUMS` 由 `release.yml` 的 `release` 作业对最终附件统一计算生成（`sha256sum`，按文件名排序），并随 Release 发布。

## 4. GitHub 构建来源证明（Artifact Attestations）

每个 Release 附件都由 GitHub Actions 的 `actions/attest-build-provenance` 生成签署的来源证明，证明该文件并非本地伪造，而是由本仓库的发布流水线构建：

```bash
# 安装 GitHub CLI（https://cli.github.com/）后，对下载的任意附件执行：
gh attestation verify .\YongHe-SRT-DoubleKiller_0.14.0_x64-setup.exe -R liyonghe-liyonghe/YongHe-SRT-DoubleKiller
# Linux 示例：
gh attestation verify ./YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage -R liyonghe-liyonghe/YongHe-SRT-DoubleKiller
```

输出应显示验证通过并列出签名工作流（`.github/workflows/release.yml`）、提交与触发事件（`v*` 标签）；若验证失败，请勿运行该附件。

## 5. SBOM（软件物料清单）

- `sbom.cdx.json` 为 CycloneDX 1.5 JSON，由 `scripts/make_sbom.mjs` 生成：包含 Cargo 全部依赖（名称、版本、许可证、purl、Cargo.lock 的 SHA-256 校验和）与 `package-lock.json` 中的 npm 包（名称、版本、purl、integrity SHA-512）。
- 可直接用任意 CycloneDX 兼容工具（如 Dependency-Track、`cyclonedx-cli`、OWASP Dependency-Check 等）读取，也可用文本编辑器/`jq` 查看：

```bash
node -e "const b=require('./sbom.cdx.json'); console.log(b.bomFormat, b.specVersion, b.components.length, 'components')"
```

- 直接依赖及其许可归档清单见 `THIRD_PARTY_NOTICES.md` 与 `licenses/`；本项目自身许可见 `LICENSE`（MIT）。

## 6. Windows 签名验证（获批并启用签名后）

当 `release.yml` 配置签名接入位后，以下验证步骤应在发布前全部通过（签名启用后的版本执行）：

```bat
signtool verify /pa /v YongHe-SRT-DoubleKiller_0.14.0_x64-setup.exe
signtool verify /pa /v yonghe-srt-doublekiller.exe
signtool verify /pa /v srtkiller.exe
```

- 要求：NSIS 安装包、绿色 exe、CLI exe 三者 `signtool verify /pa` 退出码为 0，且证书主体、时间戳服务与发布说明一致；验证日志作为 Release 工件留档。
- **当前未签名版本**执行 `signtool verify /pa` 会提示未签名（无签名），这属于降级路径的预期行为；请使用 §3 的 SHA256 与 §4 的来源证明完成校验。签名状态变更后，本手册 §1 与 README「关于 Windows 代码签名与校验」会同步更新。

## 7. Linux 包校验

```bash
# .deb 元数据与文件清单
dpkg-deb -I YongHe-SRT-DoubleKiller_0.14.0_amd64.deb
dpkg-deb -c YongHe-SRT-DoubleKiller_0.14.0_amd64.deb | head

# AppImage 校验和与运行
sha256sum YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage
chmod +x YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage
./YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage
```

`.deb` / `.AppImage` 在 ubuntu-22.04 构建并在 ubuntu-22.04 与 ubuntu-24.04 两个环境做启动验证（发布流水线自动执行）；如遇 FUSE 限制，可用 `APPIMAGE_EXTRACT_AND_RUN=1 ./YongHe-SRT-DoubleKiller_0.14.0_amd64.AppImage` 运行。

## 8. 从源码复现

如需自行从源码构建并与发布产物对照，按 `README.md` / `README.zh.md`「从源码构建」执行；发布完整流程与本地校验脚本见 `docs/RELEASING.md`（`node scripts/check_release_meta.mjs`、`node scripts/make_sbom.mjs`、`node scripts/release_notes.mjs --check`、`pwsh -File scripts/coverage_e2e.ps1` 等）。发现校验异常或安全问题请按 `SECURITY.md` 私下报告。
