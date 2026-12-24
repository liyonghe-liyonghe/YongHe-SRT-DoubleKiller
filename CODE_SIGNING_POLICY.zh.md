# 代码签名政策（Code signing policy）

[English](CODE_SIGNING_POLICY.md) | [中文](CODE_SIGNING_POLICY.zh.md)

## 项目信息

- 项目：**YongHe-SRT-DoubleKiller**（泳和字幕内容重复清理）
- 源码仓库：<https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller>
- 下载 / 发布页：<https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller/releases>
- 许可证：MIT（OSI 认可的开源许可证，见 [LICENSE](LICENSE)）
- 联系方式：仓库所有者 [@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe)（经 GitHub Issues / Security advisories）

## 免费代码签名提供方

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

项目的 SignPath Foundation 申请获批后，Windows 发布产物（NSIS 安装包、绿色版可执行文件、CLI 可执行文件）将通过 SignPath.io 使用 SignPath Foundation 签发的证书进行代码签名。每次发布签名请求均需由项目 Approver 人工批准；只有由本仓库 GitHub Actions 工作流 [`.github/workflows/release.yml`](.github/workflows/release.yml) 从本仓库源码构建的二进制才会提交签名。签名包中可能包含未签名的上游开源库与系统组件（例如 WebView2 / 系统库）。

当前状态（v0.14.0，2026-12-24）：SignPath Foundation 申请已于 2026-12-24 提交，正在等待 SignPath Foundation 审核/批准（尚未获批），因此已发布的 v0.14.0 Windows 二进制**未签名**；在启用签名前，发布提供 `SHA256SUMS`、`sbom.cdx.json` 与 GitHub 构建来源证明，校验步骤与 SmartScreen 提示见 [docs/VERIFYING_RELEASES.md](docs/VERIFYING_RELEASES.md)。

## 团队角色

本项目当前为单一维护者项目；在新增维护者之前，下列角色均由仓库所有者承担（变更将记录于本文件与仓库权限设置）：

- **Authors / Committers（可直接修改源码）**：李泳和（[@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe)）
- **Reviewers（审核非 Committer 提交的变更）**：李泳和（[@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe)）
- **Approvers（逐次批准代码签名请求 / 发布）**：李泳和（[@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe)）

### 贡献者安全要求

所有项目团队成员必须对 SignPath 与 GitHub 仓库访问启用多因素认证（MFA）。非 Committer 的变更在合并前必须由团队成员审核，每次代码签名请求必须由项目 Approver 批准。

## 隐私政策

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

- 本程序完全本地运行，不上传字幕文件、配置、日志或遥测数据。
- 预设只做本地文件导入，无应用内预设商店或自动联网下载。
- 仅当用户明确请求时才发生网络访问（例如用系统默认浏览器打开项目 GitHub 主页，或从 GitHub 下载发布版本）。
- 构建中包含的第三方组件及许可全文见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 与 `licenses/`；本项目未使用它们收集或传输用户数据。
