#!/usr/bin/env node
// 生成与历史演示同构的可复现字幕演示目录（阶段五 · README 截图素材）。
// 用法：node scripts/make_demo_fixtures.mjs [目标目录]
//   默认目标：Windows 为 D:\YongHe-SRT-Demo，其它平台为 ./YongHe-SRT-Demo
// 输出 3 个子目录共 9 个字幕文件（SRT/ASS/VTT/LRC + GBK 编码样例），内容固定、可重复生成。
import fs from "node:fs";
import path from "node:path";

const target = path.resolve(
  process.argv[2] || (process.platform === "win32" ? "D:\\YongHe-SRT-Demo" : path.join(process.cwd(), "YongHe-SRT-Demo")),
);

const dirs = ["样式示例", "第01集", "第02集"];

const crlf = (lines) => lines.join("\r\n") + "\r\n";

const files = {
  // ---- 样式示例：ASS 样式渲染 / LRC / VTT ----
  "样式示例/样式渲染.ass": crlf([
    "[Script Info]",
    "Title: 样式渲染示例",
    "ScriptType: v4.00+",
    "PlayResX: 1280",
    "PlayResY: 720",
    "WrapStyle: 0",
    "",
    "[V4+ Styles]",
    "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding",
    "Style: Default,Microsoft YaHei,36,&H00FFFFFF,&H000000FF,&H00000000,&H64000000,-1,0,0,0,100,100,0,0,1,2,0,2,20,20,24,1",
    "",
    "[Events]",
    "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text",
    "Dialogue: 0,0:00:01.00,0:00:03.20,Default,,0,0,0,,{\\b1}重复内容测试重复内容测试重复内容测试{\\b0}",
    "Dialogue: 0,0:00:03.60,0:00:06.00,Default,,0,0,0,,{\\i1}重复内容测试重复内容测试重复内容测试{\\i0}",
    "Dialogue: 0,0:00:06.40,0:00:08.80,Default,,0,0,0,,{\\u1}重复内容测试重复内容测试重复内容测试{\\u0}",
    "Dialogue: 0,0:00:09.20,0:00:11.60,Default,,0,0,0,,{\\c&H00B0FF&\\fs44}重复内容测试重复内容测试重复内容测试{\\c&HFFFFFF&\\fs36}",
  ]),
  "样式示例/歌词示例.lrc": crlf([
    "[ti:歌词示例]",
    "[ar:YongHe-SRT-DoubleKiller]",
    "[00:01.00]好的好的好的，我们开始吧",
    "[00:04.00]谢谢你谢谢你，一直陪着我",
    "[00:07.50]这一段歌词需要压缩重复的片段重复的片段重复的片段",
    "[00:11.00]再见再见，明天见",
  ]),
  "样式示例/视频字幕.vtt": crlf([
    "WEBVTT",
    "",
    "1",
    "00:00:01.000 --> 00:00:03.000",
    "这是 VTT 字幕，请稍等一下下下下。",
    "",
    "2",
    "00:00:04.000 --> 00:00:06.000",
    "好的好的，我们继续看下去。",
  ]),

  // ---- 第01集 ----
  "第01集/第01集-时间重叠.srt": crlf([
    "1",
    "00:00:01,000 --> 00:00:04,000",
    "同一时间只有一句话。",
    "",
    "2",
    "00:00:03,000 --> 00:00:06,000",
    "同一时间只有一句话。",
    "",
    "3",
    "00:00:07,000 --> 00:00:09,000",
    "时间轴冲突需要检测出来。",
    "",
    "4",
    "00:00:08,200 --> 00:00:10,500",
    "时间轴冲突需要检测出来。",
  ]),
  "第01集/第01集-行内重复.srt": crlf([
    "1",
    "00:00:01,000 --> 00:00:03,000",
    "谢谢谢谢谢谢，大家晚上好。",
    "",
    "2",
    "00:00:03,500 --> 00:00:05,500",
    "这个这个这个我知道了。",
    "",
    "3",
    "00:00:06,000 --> 00:00:08,000",
    "马上马上马上就好。",
    "",
    "4",
    "00:00:08,500 --> 00:00:10,500",
    "真的真的真的很好用。",
  ]),
  "第01集/第01集-重复片段.srt": crlf([
    "1",
    "00:00:01,000 --> 00:00:02,800",
    "他说他说他说，很高兴认识你",
    "",
    "2",
    "00:00:03,000 --> 00:00:05,000",
    "这段字幕需要压缩一下重复的片段重复的片段重复的片段",
    "",
    "3",
    "00:00:05,500 --> 00:00:07,200",
    "好的好的好的，我们马上开始",
    "",
    "4",
    "00:00:07,700 --> 00:00:09,800",
    "记得点赞收藏，我们下期再见下期再见下期再见",
  ]),

  // ---- 第02集 ----
  // GBK/GB18030 编码固定样例（base64 预热，避免依赖运行时转码库）
  "第02集/第02集-GBK编码.srt": Buffer.from(
    "MQ0KMDA6MDA6MDEsMDAwIC0tPiAwMDowMDowMywwMDANCtXiyscgR0JLILHgwuu1xLLiytTX1sS7o6zX1sS719bEu9fWxLuhow0KDQoyDQowMDowMDowNCwwMDAgLS0+IDAwOjAwOjA2LDAwMA0Kx+u87LLitb3O0rXEseDC66Os0LvQu9C70LvQu9C7oaMNCg==",
    "base64",
  ),
  "第02集/第02集-正常字幕.srt": crlf([
    "1",
    "00:00:01,000 --> 00:00:03,000",
    "这一条字幕没有任何重复内容。",
    "",
    "2",
    "00:00:04,000 --> 00:00:06,000",
    "它会被完整保留，用来对照清理结果。",
  ]),
  "第02集/第02集-连续重复.srt": crlf([
    "1",
    "00:00:01,000 --> 00:00:02,500",
    "连续重复的字幕行。",
    "",
    "2",
    "00:00:02,600 --> 00:00:04,000",
    "连续重复的字幕行。",
    "",
    "3",
    "00:00:04,500 --> 00:00:06,000",
    "后面的正常字幕。",
    "",
    "4",
    "00:00:06,200 --> 00:00:07,500",
    "后面的正常字幕。",
  ]),
};

// 注意：Node 25 在 Windows 上 fs.rmSync(recursive) 存在原生崩溃（0xC0000409），改用逐文件清理 + rmdirSync
function removeDirSafe(dir) {
  if (!fs.existsSync(dir)) return;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, ent.name);
    if (ent.isDirectory()) removeDirSafe(p);
    else fs.unlinkSync(p);
  }
  fs.rmdirSync(dir);
}

fs.mkdirSync(target, { recursive: true });
for (const d of dirs) {
  const p = path.join(target, d);
  removeDirSafe(p);
  fs.mkdirSync(p, { recursive: true });
}
for (const [rel, content] of Object.entries(files)) {
  fs.writeFileSync(path.join(target, rel), content);
}

const count = Object.keys(files).length;
console.log(`DEMO-FIXTURES: PASS（${target}，${dirs.length} 个目录 / ${count} 个字幕文件）`);
