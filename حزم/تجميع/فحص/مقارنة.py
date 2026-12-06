# -*- coding: utf-8 -*-
"""Independent differential test of the «تجميع» pack against its Python reference (interface: قرارات/مكتبات-20.md).
Env: NAHJ = interpreter, PACKS = folder holding the pack. Cases are batched into few Nahj programs."""
# -*- coding: utf-8 -*-
# ---- shared harness (copied into every comparison test; generated from the scratchpad) ----
import os
import random
import re
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding="utf-8")
NAHJ, PACKS = os.environ["NAHJ"], os.environ["PACKS"]
T0 = time.time()
RUNS = [0]
rnd = random.Random(20261202)
S1, REC = "\u241f", "\u241e"  # item separator, record start (printable control pictures)

# Nahj-side serializer: one tagged string per value, so lists, dicts, None and quotes are unambiguous.
PRELUDE = r'''عرّف _س ق
    ليكن ن = نوع_القيمة ق
    إذا ن يساوي "قائمة"
        ليكن خ = قائمة فارغة
        لكل ع في ق
            أضف (_س ع) إلى خ
        أرجع "[" + (اجمع خ مع "␟") + "]"
    وإلا إذا ن يساوي "قاموس"
        ليكن خ = قائمة فارغة
        لكل م في ق
            أضف ((_س م) + "=" + (_س (قيمة م من ق))) إلى خ
        أرجع "\{" + (اجمع خ مع "␟") + "\}"
    وإلا إذا ن يساوي "نص"
        أرجع "'" + ق
    وإلا إذا ن يساوي "صحيح"
        أرجع "i" + (نص ق)
    وإلا إذا ن يساوي "عشري"
        أرجع "f" + (نص ق)
    وإلا إذا ن يساوي "منطقي"
        أرجع "b" + (نص ق)
    وإلا إذا ن يساوي "خيار"
        إذا ق يساوي لا شيء
            أرجع "∅"
        أرجع "؟" + (نص ق)
    أرجع "؟؟" + ن
'''


def ser(x):
    if isinstance(x, bool):
        return "b" + ("صح" if x else "خطأ")
    if isinstance(x, int):
        return "i%d" % x
    if isinstance(x, float):
        return "f" + repr(x)
    if x is None:
        return "∅"
    if isinstance(x, str):
        return "'" + x
    if isinstance(x, (list, tuple)):
        return "[" + S1.join(ser(e) for e in x) + "]"
    if isinstance(x, dict):
        return "{" + S1.join(ser(k) + "=" + ser(v) for k, v in x.items()) + "}"
    raise TypeError(x)


def lit(s):
    return '"%s"' % (s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\س").replace("\t", "\\ج")
                     .replace("{", "\\{").replace("}", "\\}"))


def nn(x):
    """Python value -> Nahj expression text (parenthesised when composite or negative)."""
    if isinstance(x, bool):
        return "صح" if x else "خطأ"
    if isinstance(x, int):
        return "(%d)" % x if x < 0 else str(x)
    if isinstance(x, float):
        r = repr(x)
        assert "inf" not in r and "nan" not in r, r
        if "e" in r:  # Nahj has no exponent notation: write the same double as a plain decimal
            from decimal import Decimal
            r = format(Decimal(r), "f")
            if "." not in r:
                r += ".0"
        return "(%s)" % r if x < 0 else r
    if x is None:
        return "لا شيء"
    if isinstance(x, str):
        return lit(x)
    if isinstance(x, (list, tuple)):
        if not x:
            return "(قائمة فارغة)"
        return "(قائمة " + " و ".join(nn(e) for e in x) + ")"
    if isinstance(x, dict):
        if not x:
            return "(قاموس فارغ)"
        return "(قاموس " + " و ".join(nn(k) + " هو " + nn(v) for k, v in x.items()) + ")"
    raise TypeError(x)


def top(x):
    """like nn but without outer parentheses (for «ليكن v = ...»)"""
    t = nn(x)
    if isinstance(x, (list, tuple, dict)) and t.startswith("(") and t.endswith(")"):
        return t[1:-1]
    return t


_files = [0]


def run_nahj(use, body, timeout=60):
    _files[0] += 1
    p = os.path.join(PACKS, "فحص_مقارنة_%d.nahj" % _files[0])
    src = "".join("استخدم %s\n" % u for u in use) + PRELUDE + body
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(src)
    RUNS[0] += 1
    try:
        r = subprocess.run([NAHJ, p], capture_output=True, timeout=timeout, cwd=PACKS)
    except subprocess.TimeoutExpired:
        return -999, "", "TIMEOUT after %ds" % timeout
    return r.returncode, r.stdout.decode("utf-8", "replace").replace("\r\n", "\n"), r.stderr.decode("utf-8", "replace")


counts, fails, softfails, softcounts, errs = {}, {}, {}, {}, {}


def record(cat, soft, src, got, exp):
    c = softcounts if soft else counts
    c[cat] = c.get(cat, 0) + 1
    if got != exp:
        (softfails if soft else fails).setdefault(cat, []).append((src, got, exp))


def batch(cat, cases, use, soft=False, size=250, maxreruns=150):
    """cases: (setup_lines, expr, expected_python_value). '@' in the text becomes a unique index.
    Each case prints  REC + serialized(expr).  A case that makes Nahj fail is recorded with the
    stderr and the rest is re-run (bounded)."""
    pending = list(range(len(cases)))
    same = [0, ""]
    reruns = 0
    while pending:
        chunk, pending = pending[:size], pending[size:]
        while chunk:
            lines = []
            for i in chunk:
                setup, expr, _ = cases[i]
                for s in setup:
                    lines.append(s.replace("@", str(i)))
                lines.append('اطبع ("%s" + (_س (%s)))' % (REC, expr.replace("@", str(i))))
            code, out, err = run_nahj(use, "\n".join(lines) + "\n")
            recs = out.split(REC)[1:]
            recs = [r[:-1] if r.endswith("\n") else r for r in recs]
            done = len(recs) if code != 0 else len(chunk)
            for k in range(min(done, len(chunk))):
                i = chunk[k]
                s, e, ex = cases[i]
                got = recs[k] if k < len(recs) else "<no output>"
                record(cat, soft, " ; ".join(s + [e]).replace("@", str(i)), got, ser(ex))
            if code == 0:
                break
            msg = " ".join(err.split())[:200]
            if done == 0 and "فحص_مقارنة_" not in err:
                same[0] = same[0] + 1 if same[1] == msg else 1
                same[1] = msg
                if same[0] >= 8:
                    # the same failure at the very start of the run 8 times: the pack itself is broken, skip the rest
                    for j in chunk:
                        record(cat, soft, "(same pack error, rest skipped) " + cases[j][1], "ERROR rc=%d: %s" % (code, msg), "-")
                    break
            else:
                same[0], same[1] = 0, ""
            # the case at index `done` made Nahj stop
            i = chunk[done]
            s, e, ex = cases[i]
            record(cat, soft, " ; ".join(s + [e]).replace("@", str(i)),
                   "ERROR rc=%d: %s" % (code, " ".join(err.split())[:300]), ser(ex))
            chunk = chunk[done + 1:]
            reruns += 1
            if reruns > maxreruns:
                for j in chunk:
                    record(cat, soft, "(skipped after %d errors)" % maxreruns, "ERROR", "-")
                chunk = []


def expect_error(cat, use, lines, soft=False):
    """The program must exit non-zero with a non-empty stderr that contains Arabic text."""
    code, out, err = run_nahj(use, chr(10).join(lines) + chr(10))
    ok = code != 0 and err.strip() != "" and re.search("[؀-ۿ]", err) is not None
    c = softcounts if soft else counts
    c[cat] = c.get(cat, 0) + 1
    if not ok:
        (softfails if soft else fails).setdefault(cat, []).append(
            (" ; ".join(lines), "rc=%d stderr=%r stdout=%r" % (code, err[:200], out[:80]), "rc!=0 and Arabic message on stderr"))


def finish():
    print("== summary ==  (%d Nahj runs, %.1f s)" % (RUNS[0], time.time() - T0))
    bad = 0
    for cat in sorted(set(counts) | set(softcounts)):
        n = counts.get(cat, 0) + softcounts.get(cat, 0)
        f = len(fails.get(cat, [])) + len(softfails.get(cat, []))
        print("  %-28s %5d cases  %s" % (cat, n, "ok" if not f else "%d MISMATCH%s" % (
            f, " (soft: %d)" % len(softfails.get(cat, [])) if softfails.get(cat) else "")))
    shown = 0
    for cat, lst in fails.items():
        bad += len(lst)
        for src, got, exp in lst[:4]:
            print("FAIL [%s] %s\n   got : %s\n   want: %s" % (cat, src[:400], got[:300], exp[:300]))
        shown += 1
    for cat, lst in softfails.items():
        for src, got, exp in lst[:3]:
            print("NOTE (ambiguous in spec) [%s] %s\n   got : %s\n   want: %s" % (cat, src[:400], got[:300], exp[:300]))
    total = sum(counts.values()) + sum(softcounts.values())
    print("total %d cases, %d hard mismatches, %d soft" % (total, bad, sum(len(v) for v in softfails.values())))
    sys.exit(1 if bad else 0)

# (spec 2 Dec: أكثر_تكرارًا without the article, and جمّع قائمة مع دالة)
# ======== تجميع: reference = collections.Counter, dict.fromkeys and plain list/set logic ========
from collections import Counter

USE = ["تجميع"]
STRS = ["أ", "ب", "ج", "a", "b", "مرحبا", "hello world", "", " ", "x-y", "٣"]


def rlist(maxn=14, kind=None):
    kind = kind or rnd.choice(["int", "int", "str", "mixed", "small"])
    n = rnd.randint(0, maxn)
    if kind == "int":
        return [rnd.randint(-5, 9) for _ in range(n)]
    if kind == "small":
        return [rnd.randint(0, 2) for _ in range(n)]
    if kind == "str":
        return [rnd.choice(STRS) for _ in range(n)]
    return [rnd.choice([rnd.randint(0, 4), rnd.choice(STRS[:6])]) for _ in range(n)]


def mf(x):  # first-appearance unique
    return list(dict.fromkeys(x))


# ---- عدّ_التكرارات ----
cases = [(["ليكن ق@ = %s" % top(l)], "عدّ_التكرارات ق@", dict(Counter(l)))
         for l in [[], [1], [1, 1], ["a", "b", "a"], [3, 1, 3, 2, 1, 3], ["أ", "أ", "ب", "ج", "ب", "أ"], [0, 0, 0],
                   [1, "1", 1, "1"], ["", "", " "], [-1, -1, 1], [10 ** 20, 10 ** 20, 5]]]
cases += [(["ليكن ق@ = %s" % top(l)], "عدّ_التكرارات ق@", dict(Counter(l))) for l in (rlist(30) for _ in range(150))]
batch("عدّ_التكرارات", cases, USE)

# ---- الأكثر_تكرارًا (ties in first-appearance order, n beyond the distinct count, n = 0) ----
cases = []
fixed = [[], [1], ["a", "b", "a", "b"], ["ب", "أ", "ب", "أ", "ج"], [3, 1, 2, 3, 1, 2], [5, 5, 5, 4, 4, 3], [1, 2, 3],
         ["x", "y", "z", "y", "z", "z"], [2, 1, 1, 2, 3, 3, 4]]
lists = fixed + [rlist(20) for _ in range(200)]
for l in lists:
    c = Counter(l)
    for n in rnd.sample(range(0, len(c) + 4), min(2, len(c) + 4)):
        cases.append((["ليكن ق@ = %s" % top(l)], "الأكثر_تكرارًا ق@ مع %d" % n, [list(p) for p in c.most_common(n)]))
for l in fixed:
    for n in range(0, 5):
        cases.append((["ليكن ق@ = %s" % top(l)], "الأكثر_تكرارًا ق@ مع %d" % n, [list(p) for p in Counter(l).most_common(n)]))
cases = [(c[0], "أكثر_تكرارًا" + c[1][len("الأكثر_تكرارًا"):], c[2]) for c in cases]
batch("أكثر_تكرارًا", cases, USE)

# ---- بلا_تكرار ----
lists = [[], [1], [1, 1], [2, 1, 2, 1, 3], ["ب", "أ", "ب"], [1, "1", 1.5 if False else 2], [-1, -1, 0, 0]] + \
        [rlist(25) for _ in range(150)]
batch("بلا_تكرار", [(["ليكن ق@ = %s" % top(l)], "بلا_تكرار ق@", mf(l)) for l in lists], USE)

# ---- اتحاد / تقاطع / فرق ----
cases_u, cases_i, cases_d = [], [], []
pairs = [([], []), ([1], []), ([], [1]), ([1, 2], [2, 3]), ([1, 1, 2], [2, 2, 3, 3]), (["أ", "ب"], ["ب", "ج"]),
         ([3, 2, 1], [1, 2, 3]), ([1, 2, 3], [4, 5]), ([1, 2, 2, 3, 3, 3], [3, 3, 2]), (["a"], ["a"]), ([1, "1"], ["1", 1])]
for _ in range(180):
    k = rnd.choice(["int", "small", "str", "mixed"])
    pairs.append((rlist(12, k), rlist(12, k)))
for a, b in pairs:
    s = ["ليكن أ@ = %s" % top(a), "ليكن ب@ = %s" % top(b)]
    cases_u.append((s, "اتحاد أ@ مع ب@", mf(a + b)))
    cases_i.append((s, "تقاطع أ@ مع ب@", [x for x in mf(a) if x in b]))
    cases_d.append((s, "فرق أ@ مع ب@", [x for x in mf(a) if x not in b]))
batch("اتحاد", cases_u, USE)
batch("تقاطع", cases_i, USE)
batch("فرق", cases_d, USE)

# ---- جمّع قائمة حسب دالة ----
KEYS = [("س يعطي س % 3", lambda x: x % 3, "int"), ("س يعطي س % 2", lambda x: x % 2, "int"),
        ("س يعطي س // 4", lambda x: x // 4, "int"), ("س يعطي (س % 5) * 10", lambda x: (x % 5) * 10, "int"),
        ("س يعطي عدد س", lambda x: len(x), "str"), ("س يعطي عنصر 1 من س", lambda x: x[0], "strne"),
        ("س يعطي س > 4", lambda x: x > 4, "int"), ("س يعطي س يساوي 3", lambda x: x == 3, "int")]


def grouping(l, f):
    d = {}
    for x in l:
        d.setdefault(f(x), []).append(x)
    return d


def mk_group_cases(prep):
    cs = []
    for src, f, kind in KEYS:
        for _ in range(14 if kind != "strne" else 8):
            if kind == "int":
                l = [rnd.randint(0, 12) for _ in range(rnd.randint(0, 14))]
            elif kind == "str":
                l = [rnd.choice(STRS) for _ in range(rnd.randint(0, 10))]
            else:
                l = [rnd.choice([s for s in STRS if s]) for _ in range(rnd.randint(0, 10))]
            cs.append((["ليكن ق@ = %s" % top(l), "ليكن د@ = %s" % src], "جمّع ق@ %s د@" % prep, grouping(l, f)))
        cs.append((["ليكن ق@ = (قائمة فارغة)", "ليكن د@ = %s" % src], "جمّع ق@ %s د@" % prep, {}) if kind == "int" else
                  (["ليكن ق@ = %s" % top(["ab", "c", "de"]), "ليكن د@ = %s" % src], "جمّع ق@ %s د@" % prep,
                   grouping(["ab", "c", "de"], f)))
    # inline lambda and a named function as the argument
    l = [1, 2, 3, 4, 5, 6]
    cs.append((["ليكن ق@ = %s" % top(l)], "جمّع ق@ %s (س يعطي س %% 2)" % prep, grouping(l, lambda x: x % 2)))
    cs.append((["ليكن ق@ = %s" % top(l), "عرّف زوجي@ س", "    أرجع س % 2 يساوي 0"], "جمّع ق@ %s زوجي@" % prep,
               grouping(l, lambda x: x % 2 == 0)))
    return cs


prep = "مع"
batch("جمّع", mk_group_cases(prep), USE)

# ---- errors ----
expect_error("خطأ_نوع", USE, ['اطبع (عدّ_التكرارات 5)'], soft=True)
finish()
