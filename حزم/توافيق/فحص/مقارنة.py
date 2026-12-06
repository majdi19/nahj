# -*- coding: utf-8 -*-
"""Independent differential test of the «توافيق» pack against its Python reference (interface: قرارات/مكتبات-20.md).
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

# ======== توافيق: reference = itertools (combinations (اختيارات), permutations, product, zip, accumulate) ========
import itertools

USE = ["توافيق"]
STRS = ["أ", "ب", "ج", "a", "b", "مرحبا", ""]


def L(n, kind=None):
    kind = kind or rnd.choice(["int", "str", "mixed", "dup"])
    if kind == "int":
        return [rnd.randint(-9, 9) for _ in range(n)]
    if kind == "dup":
        return [rnd.randint(0, 2) for _ in range(n)]
    if kind == "str":
        return [rnd.choice(STRS) for _ in range(n)]
    return [rnd.choice([rnd.randint(0, 5), rnd.choice(STRS[:5])]) for _ in range(n)]


def tolist(it):
    return [list(x) for x in it]


# ---- توافيق / تباديل (k from 0 to len+1, repeated elements are positional like itertools) ----
cc, pc = [], []
for n in list(range(0, 8)) + [rnd.randint(0, 7) for _ in range(40)]:
    l = L(n)
    for k in range(0, min(n + 2, 8)):
        if rnd.random() < 0.7 or n < 4:
            cc.append((["ليكن ق@ = %s" % top(l)], "اختيارات ق@ مع %d" % k, tolist(itertools.combinations(l, k))))
        if (n <= 6 or k <= 3) and rnd.random() < 0.7:
            pc.append((["ليكن ق@ = %s" % top(l)], "تباديل ق@ مع %d" % k, tolist(itertools.permutations(l, k))))
batch("اختيارات", cc, USE)
batch("تباديل", pc, USE)

# ---- جداء ----
cases = []
for _ in range(120):
    a, b = L(rnd.randint(0, 5)), L(rnd.randint(0, 5))
    cases.append((["ليكن أ@ = %s" % top(a), "ليكن ب@ = %s" % top(b)], "جداء أ@ مع ب@", tolist(itertools.product(a, b))))
batch("جداء", cases, USE)

# ---- قطّع / نوافذ ----
cs, cw = [], []
for _ in range(150):
    l = L(rnd.randint(0, 14))
    for n in {1, 2, 3, rnd.randint(1, 6), len(l), len(l) + 1}:
        if n < 1:
            continue
        s = ["ليكن ق@ = %s" % top(l)]
        cs.append((s, "قطّع ق@ إلى %d" % n, [l[i:i + n] for i in range(0, len(l), n)]))
        cw.append((s, "نوافذ ق@ مع %d" % n, [l[i:i + n] for i in range(0, len(l) - n + 1)]))
batch("قطّع", cs, USE)
batch("نوافذ", cw, USE)

# ---- اقرن / رقّم / تراكمي ----
cz, cn, ca = [], [], []
for _ in range(150):
    a, b = L(rnd.randint(0, 8)), L(rnd.randint(0, 8))
    cz.append((["ليكن أ@ = %s" % top(a), "ليكن ب@ = %s" % top(b)], "اقرن أ@ مع ب@", tolist(zip(a, b))))
    l = L(rnd.randint(0, 9))
    cn.append((["ليكن ق@ = %s" % top(l)], "رقّم ق@", [[i, x] for i, x in enumerate(l, 1)]))
    ints = [rnd.randint(-50, 50) for _ in range(rnd.randint(0, 12))]
    ca.append((["ليكن ق@ = %s" % top(ints)], "تراكمي ق@", list(itertools.accumulate(ints))))
for a, b in [([], []), ([1], []), ([], [1]), ([1, 2, 3], ["أ"]), (["a"], [1, 2, 3])]:
    cz.append((["ليكن أ@ = %s" % top(a), "ليكن ب@ = %s" % top(b)], "اقرن أ@ مع ب@", tolist(zip(a, b))))
for l in [[5], [1, 2, 3, 4], [10 ** 18, 10 ** 18, 10 ** 18], [0, 0, 0], [-1, -2, -3]]:
    ca.append((["ليكن ق@ = %s" % top(l)], "تراكمي ق@", list(itertools.accumulate(l))))
batch("اقرن", cz, USE)
batch("رقّم", cn, USE)
batch("تراكمي", ca, USE)
fl = [[0.5, 0.25, 0.125], [0.1, 0.2, 0.3], [1.5, -2.5, 4.0], [1, 2.5, 3]]
batch("تراكمي_عشري", [(["ليكن ق@ = %s" % top(l)], "تراكمي ق@", list(itertools.accumulate(l))) for l in fl], USE)
batch("~تراكمي_نصوص (accumulate على نصوص)", [(["ليكن ق@ = %s" % top(l)], "تراكمي ق@", list(itertools.accumulate(l)))
                                           for l in (["a", "b", "c"], ["أ", "ب"])], USE, soft=True)
# nothing is changed in the input
batch("لا_تغيير_بالمدخل", [(["ليكن ق@ = %s" % top(l), "ليكن ز@ = اختيارات ق@ مع 2", "ليكن ي@ = تباديل ق@ مع 2",
                               "ليكن و@ = نوافذ ق@ مع 2", "ليكن ط@ = تراكمي ق@"], "ق@", l)
                              for l in ([1, 2, 3, 4], [5, 6], [])], USE)
finish()
