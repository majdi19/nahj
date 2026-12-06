# -*- coding: utf-8 -*-
"""Independent differential test of the «فواصل» pack against its Python reference (interface: قرارات/مكتبات-20.md).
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

# ======== فواصل: reference = Python csv (excel dialect, lineterminator "\n") ========
import csv
import io

USE = ["فواصل"]
PIECES = ["a", "b", "", "x y", " ", "1", ",", '"', "\n", "ب", "مرحبا بك", "a,b", 'say "hi"', "line1\nline2", ";",
          "\t", "é", "،", "-5", "3.5", "|", "''", "{x}", "\\"]


def pyread(text, d=","):
    return [list(r) for r in csv.reader(io.StringIO(text, newline=""), delimiter=d)]


def pywrite(rows, d=",", always=False):
    out = io.StringIO(newline="")
    w = csv.writer(out, delimiter=d, lineterminator="\n", quoting=csv.QUOTE_ALL if always else csv.QUOTE_MINIMAL)
    w.writerows(rows)
    return out.getvalue()


def field():
    return "".join(rnd.choice(PIECES) for _ in range(rnd.choice([0, 1, 1, 2, 3])))


def rows_(maxr=5, maxc=5, fixed=None):
    c = fixed
    out = []
    for _ in range(rnd.randint(1, maxr)):
        out.append([field() for _ in range(c or rnd.randint(1, maxc))])
    return out


DELIMS = [",", ",", ",", ";", "\t", "|", "،"]

# ---- اقرأ_فواصل ----
cases = []
reads = ["", "a", "a,b", "a,b\n", "a,b\nc,d", "a,b\nc,d\n", '"a,b",c', '"he said ""hi""",x', '"line1\nline2",b\nc,d',
         ",", ",,", "a,,b", "a,\n", '""', '"",""', '" a ",b', "ا,ب\nج,د\n", '"مرحبا, بك"', " a , b ", '"a""",b',
         '""""', '"a\n"', '"\n"\n', "1,2.5,-3\n", '"x"\n"y"\n', "a,b\nc\nd,e,f\n", '"a,b"\n', ",\n,\n", '"""a"""']
for t in reads:
    cases.append((['ليكن ن@ = %s' % lit(t)], "اقرأ_فواصل ن@", pyread(t)))
for _ in range(220):
    d = rnd.choice(DELIMS)
    r = rows_()
    # random quoting of fields that do not need it, and an optional missing final newline
    lines = []
    for row in r:
        if row == [""]:
            lines.append('""')
            continue
        fs = []
        for f in row:
            need = any(ch in f for ch in (d, '"', "\n"))
            if need or rnd.random() < 0.3:
                fs.append('"' + f.replace('"', '""') + '"')
            else:
                fs.append(f)
        lines.append(d.join(fs))
    t = "\n".join(lines) + ("\n" if rnd.random() < 0.7 else "")
    if t.endswith("\n\n"):
        t = t[:-1]
    exp = pyread(t, d)
    if d == ",":
        cases.append((['ليكن ن@ = %s' % lit(t)], "اقرأ_فواصل ن@", exp))
    else:
        cases.append((['ليكن ن@ = %s' % lit(t)], "اقرأ_فواصل ن@ مع %s" % lit(d), exp))
batch("اقرأ_فواصل", cases, USE)

# soft: behaviours the spec does not pin down (taken from Python)
soft = [("a\n\nb", ), ("\n", ), ("a\n\n",), ('a"b,c',), ('"a"b,c',), ("a,b\n\n\nc",)]
batch("اقرأ_فواصل~غامض", [(['ليكن ن@ = %s' % lit(t[0])], "اقرأ_فواصل ن@", pyread(t[0])) for t in soft], USE, soft=True)

# ---- اكتب_فواصل ----
cases = []
writes = [[], [["a", "b"]], [["a,b"]], [['q"q']], [["x\ny"]], [[1, 2, 3]], [[1.5, -2]], [["أ", "ب"], ["ج", "د"]],
          [[" a"]], [["a b", "c"]], [["", ""]], [["a", ""]], [["", "a"]], [[10 ** 25, -7]], [["x"], ["y"], ["z"]],
          [["\"", "\"\""]], [["a,b", 'c"d', "e\nf"]], [["١٢٣", "٤"]], [["a;b"]], [["{x}", "\\"]]]
for r in writes:
    cases.append((['ليكن ق@ = %s' % top(r)], "اكتب_فواصل ق@", pywrite(r)))
for _ in range(200):
    d = rnd.choice(DELIMS)
    r = rows_()
    # numbers in some cells
    r = [[(rnd.choice([rnd.randint(-999, 999), round(rnd.uniform(-50, 50), 2)]) if rnd.random() < 0.2 else c) for c in row]
         for row in r]
    r = [row for row in r if row != [""]]
    if not r:
        continue
    t = pywrite(r, d)
    if d == ",":
        cases.append((['ليكن ق@ = %s' % top(r)], "اكتب_فواصل ق@", t))
    else:
        cases.append((['ليكن ق@ = %s' % top(r)], "اكتب_فواصل ق@ مع %s" % lit(d), t))
batch("اكتب_فواصل", cases, USE)
batch("اكتب_فواصل~غامض", [(['ليكن ق@ = %s' % top(r)], "اكتب_فواصل ق@", pywrite(r)) for r in
                          ([[""]], [[]], [[], ["a"]], [["a"], [""]])], USE, soft=True)

# ---- round trip ----
cases = []
for _ in range(120):
    d = rnd.choice(DELIMS)
    r = [row for row in rows_() if row != [""]]
    if not r:
        continue
    arg = "" if d == "," else " مع %s" % lit(d)
    cases.append((['ليكن ق@ = %s' % top(r)], "اقرأ_فواصل (اكتب_فواصل ق@%s)%s" % (arg, arg), r))
batch("ذهاب_وإياب", cases, USE)

# ---- كقواميس / من_قواميس ----
NAMES = ["اسم", "عمر", "مدينة", "a", "b", "c", "x y", "رقم", "ملاحظة", "id"]


def dict_table():
    k = rnd.randint(1, 4)
    heads = rnd.sample(NAMES, k)
    rows = [[field() for _ in heads] for _ in range(rnd.randint(0, 4))]
    return heads, [r for r in rows if r != [""]]


cases = []
for _ in range(120):
    heads, rows = dict_table()
    t = pywrite([heads] + rows)
    exp = [dict(r) for r in csv.DictReader(io.StringIO(t, newline=""))]
    cases.append((['ليكن ن@ = %s' % lit(t)], "كقواميس ن@", exp))
for t in ["", "a,b\n", "a,b\n1,2\n", "اسم,عمر\nسامي,30\nليلى,25\n", 'a,b\n"x,y","z\nw"\n']:
    exp = [dict(r) for r in csv.DictReader(io.StringIO(t, newline=""))]
    cases.append((['ليكن ن@ = %s' % lit(t)], "كقواميس ن@", exp))
batch("كقواميس", cases, USE)
t = "a,b\n1,2\n3\n"
batch("كقواميس~غامض", [(['ليكن ن@ = %s' % lit(t)], "كقواميس ن@", [dict(r) for r in csv.DictReader(io.StringIO(t, newline=""))])],
      USE, soft=True)

cases = []
for _ in range(120):
    heads, rows = dict_table()
    if not rows:
        continue
    ds = []
    for r in rows:
        items = [(h, rnd.choice([c, rnd.randint(-99, 99)]) if rnd.random() < 0.2 else c) for h, c in zip(heads, r)]
        if ds and rnd.random() < 0.5:
            rnd.shuffle(items)
        ds.append(dict(items))
    out = io.StringIO(newline="")
    w = csv.DictWriter(out, fieldnames=list(ds[0].keys()), lineterminator="\n")
    w.writeheader()
    w.writerows(ds)
    cases.append((['ليكن ق@ = %s' % top(ds)], "من_قواميس ق@", out.getvalue()))
batch("من_قواميس", cases, USE)
batch("من_قواميس~غامض", [(['ليكن ق@ = %s' % top(ds)], "من_قواميس ق@", e) for ds, e in
                         (([], ""), ([{"a": 1}, {"a": 2, "b": 3}][:1], "a\n1\n"))], USE, soft=True)

# ---- consistency between كقواميس and من_قواميس ----
cases = []
for _ in range(40):
    heads, rows = dict_table()
    rows = [r for r in rows if r != [""]]
    if not rows:
        continue
    t = pywrite([heads] + rows)
    cases.append((['ليكن ن@ = %s' % lit(t)], "من_قواميس (كقواميس ن@)", t))
batch("قواميس_ذهاب_وإياب", cases, USE)

# ---- errors: unterminated quote must not silently succeed? (python csv is lenient: soft) ----
finish()
