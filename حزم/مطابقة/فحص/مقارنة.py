# -*- coding: utf-8 -*-
"""Independent differential test of the «مطابقة» pack against its Python reference (interface: قرارات/مكتبات-20.md).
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

# ======== مطابقة: reference = Python re (fullmatch / search / finditer / groups / sub / split) ========
USE = ["مطابقة"]

LITS = ["a", "b", "c", "a", "b", "1", " ", "-", "ب", "ا", "_", "x"]
CLASSES = ["[abc]", "[a-c]", "[^a]", "[a-cx1]", "[^ab ]", "[ا-ي]", "[0-9]", "[^0-9]", "[b-b]", "[ab-]", "[_a]"]
ESC = [r"\d", r"\w", r"\s", r"\D", r"\W", r"\S"]
PUNCT = [r"\.", r"\*", r"\+", r"\?", r"\(", r"\)", r"\[", r"\|", r"\\", r"\^", r"\$", r"\{", r"\}"]


BRACES = ["{2}", "{1,}", "{0,2}", "{1,3}", "{2,}", "{0}", "{3}", "{1,2}", "{4}", "{2,3}"]
QS = ["*", "+", "?", "*", "+", "?"]  # extended below by the brace quantifiers that work


def atom(depth):
    r = rnd.random()
    if r < 0.40:
        return rnd.choice(LITS), False
    if r < 0.50:
        return ".", False
    if r < 0.62:
        return rnd.choice(CLASSES), False
    if r < 0.74:
        return rnd.choice(ESC), False
    if r < 0.78:
        return rnd.choice(PUNCT), False
    if depth < 2:
        body, nullable = alt(depth + 1)
        return rnd.choice(["(%s)", "(?:%s)"]) % body, nullable
    return rnd.choice(LITS), False


def piece(depth):
    if rnd.random() < 0.05:
        return r"\b", True
    a, nullable = atom(depth)
    group = a.startswith("(")
    if rnd.random() < 0.45 and not (group and nullable):
        q = rnd.choice(QS)
        lazy = "?" if rnd.random() < 0.35 else ""
        return a + q + lazy, nullable or q[0] in "*?" or q in ("{0}", "{0,2}")
    return a, nullable


def seq(depth):
    parts, nullable = [], True
    if rnd.random() < 0.12:
        parts.append("^")
    for _ in range(rnd.randint(1, 4)):
        p, n = piece(depth)
        parts.append(p)
        nullable = nullable and n
    if rnd.random() < 0.12:
        parts.append("$")
    return "".join(parts), nullable


def alt(depth):
    n = rnd.choice([1, 1, 1, 2, 2, 3])
    bs = [seq(depth) for _ in range(n)]
    return "|".join(b[0] for b in bs), any(b[1] for b in bs)


def rtext():
    al = rnd.choice(["abc", "abc ", "ab1 -_", "abxc1 \n", "ابب a1", "ab"])
    return "".join(rnd.choice(al) for _ in range(rnd.randint(0, 12)))


def py_search(p, t):
    m = re.search(p, t)
    return m.group(0) if m else None



# ---- {m} {m,} {m,n} quantifiers: probed one by one; the random patterns below only use those that run ----
good_braces = []
for q in BRACES:
    p = "a" + q
    ts = ["", "a", "aa", "aaa", "aaaa", "baab"]
    cs = []
    for t in ts:
        st = ["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t)]
        cs.append((st, "ابحث_عن ص@ في ن@", py_search(p, t)))
        cs.append((st, "يطابق ص@ مع ن@", re.fullmatch(p, t) is not None))
        cs.append((st, "كل_المطابقات ص@ في ن@", [m.group(0) for m in re.finditer(p, t)]))
        cs.append((st, "ابحث_عن ص@ في ن@", py_search(p + "?", t)) if False else (st, "ابحث_عن ص@ في ن@", py_search(p, t)))
    n0 = len(fails.get("كمّ_{m,n}", []))
    batch("كمّ_{m,n}", cs, USE, maxreruns=6)
    if len(fails.get("كمّ_{m,n}", [])) == n0:
        good_braces.append(q)
    # lazy variant
    pl = "a" + q + "?"
    cl = [(["ليكن ص@ = %s" % lit(pl), "ليكن ن@ = %s" % lit(t)], "كل_المطابقات ص@ في ن@", [m.group(0) for m in re.finditer(pl, t)]) for t in ts]
    batch("كمّ_كسول_{m,n}?", cl, USE, maxreruns=6)
QS.extend(good_braces * 3)

pats = []
while len(pats) < 330:
    p = alt(0)[0]
    try:
        re.compile(p)
    except re.error:
        continue
    pats.append(p)

pairs = [(p, rtext()) for p in pats for _ in range(3)]
for p in pats[:150]:
    pairs.append((p, "".join(rnd.choice("abc1 ") for _ in range(rnd.randint(1, 6)))))

EDGE0 = [("a.*b", "aXbYb"), ("a.*?b", "aXbYb"), ("<.+?>", "<a><b>"), ("<.+>", "<a><b>"), ("a{2,3}?", "aaaa"),
        ("a{2,3}", "aaaa"), ("a{2,}", "aaaaa"), ("a{2}", "aaaaa"), ("(a|ab)(c|bcd)(d*)", "abcd"), ("a|ab", "ab"),
        ("ab|a", "ab"), ("^a", "ab"), ("a$", "ba"), ("^$", ""), ("", ""), ("", "abc"), ("^", "abc"), ("$", "abc"),
        (".*", "a\nb"), (".", "\n"), ("^b", "a\nb"), ("b$", "b\na"), ("[^a]", "\n"), (r"\w+", "مرحبا بك 123 ١٢٣ abc_d"),
        (r"\d+", "١٢٣ 45 ٤٥٦"), (r"\s", "a\tb\nc d"), (r"\s+", "a   b"), (r"\b\w+\b", "hello, world"),
        (r"\W+", "ab, cd; ef"), (r"[^\s]+", "x y  z"), (r"[ا-ي]+", "abc مرحبا def"), (r"\bب", "بيت ببيت"),
        (r"\w", "_"), (r"\w+", "été naïve"), (r"\D+", "ab12cd"), (r"\S+", "ab  cd"), (r"a*", "baac"), (r"a*?", "baac"),
        (r"x*", "abc"), (r"(a)(b)?", "ac"), (r"(a)|(b)", "b"), (r"(a)|(b)", "c"), (r"(a)", "b"), (r"a", "a"),
        (r"(a+)(b+)", "aabbb"), (r"((a)(b))", "ab"), (r"(a(b(c)))", "abc"), (r"(?:a)(b)", "ab"), (r"(?:a|b)+", "abab"),
        (r"(a|b)*c", "ababc"), (r"(a*)*b", "aaab"), (r"(a*)+", "aaa"), (r"\.", "a.b"), (r"\(\)", "()"),
        (r"\\", "a\\b"), (r"a\{2\}", "a{2}"), (r"[a\]]+", "a]a"), (r"\$\d+", "cost $15"), (r"^\s*$", "  "),
        (r"\d{3}-\d{4}", "555-1234"), (r"(\d+)\.(\d+)", "3.14 and 2.71"), (r"[A-Za-z]+", "Hello World"),
        (r"b+", "abbbc"), (r"ب+", "ببب"), (r".+", "مرحبا"), (r"[^،]+", "أ،ب،ج"),
        (r"\b", "ab cd"), ("a|", "a"), ("|a", "a"), ("(|a)", "a"), ("()", "a"), ("(a|)b", "b"),
        (r"x?", ""), (r"(x)?", ""), (r"(x)?y", "y"), (r"a.c", "a\nc"), (r"[.]", "a.b"), (r"[*+?]", "a+b"),
        (r"[(]", "(")]
EDGE = [(p, t) for p, t in EDGE0 if not [b for b in re.findall(r"\{[0-9,]+\}", p) if b not in good_braces]]
pairs += EDGE


def py_groups(p, t):
    m = re.search(p, t)
    return list(m.groups()) if m else None


cases_full, cases_search, cases_all, cases_groups = [], [], [], []
for p, t in pairs:
    setup = ["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t)]
    cases_full.append((setup, "يطابق ص@ مع ن@", re.fullmatch(p, t) is not None))
    cases_search.append((setup, "ابحث_عن ص@ في ن@", py_search(p, t)))
    cases_all.append((setup, "كل_المطابقات ص@ في ن@", [m.group(0) for m in re.finditer(p, t)]))
    cases_groups.append((setup, "مجموعات_المطابقة ص@ في ن@", py_groups(p, t)))
batch("يطابق", cases_full, USE, size=300)
batch("ابحث_عن", cases_search, USE, size=300)
batch("كل_المطابقات", cases_all, USE, size=300)
batch("مجموعات_المطابقة", cases_groups, USE, size=300)

# ---- استبدل_نمط ----
cases = []
WORDS = ["", "X", "-", "ـ", "<>", "مرحبا", " ", "{}", "'q'", "[ ]"]
for p, t in pairs[::2]:
    ng = re.compile(p).groups
    r = rnd.choice(WORDS)
    if ng and rnd.random() < 0.7:
        r = r + "\\%d" % rnd.randint(1, min(ng, 9)) + rnd.choice(WORDS)
        if ng > 1 and rnd.random() < 0.5:
            r = "\\%d|%s" % (ng, r)
    cases.append((["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t), "ليكن ب@ = %s" % lit(r)],
                  "استبدل_نمط ص@ في ن@ إلى ب@", re.sub(p, r, t)))
for p, t, r in [("(\\w+) (\\w+)", "hello world foo bar", "\\2 \\1"), ("(a)|(b)", "abc", "[\\1\\2]"), ("x*", "abxd", "-"),
                ("\\s+", "a  b \t c", " "), ("a", "aaa", "b"), ("a", "", "b"), ("", "ab", "-"), ("(a)(b)?", "ac ab", "<\\2>"),
                ("\\d", "a1b22", "#"), ("(\\d+)", "x١٢٣y45", "<\\1>"), ("ب", "ببب", "ت"), ("\\.", "a.b.c", "/"),
                ("^", "ab", ">"), ("$", "ab", "<"), ("\\b", "ab cd", "|"), ("(.)", "ab", "\\1\\1"), ("a|b", "abc", ""),
                ("a*?", "baac", "-"), ("(a+)", "aa b a", "\\1\\1")]:
    cases.append((["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t), "ليكن ب@ = %s" % lit(r)],
                  "استبدل_نمط ص@ في ن@ إلى ب@", re.sub(p, r, t)))
plain = [c for c in cases if "\\\\" not in c[0][2]]
refs = [c for c in cases if "\\\\" in c[0][2]]
batch("استبدل_نمط", plain, USE, size=300)
batch("استبدل_نمط_مع_مراجع_المجموعات", refs, USE, size=300)

# ---- قسّم_بنمط (no capture groups, like re.split without groups) ----
cases = []
for p, t in pairs:
    if re.compile(p).groups == 0:
        cases.append((["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t)], "قسّم_بنمط ص@ في ن@", re.split(p, t)))
cases = cases[:700]
for p, t in [(",", "a,b,,c"), (",", ""), (",", ","), (r"\s+", "a  b\tc\nd"), ("x*", "abc"), ("", "abc"), (r"\d", "a1b2c"),
             (r"\s*,\s*", "a , b,c ,d"), ("،", "أ،ب،ج"), ("ab", "ab"), ("a|b", "cacbc"), (r"\W+", "Hi, there! ok"),
             ("-+", "--a---b-"), ("b", "abc"), ("z", "abc"), (r"\n", "l1\nl2\n"), ("a*?", "baac"), ("^", "a\nb"),
             (r"(?:,|;)", "a,b;c")]:
    cases.append((["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t)], "قسّم_بنمط ص@ في ن@", re.split(p, t)))
batch("قسّم_بنمط", cases, USE, size=300)

# ---- soft: unspecified or Python-specific corners ----
SOFT = [("a$", "a\n"), ("^a$", "a\n"), ("a$", "ba\n"), (r"[\d]+", "a12"), (r"[\w.]+", "a.b c"), (r"[a-]", "-"),
        (r"[-a]+", "a-"), (r"a{", "a{"), (r"{x}", "{x}"), (r"a{,2}", "aaa"), (r"a{x}", "a{x}"), (r"[\s,]+", "a, b"),
        (r"[^\W\d]+", "ab1c"), (r"\d{2}\b", "12 34")]
soft_cases = []
for p, t in SOFT:
    try:
        re.compile(p)
    except re.error:
        continue
    s = ["ليكن ص@ = %s" % lit(p), "ليكن ن@ = %s" % lit(t)]
    soft_cases.append((s, "ابحث_عن ص@ في ن@", py_search(p, t)))
    soft_cases.append((s, "يطابق ص@ مع ن@", re.fullmatch(p, t) is not None))
    soft_cases.append((s, "كل_المطابقات ص@ في ن@", [m.group(0) for m in re.finditer(p, t)]))
batch("~غامض ($ قبل سطر أخير، [\\d] داخل صنف، { حرفية)", soft_cases, USE, soft=True, size=60)

# ---- errors: bad patterns must stop with an Arabic message (not hang, not silently succeed) ----
for bad in ["(", ")", "[a", "*a", "+", "a{2,1}", "\\"]:
    expect_error("خطأ_نمط_فاسد", USE, ['ليكن ص = %s' % lit(bad), 'اطبع (ابحث_عن ص في "abc")'])
finish()
