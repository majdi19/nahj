#!/usr/bin/env python3
"""قراءة القوائم العشوائية (عدد، عنصر بمواقع سالبة وبرّا الحدود، ضمن، مجموع، أكبر/أصغر، متوسط، «==» متداخلة، ضع/احذف):
exe مقابل المحرك (stdout ورمز الخروج)، ومقابل مترجم قديم إذا انعطى (stdout وstderr ورمز الخروج).
  NAHJ_X64=«نهج_x64.exe» [NAHJ_OLD=«مترجم_قديم.exe»] python فحص_عشوائي_قوائم_x64.py [من] [إلى]"""
import importlib
import os
import random
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
drv = importlib.import_module("ترجم_x64")
check = importlib.import_module("فحص_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/rin34/fuzz-list'
OLD = os.environ.get("NAHJ_OLD", "")

INTS = ["0", "1", "(0 - 1)", "7", "100", "9223372036854775807", "(0 - 9223372036854775807)", "(2 ^ 70)"]
FLOATS = ["1.5", "0.0", "(0 - 2.25)", "1.0", "7.0", "100.0"]
STRS = ['""', '"ا"', '"اَ"', '"ب"', '"ابا"', '"ab"']
OTHER = ["صح", "خطأ", "(قائمة فارغة)", "(قائمة 1 و 2)", '(قائمة "ا" و (قائمة 1))', '(قاموس "ا" هو 1)']


def value(kind):
    pool = {"int": INTS, "float": FLOATS, "num": INTS + FLOATS, "str": STRS,
            "any": INTS + FLOATS + STRS + OTHER}[kind]
    return random.choice(pool)


def lst(items):
    return "(قائمة %s)" % " و ".join(items) if items else "(قائمة فارغة)"


def program(seed):
    random.seed(seed)
    lines = []
    for n in range(4):
        kind = random.choice(["int", "float", "num", "str", "any"])
        items = [value(kind) for _ in range(random.choice([0, 1, 2, 3, 6, 20]))]
        q = "ق%d" % n
        lines.append("ليكن %s = %s" % (q, lst(items)))
        other = list(items)
        if other and random.random() < 0.5:
            other[random.randrange(len(other))] = value(kind)
        if random.random() < 0.3:
            other = other[:-1] if random.random() < 0.5 else other + [value(kind)]
        lines.append("ليكن ك%d = %s" % (n, lst(other)))
        lines.append("اطبع عدد %s و (%s == ك%d) و (%s != ك%d)" % (q, q, n, q, n))
        lines.append("اطبع (قائمة %s و ك%d) == (قائمة %s و ك%d) و (قائمة %s) == (قائمة ك%d)" % (q, n, "ك%d" % n, n, q, n))
        lines.append("اطبع %s ضمن %s و %s ضمن %s" % (value("any"), q, items and random.choice(items) or "1", q))
        if items:
            for i in (1, len(items), -1, -len(items), random.randint(1, len(items))):
                lines.append("اطبع عنصر %s من %s" % ("(0 - %d)" % -i if i < 0 else i, q))
            lines.append("اطبع (أول %s) و (آخر %s)" % (q, q))
            if kind != "any":
                lines.append("اطبع (أكبر %s) و (أصغر %s)" % (q, q))
        if kind in ("int", "float", "num"):
            lines.append("اطبع مجموع %s" % q)
            if items:
                lines.append("اطبع متوسط %s" % q)
        elif not items:
            lines.append("اطبع مجموع %s" % q)
        lines.append("اطبع %s" % q)
    lines.append("ليكن س = قائمة 1 و (قائمة 2 و 3) و 4")
    lines.append("ليكن داخلية = عنصر 2 من س")
    lines.append("أضف 9 إلى داخلية")
    lines.append("ضع 5 في س عند (0 - 1)")
    lines.append("اطبع س و داخلية و (أول (قائمة س)) و (أكبر (قائمة (قائمة 8)))")
    lines.append('اطبع (عنصر 2 من "مَرحبا") و (آخر "اب") و عدد قاموس "ا" هو 1')
    if seed % 3 == 2:  # أخطاء
        lines.append(random.choice([
            "اطبع عنصر 0 من س", "اطبع عنصر 4 من س", "اطبع عنصر (0 - 4) من س", 'اطبع عنصر "1" من س', "اطبع عنصر 1.0 من س",
            "اطبع عنصر 1 من (قائمة فارغة)", "اطبع أول (قائمة فارغة)", 'اطبع عنصر 3 من "اب"', "اطبع عنصر 1 من 5",
            "اطبع أكبر (قائمة فارغة)", "اطبع أصغر 5", 'اطبع أكبر "اب"', 'اطبع أكبر (قائمة 1 و "ا")', "اطبع أصغر (قائمة (قائمة 1) و (قائمة 2))",
            'اطبع مجموع (قائمة 1 و "ا")', 'اطبع مجموع (قائمة "ا")', "اطبع مجموع 5", "اطبع مجموع (قائمة صح)", "اطبع متوسط (قائمة فارغة)",
            "ضع 1 في س عند 0", "ضع 1 في س عند 4", "ضع 1 في س عند (0 - 9223372036854775807)", "احذف 4 من س", "احذف (0 - 4) من س",
            "اطبع 1 ضمن 5", "اطبع عدد 5", "اطبع (قائمة (قاموس \"ا\" هو 1)) == (قائمة (قاموس \"ا\" هو 1))"]))
    return "\n".join(lines) + "\n"


def run(path):
    p = subprocess.run([path], capture_output=True, timeout=60)
    return p.returncode, p.stdout, p.stderr


sys.stdout.reconfigure(encoding="utf-8")
os.makedirs(OUT, exist_ok=True)
counts = {}
first, last = (int(sys.argv[1]), int(sys.argv[2])) if len(sys.argv) > 2 else (0, 90)
for seed in range(first, last):
    src, exe = "%s/t%d.nahj" % (OUT, seed), "%s/t%d.exe" % (OUT, seed)
    open(src, "w", encoding="utf-8", newline="\n").write(program(seed))
    ok, msg = check.compile_file(src, exe)
    if not ok:
        kind = "refused"
        print(seed, msg[:150])
    else:
        e = subprocess.run([drv.ENGINE, src], capture_output=True, timeout=60)
        x = run(exe)
        kind = "match rc=%d" % x[0] if (e.returncode, e.stdout) == x[:2] else "engine-differs"
        if OLD:
            old_exe = "%s/o%d.exe" % (OUT, seed)
            subprocess.run([OLD, src, old_exe], check=True, capture_output=True, timeout=120)
            if run(old_exe) != x:
                kind = "DIFF"
                print("DIFF", seed, run(old_exe)[0], x[0], x[2].decode("utf-8", "replace")[:150])
        if kind == "engine-differs":
            print("engine", seed, e.returncode, x[0], x[2].decode("utf-8", "replace")[:150])
    counts[kind] = counts.get(kind, 0) + 1
print(counts)
sys.exit(1 if counts.get("DIFF") or counts.get("refused") else 0)
