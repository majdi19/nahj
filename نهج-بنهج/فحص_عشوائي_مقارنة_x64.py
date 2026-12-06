#!/usr/bin/env python3
"""مقارنة النصوص العشوائية («==، !=، <، <=، >، >=»، قوائم متداخلة، ضمن، قواميس، ترتيب، أكبر/أصغر، أخطاء النوع):
exe مقابل المحرك (stdout ورمز الخروج)، ومقابل مترجم قديم إذا انعطى (stdout وstderr ورمز الخروج).
  NAHJ_X64=«نهج_x64.exe» [NAHJ_OLD=«مترجم_قديم.exe»] python فحص_عشوائي_مقارنة_x64.py [من] [إلى]"""
import importlib
import os
import random
import subprocess
import sys
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
drv = importlib.import_module("ترجم_x64")
check = importlib.import_module("فحص_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/rin34/fuzz-cmp'
OLD = os.environ.get("NAHJ_OLD", "")
PARTS = ["ا", "ب", "م", "ر", "أ", "َ", "ُ", "ِ", "ّ", "ْ", "ً", "ـ", " ", "a", "b", "B", "1", "é", "ي"]


def literal(parts):
    out = "".join(parts)
    return "ا" + out if out and (unicodedata.combining(out[0]) or out.startswith("ـ")) else out


def text(pool):
    # قطع من أصل مشترك: متساويين، بادئة، آخر حرف مختلف، فاضي
    if pool and random.random() < 0.65:
        s = list(random.choice(pool))
        r = random.random()
        if r < 0.3 and s:
            s = s[:random.randint(0, len(s))]
        elif r < 0.5:
            s = s + [random.choice(PARTS)]
        elif r < 0.65 and s:
            s[random.randrange(len(s))] = random.choice(PARTS)
    else:
        s = [random.choice(PARTS) for _ in range(random.choice([0, 1, 2, 3, 6, 40]))]
    pool.append(s)
    return '"%s"' % literal(s)


def lst(items):
    return "(قائمة %s)" % " و ".join(items) if items else "(قائمة فارغة)"


def program(seed):
    random.seed(seed)
    pool, lines = [], []
    for _ in range(6):
        a, b = text(pool), text(pool)
        for op in ("==", "!=", "<", "<=", ">", ">="):
            lines.append("اطبع %s %s %s" % (a, op, b))
    words = [text(pool) for _ in range(random.choice([1, 2, 5, 12]))]
    other = list(words)
    if random.random() < 0.6:
        other[random.randrange(len(other))] = text(pool)
    if random.random() < 0.3:
        other = other[:-1]
    lines += ["ليكن ق = " + lst(words), "ليكن ك = " + lst(other),
              "اطبع ق == ك و ق != ك",
              "اطبع (قائمة ق و (قائمة 1 و ك)) == (قائمة ك و (قائمة 1 و ق))",
              "اطبع (قائمة ق و (قائمة فارغة)) == (قائمة ق و (قائمة فارغة))",
              "اطبع %s ضمن ق و %s ضمن ك" % (text(pool), random.choice(words)),
              "اطبع (مرتبة ق)", "اطبع (أكبر ق) و (أصغر ق)", "رتب ك"]
    if other:
        lines.append("اطبع ك")
    lines.append("ليكن د = قاموس فارغ")
    keys = [text(pool) for _ in range(random.choice([3, 20]))]
    for i, key in enumerate(keys):
        lines.append("ضع %d في د عند %s" % (i, key))
    lines.append("اطبع د")
    for key in (random.choice(keys), text(pool)):
        lines.append("اطبع %s ضمن د" % key)
    lines.append("اطبع قيمة %s من د" % random.choice(keys))
    lines.append('اطبع 5 == "5" و "" == "" و "" < "ا" و (قائمة 1) == "1"')
    if seed % 5 == 4:  # أخطاء النوع والمفتاح
        lines.append("اطبع %s" % random.choice([
            '"ا" < 1', '1 >= "ا"', '"ا" > (قائمة 1)', '(مرتبة (قائمة "ا" و 2))', '(أكبر (قائمة 1 و "ا"))',
            '(قائمة 1) < (قائمة 2)', 'قيمة "مش موجود" من د', '"ا" < 1.5', 'صح < "ا"']))
    return "\n".join(lines) + "\n"


def run(path):
    p = subprocess.run([path] if isinstance(path, str) else path, capture_output=True, timeout=60)
    return p.returncode, p.stdout, p.stderr


sys.stdout.reconfigure(encoding="utf-8")
os.makedirs(OUT, exist_ok=True)
counts = {}
first, last = (int(sys.argv[1]), int(sys.argv[2])) if len(sys.argv) > 2 else (0, 60)
for seed in range(first, last):
    src, exe = "%s/t%d.nahj" % (OUT, seed), "%s/t%d.exe" % (OUT, seed)
    open(src, "w", encoding="utf-8", newline="\n").write(program(seed))
    ok, msg = check.compile_file(src, exe)
    if not ok:
        kind = "refused"
        print(seed, msg[:150])
    else:
        e, x = run([drv.ENGINE, src]), run(exe)
        kind = "match rc=%d" % e[0] if e[:2] == x[:2] else "unsupported-x64" if x[0] == 70 else "DIFF"  # 70: ترتيب قائمتين
        if OLD:
            old_exe = "%s/o%d.exe" % (OUT, seed)
            subprocess.run([OLD, src, old_exe], check=True, capture_output=True, timeout=120)
            if run(old_exe) != x:
                kind = "DIFF"
        if kind == "DIFF":
            print("DIFF", seed, e[0], x[0], x[2].decode("utf-8", "replace")[:150])
    counts[kind] = counts.get(kind, 0) + 1
print(counts)
sys.exit(1 if counts.get("DIFF") or counts.get("refused") else 0)
