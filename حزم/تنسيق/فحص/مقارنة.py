# -*- coding: utf-8 -*-
"""Independent differential test of the «تنسيق» pack against its Python reference (interface: قرارات/مكتبات-20.md).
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

# ======== تنسيق: reference = Python str.format / f-strings, ljust/rjust/center ========
from decimal import Decimal

USE = ["تنسيق"]


def rfloat(maxdigits=6, lo=-1000000, hi=1000000, scale=None):
    """a float whose Nahj source (repr) has no exponent: from a short decimal string"""
    d = rnd.choice([0, 1, 2, 3, 4, 5, maxdigits]) if scale is None else scale
    v = rnd.randint(lo, hi) / (10 ** d) if d else float(rnd.randint(lo, hi))
    v = float(Decimal(rnd.randint(lo, hi)).scaleb(-d))
    return v


# ---- بفواصل ----
ints = [0, 1, -1, 12, 123, 999, 1000, -1000, 1234, 12345, 123456, 1234567, -1234567, 999999, 1000000, 10 ** 12, 10 ** 15 + 7,
        2 ** 63, -(2 ** 63), 10 ** 25, -(10 ** 25) + 1, 123456789012345678901234567890]
ints += [rnd.randint(-10 ** rnd.randint(1, 12), 10 ** rnd.randint(1, 12)) for _ in range(150)]
fl = [0.0, 0.5, -0.5, 1.5, 999.999, 1000.0, 1234.5, 1234567.891, -1234567.891, 0.001, 0.0001, 100000000.0, 123456.789012,
      1000000.5, 99999.99, -999.5]
fl += [round(rnd.uniform(-10 ** rnd.randint(1, 9), 10 ** rnd.randint(1, 9)), rnd.randint(0, 4)) for _ in range(150)]
cases = [([], "بفواصل %s" % nn(x), "{:,}".format(x)) for x in ints + fl]
batch("بفواصل", cases, USE)

# ---- بخانات (the rounding of Python: exact binary value, half-even only when exactly representable) ----
cases = []
special = [(2.675, 2), (1.005, 2), (0.125, 2), (0.375, 2), (2.5, 0), (1.5, 0), (0.5, 0), (3.5, 0), (-2.5, 0), (-0.5, 0),
           (0.045, 2), (1.45, 1), (8.345, 2), (0.001, 2), (-0.001, 2), (-0.004, 2), (0.0, 2), (5, 2), (-5, 0), (7, 3),
           (1234567.891, 1), (0.1 + 0.2, 17 if False else 5), (1e15 / 3 if False else 333333333333333.3, 1), (99.995, 2),
           (99.999, 2), (0.9999, 3), (-0.9999, 3), (12345678, 2), (0.00049, 3), (0.00051, 3), (123456789.987654321, 6),
           (2 ** 53, 1), (10 ** 15, 0), (-10 ** 15, 2), (1 / 3, 10), (2 / 3, 8), (100.0, 0), (0.7, 20 if False else 15)]
for x, n in special:
    cases.append(([], "بخانات %s مع %d" % (nn(x), n), "{:.{}f}".format(x, n)))
for _ in range(400):
    x = round(rnd.uniform(-10 ** rnd.randint(0, 8), 10 ** rnd.randint(0, 8)), rnd.randint(1, 7)) + 0.0
    n = rnd.randint(0, 6)
    cases.append(([], "بخانات %s مع %d" % (nn(x), n), "{:.{}f}".format(x, n)))
for _ in range(60):
    x = rnd.randint(-10 ** 9, 10 ** 9)
    n = rnd.randint(0, 4)
    cases.append(([], "بخانات %s مع %d" % (nn(x), n), "{:.{}f}".format(x, n)))
batch("بخانات", cases, USE)
batch("~بخانات_عدد_صحيح_ضخم", [([], "بخانات %s مع 2" % nn(x), "{:.2f}".format(x)) for x in (10 ** 30, 123456789012345678901)],
      USE, soft=True)

# ---- نسبة ----
cases = []
for x, n in [(0.5, 0), (0.256, 1), (1, 0), (0, 2), (0.0, 0), (1.5, 1), (-0.1234, 2), (0.00005, 3), (0.12345, 4), (2, 2),
             (0.005, 1), (0.995, 1), (0.9999, 2), (1 / 3, 2), (2 / 3, 0), (0.07, 0), (0.285, 1), (1.005, 0), (12.5, 0), (-1, 1)]:
    cases.append(([], "نسبة %s مع %d" % (nn(x), n), "{:.{}%}".format(x, n)))
for _ in range(300):
    x = round(rnd.uniform(-2, 2), rnd.randint(1, 6)) + 0.0
    n = rnd.randint(0, 5)
    cases.append(([], "نسبة %s مع %d" % (nn(x), n), "{:.{}%}".format(x, n)))
batch("نسبة", cases, USE)

# ---- املأ_يمين / املأ_يسار / وسّط ----
WS = ["", "a", "ab", "abc", "مرحبا", "أ", "بيت جميل", "  x ", "ab cd ef", "١٢٣", "x" * 11]
cl, cr, cc = [], [], []
for s in WS + ["".join(rnd.choice("ab أب1 ") for _ in range(rnd.randint(0, 10))) for _ in range(60)]:
    for w in sorted({0, 1, len(s), len(s) + 1, len(s) + 2, len(s) + 3, rnd.randint(0, 20)}):
        st = ["ليكن ن@ = %s" % lit(s)]
        cl.append((st, "املأ_يمين ن@ إلى %d" % w, s.ljust(w)))
        cr.append((st, "املأ_يسار ن@ إلى %d" % w, s.rjust(w)))
        cc.append((st, "وسّط ن@ إلى %d" % w, s.center(w)))
batch("املأ_يمين", cl, USE)
batch("املأ_يسار", cr, USE)
batch("وسّط", cc, USE)

# soft: strings with combining marks (Python counts code points; a display-width implementation differs)
HS = ["مَرحَبًا", "مَرحبا"]
hc = []
for sx in HS:
    for w in (6, 8, 10):
        hc += [(["ليكن ن@ = %s" % lit(sx)], "املأ_يمين ن@ إلى %d" % w, sx.ljust(w)),
               (["ليكن ن@ = %s" % lit(sx)], "املأ_يسار ن@ إلى %d" % w, sx.rjust(w)),
               (["ليكن ن@ = %s" % lit(sx)], "وسّط ن@ إلى %d" % w, sx.center(w))]
batch("~تشكيل: الطول بنقاط الكود مثل بايثون (مش عرض العرض)", hc, USE, soft=True)

# ---- جدول_نصي ----
CELLS = ["", "a", "ab", "مرحبا", "x y", "اسم", "عمر", "سامي", "ليلى", "3", "30", "1,234", "—", "long cell here"]


def py_table(rows):
    ncol = max((len(r) for r in rows), default=0)
    w = [max((len(r[i]) for r in rows if i < len(r)), default=0) for i in range(ncol)]
    return "".join("  ".join(c.ljust(w[i]) for i, c in enumerate(r)).rstrip() + "\n" for r in rows)


cases = []
fixed = [[["a"]], [["a", "b"], ["c", "d"]], [["اسم", "عمر"], ["سامي", "30"], ["ليلى", "5"]], [["", ""], ["x", ""]],
         [["x", ""], ["", "y"]], [["abc", "d", ""], ["e", "fghij", "k"]], [[""]], [["a"], ["bb"], ["ccc"]],
         ]
tables = list(fixed)
for _ in range(120):
    nc = rnd.randint(1, 5)
    tables.append([[rnd.choice(CELLS) for _ in range(nc)] for _ in range(rnd.randint(1, 6))])
for t in tables:
    cases.append((["ليكن ج@ = %s" % top(t)], "جدول_نصي ج@", py_table(t)))
batch("جدول_نصي", cases, USE)
soft = [[["مَرحبا", "x"], ["b", "y"]], [[]], [["a", "b"], ["c"]], [["a"], ["b", "c"]], [[1, 22], [333, 4]], [["اسم", 5], ["x", 12345]]]
batch("~جدول_نصي (صفوف غير متساوية، أرقام، بلا صفوف)",
      [(["ليكن ج@ = %s" % top(t)], "جدول_نصي ج@", py_table([[str(c) for c in r] for r in t])) for t in soft] +
      [(["ليكن ج@ = (قائمة فارغة)"], "جدول_نصي ج@", "")], USE, soft=True)

# ---- بأرقام_عربية ----
TR = {ord(str(i)): chr(0x660 + i) for i in range(10)}


def py_ar(s):
    return re.sub(r"(?<=[0-9])\.(?=[0-9])", "٫", s).translate(TR)


texts = ["", "0123456789", "3.14", "1.5.2", "a.b", ".5", "5.", "v1.2", "1. 2", "12.34 و 5.6", "السعر 12.50 دينار.", "1,234.56",
         "3.14159", "abc", "مرحبا", "7", "..", "1..2", "9.9.9.9", "العام 2026", "x.1", "1.x", "0.5%", "-3.5", "(1.5)", "1.\n2",
         "١٢٣", "A1.B2", "1.2.", ".1.2", "10.20.30"]
texts += ["".join(rnd.choice("0123456789..  ab،و") for _ in range(rnd.randint(0, 14))) for _ in range(150)]
batch("بأرقام_عربية", [(["ليكن ن@ = %s" % lit(t)], "بأرقام_عربية ن@", py_ar(t)) for t in texts], USE)
soft = ["١.٢", "1.٢", "١.2", "3.١٤"]
batch("~بأرقام_عربية (نقطة بجانب أرقام عربية أصلًا)", [(["ليكن ن@ = %s" % lit(t)], "بأرقام_عربية ن@", py_ar(t)) for t in soft],
      USE, soft=True)
finish()
