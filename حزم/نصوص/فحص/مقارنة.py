# -*- coding: utf-8 -*-
"""Black-box test of the نصوص (text) library of Nahj. The reference is a Python model written
here from the spec: a character is a grapheme cluster (a base character plus the combining
marks after it). Env: NAHJ (interpreter), PACKS (folder holding the library file). Exit 0 = pass."""
import os
import random
import subprocess
import sys
import time
import unicodedata

sys.stdout.reconfigure(encoding="utf-8")
NAHJ, PACKS = os.environ["NAHJ"], os.environ["PACKS"]
T0 = time.time()
rnd = random.Random(2026)

PLAIN = [chr(c) for c in range(0x621, 0x63B)] + [chr(c) for c in range(0x641, 0x64B)] + ["a", "b", "1", " "]
SMALL = ["ا", "ب", "ت", " "]  # small alphabet so that matches are frequent
KTB = "كَتَبَ"  # كَتَبَ
SHD = "شََّة"        # شَدَّة (shadda sits inside one cluster)


def clusters(s):
    out = []
    for c in s:
        if out and unicodedata.category(c).startswith("M"):
            out[-1] += c
        else:
            out.append(c)
    return out


def ref_sub(s, a, b):
    cl = clusters(s)
    n = len(cl)
    st = n + 1 + a if a < 0 else a
    en = n + 1 + b if b < 0 else b
    valid = 1 <= st <= n + 1 and 0 <= en <= n
    if valid and st > en:
        return "ok", ""
    if valid:
        return "ok", "".join(cl[st - 1:en])
    if st <= en:
        return "err", None
    return "amb", None  # invalid and start > end: the spec does not say which applies, so not tested


def find_all(needle, hay):
    nd, hy = clusters(needle), clusters(hay)
    res, i, m = [], 0, len(nd)
    while i + m <= len(hy):
        if hy[i:i + m] == nd:
            res.append(i + 1)
            i += m
        else:
            i += 1
    return res


def rand_text(alpha, lo, hi):
    return "".join(rnd.choice(alpha) for _ in range(rnd.randint(lo, hi)))


def q(s):
    assert '"' not in s and "\\" not in s and "\n" not in s
    return '"%s"' % s


def lit(n):
    return "(%d)" % n if n < 0 else "%d" % n


def run(body, name):
    p = os.path.join(PACKS, name + ".nahj")
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write("استخدم نصوص\n" + body)
    r = subprocess.run([NAHJ, p], capture_output=True, timeout=60, cwd=PACKS)
    return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")


counts, fails = {}, {}


def check(cat, src, got, exp):
    counts[cat] = counts.get(cat, 0) + 1
    if got != exp:
        fails.setdefault(cat, []).append((src, got, exp))


def batch(cat, items, wrap=True, size=300):
    """items: (Nahj expression, expected printed text). wrap=True prints between bars,
    so leading and trailing spaces are checked; wrap=False prints with قل (numbers, lists)."""
    for start in range(0, len(items), size):
        chunk = items[start:start + size]
        if wrap:
            lines = ['اطبع "|" و (%s) و "|"' % e for e, _ in chunk]
            exp = ["| %s |" % x for _, x in chunk]
        else:
            lines = ["قل (%s)" % e for e, _ in chunk]
            exp = [x for _, x in chunk]
        code, out, err = run("\n".join(lines) + "\n", "دفعة_فحص")
        got = out.replace("\r\n", "\n").split("\n")
        for k, (e, _) in enumerate(chunk):
            check(cat, e, got[k] if k < len(got) else "<no output>", exp[k])
        if code != 0:
            check(cat, "batch exit", "exit %d %s" % (code, (err or out)[-600:]), "exit 0")


def run_error(expr, cat="errors"):
    """each error case runs alone, because the program stops at the first error"""
    code, out, err = run("ليكن ن = %s\nاطبع \"مر\"\n" % expr, "خطأ_فحص")
    ok = code != 0 and "خطأ نصوص" in (out + "\n" + err) and "مر" not in out.split()
    check(cat, expr, "ok" if ok else "exit=%d out=%s err=%s" % (code, out.strip()[:200], err.strip()[:200]), "ok")


def listtext(ps):
    return "[" + "، ".join(str(p) for p in ps) + "]"


# ---------- hand-written cases (expected values are literals) ----------
hand_sub = [
    ('قطعة "abc" من 1 إلى (-1)', "abc"),
    ('قطعة "abc" من (-1) إلى (-1)', "c"),
    ('قطعة "abc" من (-3) إلى 2', "ab"),
    ('قطعة "abc" من 2 إلى 2', "b"),
    ('قطعة "abc" من 4 إلى 3', ""),
    ('قطعة "abc" من 4 إلى 0', ""),
    ('قطعة "abc" من (-1) إلى 1', ""),
    ('قطعة "" من 1 إلى 0', ""),
    ('قطعة "abc" من 1 إلى 3', "abc"),
    ('قطعة "%s" من 2 إلى 2' % KTB, "تَ"),
    ('قطعة "%s" من (-1) إلى (-1)' % KTB, "بَ"),
    ('قطعة "%s" من 1 إلى (-2)' % KTB, "كَتَ"),
    ('قطعة "%s" من 1 إلى 1' % SHD, "شََّ"),
    ('قطعة "%s" من 2 إلى 2' % SHD, "ة"),
]
hand_find = [
    ('موقع "ب" في "%s"' % KTB, "0"),
    ('موقع "بَ" في "%s"' % KTB, "3"),
    ('موقع "تَ" في "%s"' % KTB, "2"),
    ('موقع "ب" في ""', "0"),
    ('عدد_المرات "ب" في "بَبَ"', "0"),
    ('عدد_المرات "بَ" في "بَبَ"', "2"),
    ('عدد_المرات "ا" في "اَاا"', "2"),
    ('عدد_المرات "اا" في "ااااا"', "2"),
]
hand_list = [
    ('مواقع "ب" في "ب بَ ب"'.replace("بَ", "بَ"), "[1، 5]"),
    ('مواقع "تَ" في "تَتَتَ"', "[1، 2، 3]"),
    ('مواقع "اا" في "ااااا"', "[1، 3]"),
    ('مواقع "ت" في "ابا"', "[]"),
]
hand_rev = [
    ('عكس_النص "%s"' % KTB, "بَتَكَ"),
    ('عكس_النص "%s"' % SHD, "ةشََّ"),
    ('عكس_النص "abc"', "cba"),
    ('عكس_النص "a b"', "b a"),
    ('عكس_النص ""', ""),
]
batch("hand_sub", hand_sub)
batch("hand_find", hand_find, wrap=False)
batch("hand_list", hand_list, wrap=False)
batch("hand_rev", hand_rev)

# ---------- random substring ----------
sub_items, sub_err = [], []
while len(sub_items) < 300:
    s = rand_text(PLAIN, 0, 12)
    n = len(clusters(s))
    a = rnd.randint(-n - 3, n + 3)
    b = rnd.randint(-n - 3, n + 3)
    kind, val = ref_sub(s, a, b)
    if kind == "ok":
        sub_items.append(("قطعة %s من %s إلى %s" % (q(s), lit(a), lit(b)), val))
    elif kind == "err" and len(sub_err) < 40:
        sub_err.append("قطعة %s من %s إلى %s" % (q(s), lit(a), lit(b)))
batch("sub_random", sub_items)

# ---------- random search (single position, count, all positions) ----------
find_items, count_items, list_items = [], [], []
for _ in range(200):
    hay = rand_text(SMALL if rnd.random() < 0.7 else PLAIN, 0, 12)
    needle = rand_text(SMALL if rnd.random() < 0.7 else PLAIN, 1, 3)
    ps = find_all(needle, hay)
    find_items.append(('موقع %s في %s' % (q(needle), q(hay)), str(ps[0] if ps else 0)))
    count_items.append(('عدد_المرات %s في %s' % (q(needle), q(hay)), str(len(ps))))
    list_items.append(('مواقع %s في %s' % (q(needle), q(hay)), listtext(ps)))
batch("find_random", find_items, wrap=False)
batch("count_random", count_items, wrap=False)
batch("all_random", list_items, wrap=False)

# ---------- random reverse ----------
rev_items = []
for _ in range(200):
    s = rand_text(PLAIN, 0, 12)
    rev_items.append(("عكس_النص %s" % q(s), "".join(clusters(s)[::-1])))
batch("reverse_random", rev_items)

# ---------- errors (each in its own run) ----------
fixed_err = [
    'قطعة "abc" من 0 إلى 2',
    'قطعة "abc" من 1 إلى 4',
    'قطعة "abc" من 5 إلى 5',
    'قطعة "abc" من 4 إلى 4',
    'قطعة "abc" من (-5) إلى 3',
    'قطعة "abc" من (-4) إلى 2',
    'قطعة "" من 1 إلى 1',
    'قطعة "abc" من "1" إلى 2',
    'قطعة "abc" من 1 إلى "2"',
    'قطعة "abc" من 1.5 إلى 2',
    'قطعة 123 من 1 إلى 2',
    'موقع "" في "abc"',
    'مواقع "" في "abc"',
    'عدد_المرات "" في "abc"',
    'موقع "" في ""',
]
for e in fixed_err + sub_err:
    run_error(e)

total = sum(counts.values())
nf = sum(len(v) for v in fails.values())
for c in counts:
    print("%-16s checks=%-5d fails=%d" % (c, counts[c], len(fails.get(c, []))))
for c, v in fails.items():
    for src, got, exp in v[:8]:
        print("FAIL [%s] %s\n    got=%s\n    expected=%s" % (c, src, got, exp))
print("TOTAL checks=%d fails=%d time=%.1fs" % (total, nf, time.time() - T0))
sys.exit(1 if nf else 0)
