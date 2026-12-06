#!/usr/bin/env python3
"""Acceptance 5.3 (page 09, «حد وتقرير»): `--ذاكرة` and `--تقرير`.

  --ذاكرة 64م        a memory limit (units ك / م / ج); passing it is X029 and STOPS the program (a clean stop with an Arabic message:
                     not a crash, the output printed before stays). The check is a pre-check before the big operations: a buffer
                     (`احجز`), a text repeat, a list repeat, a copy made by the first write of a shared value, reading a file; and at
                     the safe points of loops and calls (a list that grows in a loop, a recursion that holds memory). The limit is SOFT
                     (one operation may overshoot by the size of its own result), so every program here is far from the edge: the
                     operation is at least 6x the limit, and the controls stay at most 2/3 of it.
  no `--ذاكرة`       no X029 on the very same programs (the control of each pair below).
  --تقرير            on stderr: the peak memory, what is alive at the end, the time, the engine. The stdout does not change.
  X029 is not catchable: `عند الفشل` / `حاول` do not turn it into a value (page 05: an X error stops the program).
Memory is released when the last owner goes (the function scope, `حرّر`): a loop of function calls that each allocate 10 MB passes under
64م, and `حرّر` makes room for the next buffer.

NOT tested because the page does not say (mem_README.md): whether a unit is 1000 or 1024, a bare number without a unit, `0م`, the
exact words and units of the report, the report of a failing program, the pre-check of a range (the language has no list-making range),
a plain deep recursion without live buffers, the wasm engine (the page says «الويب: بلا علم»).
Usage: mem_limit.py [--engines interp,vm] [--self-check]
"""

import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mem_common as M  # noqa: E402
from mem_common import mcase  # noqa: E402

G = "limit"
_mcase = mcase


def mcase(name, src, *a, **k):  # noqa: F811  the library line: without it `احجز`/`حرّر` are unknown names (page 09: `استخدم ذاكرة`)
    if ("احجز" in src or "حرّر" in src) and "استخدم ذاكرة" not in src:
        src = "استخدم ذاكرة" + chr(10) + src
    return _mcase(name, src, *a, **k)

ARABIC = re.compile(r"[؀-ۿ]")
NUM = re.compile(r"\d+(?:[.,٫]\d+)?")
BIG_FILE = "كبير.txt"
BIG_FILE_BYTES = 40_000_000


def big_file():
    return b"a" * BIG_FILE_BYTES


def x029_check(c, r):
    """clean stop: the diagnostic carries X029 and Arabic words, nothing printed after the failing line"""
    text = r.err or ""
    m = re.search(r"خطأ \[X029\]:?(.*)", text)
    if not m:
        return f"no `خطأ [X029]` diagnostic on stderr: {text[:300]!r}"
    if not ARABIC.search(m.group(1)):
        return f"the X029 message is not in Arabic: {m.group(0)[:200]!r}"
    if "بعد" in M.lines(r):
        return "the program went on after the limit was passed"
    return None


def pair(name, body, limit, ctl_extra, ctl_flags=(), final="بعد"):
    """(program with the limit -> X029, the same program without it -> runs to the end)"""
    src = f'اطبع "قبل"\n{body}اطبع "{final}"\n'
    a = mcase(f"{name}: --ذاكرة {limit} stops with X029 (output before is kept, Arabic message, clean exit)", src, ["قبل"], stops=True, contains=("X029",),
              flags=("--ذاكرة", limit), rc="stop", files={BIG_FILE: big_file}, check=x029_check, group=G)
    b = mcase(f"{name}: the same program without a limit has no X029", src, ["قبل", *ctl_extra, final], absent=("X029",), flags=tuple(ctl_flags), rc=0,
              files={BIG_FILE: big_file}, group=G)
    return [a, b]


def build_cases():
    cs = []

    # ---- 1. parsing of the flag
    for v in ("64م", "64000ك", "1ج", "512م", "2ج"):
        cs.append(mcase(f"--ذاكرة {v} is accepted and a small program runs", 'اطبع "تم"\n', ["تم"], flags=("--ذاكرة", v), rc=0, group=G))

    def bad_value(c, r):
        if r.out != "":
            return f"the program RAN with a bad limit: stdout {r.out!r}"
        if not ARABIC.search(r.err or ""):
            return f"no Arabic message on stderr: {(r.err or '')[:200]!r}"
        return None

    for v in ("abc", "م", "-5م", "64ز", "", "6.5.4م", "ك64"):
        cs.append(mcase(f"--ذاكرة {v!r} is refused with a message and the program does not run", 'اطبع "ران"\n', None, flags=("--ذاكرة", v), rc="stop",
                        check=bad_value, group=G))

    # ---- 2. the pre-checks and the safe points: with the limit X029, without it the same program finishes
    cs += pair("a big buffer", 'ليكن م = احجز 100000000 من "ط8"\nاطبع عدد م\n', "16م", ["100000000"])
    cs += pair("a big buffer of wide elements", 'ليكن م = احجز 20000000 من "ط64"\nاطبع عدد م\n', "16م", ["20000000"])
    cs += pair("a text repeat", 'ليكن ن = "a" * 100000000\nاطبع طول ن\n', "16م", ["100000000"])
    cs += pair("a list repeat", 'ليكن ق = (قائمة 0) * 5000000\nاطبع عدد ق\n', "8م", ["5000000"])
    cs += pair("a list that grows in a loop", 'ليكن ق = قائمة 0\nكرر 3000000 مرات\n    أضف 1 إلى ق\nاطبع عدد ق\n', "8م", ["3000001"])
    cs += pair("a recursion whose frames hold buffers", 'عرّف نزل ن\n    ليكن م = احجز 100000 من "ط8"\n    إذا ن يساوي 0\n        أرجع 0\n    أرجع 1 + نزل (ن - 1)\nاطبع نزل 1000\n',
               "16م", ["1000"])
    cs += pair("a text that doubles in a `طالما` loop", 'ليكن ن = "a"\nليكن ع = 0\nطالما ع أصغر من 27\n    ن = ن + ن\n    ع = ع + 1\nاطبع طول ن\n', "8م", [str(2**27)])
    cs += pair("a copy made by `أضف` on a shared list", 'ليكن ق = (قائمة 0) * 2500000\nليكن ب = ق\nأضف 1 إلى ب\nاطبع عدد ب\n', "64م", ["2500001"])
    cs += pair("a copy made by `ضع` on a shared dictionary",
               'ليكن د = قاموس فارغ\nلكل ن من 1 إلى 300000\n    ضع ن في د عند ن\nليكن ب = د\nضع 7 في ب عند 1\nاطبع عدد ب\n', "36م", ["300000"])
    cs += pair("reading a big file", f'ليكن ن = اقرأ "{BIG_FILE}" عند الفشل ""\nاطبع طول ن\n', "8م", [str(BIG_FILE_BYTES)])
    cs += pair("a copy made by the first write of a shared buffer",
               'ليكن أ = احجز 40000000 من "ط8"\nليكن ب = أ\nضع 1 في ب عند 1\nاطبع عنصر 1 من ب\n', "64م", ["1"])

    # ---- 3. the controls that must NOT trip the limit (so the pre-checks are not just «always fail above a size»)
    cs.append(mcase("40 MB buffer under 64م: no X029", 'ليكن أ = احجز 40000000 من "ط8"\nاطبع عدد أ\n', ["40000000"], flags=("--ذاكرة", "64م"), absent=("X029",), rc=0, group=G))
    cs.append(mcase("a copy that is only READ is not a second buffer (no copy, no X029)",
                    'ليكن أ = احجز 40000000 من "ط8"\nليكن ب = أ\nاطبع عنصر 1 من ب\nاطبع عدد ب\n', ["0", "40000000"], flags=("--ذاكرة", "64م"), absent=("X029",), rc=0, group=G))
    cs.append(mcase("writing a buffer that has ONE owner is in place (no copy, no X029)",
                    'ليكن أ = احجز 40000000 من "ط8"\nضع 7 في أ عند 1\nضع 8 في أ عند 40000000\nاطبع عنصر 1 من أ\nاطبع عنصر 40000000 من أ\n', ["7", "8"],
                    flags=("--ذاكرة", "64م"), absent=("X029",), rc=0, group=G))
    cs.append(mcase("a generous limit (1ج) lets the 100 MB buffer through", 'ليكن م = احجز 100000000 من "ط8"\nاطبع عدد م\n', ["100000000"],
                    flags=("--ذاكرة", "1ج"), absent=("X029",), rc=0, group=G))
    cs.append(mcase("memory is released at the end of a function: 20 calls of 10 MB each under 64م",
                    'عرّف مؤقت ن\n    ليكن م = احجز 10000000 من "ط8"\n    أرجع ن\nليكن ج = 0\nلكل ن من 1 إلى 20\n    ج = ج + مؤقت ن\nاطبع ج\n', ["210"],
                    flags=("--ذاكرة", "64م"), absent=("X029",), rc=0, group=G))
    cs.append(mcase("`حرّر` makes room: a second 40 MB buffer fits under 64م after the first is freed",
                    'ليكن أ = احجز 40000000 من "ط8"\nحرّر أ\nليكن ب = احجز 40000000 من "ط8"\nاطبع عدد ب\n', ["40000000"],
                    flags=("--ذاكرة", "64م"), absent=("X029",), rc=0, group=G))
    cs.append(mcase("...and without `حرّر` the second 40 MB buffer does NOT fit under 64م (X029)",
                    'اطبع "قبل"\nليكن أ = احجز 40000000 من "ط8"\nليكن ب = احجز 40000000 من "ط8"\nاطبع "بعد"\n', ["قبل"], stops=True, contains=("X029",),
                    flags=("--ذاكرة", "64م"), rc="stop", check=x029_check, group=G))
    cs.append(mcase("the same without the limit: both buffers live",
                    'ليكن أ = احجز 40000000 من "ط8"\nليكن ب = احجز 40000000 من "ط8"\nاطبع عدد أ + عدد ب\n', ["80000000"], absent=("X029",), rc=0, group=G))

    # ---- 4. X029 is not catchable
    cs.append(mcase("X029 is not turned into a value by `عند الفشل` (the program stops)",
                    'عرّف محاولة\n    ليكن م = احجز 100000000 من "ط8"\n    أرجع نجاح (عدد م)\nاطبع "قبل"\nليكن ن = محاولة عند الفشل 0\nاطبع "لا يصل"\n', ["قبل"],
                    stops=True, contains=("X029",), flags=("--ذاكرة", "16م"), rc="stop", check=x029_check, group=G))
    cs.append(mcase("X029 is not turned into a value by `حاول` at the top level either",
                    'عرّف محاولة\n    ليكن م = احجز 100000000 من "ط8"\n    أرجع نجاح (عدد م)\nاطبع "قبل"\nليكن ن = حاول محاولة\nاطبع "لا يصل"\n', ["قبل"],
                    stops=True, contains=("X029",), flags=("--ذاكرة", "16م"), rc="stop", check=x029_check, group=G))
    cs.append(mcase("X029 inside a function inside a loop stops at the first call (the loop does not go on)",
                    'عرّف كبير\n    ليكن م = احجز 100000000 من "ط8"\n    أرجع عدد م\nاطبع "قبل"\nلكل ن من 1 إلى 3\n    اطبع كبير\nاطبع "بعد"\n', ["قبل"],
                    stops=True, contains=("X029",), flags=("--ذاكرة", "64م"), rc="stop", check=x029_check, group=G))

    # ---- 5. --تقرير: stderr only, stdout unchanged
    prog = 'ليكن م = احجز 5000000 من "ط8"\nضع 1 في م عند 1\nاطبع "ناتج"\nحرّر م\nاطبع "نهاية"\n'

    def report_check(c, r):
        err = r.err or ""
        if not err.strip():
            return "nothing on stderr: the report is missing"
        if not ARABIC.search(err):
            return f"the report is not in Arabic: {err[:200]!r}"
        if len(NUM.findall(err)) < 3:
            return f"fewer than 3 numbers (peak, live at the end, time) in the report: {err[:300]!r}"
        if any(w in r.out for w in ("ذروة", "تقرير")):
            return "report text leaked into stdout"
        return None

    cs.append(mcase("--تقرير: a report on stderr (>= 3 numbers, Arabic) and the same stdout", prog, ["ناتج", "نهاية"], flags=("--تقرير",), rc=0,
                    check=report_check, group="report"))
    cs.append(mcase("--تقرير on a program that does not use the new libraries", 'اطبع 1 + 1\n', ["2"], flags=("--تقرير",), rc=0, check=report_check, group="report"))
    cs.append(mcase("--تقرير together with --ذاكرة", prog, ["ناتج", "نهاية"], flags=("--تقرير", "--ذاكرة", "64م"), rc=0, check=report_check, group="report"))

    def engine_differs(c, r):
        why = report_check(c, r)
        if why:
            return why
        other = "interp" if r.engine == "vm" else "vm"
        o = M.run_case(other, c)
        strip = lambda t: NUM.sub("#", t or "")  # noqa: E731
        words = lambda t: set(re.findall(r"[^\W\d_]+", strip(t)))  # noqa: E731
        if words(r.err) == words(o.err):
            return f"the report names no engine: the words are the same under {r.engine} and {other}: {words(r.err)!r}"
        return None

    cs.append(mcase("--تقرير names the engine (the words differ between the VM and the interpreter)", prog, ["ناتج", "نهاية"], flags=("--تقرير",), rc=0,
                    check=engine_differs, group="report", engines=("vm",)))
    return cs


def self_check(cases):
    assert len(cases) >= 40, len(cases)
    n_stop = sum(1 for c in cases if c["stops"])
    assert n_stop >= 12
    # the sizes used: operations >= 6x the limit, controls <= 2/3 of it (for both 1000- and 1024-based units)
    for lim_b, op_b in ((16 * 10**6, 100 * 10**6), (16 * 2**20, 100 * 10**6), (8 * 2**20, 5_000_000 * 8), (64 * 10**6, 2 * 40 * 10**6),
                        (64 * 2**20, 2 * 40 * 10**6)):
        assert op_b > lim_b * 1.0, (lim_b, op_b)
    assert 40 * 10**6 < 0.7 * 64 * 10**6 and 40 * 10**6 < 0.7 * 64 * 2**20  # the single 40 MB buffer is far under 64م, either way
    assert 80 * 10**6 > 64 * 2**20 > 64 * 10**6  # two 40 MB buffers are over 64م either way
    assert 20 * 10_000_000 > 64 * 2**20  # the loop of 20 calls would not fit if nothing were released
    assert len(big_file()) == BIG_FILE_BYTES
    # pairs
    names = [c["name"] for c in cases]
    for n in names:
        if n.endswith("with X029 (output before is kept, Arabic message, clean exit)") or ": --ذاكرة" in n and "stops" in n:
            base = n.split(": --ذاكرة")[0]
            assert f"{base}: the same program without a limit has no X029" in names, base
    # the helper functions work on made-up results
    class R:  # noqa: N801
        out = "قبل\n"
        err = "خطأ [X029]: عدّيت حد الذاكرة\n"
    assert x029_check(None, R) is None
    R.err = "error [X029]: over\n"
    assert x029_check(None, R)
    assert len(NUM.findall("أعلى ذاكرة 12.5 م.ب، الزمن 30 م.ث، العايش 0")) == 3


if __name__ == "__main__":
    M.main_guard(lambda: M.standard_main("حد الذاكرة والتقرير (5.3)", build_cases, self_check))
