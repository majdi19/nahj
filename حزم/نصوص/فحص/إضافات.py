# -*- coding: utf-8 -*-
"""Differential test of the additions of «نصوص» 1.1.0 against a Python model (clusters = a base character plus its combining marks).
Env: NAHJ = interpreter, PACKS = folder holding the library file.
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



# ======== نصوص (إضافات 1.1.0): كرّر_نص، اقسم_بأي، عنوان_لاتيني، يبدأ_بأي، ينتهي_بأي، يحتوي_أيًا ========
import unicodedata

USE = ["نصوص"]


def clusters(s):
    out = []
    for c in s:
        if out and unicodedata.category(c).startswith("M"):
            out[-1] += c
        else:
            out.append(c)
    return out


def split_ref(s, seps):
    """re.split on the alternation of seps, longest first, over grapheme clusters (each cluster mapped to one private char)"""
    table = {}

    def enc(t):
        r = []
        for c in clusters(t):
            r.append(table.setdefault(c, chr(0xE000 + len(table))))
        return "".join(r)

    es, esep = enc(s), [enc(x) for x in seps]
    if not esep:
        return [s]
    rx = "|".join(re.escape(x) for x in sorted(esep, key=len, reverse=True))
    back = {v: k for k, v in table.items()}
    return ["".join(back[c] for c in piece) for piece in re.split(rx, es)]


def title_ref(s):
    out, start = [], True
    for c in s:
        if c in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ":
            out.append(c.upper() if start else c.lower())
            start = False
        elif c in "0123456789":
            out.append(c)
            start = False
        elif c in "'\u2019":
            out.append(c)
        else:
            out.append(c)
            start = True
    return "".join(out)


ALPHA = ["a", "b", ",", ";", " ", "-", "ا", "ب", "|", "\u064e"]  # آخرها حركة (فتحة): تلتصق بما قبلها
SEPS = [",", ";", " ", "--", "-", ", ", "|", "ab", "با", "ا\u064e"]
cases = []
for _ in range(80):
    n = rnd.choice([0, 0, 1, 2, 3, 4, 6])
    s = "".join(rnd.choice(ALPHA) for _ in range(rnd.randint(0, 12)))
    seps = rnd.sample(SEPS, rnd.randint(1, 4))
    cases.append(([], "اقسم_بأي %s مع %s" % (nn(s), nn(seps)), split_ref(s, seps)))
for s, seps in [("a,b;c  d,,e", [",", ";", " "]), ("a--b-c", ["-", "--"]), ("", [","]), (",", [","]), ("abc", ["x"]), ("abc", []),
                ("1, 2,3", [", ", ","]), ("ب\u064eا", ["ب"]), ("ب\u064eا", ["ب\u064e"])]:
    cases.append(([], "اقسم_بأي %s مع %s" % (nn(s), nn(seps)), split_ref(s, seps)))
batch("اقسم_بأي", cases, USE)

cases = []
for _ in range(60):
    s = "".join(rnd.choice("abcxyzABCXYZ 0123456789-_'.é,ا") for _ in range(rnd.randint(0, 16)))
    cases.append(([], "عنوان_لاتيني %s" % nn(s), title_ref(s)))
for s in ["hello world", "HELLO wORLD", "they're here", "3rd place", "snake_case-name x", "", "  a  b  ", "عربي english عربي", "o'neil's"]:
    cases.append(([], "عنوان_لاتيني %s" % nn(s), title_ref(s)))
# حيث يتفق مع title() في بايثون (كلمات بحروف ومسافات وشرطات فقط)
for s in ["hello world", "HELLO wORLD", "a-b c", "x"]:
    assert title_ref(s) == s.title()
batch("عنوان_لاتيني", cases, USE)

cases = []
for _ in range(60):
    n = rnd.randint(-2, 5)
    s = rnd.choice(["ab", "نهج", "", "x y", "ا\u064eب"])
    cases.append(([], "كرّر_نص %s مع %s" % (nn(s), nn(n)), s * max(n, 0)))
batch("كرّر_نص", cases, USE)

W = ["ab", "abc", "b", "نهج", "ن", "", "x", "ba", "c"]
cases = []
for _ in range(120):
    s = "".join(rnd.choice("abcxبن") for _ in range(rnd.randint(0, 6)))
    l = [rnd.choice(W) for _ in range(rnd.randint(0, 4))]
    cases.append(([], "يبدأ_بأي %s مع %s" % (nn(s), nn(l)), any(s.startswith(p) for p in l)))
    cases.append(([], "ينتهي_بأي %s مع %s" % (nn(s), nn(l)), any(s.endswith(p) for p in l)))
    cases.append(([], "يحتوي_أيًا %s مع %s" % (nn(s), nn(l)), any(p in s for p in l)))
batch("بأي", cases, USE)

for lines in (
    ["اطبع كرّر_نص 5 مع 2"],
    ["اطبع كرّر_نص \"أ\" مع 2.5"],
    ["اطبع اقسم_بأي \"أ\" مع \"ب\""],
    ["اطبع اقسم_بأي \"أ\" مع (قائمة \"\")"],
    ["اطبع اقسم_بأي \"أ\" مع (قائمة 1)"],
    ["اطبع عنوان_لاتيني 5"],
    ["اطبع يبدأ_بأي \"أ\" مع \"أ\""],
    ["اطبع ينتهي_بأي \"أ\" مع (قائمة 1)"],
    ["اطبع يحتوي_أيًا 7 مع (قائمة \"أ\")"],
):
    expect_error("أخطاء", USE, lines)
finish()
