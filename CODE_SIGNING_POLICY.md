# Code signing policy

[English](CODE_SIGNING_POLICY.md) | [中文](CODE_SIGNING_POLICY.zh.md)

## Project

- Project: **YongHe-SRT-DoubleKiller** (泳和字幕内容重复清理)
- Source repository: <https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller>
- Download / release page: <https://github.com/liyonghe-liyonghe/YongHe-SRT-DoubleKiller/releases>
- License: MIT (OSI-approved; see [LICENSE](LICENSE))
- Contact: repository owner [@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe) via GitHub Issues / Security advisories

## Free code signing provided by SignPath.io

Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

Windows release artifacts (NSIS installer, portable executable, and CLI executable) are intended to be code-signed through SignPath.io using a certificate issued by SignPath Foundation once the project’s application is approved. Each release signing request requires manual approval by a project Approver. Only binaries built from source code in this repository by the GitHub Actions workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) are submitted for signing. The signed packages may include unsigned upstream open-source libraries and system components (for example WebView2 / system libraries).

Current status (v0.14.0, 2026-12-24): the SignPath Foundation application was submitted on 2026-12-24 and is awaiting SignPath Foundation review/approval, so the published v0.14.0 Windows binaries are **unsigned**. Until signing is enabled, releases provide `SHA256SUMS`, `sbom.cdx.json`, and GitHub build provenance attestations; verification and SmartScreen guidance are in [docs/VERIFYING_RELEASES.md](docs/VERIFYING_RELEASES.md).

## Team roles

This is currently a single-maintainer project; the repository owner holds all roles below until additional maintainers are appointed (changes will be recorded in this file and in repository permissions):

- **Authors / Committers** (trusted to modify source code without additional reviews): 李泳和 ([@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe))
- **Reviewers** (review changes proposed by people who are not committers): 李泳和 ([@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe))
- **Approvers** (approve each code signing request / release): 李泳和 ([@liyonghe-liyonghe](https://github.com/liyonghe-liyonghe))

### Security requirements for contributors

All project team members must use multi-factor authentication for both SignPath and GitHub repository access. Changes from non-committers must be reviewed by a team member before merging, and every code signing request requires approval by a project Approver.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

- The application runs locally and does not upload subtitle files, configuration, logs, or telemetry.
- Presets are imported from local files only; there is no in-app preset store or automatic network download.
- Network access occurs only when the user explicitly requests it (for example opening the project’s GitHub homepage in the system default browser or downloading a release from GitHub).
- Third-party components included in the build are listed in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) with license texts in `licenses/`; none of them are used to collect or transmit user data by this project.
