#!/usr/bin/env python3
"""برامج عشوائية (حساب وشروط وقوائم وقواميس): exe مقابل المحرك.  python فحص_عشوائي_x64.py [من] [إلى]"""
import os
import random, sys, os, subprocess, importlib
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
drv = importlib.import_module("ترجم_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/fuzz'

def expr(d, names):
    if d == 0 or random.random() < 0.35:
        if names and random.random() < 0.6:
            return random.choice(names)
        return str(random.choice([0, 1, 2, 3, 7, 10, 100, 12345, 2147483647, 2147483648, 4294967296]))
    op = random.choice(["+", "-", "*", "//", "%", "+", "-"])
    a, b = expr(d - 1, names), expr(d - 1, names)
    if op in ("//", "%"):
        b = "((%s) %% 97 + %d)" % (b, random.choice([1, -200]))
    return "(%s %s %s)" % (a, op, b)

def cond(names):
    c = "%s %s %s" % (expr(2, names), random.choice(["==", "!=", "<", "<=", ">", ">="]), expr(2, names))
    r = random.random()
    if r < 0.2:
        return "(%s) %s (%s)" % (c, random.choice(["و", "أو"]), cond(names))
    return c

def program(seed):
    random.seed(seed)
    lines = ["عرّف دمج أ مع ب", "    إذا أ أكبر من ب فأرجع أ - ب", "    أرجع (ب - أ) % 1000", "ليكن ق = قائمة 5 و 3 و 9", "ليكن د = قاموس فارغ"]
    names = []
    for i in range(25):
        kind = random.random()
        v = "م%d" % i
        if kind < 0.35 or not names:
            lines.append("ليكن %s = %s %% 100003" % (v, expr(3, names)))
            names.append(v)
        elif kind < 0.5:
            lines += ["إذا " + cond(names), "    اطبع \"نعم\" و %s" % expr(2, names), "وإلا", "    اطبع \"لا\" و (%s)" % cond(names)]
        elif kind < 0.6:
            n = random.choice(names)
            lines += ["لكل ع من 1 إلى %d" % random.randint(0, 6), "    %s = (%s + ع * %s) %% 100003" % (n, n, expr(1, names)), "    أضف (%s) إلى ق" % n]
        elif kind < 0.7:
            lines.append("ضع (%s) في د عند ((%s) %% 5)" % (random.choice(names), random.choice(names)))
        elif kind < 0.8:
            lines.append("اطبع (دمج (%s) مع (%s)) و ق و د" % (random.choice(names), expr(2, names)))
        elif kind < 0.85:
            lines.append("ضع (%s) في ق عند ((%s) %% (عدد ق) + 1)" % (random.choice(names), random.choice(names)))
        elif kind < 0.9:
            lines.append("رتّب ق")
        else:
            lines.append("اطبع %s و \"قيمة {%s}\" و أكبر ق و مجموع ق" % (expr(3, names), random.choice(names)))
    lines.append("اطبع " + " و ".join(names) + " و ق و د")
    return "\n".join(lines) + "\n"

counts = {}
sys.stdout.reconfigure(encoding="utf-8")
os.makedirs(OUT, exist_ok=True)
for seed in range(int(sys.argv[1]) if len(sys.argv) > 2 else 0, int(sys.argv[2]) if len(sys.argv) > 2 else 60):
    src = "%s/f%d.nahj" % (OUT, seed)
    open(src, "w", encoding="utf-8", newline="\n").write(program(seed))
    exe = "%s/f%d.exe" % (OUT, seed)
    ok, msg = drv.compile_file(src, exe)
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
