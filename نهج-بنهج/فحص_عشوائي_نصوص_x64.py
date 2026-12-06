#!/usr/bin/env python3
"""نصوص عشوائية (عربي بحركات، أسطر، قطعة فاضية) على «يبدأ/ينتهي»: exe مقابل المحرك.
  python فحص_عشوائي_نصوص_x64.py [من] [إلى]"""
import importlib
import os
import random
import subprocess
import sys
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
drv = importlib.import_module("ترجم_x64")
check = importlib.import_module("فحص_x64")  # NAHJ_X64=«نهج_x64.exe»: الترجمة بالمترجم المستقل
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/fuzz-text'

PARTS = ["ا", "ب", "م", "ر", "أ", "\u064e", "\u064f", "\u0651", "\u0652", "\u0640", " ", "a", "b", "1", "\u00e9", "e", "\u0301", "\U0001F468", "\u200d", "\U0001F469", "\U0001F44D", "\U0001F3FD", "\U0001F1EF", "\U0001F1F4", "\u0915", "\u094d", "\u093f", "\u200c", "\uac00", "\u1100", chr(92) + "n\u0627"]  # بعد السطر الجديد حرف أساس: حركة بعده خطأ لفظي بمترجم x64


def text():
    return [random.choice(PARTS) for _ in range(random.choice([0, 1, 2, 3, 5, 9]))]


def literal(parts):
    # مترجم x64 بيقرا علامة التنصيص والحركة اللي بعدها حرف واحد (من قبل)، فالنص ما بيبلّش بحركة
    out = "".join(parts)
    glued = out and (unicodedata.category(out[0])[0] == "M" or out[0] in "ـ‌‍" or 0x1F3FB <= ord(out[0]) <= 0x1F3FF)
    return "ا" + out if glued else out


def program(seed):
    random.seed(seed)
    lines = ["ليكن ع = 0"]
    for _ in range(7):  # أكتر من هيك: مترجم x64 بتخلص ذاكرته (من قبل)
        s = text()
        r = random.random()
        cut = random.randint(0, len(s))
        p = s[:cut] if r < 0.35 else s[cut:] if r < 0.7 else text()
        s, p = literal(s), literal(p)
        lines.append('اطبع (يبدأ "%s" مع "%s") و (ينتهي "%s" مع "%s")' % (s, p, s, p))
        lines.append('اطبع (عدد "%s") و (حروف "%s")' % (s, s))
        if s:
            lines.append('اطبع (أول "%s") و (آخر "%s") و (قسّم "%s" عند "ا")' % (s, s, s))
    if seed % 10 == 9:  # خطأ نوع
        lines.append('اطبع %s' % random.choice(['يبدأ 5 مع "ا"', 'ينتهي "ا" مع 5', 'يبدأ (قائمة 1) مع "ا"']))
    return "\n".join(lines) + "\n"


sys.stdout.reconfigure(encoding="utf-8")
os.makedirs(OUT, exist_ok=True)
counts = {}
first, last = (int(sys.argv[1]), int(sys.argv[2])) if len(sys.argv) > 2 else (0, 70)
for seed in range(first, last):
    src, exe = "%s/t%d.nahj" % (OUT, seed), "%s/t%d.exe" % (OUT, seed)
    open(src, "w", encoding="utf-8", newline="\n").write(program(seed))
    ok, msg = check.compile_file(src, exe)
    if not ok:
        kind = "refused"
        print(seed, msg[:150])
    else:
        e = subprocess.run([drv.ENGINE, src], capture_output=True, timeout=20)
        x = subprocess.run([exe], capture_output=True, timeout=20)
        if (e.returncode, e.stdout) == (x.returncode, x.stdout):
            kind = "match rc=%d" % e.returncode
        elif x.returncode == 70:
            kind = "refused-at-run"
        else:
            kind = "DIFF"
            print("DIFF", seed, e.returncode, x.returncode, x.stderr.decode("utf-8", "replace")[:100])
    counts[kind] = counts.get(kind, 0) + 1
print(counts)
sys.exit(1 if counts.get("DIFF") else 0)
