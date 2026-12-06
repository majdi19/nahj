# -*- coding: utf-8 -*-
"""Independent differential test of the «مؤقت» pack against its Python reference (interface: قرارات/مكتبات-20.md).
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

# ======== مؤقت: timing is not deterministic. مدة_مقروءة is compared exactly with a Python formatter;
# قِس / قِس_مرات are checked for type, plausibility and monotonicity with generous margins. ========
USE = ["مؤقت"]


def py_dur(s):
    if s < 1:
        return "%d م.ث" % round(s * 1000)
    if s < 60:
        return "%.1f ث" % s
    m = int(s // 60)
    return "%d د %d ث" % (m, round(s - 60 * m))


# ---- مدة_مقروءة: exact ----
hard, soft = [], []
# below one second: whole milliseconds, away from rounding ties
for k in list(range(0, 1000, 37)) + [0, 1, 2, 5, 10, 99, 100, 230, 500, 750, 998, 999]:
    for off in (0.0, 0.2, -0.2 if k else 0.1):
        s = (k + off) / 1000.0
        hard.append(s)
hard += [0.0, 0.0004, 0.00049, 0.0123, 0.2301, 0.9984]
# one second to a minute: one decimal, away from ties
for k in list(range(10, 600, 13)) + [10, 15, 20, 99, 100, 150, 599, 253, 594]:
    for off in (0.0, 0.02, -0.02, 0.03):
        s = (k + off * 1) / 10.0
        if 1 <= s < 60:
            hard.append(round(s, 4))
hard += [1.0, 1.04, 1.5, 2.0, 12.34, 30.0, 59.0, 59.94, 45.67]
cases = [(["ليكن ث@ = %s" % nn(float(s))], "مدة_مقروءة ث@", py_dur(s)) for s in hard]
# a minute or more, whole seconds (not multiples of 60: the shape «م د ث ث»)
ints = [61, 65, 125, 3599, 3661, 7325, 90, 119, 601, 100, 999]
ints += [rnd.randint(61, 20000) for _ in range(60)]
ints = [i for i in ints if i % 60]
cases += [(["ليكن ث@ = %s" % nn(float(i))], "مدة_مقروءة ث@", py_dur(i)) for i in ints]
batch("مدة_مقروءة", cases, USE)
# ints as input, exact minutes, fractional seconds above a minute, and rounding up to the next unit
soft_cases = [(["ليكن ث@ = %s" % nn(s)], "مدة_مقروءة ث@", py_dur(s)) for s in
              [2, 0, 5, 59, 60, 120, 60.0, 180.0, 125.4, 125.6, 59.96, 0.9996, 0.9999, 119.7, 0.2305, 0.0005, 1]]
batch("~مدة_مقروءة (حدود وتقريب وأعداد صحيحة)", soft_cases, USE, soft=True)

# ---- قِس / قِس_مرات ----
WORK = """عرّف عمل_صغير ك
    ليكن ج = 0
    لكل ي من 1 إلى 40000
        ج = (ج * 31 + ي) % 1000003
    أرجع ج
عرّف عمل_كبير ك
    ليكن ج = 0
    لكل ي من 1 إلى 2000000
        ج = (ج * 31 + ي) % 1000003
    أرجع ج
عرّف عمل_فارغ ك
    أرجع 0
"""


def timing(form):
    f = {"bare": "%s", "paren": "(%s)"}[form]
    body = WORK
    for tag, fn in [("e", "عمل_فارغ"), ("s1", "عمل_صغير"), ("s2", "عمل_صغير"), ("s3", "عمل_صغير"),
                    ("b1", "عمل_كبير"), ("b2", "عمل_كبير"), ("b3", "عمل_كبير")]:
        body += 'ليكن ز%s = قِس %s\nاطبع "%s" و (نوع_القيمة ز%s) و (نص ز%s)\n' % (tag, f % fn, tag, tag, tag)
    return body


def parse(out):
    res = {}
    for ln in out.split("\n"):
        p = ln.split(" ")
        if len(p) == 3:
            res[p[0]] = (p[1], p[2])
    return res


t0 = time.time()
used = None
for form in ("bare", "paren"):
    code, out, err = run_nahj(USE, timing(form), timeout=90)
    wall = time.time() - t0
    r = parse(out)
    ok = code == 0 and all(k in r for k in ("e", "s1", "s3", "b1", "b3"))
    if ok:
        used = form
        break
    if form == "bare":
        record("قِس~الصيغة_بلا_أقواس", True, "قِس عمل_صغير", "rc=%d %s" % (code, " ".join(err.split())[:250]),
               "a number of seconds (zero-parameter function passed by name)")
        softcounts["قِس~الصيغة_بلا_أقواس"] = 1
if used is None:
    record("قِس", False, "قِس عمل_صغير / قِس (عمل_صغير)", "rc=%d err=%s out=%s" % (code, " ".join(err.split())[:300], out[:200]), "numbers")
else:
    types = [r[k][0] for k in ("e", "s1", "s2", "s3", "b1", "b2", "b3")]
    record("قِس: النوع (عشري أو صحيح)", False, "types=" + ",".join(types),
           str(all(t in ("عشري", "صحيح") for t in types)), "True")
    vals = {k: float(r[k][1]) for k in ("e", "s1", "s2", "s3", "b1", "b2", "b3")}
    small, big = min(vals["s1"], vals["s2"], vals["s3"]), min(vals["b1"], vals["b2"], vals["b3"])
    record("قِس: غير سالب", False, str(vals), str(min(vals.values()) >= 0), "True")
    record("قِس: الأكبر أبطأ (50x شغل: لازم >= 3x وقت)", False, "small=%g big=%g" % (small, big),
           str(big > 3 * max(small, 1e-9)), "True")
    record("قِس: بالثواني (أقل من زمن البرنامج كله)", False, "big=%g wall=%g" % (big, wall), str(big < wall), "True")
    record("قِس: الشغل الكبير يأخذ أكثر من ملّي ثانية واحدة (مش بالنانو/المللي)", False, "big=%g" % big, str(big > 0.0005), "True")
    record("قِس: الفارغ أسرع من الكبير", False, "e=%g big=%g" % (vals["e"], big), str(vals["e"] < big), "True")
    # the unit: the measured seconds must be consistent with the wall clock of one extra run of only the big job
    t1 = time.time()
    code2, out2, err2 = run_nahj(USE, WORK + "اطبع (قِس %s)\n" % {"bare": "عمل_كبير", "paren": "(عمل_كبير)"}[used])
    w2 = time.time() - t1
    try:
        m = float(out2.strip())
        record("قِس: متناسق مع ساعة الجدار", False, "measured=%g wall(process)=%g" % (m, w2),
               str(0.2 * (w2 - 0.25) <= m <= w2), "True")
    except ValueError:
        record("قِس: متناسق مع ساعة الجدار", False, "rc=%d out=%r err=%r" % (code2, out2[:80], err2[:200]), "a number")

    # the spec's own form: an inline one-parameter lambda
    code4, out4, err4 = run_nahj(USE, WORK + "ليكن ز = قِس (س يعطي عمل_كبير س)" + chr(10) + "اطبع (نوع_القيمة ز) و (ز > 0.0005)" + chr(10))
    record("قِس: لامبدا مباشرة (س يعطي ...)", False, "rc=%d out=%r err=%r" % (code4, out4[:60], " ".join(err4.split())[:200]),
           str(code4 == 0 and out4.strip() in ("عشري صح", "صحيح صح")), "True")

    # ---- قِس_مرات ----
    form = {"bare": "%s", "paren": "(%s)"}[used]
    tb = WORK
    for tag, n, fn in [("a1", 1, "عمل_صغير"), ("a3", 3, "عمل_صغير"), ("a5", 5, "عمل_صغير"), ("c1", 1, "عمل_كبير"),
                       ("c3", 3, "عمل_كبير")]:
        tb += 'ليكن ز%s = قِس_مرات %s مع %d\nاطبع "%s" و (نوع_القيمة ز%s)\nاطبع "%s" و (نص ز%s)\n' % (tag, form % fn, n, tag, tag, tag, tag)
    code3, out3, err3 = run_nahj(USE, tb, timeout=120)
    lines = out3.split("\n")
    got = {}
    for i in range(0, len(lines) - 1, 2):
        a, b = lines[i].split(" ", 1), lines[i + 1].split(" ", 1)
        if len(a) == 2 and len(b) == 2:
            got[a[0]] = (a[1], b[1])
    if code3 != 0 or len(got) < 5:
        record("قِس_مرات", False, "قِس_مرات عمل مع ن", "rc=%d err=%s out=%s" % (code3, " ".join(err3.split())[:300], out3[:200]),
               "type + value for n=1,3,5")
    else:
        def first_number(tag):
            t, v = got[tag]
            if t == "قائمة":
                nums = [float(x) for x in re.findall(r"[-0-9.]+", v)]
                return nums
            return [float(v)]
        shape = {t: got[t][0] for t in got}
        record("قِس_مرات: النوع رقم أو قائمة أرقام", False, str(shape), str(all(v in ("عشري", "صحيح", "قائمة") for v in shape.values())), "True")
        try:
            sm = first_number("a3")
            bg = first_number("c3")
            record("قِس_مرات: موجب", False, "%s %s" % (sm, bg), str(all(x >= 0 for x in sm + bg)), "True")
            record("قِس_مرات: الأكبر أبطأ (>= 3x)", False, "small=%s big=%s" % (sm, bg),
                   str(min(bg) > 3 * max(min(sm), 1e-9)), "True")
            if got["a3"][0] == "قائمة":
                record("قِس_مرات: قائمة بطول ن", False, "a1=%d a3=%d a5=%d" % (len(first_number("a1")), len(sm), len(first_number("a5"))),
                       str((len(first_number("a1")), len(sm), len(first_number("a5"))) == (1, 3, 5)), "True")
            print("   (قِس_مرات returns: %s)" % ", ".join("%s=%s" % (k, got[k][0]) for k in sorted(got)))
        except ValueError as e:
            record("قِس_مرات: قراءة الناتج", False, str(got), "numbers (%s)" % e)

# ---- error: a function that needs an argument / not a function ----
expect_error("خطأ_نوع", USE, ["اطبع (قِس 5)"], soft=True)
finish()
