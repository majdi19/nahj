# -*- coding: utf-8 -*-
"""Independent differential test of the «طوابير» pack against its Python reference (interface: قرارات/مكتبات-20.md).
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

# ======== طوابير: reference = list as stack, collections.deque as queue, heapq as min-heap ========
import heapq
from collections import deque

USE = ["طوابير"]
VALS = [lambda: rnd.randint(-9, 9), lambda: rnd.randint(0, 3), lambda: rnd.choice(["أ", "ب", "a", "z", ""]),
        lambda: [rnd.randint(0, 3), "x"]]


def program(kind, nops, valgen, heap_layout=False):
    """returns (setup lines with '@', python expected [final state, popped values])"""
    lines = ["ليكن م@ = قائمة فارغة", "ليكن ن@ = قائمة فارغة", "ليكن ر@ = 0"]
    push = {"s": "ادفع", "q": "أدخل", "h": "أضف_للكومة"}[kind]
    pop = {"s": "اسحب", "q": "أخرج", "h": "اسحب_الأصغر"}[kind]
    py = [] if kind != "q" else deque()
    out = []
    for _ in range(nops):
        if len(py) and rnd.random() < 0.4:
            lines.append("ر@ = %s م@" % pop)
            lines.append("أضف ر@ إلى ن@")
            if kind == "s":
                out.append(py.pop())
            elif kind == "q":
                out.append(py.popleft())
            else:
                out.append(heapq.heappop(py))
        else:
            v = valgen()
            lines.append("%s م@ مع %s" % (push, nn(v)))
            if kind == "s":
                py.append(v)
            elif kind == "q":
                py.append(v)
            else:
                heapq.heappush(py, v)
    return lines, [list(py), out]


# ---- مكدّس: ادفع / اسحب ----
cases = []
for i in range(150):
    vg = rnd.choice([VALS[0], VALS[1], VALS[2], VALS[3], lambda: rnd.choice([rnd.randint(0, 5), "s"])])
    lines, exp = program("s", rnd.randint(0, 40), vg)
    cases.append((lines, "قائمة م@ و ن@", exp))
batch("مكدّس", cases, USE)

# ---- طابور: أدخل / أخرج ----
cases = []
for i in range(150):
    vg = rnd.choice([VALS[0], VALS[1], VALS[2], VALS[3], lambda: rnd.choice([rnd.randint(0, 5), "s"])])
    lines, exp = program("q", rnd.randint(0, 40), vg)
    cases.append((lines, "قائمة م@ و ن@", exp))
batch("طابور", cases, USE)

# ---- كومة صغرى: exact heapq layout of the plain list, and the pop order ----
cases = []
for i in range(160):
    vg = rnd.choice([VALS[0], VALS[1], VALS[2], lambda: round(rnd.uniform(-5, 5), 1)])
    lines, exp = program("h", rnd.randint(0, 40), vg)
    cases.append((lines, "قائمة م@ و ن@", exp))
batch("كومة (الترتيب الداخلي مثل heapq + ترتيب السحب)", cases, USE)

# push everything then pop everything: must come out sorted
cases = []
for i in range(60):
    vs = [rnd.randint(-20, 20) for _ in range(rnd.randint(1, 25))]
    lines = ["ليكن م@ = قائمة فارغة", "ليكن ن@ = قائمة فارغة", "ليكن ر@ = 0"]
    lines += ["أضف_للكومة م@ مع %s" % nn(v) for v in vs]
    lines += ["كرر %d مرات" % len(vs), "    ر@ = اسحب_الأصغر م@", "    أضف ر@ إلى ن@"]
    cases.append((lines, "قائمة م@ و ن@", [[], sorted(vs)]))
batch("كومة_ترتيب_السحب", cases, USE)

# ---- كوّم (heapify) ----
cases, cases_after = [], []
lists = [[], [1], [2, 1], [3, 2, 1], [5, 4, 3, 2, 1], [1, 2, 3, 4, 5], [2, 2, 2], ["ب", "أ", "ج"], [0.5, -1.5, 2.0]]
lists += [[rnd.randint(-30, 30) for _ in range(rnd.randint(0, 25))] for _ in range(150)]
lists += [[rnd.choice(["أ", "ب", "ج", "د", "a", "b"]) for _ in range(rnd.randint(1, 9))] for _ in range(20)]
for l in lists:
    h = list(l)
    heapq.heapify(h)
    cases.append((["ليكن ق@ = %s" % top(l)], "كوّم ق@", h))
    # the returned heap then used: pop all in order
    cases_after.append((["ليكن ق@ = %s" % top(l), "ليكن م@ = كوّم ق@", "ليكن ن@ = قائمة فارغة", "ليكن ر@ = 0",
                         "كرر (عدد م@) مرات", "    ر@ = اسحب_الأصغر م@", "    أضف ر@ إلى ن@"], "ن@", sorted(l)))
batch("كوّم", cases, USE)
batch("كوّم ثم اسحب_الأصغر", cases_after, USE)
# the argument itself afterwards (spec: «← كومة»; whether it is also changed in place is not specified)
batch("~كوّم: القائمة الأصلية بعد الاستدعاء", [(["ليكن ق@ = %s" % top(l), "ليكن ز@ = كوّم ق@"], "ق@", (lambda h: (heapq.heapify(h), h)[1])(list(l)))
                                             for l in lists[:30]], USE, soft=True)

# ---- أصغر_ن / أكبر_ن ----
cases_s, cases_l = [], []
lists = [[], [1], [3, 1, 2], [5, 5, 5], [1, 2, 3, 4, 5], ["ب", "أ", "ج"], [2.5, -1.0, 7.25]]
lists += [[rnd.randint(-20, 20) for _ in range(rnd.randint(0, 20))] for _ in range(150)]
lists += [[rnd.choice(["أ", "ب", "ج", "د", "a", "b", ""]) for _ in range(rnd.randint(0, 9))] for _ in range(20)]
for l in lists:
    for n in {0, 1, rnd.randint(0, len(l) + 3), len(l), len(l) + 2}:
        s = ["ليكن ق@ = %s" % top(l)]
        cases_s.append((s, "أصغر_ن ق@ مع %d" % n, heapq.nsmallest(n, l)))
        cases_l.append((s, "أكبر_ن ق@ مع %d" % n, heapq.nlargest(n, l)))
batch("أصغر_ن", cases_s, USE)
batch("أكبر_ن", cases_l, USE)
# the input list must be left alone
batch("أصغر_ن_لا_يغيّر_المدخل", [(["ليكن ق@ = %s" % top(l), "ليكن ز@ = أصغر_ن ق@ مع 2"], "ق@", l) for l in lists[:30]], USE)
batch("أكبر_ن_لا_يغيّر_المدخل", [(["ليكن ق@ = %s" % top(l), "ليكن ز@ = أكبر_ن ق@ مع 2"], "ق@", l) for l in lists[:30]], USE)

# ---- empty pops: Arabic error, non-zero exit, non-empty stderr ----
for fn, name in [("اسحب", "مكدّس"), ("أخرج", "طابور"), ("اسحب_الأصغر", "كومة")]:
    expect_error("سحب_من_فاضي:" + name, USE, ["ليكن م = قائمة فارغة", "ليكن ر = %s م" % fn, "اطبع ر"])
    expect_error("سحب_من_فاضي_بعد_إفراغ:" + name, USE, [
        "ليكن م = قائمة فارغة",
        {"اسحب": "ادفع", "أخرج": "أدخل", "اسحب_الأصغر": "أضف_للكومة"}[fn] + " م مع 1",
        "ليكن ر = %s م" % fn, "ليكن ز = %s م" % fn, "اطبع ر"])
expect_error("سحب_من_فاضي:بعد_كوّم", USE, ["ليكن م = كوّم (قائمة فارغة)", "ليكن ر = اسحب_الأصغر م", "اطبع ر"])
finish()
