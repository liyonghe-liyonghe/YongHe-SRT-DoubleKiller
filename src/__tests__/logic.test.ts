import { describe, expect, it } from "vitest";
import { filterRows, reviewToggleAction, summarize } from "../logic";

describe("reviewToggleAction（审阅状态切换）", () => {
  it("未审阅点击 approve → approve；再点 approve → toggle-off（取消）", () => {
    expect(reviewToggleAction("", "approve")).toBe("approve");
    expect(reviewToggleAction("approved", "approve")).toBe("toggle-off");
  });
  it("未审阅点击 reject → reject；再点 reject → toggle-off", () => {
    expect(reviewToggleAction("", "reject")).toBe("reject");
    expect(reviewToggleAction("rejected", "reject")).toBe("toggle-off");
  });
  it("已审阅一侧切换另一侧：approved → reject / rejected → approve", () => {
    expect(reviewToggleAction("approved", "reject")).toBe("reject");
    expect(reviewToggleAction("rejected", "approve")).toBe("approve");
  });
});

describe("filterRows（文件筛选）", () => {
  const rows = [
    { path: "D:/subs/a.srt", entries: 10, changed: 2, modified: true, status: "ok" },
    { path: "D:/subs/b.ass", entries: 8, changed: 0, modified: false, status: "ok" },
    { path: "E:/movie/C.VTT", entries: 0, changed: 0, modified: false, status: "error" },
    { path: "D:/subs/clean.srt", entries: 5, changed: 0, modified: false, status: "ok" },
  ];
  it("空条件返回全部", () => {
    expect(filterRows(rows, {})).toHaveLength(4);
  });
  it("关键字大小写不敏感且只匹配路径", () => {
    expect(filterRows(rows, { query: "c.vtt" }).map((r) => r.path)).toEqual(["E:/movie/C.VTT"]);
    expect(filterRows(rows, { query: "  SUBS " }).length).toBe(3);
  });
  it("仅显示有改动：modified 或 changed>0", () => {
    expect(filterRows(rows, { onlyChanged: true }).map((r) => r.path)).toEqual(["D:/subs/a.srt"]);
  });
  it("状态过滤 all 等同不过滤；error 仅失败文件", () => {
    expect(filterRows(rows, { status: "all" })).toHaveLength(4);
    expect(filterRows(rows, { status: "error" }).map((r) => r.path)).toEqual(["E:/movie/C.VTT"]);
  });
  it("组合条件（关键字 + 状态 + 仅改动）", () => {
    expect(filterRows(rows, { query: "subs", onlyChanged: true, status: "ok" }).map((r) => r.path)).toEqual(["D:/subs/a.srt"]);
  });
  it("不修改原数组", () => {
    const copy = rows.slice();
    filterRows(rows, { query: "a" });
    expect(rows).toEqual(copy);
  });
});

describe("summarize（统计计算）", () => {
  it("空列表全 0 且占比 0", () => {
    expect(summarize([])).toEqual({
      files: 0, okFiles: 0, errorFiles: 0, modifiedFiles: 0,
      totalEntries: 0, changedEntries: 0, overlaps: 0, consecutives: 0, changedRatio: 0,
    });
  });
  it("聚合成功/失败、改动文件（modified 或 changed>0）、条目与信号计数", () => {
    const s = summarize([
      { entries: 10, changed: 2, modified: true, overlaps: 1, consecutives: 0, status: "ok" },
      { entries: 10, changed: 0, modified: false, overlaps: 0, consecutives: 2, status: "ok" },
      { entries: 0, changed: 0, modified: false, status: "error" },
      { entries: 10, changed: 3, modified: false, status: "ok" }, // 仅凭 changed>0 也计改动文件
    ]);
    expect(s.files).toBe(4);
    expect(s.okFiles).toBe(3);
    expect(s.errorFiles).toBe(1);
    expect(s.modifiedFiles).toBe(2);
    expect(s.totalEntries).toBe(30);
    expect(s.changedEntries).toBe(5);
    expect(s.overlaps).toBe(1);
    expect(s.consecutives).toBe(2);
    expect(s.changedRatio).toBe(0.1667);
  });
  it("占比按 4 位小数四舍五入", () => {
    expect(summarize([{ entries: 3, changed: 1 }]).changedRatio).toBe(0.3333);
    expect(summarize([{ entries: 3, changed: 2 }]).changedRatio).toBe(0.6667);
  });
});
