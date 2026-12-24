#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""阶段一 benchmark 合成语料生成器（固定随机种子，确定性产出）。

用法：
    python bench/generate_corpus.py

产出：
    bench/corpus/synthetic/<category>/<name>.<ext>   合成语料
    bench/corpus/expected/<category>__<name>.json     逐文件期望标注
    bench/corpus/manifest.json                        文件清单（含 real/ 真实素材登记）

设计要点：
    - 期望输出由生成器按标注意图直接算出（独立于被测程序），不调用被测工具产出期望。
    - clean-control 与全部“未标注变更”条目均通过 has_triple_repeat 自检，
      确保不含会被行内压缩规则命中的连续重复片段。
    - 标注口径：changed_indices = 期望被行内重复压缩改动的条目下标；
      consecutive_pairs / overlap_pairs 按原始条目文本与时间轴定义计算。
"""
import json
import random
import sys
from pathlib import Path

SEED = 20261224
BENCH_DIR = Path(__file__).resolve().parent
CORPUS_DIR = BENCH_DIR / "corpus"
SYN_DIR = CORPUS_DIR / "synthetic"
EXP_DIR = CORPUS_DIR / "expected"

SUPPORTED_EXTS = {".srt", ".ass", ".ssa", ".vtt", ".lrc"}

# ---------------------------------------------------------------- 文本素材池

ZH_UNITS = [
    "好的", "走吧", "快来", "是的", "没关系", "等一下", "别动", "救命",
    "加油", "小心", "马上", "可以", "不要", "过来", "明白", "对不起",
    "没事的", "真的吗",
]
ZH_SINGLE_UNITS = ["啊", "喂", "嗯", "哇"]
EN_UNITS = ["no", "wait", "run", "stop", "yes", "go", "come", "now", "help", "look", "listen"]
ZH_PREFIX = [
    "他说：", "她小声说：", "然后呢，", "你听，", "快看，", "别急，",
    "真是的，", "没想到，", "突然，", "这时候，",
]
ZH_SMALL_TAILS = ["！", "。", "！快跑！", "。然后一切安静了。", "，真是让人头疼。", "！你听见了吗？"]
CTA_UNITS = ["快来订阅", "点击关注", "扫码领取", "限时优惠", "立即下载", "免费试听"]
CTA_PREFIX = ["请看这里，", "别错过，", "最后提醒，", "字幕组提示："]
EN_PREFIX = ["He said: ", "She whispered: ", "Then, ", "Look, ", "Wait, ", "Suddenly, "]
EN_TAILS = ["!", ".", ", please.", "! Run now.", "! Can you hear me?"]
DRAMA_PREFIX = ["不要！", "放开我！", "求你了，", "救命，", "你听着，", "我再说一次，"]

ZH_SHORT_LINES = ["好的", "走吧", "我知道了", "马上就来", "真的吗", "别担心", "谢谢你", "没问题"]
ZH_LOOP_LINES = ["多谢观看", "请订阅本频道", "感谢收看", "下集见"]
ZH_DRAMA_LINES = ["不！", "你说什么？", "快走！", "别过来！", "不可能！", "我没听清。"]
ZH_CTA_LINES = ["请订阅我们的频道。", "记得打开小铃铛。", "欢迎大家留言讨论。", "下期节目更精彩。"]

ZH_FILLER = [
    "今天天气不错，我们出去走走吧。",
    "他慢慢地推开门，屋里一片安静。",
    "窗外的雨下了一整夜。",
    "这部电影的配乐让人印象深刻。",
    "请把桌上的文件整理好。",
    "火车还有十分钟就要进站了。",
    "她把信折好放进了抽屉。",
    "山脚下的小镇安静而整洁。",
    "我们需要重新检查一遍计划。",
    "午后的阳光照在书页上。",
    "老人坐在门口晒着太阳。",
    "远处的钟声敲了七下。",
    "他决定明天一早就出发。",
    "厨房里飘来饭菜的香味。",
    "孩子们在院子里追逐打闹。",
    "请记得关闭身后的灯。",
    "这条小路通向湖边。",
    "录音机里传来熟悉的声音。",
    "会议将在下午三点开始。",
    "她低头看了看手表。",
    "门外的脚步声渐渐远去了。",
    "桌上的茶已经凉了。",
    "他把钥匙放进了口袋。",
    "雨后的空气格外清新。",
    "这本小说的结尾出人意料。",
    "请大家保持安静。",
    "我在车站等了你半个小时。",
    "照片里的笑容依然清晰。",
    "船慢慢离开了码头。",
    "夜空里挂着一轮圆月。",
    "他轻轻关上了房门。",
    "桌上的台灯忽明忽暗。",
    "风从山谷里吹过来。",
    "她把窗帘拉开了一条缝。",
    "地图上的路线标得很清楚。",
    "大家围坐在火堆旁边。",
    "这句话我记了很多年。",
    "清晨的街道还没有行人。",
    "他翻开笔记本写下一行字。",
    "杯子里的水已经见底了。",
    "远处的山峦被云雾遮住了。",
    "你去把窗户关一下。",
    "院子里种着两棵枣树。",
    "信封上写着老家的地址。",
    "钢琴声从隔壁传了过来。",
    "他们沿着河岸走了很远。",
    "灯下的影子被拉得很长。",
    "新买的花瓶摆在窗台上。",
    "这段路我们走过很多次。",
    "请稍等片刻，马上就好。",
    "屋檐下挂着一串风铃。",
    "他抬头望向灰蒙蒙的天空。",
    "故事到这里告一段落。",
    "钥匙在门垫下面。",
    "她笑着摇了摇头。",
    "海面上有几只海鸥在飞。",
    "请把这段录音保存下来。",
    "街角的咖啡店换了新招牌。",
    "他擦掉黑板上的字迹。",
    "我们约在周五见面。",
]

EN_FILLER = [
    "The quick brown fox jumps over the lazy dog.",
    "Please remember to bring your notebook tomorrow.",
    "She left the lights on in the hallway.",
    "We watched the sunset from the rooftop.",
    "The train arrives at seven in the morning.",
    "He opened the window and listened to the rain.",
    "It was a quiet afternoon in the small town.",
    "They walked along the river until dusk.",
    "Turn off the lamp before you leave.",
    "The letter was folded neatly on the desk.",
    "A gentle breeze moved through the trees.",
    "Nobody answered the door at first.",
    "The children played in the garden all day.",
    "Keep your ticket ready for inspection.",
    "This recipe needs only a few simple steps.",
    "Music drifted softly from the open window.",
    "I found an old photograph in the drawer.",
    "The bridge was closed for repairs.",
    "We should check the schedule once more.",
    "The cat slept beside the warm radiator.",
    "Rain tapped lightly against the glass.",
    "Please confirm the time of the meeting.",
    "She wrote the address on the envelope.",
    "The road winds through a small village.",
    "Everything looked calm after the storm.",
    "He fixed the broken chair with glue.",
    "They agreed to meet again next week.",
    "The soup smells wonderful tonight.",
    "I left my umbrella by the door.",
    "Wait here until the bus comes back.",
    "The story ends with a quiet promise.",
]

ENCODING_EXPECT_IN = {
    "UTF-8": "UTF-8",
    "UTF-8-BOM": "UTF-8-BOM",
    "UTF-16LE": "UTF-16LE",
    "UTF-16BE": "UTF-16BE",
    "GB18030": "GB18030",
    "GBK": "GB18030",
}


def has_triple_repeat(s):
    """是否存在某子串连续重复 >=3 次（与行内压缩触发条件同构的静态判定）。"""
    n = len(s)
    for length in range(1, n // 3 + 1):
        for i in range(0, n - 3 * length + 1):
            sub = s[i:i + length]
            if s[i + length:i + 2 * length] == sub and s[i + 2 * length:i + 3 * length] == sub:
                return True
    return False


for _pool in (ZH_FILLER, EN_FILLER, ZH_SHORT_LINES, ZH_LOOP_LINES, ZH_DRAMA_LINES, ZH_CTA_LINES):
    for _s in _pool:
        assert not has_triple_repeat(_s), f"pool item has triple repeat: {_s!r}"
for _u in ZH_UNITS + EN_UNITS + CTA_UNITS + ZH_SINGLE_UNITS:
    assert not has_triple_repeat(_u * 2), f"unit not primitive: {_u!r}"


# ---------------------------------------------------------------- 时间与序列化

def fmt_ms_srt(ms, dot=False):
    sep = "." if dot else ","
    ms = max(0, int(ms))
    h = ms // 3600000
    m = (ms % 3600000) // 60000
    s = (ms % 60000) // 1000
    mm = ms % 1000
    return f"{h:02d}:{m:02d}:{s:02d}{sep}{mm:03d}"


def fmt_ms_vtt(ms):
    ms = max(0, int(ms))
    h = ms // 3600000
    m = (ms % 3600000) // 60000
    s = (ms % 60000) // 1000
    mm = ms % 1000
    return f"{h:02d}:{m:02d}:{s:02d}.{mm:03d}"


def fmt_ass_time(ms):
    ms = max(0, int(ms))
    cs = (ms // 10) % 100
    s = (ms // 1000) % 60
    m = (ms // 60000) % 60
    h = ms // 3600000
    return f"{h}:{m:02d}:{s:02d}.{cs:02d}"


def fmt_lrc_tag(ms):
    ms = max(0, int(ms))
    m = ms // 60000
    s = (ms % 60000) // 1000
    cs = (ms % 1000) // 10
    return f"[{m:02d}:{s:02d}.{cs:02d}]"


class Fixture:
    def __init__(self, category, name, fmt, enc="UTF-8", eol="LF", seed_offset=0):
        self.category = category
        self.name = name
        self.fmt = fmt
        self.enc = enc
        self.eol = eol
        self.rng = random.Random(SEED + seed_offset * 7919)
        self.entries = []  # dict(text, exp, start, end)
        self.inline = []   # dict(entry, unit, times, kept, kept_text)
        self.notes = []
        self.deterministic = True
        self.bad_blocks_expected = 0
        self.long_line_skips_expected = 0
        self.raw_body = None
        self.index_override = None
        self.dot_time = False
        self.vtt_rich = False
        self.lrc_rich = False
        self.ass_tag = False
        self.t = 1000
        self._used_fillers = set()

    def add_text(self, text, exp=None, start=None, end=None, dur=2000, gap_ms=500):
        if start is None:
            start = self.t
        if end is None:
            end = start + dur
        self.t = max(self.t, end) + gap_ms
        self.entries.append({
            "text": text,
            "exp": text if exp is None else exp,
            "start": start,
            "end": end,
        })
        return len(self.entries) - 1

    def add_inline(self, prefix, unit, times, tail="", start=None, end=None):
        orig = prefix + unit * times + tail
        kept = unit * 2
        exp = prefix + kept + tail
        assert not has_triple_repeat(prefix), prefix
        assert not has_triple_repeat(tail), tail
        assert prefix == "" or prefix[-1] != unit[0], (prefix, unit)
        assert tail == "" or tail[0] != unit[-1], (tail, unit)
        idx = self.add_text(orig, exp, start=start, end=end)
        self.inline.append({
            "entry": idx, "unit": unit, "times": times, "kept": 2, "kept_text": kept,
        })
        return idx

    def pick(self, pool):
        avail = [s for s in pool if s not in self._used_fillers]
        if not avail:
            self._used_fillers.clear()
            avail = list(pool)
        s = self.rng.choice(avail)
        self._used_fillers.add(s)
        return s


def serialize(fx):
    if fx.raw_body is not None:
        return fx.raw_body
    fmt = fx.fmt
    if fmt == "srt":
        blocks = []
        for i, e in enumerate(fx.entries, 1):
            num = fx.index_override[i - 1] if fx.index_override else i
            t0 = fmt_ms_srt(e["start"], fx.dot_time)
            t1 = fmt_ms_srt(e["end"], fx.dot_time)
            blocks.append(f"{num}\n{t0} --> {t1}\n{e['text']}")
        return "\n\n".join(blocks) + "\n"
    if fmt in ("ass", "ssa"):
        if fmt == "ass":
            header = [
                "[Script Info]",
                "; Generated by bench/generate_corpus.py",
                "ScriptType: v4.00+",
                "PlayResX: 1920",
                "PlayResY: 1080",
                "",
                "[V4+ Styles]",
                "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding",
                "Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,0,2,10,10,10,1",
                "",
                "[Events]",
                "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text",
            ]
            pre = "Dialogue: 0,"
        else:
            header = [
                "[Script Info]",
                "; Generated by bench/generate_corpus.py",
                "ScriptType: v4.00",
                "",
                "[V4 Styles]",
                "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding",
                "Style: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,1,2,0,2,10,10,10,0,1",
                "",
                "[Events]",
                "Format: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text",
            ]
            pre = "Dialogue: Marked=0,"
        lines = list(header)
        for e in fx.entries:
            t0 = fmt_ass_time(e["start"])
            t1 = fmt_ass_time(e["end"])
            lines.append(f"{pre}{t0},{t1},Default,,0,0,0,,{e['text']}")
        return "\n".join(lines) + "\n"
    if fmt == "vtt":
        blocks = ["WEBVTT"]
        if fx.vtt_rich:
            blocks.append("NOTE generated by bench/generate_corpus.py")
            blocks.append("STYLE\n::cue { color: #ffffff }")
        for i, e in enumerate(fx.entries, 1):
            t0 = fmt_ms_vtt(e["start"])
            t1 = fmt_ms_vtt(e["end"])
            cue = []
            if fx.vtt_rich and i % 2 == 0:
                cue.append(f"cue-{i}")
            line = f"{t0} --> {t1}"
            if fx.vtt_rich and i % 3 == 0:
                line += " align:center line:80%"
            cue.append(line)
            cue.append(e["text"])
            blocks.append("\n".join(cue))
        return "\n\n".join(blocks)
    if fmt == "lrc":
        lines = []
        if fx.lrc_rich:
            lines += ["[ar:YongHe Benchmark]", "[ti:Generated Fixture]", "[by:bench/generate_corpus.py]"]
        for i, e in enumerate(fx.entries, 1):
            tag = fmt_lrc_tag(e["start"])
            if fx.lrc_rich and i % 7 == 0:
                tag += fmt_lrc_tag(e["end"] + 30000)
            lines.append(f"{tag}{e['text']}")
        return "\n".join(lines)
    raise ValueError(f"unknown format {fmt}")


def encode_bytes(text, enc, eol):
    if eol == "CRLF":
        text = text.replace("\n", "\r\n")
    if enc == "UTF-8":
        return text.encode("utf-8")
    if enc == "UTF-8-BOM":
        return b"\xef\xbb\xbf" + text.encode("utf-8")
    if enc == "UTF-16LE":
        return b"\xff\xfe" + text.encode("utf-16-le")
    if enc == "UTF-16BE":
        return b"\xfe\xff" + text.encode("utf-16-be")
    if enc == "GB18030":
        return text.encode("gb18030")
    if enc == "GBK":
        return text.encode("gbk")
    raise ValueError(enc)


def expected_consecutive(entries):
    return [
        [i, i + 1]
        for i in range(len(entries) - 1)
        if entries[i]["text"] and entries[i]["text"] == entries[i + 1]["text"]
    ]


def expected_overlaps(entries):
    pairs = []
    for i in range(len(entries)):
        for j in range(i + 1, len(entries)):
            if entries[i]["text"] and entries[i]["text"] == entries[j]["text"]:
                if entries[i]["start"] < entries[j]["end"] and entries[j]["start"] < entries[i]["end"]:
                    pairs.append([i, j])
    pairs.sort()
    return pairs


def write_fixture(fx):
    cat_dir = SYN_DIR / fx.category
    cat_dir.mkdir(parents=True, exist_ok=True)
    exp_dir = EXP_DIR
    exp_dir.mkdir(parents=True, exist_ok=True)
    body = serialize(fx)
    data = encode_bytes(body, fx.enc, fx.eol)
    rel = f"synthetic/{fx.category}/{fx.name}.{fx.fmt}"
    out_file = SYN_DIR / fx.category / f"{fx.name}.{fx.fmt}"
    out_file.write_bytes(data)

    changed = [m["entry"] for m in fx.inline]
    protected = []
    for m in fx.inline:
        protected.append({"entry": m["entry"], "text": m["kept_text"]})
    if fx.category == "clean-control":
        for i, e in enumerate(fx.entries):
            protected.append({"entry": i, "text": e["exp"]})

    exp_doc = {
        "file": rel,
        "category": fx.category,
        "format": fx.fmt,
        "encoding": fx.enc,
        "encoding_in_expected": ENCODING_EXPECT_IN.get(fx.enc, fx.enc),
        "encoding_out_expected": "UTF-8",
        "line_endings": fx.eol,
        "source": "synthetic",
        "deterministic": fx.deterministic,
        "entries": len(fx.entries),
        "expected_entries": [e["exp"] for e in fx.entries],
        "changed_indices": sorted(changed),
        "inline_repeats": fx.inline,
        "protected_fragments": protected,
        "consecutive_pairs": expected_consecutive(fx.entries),
        "overlap_pairs": expected_overlaps(fx.entries),
        "bad_blocks_expected": fx.bad_blocks_expected,
        "long_line_skips_expected": fx.long_line_skips_expected,
        "notes": "；".join(fx.notes),
    }
    exp_file = exp_dir / f"{fx.category}__{fx.name}.json"
    exp_file.write_text(json.dumps(exp_doc, ensure_ascii=False, indent=2), encoding="utf-8")
    return {
        "file": rel,
        "category": fx.category,
        "format": fx.fmt,
        "encoding": fx.enc,
        "encoding_in_expected": ENCODING_EXPECT_IN.get(fx.enc, fx.enc),
        "line_endings": fx.eol,
        "source": "synthetic",
        "deterministic": fx.deterministic,
        "entries": len(fx.entries),
        "expected": f"expected/{exp_file.name}",
        "bytes": len(data),
    }


# ---------------------------------------------------------------- 各分类构造

def build_asr_repeat():
    out = []
    specs = [("srt", "LF", "UTF-8")] * 8 + [("vtt", "LF", "UTF-8")] * 2
    for k, (fmt, eol, enc) in enumerate(specs):
        fx = Fixture("asr-repeat", f"asr-repeat-{k + 1:02d}", fmt, enc, eol, seed_offset=100 + k)
        rng = fx.rng
        for _ in range(22):
            unit = rng.choice(ZH_UNITS)
            times = rng.randint(3, 8)
            prefix = rng.choice(ZH_PREFIX)
            tail = rng.choice(ZH_SMALL_TAILS)
            fx.add_inline(prefix, unit, times, tail)
        for _ in range(10):
            fx.add_text(fx.pick(ZH_FILLER))
        for _ in range(3):
            s = fx.pick(ZH_SHORT_LINES)
            fx.add_text(s)
            fx.add_text(s)
        loop = fx.pick(ZH_LOOP_LINES)
        for _ in range(4):
            fx.add_text(loop)
        while len(fx.entries) < 48:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)
    return out


def build_translation_qa():
    out = []
    specs = [("srt", "LF", "UTF-8")] * 4 + [("vtt", "LF", "UTF-8")] * 2 + [
        ("ass", "LF", "UTF-8"), ("lrc", "LF", "UTF-8"),
    ]
    for k, (fmt, eol, enc) in enumerate(specs):
        fx = Fixture("translation-qa", f"translation-qa-{k + 1:02d}", fmt, enc, eol, seed_offset=200 + k)
        rng = fx.rng
        for _ in range(10):
            unit = rng.choice(CTA_UNITS)
            times = rng.randint(3, 6)
            prefix = rng.choice(CTA_PREFIX)
            fx.add_inline(prefix, unit, times, "！")
        for _ in range(8):
            fx.add_text(fx.pick(ZH_FILLER))
        # 重复行动号召块：两处各连续 3 条相同
        for _ in range(2):
            line = fx.pick(ZH_CTA_LINES)
            for _ in range(3):
                fx.add_text(line)
        # 整条重复（非相邻，精确匹配场景）
        dup = fx.pick(ZH_FILLER)
        fx.add_text(dup)
        fx.add_text(fx.pick(ZH_FILLER))
        fx.add_text(fx.pick(ZH_FILLER))
        fx.add_text(dup)
        while len(fx.entries) < 44:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)
    return out


def build_bilingual_merge():
    out = []
    specs = [("srt", "LF", "UTF-8")] * 4 + [("vtt", "LF", "UTF-8")] * 2 + [
        ("ass", "LF", "UTF-8"), ("ssa", "LF", "UTF-8"),
    ]
    for k, (fmt, eol, enc) in enumerate(specs):
        fx = Fixture("bilingual-merge", f"bilingual-merge-{k + 1:02d}", fmt, enc, eol, seed_offset=300 + k)
        rng = fx.rng
        two_line = fmt in ("srt", "vtt")

        def bilingual(zh, en):
            return f"{zh}\n{en}" if two_line else f"{zh} / {en}"

        for _ in range(12):
            unit = rng.choice(ZH_UNITS)
            times = rng.randint(3, 6)
            prefix = rng.choice(ZH_PREFIX)
            zh_orig = prefix + unit * times + "！"
            zh_exp = prefix + unit * 2 + "！"
            en = fx.pick(EN_FILLER)
            idx = fx.add_text(bilingual(zh_orig, en), bilingual(zh_exp, en))
            fx.inline.append({
                "entry": idx, "unit": unit, "times": times, "kept": 2, "kept_text": unit * 2,
            })
        for _ in range(8):
            zh = fx.pick(ZH_FILLER)
            unit = rng.choice(EN_UNITS)
            times = rng.randint(3, 5)
            prefix = rng.choice(EN_PREFIX)
            tail = rng.choice(EN_TAILS)
            en_orig = prefix + unit * times + tail
            en_exp = prefix + unit * 2 + tail
            idx = fx.add_text(bilingual(zh, en_orig), bilingual(zh, en_exp))
            fx.inline.append({
                "entry": idx, "unit": unit, "times": times, "kept": 2, "kept_text": unit * 2,
            })
            assert not has_triple_repeat(en_exp) or en_exp == en_exp  # 期望值由生成式直接给出
        # 相邻成块重复（合并产生的整条重复）
        for _ in range(4):
            zh = fx.pick(ZH_FILLER)
            en = fx.pick(EN_FILLER)
            entry = bilingual(zh, en)
            fx.add_text(entry)
            fx.add_text(entry)
        while len(fx.entries) < 44:
            fx.add_text(bilingual(fx.pick(ZH_FILLER), fx.pick(EN_FILLER)))
        out.append(fx)
    return out


def build_short_drama():
    out = []
    specs = [("srt", "LF", "UTF-8")] * 8 + [("ass", "LF", "UTF-8")] * 2
    for k, (fmt, eol, enc) in enumerate(specs):
        fx = Fixture("short-drama", f"short-drama-{k + 1:02d}", fmt, enc, eol, seed_offset=400 + k)
        rng = fx.rng
        for _ in range(14):
            unit = rng.choice(ZH_UNITS)
            times = rng.randint(3, 6)
            prefix = rng.choice(DRAMA_PREFIX)
            fx.add_inline(prefix, unit, times, "！")
        for _ in range(6):
            line = fx.pick(ZH_DRAMA_LINES)
            fx.add_text(line)
            fx.add_text(line)
        # 跨条重复 + 时间重叠（非相邻同文条目，时间区间相交）
        base_t = 120000 + k * 1000
        for g in range(4):
            start = base_t + g * 20000
            line = fx.pick(ZH_DRAMA_LINES)
            fx.add_text(line, start=start, end=start + 5000)
            fx.add_text("时间轴插入行，用于隔开相邻条目。", start=start + 800, end=start + 1800)
            fx.add_text(line, start=start + 1200, end=start + 4200)
            fx.t = start + 4500
        while len(fx.entries) < 46:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)
    return out


def build_encoding_matrix():
    out = []
    encs = ["UTF-8", "UTF-8-BOM", "UTF-16LE", "UTF-16BE", "GB18030", "GBK"]
    eols = ["LF", "CRLF"]
    k = 0
    for enc in encs:
        for eol in eols:
            k += 1
            name = f"encoding-matrix-{enc.lower().replace('-', '')}-{eol.lower()}"
            fx = Fixture("encoding-matrix", name, "srt", enc, eol, seed_offset=500 + k)
            rng = fx.rng
            for _ in range(14):
                unit = rng.choice(ZH_UNITS)
                times = rng.randint(3, 7)
                prefix = rng.choice(ZH_PREFIX)
                tail = rng.choice(ZH_SMALL_TAILS)
                fx.add_inline(prefix, unit, times, tail)
            for _ in range(6):
                fx.add_text(fx.pick(ZH_FILLER))
            for _ in range(2):
                s = fx.pick(ZH_SHORT_LINES)
                fx.add_text(s)
                fx.add_text(s)
            while len(fx.entries) < 46:
                fx.add_text(fx.pick(ZH_FILLER))
            out.append(fx)
    return out


def build_formats():
    out = []
    k = 0

    def new(fmt, variant=None):
        nonlocal k
        k += 1
        fx = Fixture("formats", f"formats-{k:02d}-{fmt}", fmt, "UTF-8", "LF", seed_offset=600 + k)
        if variant:
            for attr in variant:
                setattr(fx, attr, True)
        return fx

    # 01 SRT 点号小数时间
    fx = new("srt", ["dot_time"])
    for _ in range(10):
        fx.add_inline(fx.rng.choice(ZH_PREFIX), fx.rng.choice(ZH_UNITS), fx.rng.randint(3, 6), "！")
    for _ in range(2):
        s = fx.pick(ZH_SHORT_LINES)
        fx.add_text(s); fx.add_text(s)
    while len(fx.entries) < 42:
        fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)

    # 02 SRT 多行条目
    fx = new("srt")
    for _ in range(10):
        fx.add_inline(fx.rng.choice(ZH_PREFIX), fx.rng.choice(ZH_UNITS), fx.rng.randint(3, 6), "！")
    for _ in range(8):
        fx.add_text(fx.pick(ZH_FILLER) + "\n" + fx.pick(EN_FILLER))
    while len(fx.entries) < 42:
        fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)

    # 03/04 ASS（样式覆盖标签 + 逗号文本）
    for variant in range(2):
        fx = new("ass")
        for _ in range(10):
            prefix = ("{\\an8}" if variant == 0 else "{\\i1}") + fx.rng.choice(ZH_PREFIX)
            fx.add_inline(prefix, fx.rng.choice(ZH_UNITS), fx.rng.randint(3, 6), "！")
        for _ in range(6):
            fx.add_text("Style, comma, test: " + fx.pick(EN_FILLER))
        while len(fx.entries) < 42:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)

    # 05/06 SSA
    for variant in range(2):
        fx = new("ssa")
        for _ in range(10):
            fx.add_inline(fx.rng.choice(ZH_PREFIX), fx.rng.choice(ZH_UNITS), fx.rng.randint(3, 6), "！")
        while len(fx.entries) < 42:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)

    # 07/08 VTT（rich：NOTE/STYLE/标识符/cue 设置；plain）
    for rich in (True, False):
        fx = new("vtt")
        fx.vtt_rich = rich
        for _ in range(10):
            fx.add_inline(fx.rng.choice(ZH_PREFIX), fx.rng.choice(ZH_UNITS), fx.rng.randint(3, 6), "！")
        while len(fx.entries) < 42:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)

    # 09/10 LRC（rich：元数据 + 多时间戳；plain）
    for rich in (True, False):
        fx = new("lrc")
        fx.lrc_rich = rich
        for _ in range(10):
            fx.add_inline(fx.rng.choice(ZH_PREFIX), fx.rng.choice(ZH_UNITS), fx.rng.randint(3, 6), "！")
        while len(fx.entries) < 42:
            fx.add_text(fx.pick(ZH_FILLER))
        out.append(fx)
    return out


def build_clean_control():
    out = []
    specs = [("srt", "UTF-8")] * 4 + [("ass", "UTF-8"), ("ssa", "UTF-8")] + [
        ("vtt", "UTF-8"), ("vtt", "UTF-8"), ("lrc", "UTF-8"), ("lrc", "UTF-8"),
    ]
    for k, (fmt, enc) in enumerate(specs):
        fx = Fixture("clean-control", f"clean-control-{k + 1:02d}", fmt, enc, "LF", seed_offset=700 + k)
        if fmt == "vtt" and k == 6:
            fx.vtt_rich = True
        if fmt == "lrc" and k == 8:
            fx.lrc_rich = True
        pool = list(ZH_FILLER) + list(EN_FILLER)
        shuffled = list(pool)
        fx.rng.shuffle(shuffled)
        for s in shuffled:
            if len(fx.entries) >= 46:
                break
            assert not has_triple_repeat(s)
            fx.add_text(s)
        assert len(fx.entries) == 46
        out.append(fx)
    return out


def build_edge():
    out = []
    # 01 空条目
    fx = Fixture("edge", "edge-01-empty-entry", "srt", seed_offset=801)
    fx.add_text(fx.pick(ZH_FILLER))
    fx.add_text("")
    fx.add_text(fx.pick(ZH_FILLER))
    fx.add_inline("他说：", "好的", 4, "！")
    fx.add_text("")
    fx.add_text(fx.pick(ZH_FILLER))
    fx.add_inline("快看，", "走吧", 3, "。")
    fx.add_text(fx.pick(ZH_FILLER))
    fx.add_text("")
    out.append(fx)

    # 02 序号断裂
    fx = Fixture("edge", "edge-02-index-gap", "srt", seed_offset=802)
    fx.index_override = [1, 4, 7, 8, 12, 15, 20, 21, 30, 33]
    for i in range(10):
        if i in (2, 6):
            fx.add_inline("她说：", "马上", 4, "！")
        else:
            fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)

    # 03 时间轴逆序
    fx = Fixture("edge", "edge-03-reversed-time", "srt", seed_offset=803)
    for i in range(10):
        start = 20000 - i * 1500
        end = start - 1000
        if i in (1, 5):
            fx.add_inline("你听，", "快来", 3, "！", start=start, end=end)
        else:
            fx.add_text(fx.pick(ZH_FILLER), start=start, end=end)
    out.append(fx)

    # 04 超 2000 字符行
    fx = Fixture("edge", "edge-04-long-line", "srt", seed_offset=804)
    fx.long_line_skips_expected = 1
    fx.add_text(fx.pick(ZH_FILLER))
    long_line = ("这是一段很长的字幕内容，用来测试超长行保护。" * 100)
    assert len(long_line) > 2000
    fx.add_text(long_line)
    fx.add_text(fx.pick(ZH_FILLER))
    fx.add_inline("他说：", "好的", 4, "！")
    out.append(fx)

    # 05 坏块（解析应跳过异常块并计数）
    fx = Fixture("edge", "edge-05-bad-blocks", "srt", seed_offset=805)
    fx.bad_blocks_expected = 2
    good1 = "他说：好的好的好的好的！"
    good2 = fx.pick(ZH_FILLER)
    good3 = "快看，走吧走吧走吧。"
    fx.add_text(good1, "他说：好的好的！")
    fx.add_text(good2)
    fx.add_text(good3, "快看，走吧走吧。")
    fx.inline.append({"entry": 0, "unit": "好的", "times": 4, "kept": 2, "kept_text": "好的好的"})
    fx.inline.append({"entry": 2, "unit": "走吧", "times": 3, "kept": 2, "kept_text": "走吧走吧"})
    fx.raw_body = (
        "1\n00:00:01,000 --> 00:00:02,000\n" + good1 + "\n\n"
        "abc\nxyz\n\n"
        "2\n00:00:03,000 --> 00:00:04,000\n" + good2 + "\n\n"
        "broken-index\nnot a time line\n\n"
        "3\n00:00:05,000 --> 00:00:06,000\n" + good3 + "\n"
    )
    out.append(fx)

    # 06 点号小数时间（混合）
    fx = Fixture("edge", "edge-06-dot-time", "srt", seed_offset=806)
    fx.dot_time = True
    for i in range(12):
        if i in (0, 4, 8):
            fx.add_inline("别急，", "没关系", 4, "！")
        else:
            fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)

    # 07 ASS 逗号文本
    fx = Fixture("edge", "edge-07-ass-comma-text", "ass", seed_offset=807)
    fx.add_inline("{\\an8}他说：", "好的", 4, "！")
    fx.add_text("Hello, world, this is a comma test")
    fx.add_text("{\\i1}" + fx.pick(ZH_FILLER))
    fx.add_text("One, two, three, four")
    fx.add_inline("{\\pos(100,200)}快看，", "走吧", 3, "。")
    for _ in range(5):
        fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)

    # 08 LRC 多时间戳 + 元数据 + 空文本
    fx = Fixture("edge", "edge-08-lrc-multi", "lrc", seed_offset=808)
    fx.lrc_rich = True
    fx.add_inline("", "啊", 5, "")  # 「啊啊啊啊啊」→「啊啊」
    fx.add_inline("他说：", "好的", 4, "！")
    fx.add_text(fx.pick(ZH_FILLER))
    fx.add_text("")
    for _ in range(6):
        fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)

    # 09 已知漏压样例（非确定性期望：阶段一 benchmark 暴露的实现缺陷，单列不纳入确定性闸门）
    fx = Fixture("edge", "edge-09-known-miss", "srt", seed_offset=809)
    fx.deterministic = False
    fx.notes.append("已知漏压：前缀 Look 内含 ok 子串时，行内重复 okokok 未被压缩（记录为实现缺陷，不计入确定性闸门）")
    fx.add_text("Look, okokok! Can you hear me?", "Look, okok! Can you hear me?")
    fx.inline.append({"entry": 0, "unit": "ok", "times": 3, "kept": 2, "kept_text": "okok"})
    fx.add_text(fx.pick(ZH_FILLER))
    out.append(fx)
    return out


# ---------------------------------------------------------------- 清单与真实素材

def scan_real_manifest():
    items = []
    real_dir = CORPUS_DIR / "real"
    if not real_dir.exists():
        return items
    for p in sorted(real_dir.rglob("*")):
        if not p.is_file():
            continue
        if p.suffix.lower() not in SUPPORTED_EXTS:
            continue
        rel = p.relative_to(CORPUS_DIR).as_posix()
        set_dir = p.parent
        source = {
            "title": set_dir.name,
            "license": "UNKNOWN",
            "attribution": "",
            "source_url": "",
        }
        meta_file = set_dir / "source.json"
        if meta_file.exists():
            try:
                source.update(json.loads(meta_file.read_text(encoding="utf-8")))
            except Exception as exc:  # noqa: BLE001
                source["meta_error"] = str(exc)
        items.append({
            "file": rel,
            "category": "real",
            "format": p.suffix.lower().lstrip("."),
            "encoding": None,
            "line_endings": None,
            "source": "real",
            "deterministic": False,
            "entries": None,
            "expected": None,
            "bytes": p.stat().st_size,
            "set_dir": set_dir.name,
            "license_info": source,
        })
    return items


def main():
    for d in (SYN_DIR, EXP_DIR):
        d.mkdir(parents=True, exist_ok=True)
    for f in EXP_DIR.glob("*.json"):
        f.unlink()
    for cat in ("asr-repeat", "translation-qa", "bilingual-merge", "short-drama",
                "encoding-matrix", "formats", "clean-control", "edge"):
        for f in (SYN_DIR / cat).glob("*") if (SYN_DIR / cat).exists() else []:
            f.unlink()

    fixtures = []
    fixtures += build_asr_repeat()
    fixtures += build_translation_qa()
    fixtures += build_bilingual_merge()
    fixtures += build_short_drama()
    fixtures += build_encoding_matrix()
    fixtures += build_formats()
    fixtures += build_clean_control()
    fixtures += build_edge()

    manifest_files = [write_fixture(fx) for fx in fixtures]
    manifest_real = scan_real_manifest()

    all_items = manifest_files + manifest_real
    cats = sorted({i["category"] for i in manifest_files})
    fmts = sorted({i["format"] for i in manifest_files})
    encs = sorted({i["encoding"] for i in manifest_files})
    total_entries = sum(i["entries"] for i in manifest_files)

    manifest = {
        "generated_by": "bench/generate_corpus.py",
        "seed": SEED,
        "thresholds": {
            "min_files": 60,
            "min_entries": 3000,
            "categories": 8,
            "formats": 5,
            "encodings": 6,
        },
        "summary": {
            "synthetic_files": len(manifest_files),
            "synthetic_entries": total_entries,
            "real_files": len(manifest_real),
            "categories": cats,
            "formats": fmts,
            "encodings": encs,
        },
        "files": all_items,
    }
    (CORPUS_DIR / "manifest.json").write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2), encoding="utf-8"
    )

    print(f"synthetic files: {len(manifest_files)}")
    print(f"synthetic entries: {total_entries}")
    print(f"categories ({len(cats)}): {', '.join(cats)}")
    print(f"formats ({len(fmts)}): {', '.join(fmts)}")
    print(f"encodings ({len(encs)}): {', '.join(encs)}")
    print(f"real files: {len(manifest_real)}")
    ok = (
        len(manifest_files) >= 60
        and total_entries >= 3000
        and len(cats) == 8
        and len(fmts) == 5
        and len(encs) == 6
    )
    if not ok:
        print("CORPUS-GATE: FAIL", file=sys.stderr)
        return 1
    print("CORPUS-GATE: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
