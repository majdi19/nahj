# -*- coding: utf-8 -*-
"""حالات فحص قطعة النصوص: مدخلات موجّهة + عشوائية بذرة ثابتة. كل حالة = (عملية، وسائط).

العمليات (النص = str بايثون؛ القائمة = list من str):
  len s | item n s | first s | last s | chars s | split s sep | replace s a b | contains s t | starts s t | ends s t
  trim s | lines s | reversed s | join list sep | chr n | cmp a b | cat a b | toint s
"""
import random

# ذرّات: كل واحدة حرف نهج واحد أو أكثر، من الأنواع اللي بتأثّر على العناقيد
ATOMS = [
    "a", "b", "c", "x", "A", " ", "  ", ",", ", ", "-", "--", "ab", "abc", "aa", "xyz", "1", "23", "-5", "٣", "۷", "٫", "−",
    "\n", "\r", "\r\n", "\t", "\n\n", " \t ", "\x0b", "\x0c", "\x00", "\x7f",
    "م", "ر", "ح", "با", "كتاب", "السلام", "عليكم", "ال", "ـ", "؟", "،",
    "\u064e", "\u064f", "\u0651", "\u0652", "\u064b", "\u0670",                     # حركات (تمديد)
    "مَرْحَبًا", "كَتَبَ", "بِسْمِ", "\u0627\u064e", "ب\u0651\u064e",
    "e\u0301", "n\u0303", "a\u0308\u0304", "é", "ñ", "ü", "ß", "İ", "ǅ",
    "\u0600", "\u0600\u0627", "\u0605", "\u06dd", "\u070f",                           # سابقات
    "\u200b", "\u200c", "\u200d", "\u200e", "\u200f", "\ufeff", "\u00ad", "\u2028", "\u2029", "\u061c",
    "\u00a0", "\u3000", "\u2003", "\u1680", "\u2000", "\u202f", "\u205f", "\x85",
    "😀", "👍", "👍🏽", "❤", "❤\ufe0f", "👨\u200d👩\u200d👧", "🏳\ufe0f\u200d🌈", "©", "®", "™", "\u2194", "☺", "#\ufe0f\u20e3",
    "🇵", "🇸", "🇵🇸", "🇯🇴", "🇵🇸🇯🇴🇸🇦", "🇦🇧🇨",
    "한", "글", "\u1112\u1161\u11ab", "\u1100", "\u1161", "\u11a8", "각", "갂", "\ua960", "\ud7b0",
    "中", "文", "日本語", "ひ", "カ", "क्ष", "क्‍ष", "क्", "ष", "क्ष्म", "ক্ষ", "ક્ત", "ക്ക", "క్ష", "é\u0301", "\u0e01\u0e33", "क्ष", "ि", "\u0903",
    "\U0001f3fb", "\U000e0067", "\U000e007f", "\u2640\ufe0f", "👩\u200d⚕\ufe0f",
]
# نقاط ترميز للتشويش الكامل: (من، إلى) متساوية الاحتمال بين المدى
RANGES = [(32, 126), (127, 160), (161, 767), (768, 879), (880, 1023), (1424, 1535), (1536, 1541), (1542, 1791), (1611, 1631),
          (2304, 2431), (2432, 3455), (3585, 3675), (4352, 4607), (6155, 6159), (7616, 7679), (8192, 8303), (8400, 8447), (9984, 10175),
          (12288, 12351), (12441, 12442), (44032, 44100), (55216, 55291), (65024, 65039), (65279, 65279), (127462, 127487),
          (127744, 128000), (128512, 128591), (917504, 917631), (131072, 131100)]

DIRECTED_TEXTS = ["", " ", "a", "hello", "hello world", "  padded  ", "a,b,,c", "a--b--c", "aaaa", "abcabc", "مرحبا", "مرحبا بالعالم",
                  "السلام عليكم ورحمة الله", "مَرْحَبًا", "كَتَبَ الطالبُ", "e\u0301a", "1\r\n2\r\n3", "\r\n", "a\rb", "x\n\ny\n", "\n",
                  "👨\u200d👩\u200d👧 family", "🇵🇸🇯🇴🇸🇦x", "한글", "\u1112\u1161\u11ab\u1100\u1161", "\u0600\u0627x", "😀😀😀",
                  "tab\there", "\u3000x\u2003", "\u00a0 y \u00a0", "line1\nline2\r\nline3\n", "ab\u200d", "\u200dab"]


def rtext(r, lo=1, hi=8):
    return "".join(r.choice(ATOMS) for _ in range(r.randint(lo, hi)))


def rfuzz(r, lo=0, hi=14):
    out = []
    for _ in range(r.randint(lo, hi)):
        a, b = r.choice(RANGES)
        c = r.randint(a, b)
        if 0xD800 <= c <= 0xDFFF:
            c = 0x41
        out.append(chr(c))
    return "".join(out)


def pick_text(r):
    k = r.random()
    if k < 0.15:
        return r.choice(DIRECTED_TEXTS)
    if k < 0.75:
        return rtext(r)
    return rfuzz(r)


def pick_sep(r, s):
    k = r.random()
    cps = list(s)
    if k < 0.08:
        return ""
    if k < 0.55 and cps:
        i = r.randrange(len(cps))
        j = min(len(cps), i + r.randint(1, 4))
        return "".join(cps[i:j])
    if k < 0.75:
        return r.choice(ATOMS)
    if k < 0.85:
        return r.choice(["\u0301", "\u064e", "\u0651", "\u200d", "\u20e3", "\ufe0f", "\u1161"])
    return rtext(r, 1, 2)


def directed():
    out = []
    for s in DIRECTED_TEXTS:
        out += [("len", [s]), ("chars", [s]), ("reversed", [s]), ("trim", [s]), ("lines", [s]), ("toint", [s])]
        if s:
            out += [("first", [s]), ("last", [s]), ("item", [1, s]), ("item", [-1, s])]
        for sep in ["", ",", "-", "--", "a", "ab", "\n", "\r\n", "\u064e", "\u0301", "x", "ا", "🇸", "\u200d", " "]:
            out += [("split", [s, sep]), ("contains", [s, sep]), ("starts", [s, sep]), ("ends", [s, sep]),
                    ("replace", [s, sep, "<>"]), ("replace", [s, sep, ""])]
    out += [("chr", [n]) for n in (0, 65, 127, 128, 233, 1575, 1611, 2047, 2048, 8205, 55295, 57344, 65535, 65536, 128512, 1114111)]
    out += [("cmp", [a, b]) for a in ("a", "ab", "", "ب", "😀", "\uffff") for b in ("a", "ab", "", "ب", "😀", "\uffff", "ba")]
    out += [("join", [[], ","]), ("join", [["a"], ","]), ("join", [["a", "b", "c"], ", "]), ("join", [["ا", "ب", ""], ""]), ("join", [["x", "", "y"], "|"])]
    out += [("cat", ["", ""]), ("cat", ["مر", "حبا"]), ("cat", ["e", "\u0301"])]
    for t in ["12", " 12 ", "-7", "+7", "٣٤", "۱۲۳", "−5", "+", "-", "", "abc", "1.5", "1e3", "12a", "\u00a012\u00a0", "000", "999999999", "-999999999", "٠٠٧"]:
        out.append(("toint", [t]))
    return out


def random_cases(seed, n):
    r = random.Random(seed)
    out = []
    ops = ["len", "item", "first", "last", "chars", "split", "replace", "contains", "starts", "ends", "trim", "lines", "reversed", "join", "cmp", "cat", "toint"]
    for _ in range(n):
        op = r.choice(ops)
        s = pick_text(r)
        if op in ("len", "first", "last", "chars", "trim", "lines", "reversed"):
            if op in ("first", "last") and not s:
                s = "x" + s
            out.append((op, [s]))
        elif op == "item":
            k = len(s) or 1
            out.append((op, [r.choice([1, 2, -1, -2, r.randint(1, k), -r.randint(1, k)]), s or "x"]))
        elif op in ("split", "contains", "starts", "ends"):
            out.append((op, [s, pick_sep(r, s)]))
        elif op == "replace":
            sep = pick_sep(r, s)
            out.append((op, [s, sep, r.choice(["", "x", "<>", "مر", "😀", "\u0301", "\r\n", sep + sep])]))
        elif op == "join":
            out.append((op, [[pick_text(r) for _ in range(r.randint(0, 5))], r.choice(["", ",", ", ", "،", "\n", "ab", "\u064e"])]))
        elif op == "cmp":
            t = pick_text(r)
            out.append((op, [s, t if r.random() < 0.7 else s]))
        elif op == "cat":
            out.append((op, [s, pick_text(r)]))
        elif op == "toint":
            out.append((op, [r.choice([s, str(r.randint(-10**8, 10**8)), " " + str(r.randint(0, 999)) + " ", "٣" * r.randint(1, 4), "-" + "۷" * r.randint(1, 3), "+" + str(r.randint(0, 99))])]))
    return out


# حالات لازم تفشل على المحرك وعلى القطعة
ERROR_CASES = [("item", [0, "abc"]), ("item", [4, "abc"]), ("item", [-4, "abc"]), ("item", [1, ""]), ("first", [""]), ("last", [""]),
               ("chr", [-1]), ("chr", [1114112]), ("chr", [55296]), ("chr", [57343]), ("item", [3, "مَرْ"]), ("item", [-1, ""])]
