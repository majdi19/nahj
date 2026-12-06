#!/usr/bin/env python3
"""Independent acceptance tests for the review fixes of page 09 (items 1-7, 9, 10, 12; 8 and 11 stay written, not fixed).

Written from `قرارات/09-الذاكرة-والتحكم.md` (page), `مراجعة-أوبس-صفحة-09.md` (what to cover) and the docs, NOT from the fixes or their
tests. Variations of the review's examples, not the examples. Expected values are written by hand or computed here, never from a binary.
Item -> group name: i1 `طالما` safe point · i2 buffer names in scopes (Arduino) · i3 register words/widths · i4 names shadowing library
words · i5 shared list/dict copy-on-write limit · i6 `-fwrapv` · i7 `صحيح` on Long · i9 danger names through modules · i10 `ثابت` buffer,
no-arg call statement · i12 Python error types (and guards).
Run: review09.py --only host [--engines interp,vm] | --only arduino (tools build) | --only py (codegen-python) [--item i1,i4] [--self-check]
Arduino cases call `lang0 أردوينو f.l0 [--لوحة esp32|uno_r4] --مخرج DIR` and read every file written there (platformio.ini, sources); no C++
is compiled (no tools on the machine), so they check text. Host `--محاكاة` cases run the normal engines with the fake register space.

NOT SPECIFIED by the page (widest set accepted; every refusal is then "an A-code" or "any diagnostic"):
 * i2: same name in NESTED or SIBLING scopes: the page does not say. Accepted: an A-code refusal (the review's A009) OR success with one
   separate array per declaration (sizes 4/5/6 differ so a shared array shows). Same name in two FUNCTIONS and different names must pass (lead).
 * i3: code of a malformed register call (extra or missing preposition, no width): any diagnostic. `ط64` on the board: any A-code (page: «خطأ A»),
   on `--محاكاة` success or any diagnostic. The log line spelling: only the hex address `0x..` and the read-back value are checked.
 * i7: no C++ compiler here: `صحيح` on Long is checked by DIFFERENTIAL text (the count of `int32_t` must not grow); on Int a no-op cast is tolerated.
 * i9: which code a leaked danger name gets (X001/X025/X030 ...): any diagnostic, and no register access may happen.
 * i10: the code of a write through a `ثابت` buffer: any A-code.
 * i12: the cargo wiring of accept30 (`acc_30.rs`) cannot be tested from outside, so it is skipped; what is tested is the Python error type that the
   generated Python raises (ZeroDivisionError, IndexError, KeyError, AssertionError for X003, X005, X006, X021).
 * Review vs page: the review says `A009` for the shadowed buffer; the page only says «خطأ A» for what it refuses and is silent on shadowing, hence the
   either/or above. Heavy memory programs are sized for >= 8-byte and <= 32-byte list elements; they never need more than ~200 MB even if the check is missing.
"""

import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mem_common as M  # noqa: E402

C = M.C
mcase = M.mcase
lines = M.lines

DANGER = ["اقرأ_عنوان", "اكتب_عنوان"]
MEMW = ["احجز", "حرّر"]
BITSW = ["لف", "ضيّق", "بت_و", "بت_أو", "بت_فرق", "بت_عكس", "أزح_يسار", "أزح_يمين", "بت", "عدد_البتات"]
WIDTHS8 = [w for w, _, _ in M.WIDTHS]  # ط8 .. ص64
EXAMPLE_VAL = {"ط8": 200, "ط16": 60000, "ط32": 3000000000, "ط64": 2**40 + 5, "ص8": -100, "ص16": -30000, "ص32": -2000000000, "ص64": -(2**40)}
ITEMS = ["i1", "i2", "i3", "i4", "i5", "i6", "i7", "i9", "i10", "i12"]


def L(*xs):
    return "[" + "، ".join(str(x) for x in xs) + "]"


def lit(n):
    return f"({n})" if n < 0 else str(n)


def has_a_code(r):
    return any(k.startswith("A") for k in r.codes)


# --------------------------------------------------------------------------------------------- i1: `طالما` is a safe point
def i1():
    g = "i1"
    lim = ("--ذاكرة", "2م")
    stop = lambda name, src, **kw: mcase(name, src, ["بدأ"], stops=True, contains=("X029",), rc="stop", flags=kw.pop("flags", lim), group=g, **kw)
    dbl = 'اطبع "بدأ"\nليكن ن = "ab"\nليكن ع = 0\nطالما ع أصغر من 24\n    ن = ن + ن\n    ع = ع + 1\nاطبع "انتهى"\n'
    cs = [
        stop("i1 text doubling in a top-level طالما", dbl),
        stop("i1 nested طالما: the doubling is in the inner one",
             'اطبع "بدأ"\nليكن ن = "ab"\nليكن خ = 0\nطالما خ أصغر من 3\n    ليكن د = 0\n    طالما د أصغر من 8\n        ن = ن + ن\n        د = د + 1\n    خ = خ + 1\nاطبع "انتهى"\n'),
        stop("i1 طالما inside a function",
             'عرّف نمّي ن\n    ليكن ك = ن\n    ليكن ع = 0\n    طالما ع أصغر من 24\n        ك = ك + ك\n        ع = ع + 1\n    أرجع ك\nاطبع "بدأ"\nاطبع طول (نمّي "ab")\n'),
        stop("i1 list growth by أضف in طالما",
             'اطبع "بدأ"\nليكن ق = قائمة فارغة\nليكن ع = 0\nطالما ع أصغر من 1000000\n    أضف ع إلى ق\n    ع = ع + 1\nاطبع "انتهى"\n'),
        stop("i1 nested طالما with list growth (many short inner loops)",
             'اطبع "بدأ"\nليكن ق = قائمة فارغة\nليكن خ = 0\nطالما خ أصغر من 10\n    ليكن د = 0\n    طالما د أصغر من 100000\n        أضف د إلى ق\n        د = د + 1\n    خ = خ + 1\nاطبع "انتهى"\n'),
        stop("i1 linear text growth (8 bytes a round)",
             'اطبع "بدأ"\nليكن ن = ""\nليكن ع = 0\nطالما ع أصغر من 400000\n    ن = ن + "abcdefgh"\n    ع = ع + 1\nاطبع "انتهى"\n', flags=("--ذاكرة", "1م")),
        stop("i1 dictionary growth in طالما",
             'اطبع "بدأ"\nليكن د = قاموس فارغ\nليكن ع = 0\nطالما ع أصغر من 600000\n    ضع ع في د عند ع\n    ع = ع + 1\nاطبع "انتهى"\n'),
        # guards: loops that stay under the limit must not be stopped
        mcase("i1 guard: doubling that stays under the limit", 'ليكن ن = "ab"\nليكن ع = 0\nطالما ع أصغر من 16\n    ن = ن + ن\n    ع = ع + 1\nاطبع طول ن\nاطبع "انتهى"\n',
              [str(2**17), "انتهى"], flags=("--ذاكرة", "8م"), group=g),
        mcase("i1 guard: nested طالما, 90000 light rounds", "ليكن ج = 0\nليكن أ = 0\nطالما أ أصغر من 300\n    ليكن ب = 0\n    طالما ب أصغر من 300\n        ج = ج + 1\n        ب = ب + 1\n    أ = أ + 1\nاطبع ج\n",
              ["90000"], flags=("--ذاكرة", "4م"), group=g),
        mcase("i1 guard: a function with a small list grown in طالما", 'عرّف ابنِ ن\n    ليكن ق = قائمة فارغة\n    ليكن ع = 0\n    طالما ع أصغر من ن\n        أضف ع إلى ق\n        ع = ع + 1\n    أرجع ق\nاطبع عدد (ابنِ 20000)\n',
              ["20000"], flags=("--ذاكرة", "2م"), group=g),
        mcase("i1 guard: 200000 rounds with توقف and تابع", "ليكن ع = 0\nليكن ج = 0\nطالما صح\n    ع = ع + 1\n    إذا ع % 2 يساوي 0\n        تابع\n    إذا ع أكبر من 200000\n        توقف\n    ج = ج + 1\nاطبع ج\n",
              ["100000"], flags=("--ذاكرة", "4م"), group=g),
    ]
    return cs


# --------------------------------------------------------------------------------------------- i4: names that shadow library words
def i4():
    g = "i4"
    cs = []
    for w in MEMW + BITSW + DANGER:
        lib = "استخدم ذاكرة" if w in MEMW else "استخدم بتات" if w in BITSW else "استخدم خطر"
        src = (f"{lib}\nعرّف ف1 {w}\n    أرجع {w} + 1\nعرّف ف2 {w}\n    أرجع {w} 5\nعرّف ف3 أ\n    ليكن {w} = (س يعطي س + 100)\n    أرجع {w} أ\n"
               f"عرّف ف4 ن\n    ليكن م = 0\n    لكل {w} من 1 إلى ن\n        م = م + {w}\n    أرجع م\n"
               f"اطبع ف1 4\nاطبع ف2 (س يعطي س * 2)\nاطبع ف3 1\nاطبع ف4 4\nاطبع طبّق ({w} يعطي {w} * 2) على (قائمة 1 و 2 و 3)\n")
        cs.append(mcase(f"i4 `{w}` as parameter, local, loop variable and lambda parameter", src, ["5", "10", "101", "10", L(2, 4, 6)], group=g,
                        flags=("--محاكاة",) if w in DANGER else ()))
    cs.append(mcase("i4 the library word still works elsewhere (حرّر and احجز next to a parameter named حرّر)",
                    'استخدم ذاكرة\nعرّف ف حرّر\n    أرجع حرّر 5\nليكن م = احجز 2 من "ط8"\nضع 7 في م عند 1\nاطبع ف (س يعطي س * 2)\nاطبع م\nحرّر م\nاطبع م\n',
                    ["10", L(7, 0), "مخزن محرّر"], group=g))
    cs.append(mcase("i4 the library word still works elsewhere (لف next to a lambda parameter named لف)",
                    'استخدم بتات\nاطبع طبّق (لف يعطي لف * 3) على (قائمة 1 و 2)\nاطبع لف 300 إلى "ط8"\nعرّف ز لف\n    أرجع لف - 1\nاطبع ز 10\nاطبع لف 256 إلى "ط8"\n',
                    [L(3, 6), "44", "9", "0"], group=g))
    return cs


# --------------------------------------------------------------------------------------------- i5: shared list/dict, limit, value semantics
def i5():
    g = "i5"
    K, NL, ND = 14, 500000, 100000
    lim = ("--ذاكرة", "48م")

    def heavy(kind, op):
        if kind == "list":
            build = f"ليكن أ = قائمة فارغة\nليكن ع = 0\nطالما ع أصغر من {NL}\n    أضف ع إلى أ\n    ع = ع + 1\n"
            act = {"أضف": "أضف 1 إلى {n}", "ضع": "ضع 7 في {n} عند 1", "احذف": "احذف 1 من {n}"}[op]
        else:
            build = f"ليكن أ = قاموس فارغ\nليكن ع = 0\nطالما ع أصغر من {ND}\n    ضع ع في أ عند ع\n    ع = ع + 1\n"
            act = "ضع 7 في {n} عند -5"
        body = "".join(f"ليكن ب{i} = أ\n{act.format(n=f'ب{i}')}\n" for i in range(1, K + 1))
        return 'اطبع "بدأ"\n' + build + body + 'اطبع "انتهى"\n'

    cs = []
    for kind, op in (("list", "أضف"), ("list", "ضع"), ("list", "احذف"), ("dict", "ضع")):
        cs.append(mcase(f"i5 {K} copies of a shared {kind} made by {op} pass the limit (X029, both engines)", heavy(kind, op), ["بدأ"], stops=True,
                        contains=("X029",), rc="stop", flags=lim, group=g))
    ample = ("--ذاكرة", "64م")
    cs.append(mcase("i5 shared list: أضف/ضع/احذف change one name only (limit ample)",
                    "ليكن أ = قائمة 1 و 2 و 3\nليكن ب = أ\nأضف 4 إلى ب\nاطبع أ\nاطبع ب\nليكن ج = أ\nضع 9 في ج عند 1\nاطبع أ\nاطبع ج\nليكن د = ب\nاحذف 1 من د\nاطبع ب\nاطبع د\n",
                    [L(1, 2, 3), L(1, 2, 3, 4), L(1, 2, 3), L(9, 2, 3), L(1, 2, 3, 4), L(2, 3, 4)], flags=ample, group=g))
    cs.append(mcase("i5 shared dictionary: ضع changes one name only (limit ample)",
                    'ليكن د1 = قاموس "أ" هو 1 و "ب" هو 2\nليكن د2 = د1\nضع 5 في د2 عند "ج"\nضع 7 في د2 عند "أ"\nاطبع د1\nاطبع د2\nليكن د3 = د1\nضع 0 في د1 عند "ب"\nاطبع د3\nاطبع د1\n',
                    ['{"أ": 1، "ب": 2}', '{"أ": 7، "ب": 2، "ج": 5}', '{"أ": 1، "ب": 2}', '{"أ": 1، "ب": 0}'], flags=ample, group=g))
    cs.append(mcase("i5 عدّل writes the caller's list only; the shared name keeps its value (limit ample)",
                    "عدّل زد ق\n    أضف 1 إلى ق\n    ضع 5 في ق عند 1\nليكن أ = قائمة 1 و 2 و 3\nليكن ب = أ\nزد ب\nاطبع أ\nاطبع ب\nليكن د = ب\nزد د\nاطبع ب\nاطبع د\n",
                    [L(1, 2, 3), L(5, 2, 3, 1), L(5, 2, 3, 1), L(5, 2, 3, 1, 1)], flags=ample, group=g))
    return cs


# --------------------------------------------------------------------------------------------- i3 (host part): register words under --محاكاة
def i3_host():
    g = "i3"
    sim = ("--محاكاة",)
    cs = []
    for k, w in enumerate(WIDTHS8):
        v, a = EXAMPLE_VAL[w], 4660 + k
        src = f'استخدم خطر\nاكتب_عنوان {lit(v)} في {a} مع "{w}"\nاطبع اقرأ_عنوان {a} مع "{w}"\n'

        def chk(c, r, v=v, a=a, w=w):
            if r.rc != 0:
                return None if w == "ط64" and M.ERR_RE.search(r.err) else f"failed: {r.brief()}"
            text = (r.out + r.err).lower()
            if f"0x{a:x}" not in text:
                return f"no register line with the hex address 0x{a:x}: {text[:300]!r}"
            if str(v) not in lines(r):
                return f"the read did not give back the last write {v}: {r.out[:200]!r}"
            return None

        cs.append(mcase(f"i3 sim: write then read with {w}", src, check=chk, flags=sim, group=g, refusal=(w == "ط64")))
    cs.append(mcase("i3 sim: a read of an address nobody wrote gives 0; two writes, the last one wins",
                    'استخدم خطر\nاطبع اقرأ_عنوان 99 مع "ط16"\nاكتب_عنوان 5 في 4096 مع "ط8"\nاكتب_عنوان 6 في 4096 مع "ط8"\nاطبع اقرأ_عنوان 4096 مع "ط8"\n',
                    check=lambda c, r: None if lines(r)[-1] == "6" and "0" in lines(r) and "0x1000" in (r.out + r.err).lower() else f"got {r.out[:300]!r}",
                    flags=sim, group=g))
    for name, body, bad in (
        ("a write with no «في» (it used to be read as a read)", 'اكتب_عنوان 255 مع "ط32"', 255),
        ("a read with an extra «في» (it used to write)", 'اقرأ_عنوان 5 في 4660 مع "ط8"', 4660),
        ("a read with no width", "اطبع اقرأ_عنوان 4660", 4660),
        ("a write with no width", "اكتب_عنوان 77 في 4660", 4660),
        ("a read with a second «مع»", 'اطبع اقرأ_عنوان 4660 مع "ط32" مع "ط8"', 4660),
        ("an unknown width name", 'اطبع اقرأ_عنوان 4660 مع "ط7"', 4660),
    ):
        cs.append(mcase(f"i3 sim refuses: {name}", f"استخدم خطر\n{body}\n", stops=True, anycode=True, rc="stop", flags=sim, group=g,
                        check=lambda c, r, bad=bad: f"an access to 0x{bad:x} was made" if f"0x{bad:x}" in (r.out + r.err).lower() else None))
    return cs


# --------------------------------------------------------------------------------------------- i9: danger names must not come out of a module
def i9():
    g = "i9"
    sim = ("--محاكاة",)
    no_access = lambda c, r: "a register access happened" if ("0x1234" in (r.out + r.err).lower()) else None
    cs = []
    mods = {
        "alias with ليكن": ("ليكن س5 = اقرأ_عنوان", "اطبع س5 4660 مع \"ط32\""),
        "alias with ثابت": ("ثابت ق = اقرأ_عنوان", "اطبع ق 4660 مع \"ط32\""),
        "write alias": ("ليكن ك = اكتب_عنوان", "ك 1 في 4660 مع \"ط32\""),
        "alias of an alias": ("ليكن س5 = اقرأ_عنوان\nليكن ز = س5", "اطبع ز 4660 مع \"ط32\""),
        "hamza-less spelling": ("ليكن س5 = اقرا_عنوان", "اطبع س5 4660 مع \"ط32\""),
        "hamza spelling": ("ليكن س5 = إقرأ_عنوان", "اطبع س5 4660 مع \"ط32\""),
        "the plain name, no alias": ("ليكن ن = 1", "اطبع اقرأ_عنوان 4660 مع \"ط32\""),
    }
    for i, (name, (mod, use)) in enumerate(mods.items()):
        fn = f"مكتبة_خطر{i + 1}"
        cs.append(mcase(f"i9 module exports a danger name: {name}", f"استخدم {fn}\nاطبع 1\n{use}\n", stops=True, anycode=True, rc="stop", flags=sim, group=g,
                        files={f"{fn}.nahj": f"استخدم خطر\n{mod}\nليكن آمن = 5\n"}, check=no_access))
    cs.append(mcase("i9 guard: a module without danger words exports normally", "استخدم مكتبة_سليمة9\nاطبع آمن\nاطبع ضاعف 21\n", ["5", "42"], group=g,
                    files={"مكتبة_سليمة9.nahj": "ليكن آمن = 5\nعرّف ضاعف ن\n    أرجع ن * 2\n"}))
    cs.append(mcase("i9 guard: a module that uses خطر itself still lets the importer use its OWN خطر line", "استخدم مكتبة_خطر9\nاستخدم خطر\nاكتب_عنوان 9 في 4660 مع \"ط32\"\nاطبع اقرأ_عنوان 4660 مع \"ط32\"\nاطبع آمن\n",
                    check=lambda c, r: None if lines(r)[-2:] == ["9", "5"] and "0x1234" in (r.out + r.err).lower() else f"got {r.out[:300]!r} {r.err[:200]!r}",
                    flags=sim, group=g, files={"مكتبة_خطر9.nahj": "استخدم خطر\nليكن آمن = 5\n"}))
    return cs


# --------------------------------------------------------------------------------------------- i12: Python error types (+ host codes, guards)
def i12():
    g = "i12"
    progs = [
        ("X003", "ZeroDivisionError", 'اطبع "قبل"\nليكن ص = 0\nاطبع 10 / ص\nاطبع "بعد"\n'),
        ("X003", "ZeroDivisionError", 'اطبع "قبل"\nليكن ص = 0\nاطبع 10 % ص\nاطبع "بعد"\n'),
        ("X005", "IndexError", 'اطبع "قبل"\nليكن ق = قائمة 1 و 2\nاطبع عنصر 5 من ق\nاطبع "بعد"\n'),
        ("X006", "KeyError", 'اطبع "قبل"\nليكن د = قاموس "أ" هو 1\nاطبع قيمة "ز" من د\nاطبع "بعد"\n'),
        ("X021", "AssertionError", 'عرّف ف ن\n    يشترط ن أكبر من 0\n    أرجع ن\nاطبع "قبل"\nاطبع ف (-1)\nاطبع "بعد"\n'),
    ]
    cs = []
    for k, (code, pyname, src) in enumerate(progs):
        before = ["قبل"] if "قبل" in src else []
        cs.append(mcase(f"i12 {code} on interp and vm #{k + 1}", src, before, stops=True, contains=(code,), rc="stop", group=g))
        cs.append(mcase(f"i12 {code} in generated Python is a {pyname} #{k + 1}", src, before, stops=True, contains=(pyname,), rc="stop", engines=("py",), group=g))
    ok = 'ليكن ق = قائمة 3 و 1 و 2\nليكن د = قاموس "أ" هو 4\nعرّف ف ن\n    يشترط ن أكبر من 0\n    أرجع ن * 2\nاطبع ف 4\nاطبع عنصر 2 من ق\nاطبع قيمة "أ" من د\nاطبع 7 / 2\n'
    cs.append(mcase("i12 guard: ordinary programs print the same on all three", ok, ["8", "1", "4", "3.5"], engines=("interp", "vm", "py"), group=g))
    return cs


# --------------------------------------------------------------------------------------------- Arduino (generated C++), text checks
def arr_decl(cpp, n):
    return re.search(rf"\w+\s*\[\s*{n}\s*\]\s*(?:=|;)", cpp) is not None


def arrays_present(sizes):
    def chk(c, r):
        if r.rc != 0:
            return f"must generate, got {r.brief()}"
        miss = [n for n in sizes if not arr_decl(r.cpp, n)]
        return f"no separate array of size {miss} in the C++ (a shared array?)" if miss else None
    return chk


def refused_or_separate(sizes):
    def chk(c, r):
        if r.rc != 0:
            return None if has_a_code(r) else f"refused without an A-code: {r.err.strip()[:200]!r}"
        return arrays_present(sizes)(c, r)
    return chk


def call_statements(cpp):
    ty = re.compile(r"^\s*(void|int|long|float|double|bool|static|extern|const|u?int\d*_t)\b")
    return [l for l in cpp.splitlines() if re.search(r"\b\w+\(\)\s*;", l) and not ty.match(l)]


def gen(name, src, group, **kw):
    return mcase(name, src, engines=("gen",), group=group, **kw)


def refused(name, src, group, **kw):
    return gen(name, src, group, stops=True, anycode=True, rc="stop", **kw)


def arduino_cases():
    cs = []
    M_ = 'استخدم ذاكرة\n'
    # ---- i2
    B = lambda n, nm="م": f'ليكن {nm} = احجز {n} من "ط8"'
    cs.append(gen("i2 three nested scopes, one name", f"{M_}{B(4)}\nضع 9 في م عند 1\nإذا صح\n    {B(5)}\n    ضع 8 في م عند 1\n    إذا صح\n        {B(6)}\n        اطبع عنصر 1 من م\nاطبع عنصر 1 من م\n",
                  "i2", check=refused_or_separate((4, 5, 6)), refusal=True))
    cs.append(gen("i2 same name nested in a loop body", f"{M_}{B(4)}\nلكل ي من 1 إلى 2\n    {B(5)}\n    ضع ي في م عند 1\nاطبع عنصر 1 من م\n", "i2",
                  check=refused_or_separate((4, 5)), refusal=True))
    cs.append(gen("i2 sibling scopes, one name", f"{M_}إذا صح\n    {B(4)}\n    اطبع عنصر 1 من م\nإذا صح\n    {B(5)}\n    اطبع عنصر 1 من م\n", "i2", check=refused_or_separate((4, 5)), refusal=True))
    cs.append(gen("i2 two sibling loops, one name", f"{M_}لكل ي من 1 إلى 2\n    {B(4)}\n    ضع ي في م عند 1\nلكل ي من 1 إلى 2\n    {B(5)}\n    اطبع عنصر 1 من م\n", "i2",
                  check=refused_or_separate((4, 5)), refusal=True))
    cs.append(gen("i2 different names in nested scopes must pass", f"{M_}{B(4, 'م1')}\nضع 9 في م1 عند 1\nإذا صح\n    {B(5, 'م2')}\n    ضع 8 في م2 عند 1\n    إذا صح\n        {B(6, 'م3')}\n        اطبع (عنصر 1 من م3) + (عنصر 1 من م1)\n",
                  "i2", rc=0, check=arrays_present((4, 5, 6))))
    cs.append(gen("i2 the same name in two functions must pass", f"{M_}عرّف أول ن\n    {B(4)}\n    ضع ن في م عند 1\n    أرجع عنصر 1 من م\nعرّف ثاني ن\n    {B(5)}\n    ضع ن في م عند 1\n    أرجع عنصر 1 من م\nاطبع أول 3\nاطبع ثاني 4\n",
                  "i2", rc=0, check=arrays_present((4, 5)), flags=("--لوحة", "uno_r4")))
    cs.append(gen("i2 a buffer in a loop body, alone, must pass", f"{M_}لكل ي من 1 إلى 3\n    {B(4)}\n    ضع ي في م عند 1\n    اطبع عنصر 1 من م\n", "i2", rc=0, check=arrays_present((4,))))
    cs.append(gen("i2 a function-local buffer and a top-level one, different names, must pass", f"{M_}{B(4, 'ع')}\nعرّف ف ن\n    {B(5, 'خ')}\n    ضع ن في خ عند 2\n    أرجع عنصر 2 من خ\nضع 1 في ع عند 1\nاطبع ف 7\n",
                  "i2", rc=0, check=arrays_present((4, 5))))
    # ---- i3 (generated C++)
    for w in WIDTHS8:
        if w == "ط64":
            for word, body in (("write", 'اكتب_عنوان 5 في 100 مع "ط64"'), ("read", 'اطبع اقرأ_عنوان 100 مع "ط64"')):
                cs.append(refused(f"i3 gen {word} with ط64 is an A-code error on the board", f"استخدم خطر\n{body}\n", "i3",
                                  check=lambda c, r: None if has_a_code(r) else f"no A-code: {r.codes}"))
            continue
        for word, body in (("write", f'اكتب_عنوان 5 في 100 مع "{w}"'), ("read", f'ليكن ر = اقرأ_عنوان 100 مع "{w}"\nاطبع ر')):
            cs.append(gen(f"i3 gen {word} with {w}", f"استخدم خطر\n{body}\n", "i3", rc=0,
                          check=lambda c, r: None if r.rc == 0 and "volatile" in r.cpp else f"no volatile access in the C++ ({r.brief()})"))

    def distinct(c, r):
        acc = [l.strip() for l in r.cpp.splitlines() if re.search(r"\b(100|0x0*64)\b", l)]
        return None if r.rc == 0 and len(set(acc)) >= 7 else f"expected 7 different access lines for 7 widths, got {len(set(acc))}: {acc[:8]}"
    ws7 = [w for w in WIDTHS8 if w != "ط64"]
    cs.append(gen("i3 gen all 7 writes differ by width", "استخدم خطر\n" + "".join(f'اكتب_عنوان 5 في 100 مع "{w}"\n' for w in ws7), "i3", rc=0, check=distinct))
    cs.append(gen("i3 gen all 7 reads differ by width", "استخدم خطر\n" + "".join(f'اطبع اقرأ_عنوان 100 مع "{w}"\n' for w in ws7), "i3", rc=0, check=distinct))
    for name, body in (("a write with no «في»", 'اكتب_عنوان 255 مع "ط32"'), ("a read with an extra «في»", 'اقرأ_عنوان 5 في 100 مع "ط8"'),
                       ("a read with no width", "اطبع اقرأ_عنوان 100"), ("a write with no width", "اكتب_عنوان 5 في 100"), ("no خطر line", 'اطبع اقرأ_عنوان 100 مع "ط32"')):
        pre = "" if name == "no خطر line" else "استخدم خطر\n"
        cs.append(refused(f"i3 gen refuses {name}", f"{pre}{body}\n", "i3", check=lambda c, r: "volatile access was generated" if "volatile" in r.cpp else None))
    # ---- i6
    prog = f'{M_}{B(4)}\nضع 1 في م عند 1\nاطبع عنصر 1 من م\n'

    def wrapv(c, r):
        if r.rc != 0 or not r.ini:
            return f"no platformio.ini ({r.brief()})"
        m = re.search(r"^[ \t]*build_flags[ \t]*=(.*(?:\n[ \t]+.*)*)", r.ini, re.M)
        if not m or "-fwrapv" not in m.group(1):
            return f"no -fwrapv inside build_flags:\n{r.ini[:400]}"
        return None if "[env" in r.ini else "no [env:...] section"
    for b in ("esp32", "uno_r4"):
        cs.append(gen(f"i6 platformio.ini of {b} has -fwrapv", prog, "i6", rc=0, check=wrapv, flags=("--لوحة", b)))
    cs.append(gen("i6 platformio.ini of the default board has -fwrapv", 'اطبع 1\n', "i6", rc=0, check=wrapv))
    cs.append(gen("i6 platformio.ini of a program with registers (uno_r4)", 'استخدم خطر\nاكتب_عنوان 1 في 100 مع "ط32"\n', "i6", rc=0, check=wrapv, flags=("--لوحة", "uno_r4")))
    # ---- i7: differential text checks
    base_tpl = "استخدم بتات\nليكن ف = 2.5\nليكن ح = صحيح ف\n{decl}\nليكن ص = {e}\nاطبع ص\nاطبع ح\n"

    def n32(t):
        return len(re.findall(r"int32_t", t))

    def n64(t):
        return len(re.findall(r"int64_t", t))
    for name, decl, strict in (("Long from ط32", 'ليكن ك = لف 5 إلى "ط32"', True), ("Long from ص64", 'ليكن ك = لف 5 إلى "ص64"', True), ("Long from ط32 inside a function", None, True),
                               ("Int", "ليكن ك = 7", False), ("Float", "ليكن ك = 2.5", False)):
        if decl is None:
            src = "استخدم بتات\nعرّف ق ن\n    ليكن ك = لف ن إلى \"ط32\"\n    أرجع {e}\nاطبع ق 5\n"
            base, test = src.format(e="ك"), src.format(e="صحيح ك")
        else:
            base, test = base_tpl.format(decl=decl, e="ك"), base_tpl.format(decl=decl, e="صحيح ك")

        def chk(c, r, strict=strict, name=name):
            if r.rc != 0 or r.base_rc != 0:
                return f"generation failed: {r.brief()} / base rc {r.base_rc}"
            if name.startswith("Float"):
                return None
            if strict and (n32(r.cpp) > n32(r.base_cpp)):
                return f"صحيح on a Long narrowed it: int32_t count {n32(r.base_cpp)} -> {n32(r.cpp)}"
            if n64(r.cpp) < n64(r.base_cpp):
                return f"int64_t count fell {n64(r.base_cpp)} -> {n64(r.cpp)}: the Long was narrowed"
            return None
        c = gen(f"i7 صحيح of a {name} keeps the value (differential)", test, "i7", rc=0, check=chk)
        c["base"] = base
        cs.append(c)
    # ---- i10
    const_w = [("top level", f'{M_}ثابت م = احجز 4 من "ط8"\nضع 1 في م عند 1\nاطبع عنصر 1 من م\n'),
               ("inside إذا", f'{M_}ثابت م = احجز 4 من "ط8"\nإذا صح\n    ضع 1 في م عند 2\nاطبع عنصر 1 من م\n'),
               ("inside a loop", f'{M_}ثابت م = احجز 4 من "ط8"\nلكل ي من 1 إلى 3\n    ضع ي في م عند ي\nاطبع عنصر 1 من م\n'),
               ("inside a function (local ثابت)", f'{M_}عرّف ف ن\n    ثابت م = احجز 4 من "ط8"\n    ضع ن في م عند 1\n    أرجع عنصر 1 من م\nاطبع ف 3\n'),
               ("through a negative-free second write", f'{M_}ثابت م = احجز 4 من "ط8"\nاطبع عنصر 1 من م\nضع 2 في م عند 3\n')]
    for name, src in const_w:
        cs.append(refused(f"i10 `ضع` into a ثابت buffer, {name}", src, "i10", check=lambda c, r: None if has_a_code(r) else f"no A-code: {r.codes} {r.err[:200]!r}"))
    cs.append(gen("i10 guard: the same writes through ليكن pass", f'{M_}ليكن م = احجز 4 من "ط8"\nضع 1 في م عند 1\nاطبع عنصر 1 من م\n', "i10", rc=0, check=arrays_present((4,))))
    cs.append(gen("i10 guard: a ثابت buffer that is only read passes", f'{M_}ثابت م = احجز 4 من "ط8"\nاطبع عنصر 1 من م\nاطبع عدد م\n', "i10", rc=0, check=arrays_present((4,))))
    calls = [("top level", 'عرّف نبّه\n    اطبع "x"\nنبّه\n', 1), ("inside another function", 'عرّف نبّه\n    اطبع "x"\nعرّف غلاف ن\n    نبّه\n    أرجع ن\nاطبع غلاف 1\n', 1),
             ("inside كل لحظة", 'عرّف نبّه\n    اطبع "x"\nكل لحظة\n    نبّه\n    انتظر 100\n', 1), ("inside إذا", 'عرّف نبّه\n    اطبع "x"\nإذا صح\n    نبّه\n', 1),
             ("twice in a row", 'عرّف نبّه\n    اطبع "x"\nنبّه\nنبّه\n', 2)]
    for name, src, n in calls:
        cs.append(gen(f"i10 a no-argument call as a statement, {name}", src, "i10", rc=0, absent=("A001",),
                      check=lambda c, r, n=n: None if len(call_statements(r.cpp)) >= n else f"no call statement in the C++: {call_statements(r.cpp)}"))
    return cs


# --------------------------------------------------------------------------------------------- the Arduino runner
def run_gen(c):
    exe = str(C.find_bin())
    base = c.get("base")
    f = C._write_src(c["src"])
    r = _gen_one(exe, f, c["flags"], c["stdin"])
    if base is not None:
        b = _gen_one(exe, C._write_src(base), c["flags"], "")
        r.base_cpp, r.base_rc = b.cpp, b.rc
    return r


def _gen_one(exe, f, flags, stdin):
    out = C.WORK / f"gen_{f.stem}"
    out.mkdir(exist_ok=True)
    t0 = time.perf_counter()
    try:
        p = subprocess.run([exe, "أردوينو", str(f), *flags, "--مخرج", str(out)], input=stdin.encode("utf-8"), capture_output=True, timeout=120, cwd=str(C.WORK))
    except subprocess.TimeoutExpired:
        r = C.Result("gen", rc=None, timeout=True)
        r.cpp, r.ini = "", ""
        return r
    err = C._norm(p.stderr)
    r = C.Result("gen", rc=p.returncode, out=C._norm(p.stdout), err=err, ms=(time.perf_counter() - t0) * 1000, codes=C.codes_of(err))
    texts, ini = [], ""
    for q in sorted(out.rglob("*")):
        if q.is_file() and q.suffix.lower() in (".cpp", ".ino", ".h", ".hpp", ".c"):
            texts.append(q.read_text(encoding="utf-8", errors="replace"))
        if q.is_file() and q.name == "platformio.ini":
            ini = q.read_text(encoding="utf-8", errors="replace")
    r.cpp = "\n".join(texts) if texts else r.out
    r.ini = ini
    return r


def probe_arduino():
    r = _gen_one(str(C.find_bin()), C._write_src("اطبع 1\n"), (), "")
    if r.rc != 0 or not r.cpp.strip():
        raise C.HarnessError(f"`lang0 أردوينو` does not work in this build (needs --features tools): {r.err.strip()[:200]}")


def run_gen_cases(cases, F):
    probe_arduino()
    with ThreadPoolExecutor(max_workers=C.jobs()) as ex:
        res = list(ex.map(run_gen, cases))
    for c, r in zip(cases, res):
        why = M.judge(c, r)
        F.check(why is None, f"[gen] {c['name']}", why or "")


# --------------------------------------------------------------------------------------------- table and main
def build_cases():
    return i1() + i4() + i5() + i3_host() + i9() + i12() + arduino_cases()


def self_check(cases):
    import collections
    n = collections.Counter((c["group"], "gen" if c["engines"] == ("gen",) else "py" if c["engines"] == ("py",) else "host") for c in cases)
    for g in ITEMS:
        assert sum(v for (gg, _), v in n.items() if gg == g) >= 4, f"{g} has too few cases: {n}"
    assert all(c["group"] in ITEMS for c in cases)
    assert len(WIDTHS8) == 8 and set(EXAMPLE_VAL) == set(WIDTHS8)
    for w, bits, signed in M.WIDTHS:
        assert M.fits(EXAMPLE_VAL[w], bits, signed), w
    assert 2 * 2**16 == 131072 and 300 * 300 == 90000
    # the helpers on sample C++ (what the checks assume about text)
    assert arr_decl("static uint8_t u_m[4] = {0};", 4) and not arr_decl("x = u_m[4] + 1;", 4) and arr_decl("uint8_t m[5];", 5)
    assert call_statements("void u_f();\nvoid setup() {\n  u_f();\n}\n") == ["  u_f();"]
    assert not call_statements("void u_f();\nint32_t u_g();\n")
    ini = "[env:x]\nbuild_flags =\n    -DFOO\n    -fwrapv\nframework = arduino\n"
    assert "-fwrapv" in re.search(r"^[ \t]*build_flags[ \t]*=(.*(?:\n[ \t]+.*)*)", ini, re.M).group(1)
    assert re.search(r"^[ \t]*build_flags[ \t]*=(.*(?:\n[ \t]+.*)*)", "build_flags = -DA\nupload_speed = 1\n-fwrapv\n", re.M).group(1).strip() == "-DA"
    assert L(1, 2) == "[1، 2]" and lit(-3) == "(-3)"
    names = DANGER + MEMW + BITSW
    assert len(set(names)) == len(names) == 14
    assert len(i4()) == len(names) + 2 and len(i5()) == 7 and sum(1 for c in i3_host()) == 8 + 1 + 6


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--self-check", action="store_true")
    ap.add_argument("--only", default="host", choices=["host", "arduino", "py"], help="host: interp+vm cases; arduino: generated C++ (tools build); py: generated Python")
    ap.add_argument("--engines", default="", help="host/py engines (default interp,vm / py)")
    ap.add_argument("--item", default="", help="comma-separated groups, e.g. i1,i4")
    a = ap.parse_args()
    cases = build_cases()
    if a.self_check:
        M.wellformed(cases)
        self_check(cases)
        print(f"self-check ok ({len(cases)} cases)")
        return 0
    items = [x for x in a.item.split(",") if x]
    cases = [c for c in cases if not items or c["group"] in items]
    F = C.Failures()
    if a.only == "arduino":
        cs = [c for c in cases if c["engines"] == ("gen",)]
        run_gen_cases(cs, F)
        return F.report(f"review09 Arduino ({len(cs)} cases)")
    engines = C.parse_engines(a.engines or ("py" if a.only == "py" else "interp,vm"))
    C.require_engines(engines)
    M.run_cases(engines, [c for c in cases if c["engines"] != ("gen",)], F)
    return F.report(f"review09 {a.only} ({','.join(engines)})")


if __name__ == "__main__":
    M.main_guard(main)
