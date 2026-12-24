# 预设提交模板（PRESET SUBMISSION TEMPLATE）

> 提交社区预设（`presets/community/<id>.srtpreset.json`）时请按本模板填写 PR 描述。

## 1. 预设信息

- 预设 id：`<id>`（小写连字符，不得与内置/已合并预设重复）
- 版本：`<x.y.z>`；`minAppVersion`：`<x.y.z>`
- 适用场景 / 不适用场景：
- 与内置预设的差异（检测维度、`keep_repeats`、`append_spaces`、`symbols` 等）：

## 2. 参数依据

- 在哪些语料上做过对照（如 `bench/corpus/synthetic/<category>`、真实素材、自有样例）：
- 关键指标（条目级 Precision / Recall、clean-control 误改条目、受保护片段被删比例）：
- 是否新增/修改 benchmark 断言日志（`bench/results/`）：

## 3. 提交前自检

- [ ] `presets/community/<id>.srtpreset.json` 符合 `schema/srtpreset.schema.json`（仅 CleanRules 字段、无未知字段、数值边界 0–10）
- [ ] 本地运行 `srtkiller presets validate presets/community/<id>.srtpreset.json` 通过
- [ ] 本地运行 `python bench/verify_presets.py --gate` 内置预设断言仍全部通过
- [ ] 未修改 `presets/` 下内置预设文件（如需修改内置预设，请另开 Issue 说明并附 benchmark 断言）
- [ ] 文档/描述写明本地导入定位，不引入联网下载或在线商店
