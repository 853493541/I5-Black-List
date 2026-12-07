"""Very big 批量导入 pastes, written the way the friend writes her 黑名单 notes, to try the app at its limits.

    python tools/extreme_lists.py [--out tests/fixtures/extreme]

The friend's real notes (blacklist_detect/importing.py, top) are 名字（原因）, one person a line, copied out of a
phone notes app: full-width brackets, several names before one （原因） separated by ，, and a 原因 the notes app
broke onto the next line in the middle of a word (弃 / 票). The 原因 is spoken game talk about 模仿者狂欢 (行为狼,
轨迹狼, 身份撞了, 弃票, 双排). These files keep exactly that shape, with made-up names and many more people:

    1 two thousand names.txt   2,000 different people, a few named twice with a second 原因.
    2 very long notes.txt      300 people whose 原因 run over many lines, many longer than the 200 characters
                               the app keeps.
    3 odd text.txt             her shape with what real copies bring: symbols, emoji, kana, 한글, 𠮷, full-width
                               letters, half-width and other brackets, a title line, blank lines, odd spaces, a
                               missing ）, names already in file 1 and names the game cut short.

The same seed always gives the same bytes. The names are made up; none is a real player's.
"""

from __future__ import annotations

import argparse
import random
import unicodedata
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
FILES = ("1 two thousand names.txt", "2 very long notes.txt", "3 odd text.txt")
# The friend's own four lines name real players: never generate those names.
REAL = {"挖野菜养你吖", "小小丑不会输", "少主薇", "翻箱震慑是北城"}

VERB_OBJ = ["拔萝卜", "摘星星", "晒月亮", "捞月亮", "抓蝴蝶", "养猫猫", "吃西瓜", "喝奶茶", "种玫瑰", "偷月亮", "数星星",
            "看晚霞", "等风来", "追月亮", "捡贝壳", "放风筝", "啃苹果", "煮泡面", "吹泡泡", "摸鱼鱼", "接星星", "折纸鹤",
            "挖土豆", "剥橘子", "抱抱熊", "养小鱼", "种草莓", "晒被子"]
TAIL = ["养你吖", "等你呀", "送你吖", "给你呀", "陪你玩", "的少年", "的小孩", "小能手", "不累吖", "去了呀", "的人"]
WHO = ["小丑", "大魔王", "小侦探", "小怪盗", "小神偷", "小猎人", "小锁匠", "老船长", "小哨兵", "小牛仔", "小邮差", "小导演",
       "小顾问", "小棋手", "千面猫", "小药师", "大猎人", "小骑士", "小狐狸", "小学徒"]
WHO_TAIL = ["不会输", "不想输", "别输了", "要赢吖", "赢麻了", "又输了", "会发光", "不服输", "超级强", "在摸鱼", "睡着了",
            "要上分", "不认输"]
DEED = ["翻箱", "守望", "听雨", "等风", "看海", "折花", "抱月", "踏雪", "执灯", "拾光", "望月", "揽星"]
AWE = ["震慑", "守护", "等候", "归来", "流浪", "长眠", "停留"]
PLACE = ["北城", "南巷", "西洲", "东篱", "长安", "江南", "旧城", "深巷", "海岛", "雪山", "白沙街", "疯人院"]
SOFT = ["少主", "公主", "小鹿", "团子", "汤圆", "奶糖", "柚子", "橘子", "白桃", "桃桃", "糖糖", "月月", "安安", "宝宝",
        "星星", "阿狸", "七七", "可可", "朵朵", "晚晚", "知意", "南风", "清欢", "初夏", "鹿鸣", "云深"]
SOFT_TAIL = ["薇", "酱", "吖", "呀", "喵", "叽", "丶", "鸭", "哒", "z", "QAQ", "ovo", "233", "666", "520", "1314", "77"]
ADJ = ["温柔的", "暴躁", "迷糊", "社恐", "佛系", "可爱", "快乐", "沉默的", "勇敢的", "孤独的", "爱哭的", "不吃香菜的",
       "熬夜", "早睡", "躺平", "认真的"]
NOUN = ["猫", "小鹿", "兔叽", "鱼", "狐狸", "团子", "少年", "姐姐", "哥哥", "企鹅", "仓鼠", "考拉", "小熊", "海獭"]
LATIN = ["Yuki", "momo", "Lucky", "Kiki", "Coco", "Nana", "Lily", "Mia", "Zero", "Ace", "Mint", "Bobo", "Joy", "Ann",
         "Neko", "Sky", "Leo", "Uni", "Cici", "Dodo"]
FAMILY = ["林", "苏", "顾", "叶", "沈", "江", "陆", "温", "宋", "许", "白", "秦", "夏", "谢", "姜"]
GIVEN = ["小鹿", "沐", "南风", "知秋", "晚吟", "清欢", "星河", "念念", "一一", "时雨", "听澜", "初见", "北辰", "未央"]

# 原因 as she says them: who did what in the game, and what she thinks of them.
DID = [
    "讲了行为狼", "讲了轨迹狼", "身份撞了还不认", "还给狼弃票", "狼能赢的送", "双排顾问", "开局就炸房", "挂机一整局",
    "场外报身份", "贴脸开麦", "不尊重底牌", "乱投票", "假跳侦探", "跳银行家还被查", "发言全是废话", "票都投歪了",
    "第一轮就秒退", "送人头", "帮狼抗推好人", "做身份做烂了", "银行家拿了钱不交", "锁匠乱锁门", "治安官乱开枪",
    "猎人一刀砍死好人", "演说家就说一句话", "千面人都不藏", "神偷偷完就跑", "不跟票", "狼坑都不站",
    "金水全给了狼", "倒钩狼", "冲锋狼还冲歪了", "深水狼装好人", "第一天就自爆", "跟狼双排", "车队报点",
    "场外开黑", "连麦带节奏", "刷屏骂人", "输了就退游", "摆烂", "抢别人的身份", "查验结果乱报", "密信不交",
    "任务一个不做", "会议上一直插话", "复盘还甩锅", "跳侦探被打脸", "灵媒乱说话", "执灯人灯都不点",
    "拳击手打队友", "牛仔乱开枪", "药剂师毒错人", "处刑人刀自己人", "催眠师乱催", "怪盗偷完不认",
]
THINK = [
    "纯粹的傻逼", "弱智来着", "脑子有坑", "纯纯的演员", "搅屎棍", "巨坑", "坑货", "菜还爱叫", "嘴臭", "素质极差",
    "玻璃心", "戏精", "杠精", "真服了", "无语", "别排", "避雷", "见一次拉黑一次", "拉黑了", "心态崩了还怪别人",
    "听不懂人话", "像个人机", "笑死", "气死我了", "下次见到直接投", "不知道在玩什么", "太离谱了",
]
WHEN = ["上周", "昨晚", "第二局", "疯人院那把", "白沙街那把", "闪金石窟那把", "庄园那局", "上次三排", "周末那把", "今天"]
JOIN = ["，"] * 8 + ["、"] * 3 + ["，还", "，然后", "，结果", "，关键是", "，最后", "。", " "]
LONG_JOIN = ["，"] * 8 + ["。"] * 4 + ["！", "……", "？？", " ", "，而且", "，然后", "，结果", "。最离谱的是", "，后来", "，又"]

ODD_NAMES = ["丶{}", "{}丶", "{}ゞ", "ღ{}", "{}♡", "☆{}☆", "{}℡", "灬{}灬", "{}✨", "🐱{}", "{}·", "﹏{}", "ˇ{}ˇ",
             "{}🌙", "★{}", "{}~", "{}ღ", "{}♪"]
ODD_WHOLE = ["ゆきちゃん", "さくら丶", "하늘이", "별빛소녀", "憂鬱的貓", "夢裡尋她", "ＫＩＤ", "ＬＵＣＫＹ星", "𠮷野家", "𠮷祥物",
             "Yuki_233", "momo.", "ACE·零", "Ｍｉｎｔ", "a1b2c3", "Q", "一", "喵", "ⅨⅨ", "①号玩家"]
ODD_REASON = ["笑死😂", "气死了😡😡😡", "真的会谢🙂", "“我是好人”说了八百遍", "……", "！！！", "？？？", "3v3都能输",
              "12人局就他一个人在演", "~~~", "说什么“相信我”", "发言：嗯嗯嗯", "#避雷", "@所有人 别排他", "100%是狼",
              "哈哈哈哈哈哈哈哈", "emmm", "......"]


def width(name: str) -> float:
    """The app's name room (importing._width): a Latin letter or digit is half a Chinese character."""
    return sum(0.5 if ch.isascii() else 1 for ch in name)


def fold(name: str) -> str:
    """Close enough to the app's comparison form to keep made-up names apart: letters and digits, case folded."""
    text = unicodedata.normalize("NFKC", name)
    return "".join(ch for ch in text if unicodedata.category(ch)[:1] in ("L", "N")).casefold()


class Names:
    """Made-up game names, each a different person: no two the same, none the start of another (the app takes a
    name of 4 or more that starts another for the same person, cut short by the game)."""

    def __init__(self, rng: random.Random) -> None:
        self.rng = rng
        self.taken: list[str] = []
        self.keys: set[str] = set()

    def _one(self) -> str:
        r = self.rng
        kind = r.randrange(9)
        if kind == 0:
            return r.choice(VERB_OBJ) + r.choice(TAIL)
        if kind == 1:
            return r.choice(WHO) + r.choice(WHO_TAIL)
        if kind == 2:
            return r.choice(DEED) + r.choice(AWE) + "是" + r.choice(PLACE)
        if kind == 3:
            return r.choice(SOFT) + r.choice(SOFT_TAIL)
        if kind == 4:
            return r.choice(ADJ) + r.choice(NOUN)
        if kind == 5:
            return r.choice(LATIN) + r.choice(["", "丶", "酱", "吖", "", str(r.randrange(10, 1000))]) + r.choice(["", r.choice(SOFT)])
        if kind == 6:
            return r.choice(FAMILY) + r.choice(GIVEN)
        if kind == 7:
            return r.choice(SOFT) + r.choice(["不想", "想要", "爱吃", "不吃", "在等"]) + r.choice(["上班", "下班", "香菜", "早八", "你", "夏天"])
        return r.choice(PLACE) + r.choice(["的", ""]) + r.choice(NOUN) + r.choice(["", "吖", "丶"])

    def fits(self, name: str) -> bool:
        key = fold(name)
        if not key or key.isdigit() or name in REAL or not 2 <= len(key) or width(name) > 8 or key in self.keys:
            return False
        for other in self.keys:
            short, long = (key, other) if len(key) <= len(other) else (other, key)
            if len(short) >= 4 and long.startswith(short):
                return False
        return True

    def new(self) -> str:
        while True:
            name = self._one()
            if self.fits(name):
                self.taken.append(name)
                self.keys.add(fold(name))
                return name


def reason(rng: random.Random) -> str:
    """One 原因 in her way: one to three things they did, often what she thinks of them at the end."""
    parts = rng.sample(DID, rng.choice([1, 1, 2, 2, 3]))
    if rng.random() < 0.25:
        parts[0] = rng.choice(WHEN) + parts[0]
    text = parts[0] + "".join(rng.choice(JOIN) + part for part in parts[1:])
    if rng.random() < 0.6:
        text += rng.choice(["，", "，", "，", "。", " "]) + rng.choice(THINK)
    if rng.random() < 0.15:
        text = rng.choice(THINK)
    return text.replace("  ", " ").strip()


def wrap(text: str, rng: random.Random, every: tuple[int, int]) -> str:
    """Line breaks where a narrow notes app broke the 原因 (her 弃 / 票), anywhere in it."""
    out, left = [], text
    while len(left) > every[1]:
        cut = rng.randint(*every)
        out.append(left[:cut])
        left = left[cut:]
    out.append(left)
    return "\n".join(out)


def line(names: list[str], note: str) -> str:
    return "，".join(names) + "（" + note + "）"


def two_thousand(rng: random.Random, names: Names) -> tuple[str, list[str]]:
    people = [names.new() for _ in range(2000)]
    lines: list[str] = []
    index = 0
    while index < len(people):
        group = 1
        if rng.random() < 0.12:
            group = rng.choice([2, 2, 3])
        who = people[index : index + group]
        index += group
        note = reason(rng)
        if len(note) >= 10 and rng.random() < 0.12:
            note = wrap(note, rng, (4, max(5, len(note) - 2)))
        lines.append(line(who, note))
    # A few named again further down, with something new: one person, both 原因.
    for name in rng.sample(people[:1500], 20):
        lines.insert(rng.randrange(len(lines) // 2, len(lines)), line([name], reason(rng)))
    return "\n".join(lines) + "\n", people


def long_note(rng: random.Random, size: int) -> str:
    text = ""
    while len(text) < size:
        piece = rng.choice(DID + THINK + [w + d for w in WHEN for d in rng.sample(DID, 1)])
        text += (rng.choice(LONG_JOIN) if text else "") + piece
    return text[:size].rstrip("，、") + rng.choice(["。", "！", "", "……"])


def very_long(rng: random.Random, names: Names) -> str:
    lines = []
    for n in range(300):
        size = rng.choice([rng.randint(150, 200)] * 6 + [rng.randint(201, 400)] * 3 + [rng.randint(401, 800)])
        who = [names.new()] + ([names.new()] if n % 25 == 0 else [])
        lines.append(line(who, wrap(long_note(rng, size), rng, (14, 30))))
    return "\n".join(lines) + "\n"


def odd(rng: random.Random, names: Names, first: list[str]) -> str:
    out = ["避雷名单（持续更新）", ""]
    for n in range(300):
        kind = n % 12
        if kind == 0:
            who = [rng.choice(ODD_NAMES).format(names.new())]
        elif kind == 1:
            who = [ODD_WHOLE[(n // 12) % len(ODD_WHOLE)]]
        elif kind == 2:
            # Already in file 1: a second 原因 for the same person.
            who = [rng.choice(first)]
        elif kind == 3:
            # The game cut the name short (the start of one in file 1).
            long = [name for name in first if len(fold(name)) >= 6]
            who = [rng.choice(long)[:rng.choice([4, 5])]]
        elif kind == 4:
            who = [names.new(), names.new(), names.new()]
        else:
            who = [names.new()]
        note = reason(rng)
        if rng.random() < 0.4:
            note += rng.choice(ODD_REASON)
        if kind == 4:
            text = "、".join(who) + "（" + note + "）"
        elif kind == 5:
            text = who[0] + "(" + note + ")"
        elif kind == 6:
            text = who[0] + "【" + note + "】"
        elif kind == 7:
            text = "　" + who[0] + " （" + note + "） "
        elif kind == 8:
            text = who[0][:1] + "​" + who[0][1:] + "（" + wrap(note, rng, (3, max(4, len(note) - 1))) + "）"
        elif kind == 9:
            text = who[0] + "（" + note + "）（" + rng.choice(THINK) + "）"
        elif kind == 10:
            text = who[0] + "\t" + note
        else:
            text = line(who, note)
        out.append(text)
        if n % 37 == 0:
            out.append("")
    # Copied before she finished the last one: no ）.
    out.append(names.new() + "（" + reason(rng))
    return "\r\n".join(out) + "\r\n"


def build(seed: int = 20261207) -> dict[str, str]:
    rng = random.Random(seed)
    names = Names(rng)
    first, people = two_thousand(rng, names)
    return {FILES[0]: first, FILES[1]: very_long(rng, names), FILES[2]: odd(rng, names, people)}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=REPO / "tests" / "fixtures" / "extreme")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for name, text in build().items():
        # UTF-8 with a BOM, so Notepad on a Chinese Windows opens it right; newline as written (file 3 is CRLF).
        (args.out / name).write_bytes(b"\xef\xbb\xbf" + text.encode("utf-8"))
        print(f"{name}: {len(text.splitlines())} lines, {len(text)} characters")


if __name__ == "__main__":
    main()
