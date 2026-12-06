# -*- coding: utf-8 -*-
"""Independent test of the عربية pack. References: Windows ICU plural rules for "ar" and a
normaliser written here from the interface. Env: NAHJ, PACKS."""
import ctypes as C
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

icu = C.CDLL("icu.dll")
icu.uplrules_open.restype = C.c_void_p
icu.uplrules_open.argtypes = [C.c_char_p, C.POINTER(C.c_int)]
icu.uplrules_select.argtypes = [C.c_void_p, C.c_double, C.c_wchar_p, C.c_int32, C.POINTER(C.c_int)]
st = C.c_int(0)
PR = icu.uplrules_open(b"ar", C.byref(st))
assert PR and st.value <= 0
NAMES = {"zero": "صفر", "one": "مفرد", "two": "مثنى", "few": "قليل", "many": "كثير", "other": "أخرى"}
ORDER = list(NAMES.values())


def category(text):
    """text is a decimal literal; ICU takes a double, so huge integers are reduced mod 100
    (the Arabic rules only look at 0, 1, 2 and n % 100)."""
    t = text.lstrip("-")
    if "." not in t and len(t) > 12:
        t = str(100 + int(t) % 100)
    buf = C.create_unicode_buffer(16)
    e = C.c_int(0)
    n = icu.uplrules_select(PR, abs(float(t)), buf, 16, C.byref(e))
    assert e.value <= 0
    return NAMES[buf.value[:n]]


HARAKAT = {chr(c) for c in range(0x64B, 0x656)} | {"ٰ", "ـ"}
FOLD = str.maketrans({"أ": "ا", "إ": "ا", "آ": "ا", "ٱ": "ا", "ى": "ي", "ة": "ه", "ؤ": "و", "ئ": "ي"})


def strip(s):
    return "".join(c for c in s if c not in HARAKAT)


def norm(s):
    # combining hamza/madda are inside the removed range, so decomposed forms fold to the base letter
    return strip(s).translate(FOLD)


def run(body, name):
    p = os.path.join(PACKS, name + ".nahj")
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write("استخدم عربية\n" + body)
    r = subprocess.run([NAHJ, p], capture_output=True, timeout=60, cwd=PACKS)
    return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")


counts, fails = {}, {}


def check(cat, src, got, exp):
    counts[cat] = counts.get(cat, 0) + 1
    if got != exp:
        fails.setdefault(cat, []).append((src, got, exp))


def batch(cat, items, size=300):
    """items: (setup lines using {v}, print expr using {v}, expected). Every line is printed
    between bars so leading and trailing spaces are checked."""
    for start in range(0, len(items), size):
        lines, meta = [], []
        for i, (setup, expr, exp) in enumerate(items[start:start + size]):
            v = "ق%d" % i
            lines += [s.replace("{v}", v) for s in setup]
            expr = expr.replace("{v}", v)
            lines.append('اطبع "|" و (%s) و "|"' % expr)
            meta.append((" ; ".join([s.replace("{v}", v) for s in setup] + [expr]), "| %s |" % exp))
        code, out, err = run("\n".join(lines) + "\n", "دفعة_فحص")
        got = out.replace("\r\n", "\n").split("\n")
        for k, (src, exp) in enumerate(meta):
            check(cat, src, got[k] if k < len(got) else "<no output>", exp)
        if code != 0:
            check(cat, "batch exit", "exit %d %s" % (code, (err or out)[-900:]), "exit 0")


def lit(x):
    return "(%s)" % x if x.startswith("-") else x


def q(s):
    assert '"' not in s and "\\" not in s and "\n" not in s
    return '"%s"' % s


def b(x):
    return "صح" if x else "خطأ"


# ---------- plurals ----------
nums = [str(i) for i in range(1001)] + [str(-i) for i in range(1, 224, 3)]
for base in [1000, 10000, 100000, 1000000, 10 ** 9, 10 ** 12, 10 ** 15, 10 ** 17]:
    for r in [0, 1, 2, 3, 10, 11, 99, 100, 101, 102, 103, 110, 111]:
        nums.append(str(base + r))
nums += ["9223372036854775807", "-9223372036854775807"]
decs = ["0.0", "1.0", "2.0", "3.0", "11.0", "100.0", "103.0", "111.0", "0.1", "0.5", "0.9", "1.1", "1.5", "2.5", "2.1",
        "3.5", "9.5", "10.5", "10.0", "11.5", "99.5", "99.0", "100.5", "101.0", "102.0", "103.5", "110.5", "1000000.0",
        "0.001", "1.001", "2.000001", "3.25", "-1.0", "-2.0", "-0.5", "-3.0", "-11.0", "-1.5", "-103.0"]
decs += ["%d.%d" % (rnd.randint(0, 5000), rnd.choice([0, 25, 5, 75])) for _ in range(200)]
batch("plural_int", [([], "صنف_العدد " + lit(n), category(n)) for n in nums])
batch("plural_dec", [([], "صنف_العدد " + lit(n), category(n)) for n in decs])

# ---------- معدود ----------
FORMS = ["لا كتب", "كتاب واحد", "كتابان", "# كتب", "# كتابًا", "# كتاب"]
setup = "ليكن صيغ = قائمة " + " و ".join(q(f) for f in FORMS)
sample = ["0", "1", "2", "3", "10", "11", "99", "100", "101", "102", "103", "111", "1000", "1000003", "-1", "-5", "-11", "2.5",
          "0.5", "103.0"] + [str(rnd.randint(0, 100000)) for _ in range(100)]
# the number is expected to appear the way the language itself prints it
code, out, err = run("".join("اطبع %s\n" % lit(n) for n in sample), "طباعة_فحص")
printed = out.split()
assert code == 0 and len(printed) == len(sample), (out, err)
items = []
for i, (n, p) in enumerate(zip(sample, printed)):
    exp = FORMS[ORDER.index(category(n))].replace("#", p)
    items.append(([setup] if i % 300 == 0 else [], "معدود %s مع صيغ" % lit(n), exp))
batch("counted", items)


# قرار 3 ديسمبر (قرارات/بحث-عربي-والعلامات.md): البحث بس بيتجاهل كل العلامات العربية وZWNJ/ZWJ
SEARCH_RANGES = [(0x610, 0x61A), (0x64B, 0x65F), (0x670, 0x670), (0x6D6, 0x6DC), (0x6DF, 0x6E4), (0x6E7, 0x6E8),
                 (0x6EA, 0x6ED), (0x897, 0x89F), (0x8CA, 0x8E1), (0x8E3, 0x8FF), (0x200C, 0x200D)]
SEARCH_DROP = {chr(c) for a, b in SEARCH_RANGES for c in range(a, b + 1)}


def search_norm(s):
    return norm("".join(c for c in s if c not in SEARCH_DROP))


multi = ["# صفر #", "# واحد #", "# اثنان #", "# من أصل # كتب", "# ثم #", "بلا رقم"]
setup = "ليكن صيغ = قائمة " + " و ".join(q(f) for f in multi)
batch("counted_multi#", [([setup] if i == 0 else [], "معدود %s مع صيغ" % n, multi[ORDER.index(category(n))].replace("#", n))
                         for i, n in enumerate(["0", "1", "2", "5", "15", "100"])])

# ---------- normalisation ----------
LETTERS = [chr(c) for c in range(0x621, 0x63B)] + [chr(c) for c in range(0x641, 0x64B)]
SPECIAL = list("أإآٱىةؤئاويء")
MARKS = sorted(HARAKAT)
COMBOS = ["أ", "إ", "آ", "ؤ", "ئ", "ىٔ", "أَ", "هٔ"]
OTHER = list("  abcXYZ019.,-!()") + list("،؛؟٠١٩پچگژڤک") + ["ی", "ہ", "ٖ", "ٟ", "ؿ", "ۖ", "ﻻ", "‌", "‏"]


def rand_string(n=None):
    out = []
    for _ in range(rnd.randint(0, 18) if n is None else n):
        k = rnd.random()
        pool = LETTERS if k < .33 else SPECIAL if k < .55 else MARKS if k < .75 else COMBOS if k < .85 else OTHER
        out.append(rnd.choice(pool))
    return "".join(out)


fixed = ["", " ", "ـــ", "".join(MARKS), "أإآٱىةؤئ", "".join(COMBOS), "مُحَمَّدٌ", "الرَّحْمَـٰنِ", "إِلَى المَدْرَسَةِ", "مسؤول شيء قائمة"]
fixed += ["ب" + chr(c) + "ت" for c in range(0x610, 0x670)]
strings = fixed + [unicodedata.normalize("NFC", rand_string()) for _ in range(200)] \
    + [unicodedata.normalize("NFD", rand_string()) for _ in range(200)] + [rand_string() for _ in range(300)]
batch("strip", [([], "بلا_تشكيل " + q(s), strip(s)) for s in strings])
batch("normalise", [([], "طبّع " + q(s), norm(s)) for s in strings])
batch("idempotent", [([], "طبّع (طبّع %s)" % q(s), norm(s)) for s in strings[::5]])

# ---------- matching ----------


def vary(s):
    """another spelling of s with the same normal form"""
    rev = {"ا": "اأإآٱ", "ي": "يىئ", "ه": "هة", "و": "وؤ"}
    out = []
    for c in norm(s):
        out.append(rnd.choice(rev.get(c, c)))
        if rnd.random() < .4:
            out.append(rnd.choice(MARKS))
    r = "".join(out)
    return unicodedata.normalize("NFD", r) if rnd.random() < .4 else r


match, contain = [], []
for i in range(300):
    a = rand_string(rnd.randint(1, 10))
    c = vary(a) if i % 2 == 0 else rand_string(rnd.randint(1, 10))
    match.append(([], "يطابق %s مع %s" % (q(a), q(c)), b(norm(a) == norm(c))))
    s = rand_string(rnd.randint(3, 16))
    if i % 2 == 0:
        x = rnd.randrange(len(s))
        part = vary(s[x:x + rnd.randint(1, 6)])
    else:
        part = rand_string(rnd.randint(1, 3))
    contain.append(([], "يحتوي_عربي %s مع %s" % (q(s), q(part)), b(search_norm(part) in search_norm(s))))
for s, p in [("", ""), ("كتاب", ""), ("", "ك"), ("ك", "كتاب"), ("كتاب", "َ")]:
    contain.append(([], "يحتوي_عربي %s مع %s" % (q(s), q(p)), b(search_norm(p) in search_norm(s))))
    match.append(([], "يطابق %s مع %s" % (q(s), q(p)), b(norm(s) == norm(p))))
batch("matches", match)
batch("contains", contain)

# search: print each hit on its own line
body, exp = [], []
for i in range(120):
    stem = rand_string(rnd.randint(1, 4))
    words = []
    for _ in range(rnd.randint(1, 8)):
        words.append(rand_string(2) + vary(stem) + rand_string(1) if rnd.random() < .5 else rand_string(rnd.randint(1, 7)))
    if i % 10 == 0:
        words += words[:2]  # duplicates must be kept
    w = stem if i % 17 else "غغغغغغ"
    body.append("ليكن ق%d = قائمة %s" % (i, " و ".join(q(x) for x in words)) if len(words) > 1 else
                "ليكن ق%d = قائمة فارغة\nأضف %s إلى ق%d" % (i, q(words[0]), i))
    body.append("لكل س%d في ابحث_عربي ق%d مع %s\n    اطبع \"|\" و س%d و \"|\"" % (i, i, q(w), i))
    body.append('اطبع "=%d"' % i)
    exp += ["| %s |" % x for x in words if search_norm(w) in search_norm(x)] + ["=%d" % i]
body.append('ليكن فاضية = قائمة فارغة\nلكل س في ابحث_عربي فاضية مع "ا"\n    اطبع "خطأ"\nاطبع "انتهى"')
exp.append("انتهى")
code, out, err = run("\n".join(body) + "\n", "بحث_فحص")
got = out.replace("\r\n", "\n").rstrip("\n").split("\n")
for k in range(max(len(got), len(exp))):
    check("search", "line %d of بحث_فحص.nahj output" % k, got[k] if k < len(got) else "<none>", exp[k] if k < len(exp) else "<none>")
if code != 0:
    check("search", "exit", "exit %d %s" % (code, (err or out)[-900:]), "exit 0")

# ---------- errors ----------
five = 'قائمة "a" و "b" و "c" و "d" و "e"'
seven = five + ' و "f" و "g"'
errs = ["صنف_العدد \"x\"", "صنف_العدد صح", "معدود 3 مع (%s)" % five, "معدود 3 مع (%s)" % seven, "معدود 0 مع (%s)" % five,
        "معدود 3 مع \"abc\"", "معدود \"3\" مع (%s و \"f\")" % five, "معدود 3 مع (قائمة 1 و 2 و 3 و 4 و 5 و 6)",
        "بلا_تشكيل 5", "طبّع 5", "طبّع (قائمة \"a\" و \"b\")", "يطابق 1 مع \"a\"", "يطابق \"a\" مع 1",
        "يحتوي_عربي 1 مع \"a\"", "يحتوي_عربي \"a\" مع 1", "ابحث_عربي \"abc\" مع \"a\"",
        "ابحث_عربي (قائمة 1 و 2) مع \"a\"", "ابحث_عربي (قائمة \"a\" و \"b\") مع 1"]
for e in errs:
    code, out, err = run("ليكن ن = %s\nاطبع \"مر\" و ن\n" % e, "خطأ_فحص")
    ok = code != 0 and any(l.startswith("خطأ عربية:") for l in (out + "\n" + err).split("\n"))
    check("errors", e, "ok" if ok else "exit=%d %s" % (code, (out + err).strip()[:220]), "ok")

total = sum(counts.values())
nf = sum(len(v) for v in fails.values())
for c in counts:
    print("%-15s checks=%-5d fails=%d" % (c, counts[c], len(fails.get(c, []))))
for c, v in fails.items():
    for src, got, exp in v[:(20 if c == "errors" else 4)]:
        print("FAIL [%s] %s\n    got=%s\n    expected=%s" % (c, src, got.encode("unicode_escape").decode() if c in ("strip", "normalise") else got,
                                                          exp.encode("unicode_escape").decode() if c in ("strip", "normalise") else exp))
print("TOTAL checks=%d fails=%d time=%.1fs" % (total, nf, time.time() - T0))
sys.exit(1 if nf else 0)
