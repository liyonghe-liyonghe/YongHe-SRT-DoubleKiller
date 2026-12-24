# 社区预设（presets/community/）

- 这里存放社区贡献的 `*.srtpreset.json`（schema v1，见 `docs/presets.md` 与 `schema/srtpreset.schema.json`）。
- 起步阶段与主仓库同库维护；规模变大后可拆独立仓库。
- 提交前自检：`srtkiller presets validate presets/community/<id>.srtpreset.json`；PR 按 `.github/PRESET_SUBMISSION_TEMPLATE.md` 填写。
- `example.srtpreset.json` 仅为格式模板（id=`community-example`），请勿直接作为场景预设发布。
- 应用内不做在线商店、不自动联网下载；所有预设均以本地文件显式导入。
