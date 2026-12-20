# -*- coding: utf-8 -*-
"""Differential test of the «مجموعات» pack against Python set (random cases batched into few Nahj programs).
Env: NAHJ = interpreter, PACKS = folder holding the pack.
"""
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



# ======== مجموعات: reference = Python set ========
USE = ["مجموعات"]
INTS = lambda: rnd.randint(-3, 6)
STRS = lambda: rnd.choice(["أ", "ب", "ج", "د", "abc", "", "1"])
MIX = lambda: rnd.choice([INTS, STRS])()


def lst(gen, lo=0, hi=8):
    return [gen() for _ in range(rnd.randint(lo, hi))]


def S(items):
    return "(مجموعة_من %s)" % nn(items)


def srt(x):
    return sorted(x)


# ---- البناء والمرتبة ----
cases = []
for gen in (INTS, STRS):
    for _ in range(60):
        l = lst(gen)
        cases.append(([], "عناصر_مرتبة %s" % S(l), srt(set(l))))
        cases.append(([], "حجم_المجموعة %s" % S(l), len(set(l))))
cases.append(([], "عناصر_مرتبة مجموعة_فارغة", []))
cases.append(([], "حجم_المجموعة مجموعة_فارغة", 0))
batch("بناء", cases, USE)

# ---- الانتماء ----
cases = []
for gen in (INTS, STRS):
    for _ in range(60):
        l, x = lst(gen), gen()
        cases.append(([], "ينتمي %s إلى %s" % (nn(x), S(l)), x in set(l)))
for x in (2.5, 0.0):  # عشري: ليس عنصرًا ممكنًا، فالجواب خطأ بلا إيقاف
    cases.append(([], "ينتمي %s إلى %s" % (nn(x), S([1, 2])), False))
cases.append(([], "ينتمي صح إلى %s" % S([1, 2]), False))  # صح ليس 1 في نهج
cases.append(([], "حجم_المجموعة %s" % S([1, True, "1"]), 3))
batch("انتماء", cases, USE)

# ---- العمليات الثنائية ----
OPS = [
    ("اتحاد_المجموعات", lambda a, b: a | b),
    ("تقاطع_المجموعات", lambda a, b: a & b),
    ("فرق_المجموعات", lambda a, b: a - b),
    ("فرق_متماثل", lambda a, b: a ^ b),
]
cases = []
for gen in (INTS, STRS):
    for fn, f in OPS:
        for _ in range(40):
            a, b = lst(gen), lst(gen)
            cases.append(([], "عناصر_مرتبة (%s %s مع %s)" % (fn, S(a), S(b)), srt(f(set(a), set(b)))))
        cases.append(([], "عناصر_مرتبة (%s %s مع %s)" % (fn, S([]), S([1])), srt(f(set(), {1}))))
        cases.append(([], "عناصر_مرتبة (%s %s مع %s)" % (fn, S([1]), S([])), srt(f({1}, set()))))
# مجموعات من أنواع مختلطة: نقارن الحجم لأن الترتيب لا يخلط الأنواع
for fn, f in OPS:
    for _ in range(30):
        a, b = lst(MIX), lst(MIX)
        cases.append(([], "حجم_المجموعة (%s %s مع %s)" % (fn, S(a), S(b)), len(f(set(a), set(b)))))
batch("عمليات", cases, USE)

# ---- المقارنات ----
cases = []
for gen in (INTS, STRS):
    for _ in range(50):
        a, b = lst(gen, 0, 5), lst(gen, 0, 6)
        if rnd.random() < 0.3:
            b = b + a
        sa, sb = set(a), set(b)
        cases.append(([], "مجموعة_جزئية %s من %s" % (S(a), S(b)), sa <= sb))
        cases.append(([], "منفصلتان %s مع %s" % (S(a), S(b)), sa.isdisjoint(sb)))
        cases.append(([], "مجموعتان_متساويتان %s مع %s" % (S(a), S(b)), sa == sb))
        c = list(a)
        rnd.shuffle(c)
        cases.append(([], "مجموعتان_متساويتان %s مع %s" % (S(a), S(c + a)), True))
batch("مقارنات", cases, USE)

# ---- أضف وأزل (دوال عدّل) مقابل set.add وset.discard ----
cases = []
for gen in (INTS, STRS):
    for _ in range(60):
        lines, py = ["ليكن م@ = مجموعة_فارغة"], set()
        for _ in range(rnd.randint(1, 14)):
            v = gen()
            if rnd.random() < 0.65:
                lines.append("أضف_للمجموعة م@ مع %s" % nn(v))
                py.add(v)
            else:
                lines.append("أزل_من_المجموعة م@ مع %s" % nn(v))
                py.discard(v)
        cases.append((lines, "قائمة (عناصر_مرتبة م@) و (حجم_المجموعة م@)", [srt(py), len(py)]))
batch("أضف_وأزل", cases, USE)

# ---- أضف وأزل بدءًا من مجموعة جاهزة، والمدخل الأصلي لا يتغيّر في العمليات ----
cases = []
for _ in range(40):
    a, b = lst(INTS), lst(INTS)
    cases.append((["ليكن أ@ = %s" % S(a), "ليكن ب@ = %s" % S(b), "ليكن ن@ = اتحاد_المجموعات أ@ مع ب@",
                   "ليكن ت@ = تقاطع_المجموعات أ@ مع ب@", "ليكن ف@ = فرق_المجموعات أ@ مع ب@"],
                  "قائمة (عناصر_مرتبة أ@) و (عناصر_مرتبة ب@)", [srt(set(a)), srt(set(b))]))
batch("المدخل_لا_يتغير", cases, USE)

# ---- أخطاء: عنصر لا يصلح، ونوع خاطئ ----
for lines in (
    ["ليكن م = مجموعة_فارغة", "أضف_للمجموعة م مع 2.5", "اطبع م"],
    ["ليكن م = مجموعة_من (قائمة 1 و 2.5)", "اطبع م"],
    ["ليكن م = مجموعة_من 5", "اطبع م"],
    ["ليكن م = قائمة 1 و 2", "اطبع حجم_المجموعة م"],
    ["ليكن م = قائمة 1 و 2", "اطبع ينتمي 1 إلى م"],
    ["اطبع عناصر_مرتبة (قائمة 1)"],
    ["اطبع اتحاد_المجموعات (قائمة 1) مع مجموعة_فارغة"],
    ["اطبع مجموعة_جزئية مجموعة_فارغة من 3"],
    ["اطبع عناصر_مرتبة (مجموعة_من (قائمة 1 و \"أ\"))"],
):
    expect_error("أخطاء", USE, lines)
finish()
