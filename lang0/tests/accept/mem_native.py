#!/usr/bin/env python3
"""Acceptance 5 + 3.2 (page 09, last line: «برنامج فيه هالمكتبات بيشتغل أصلي على الآلة»): a program that uses `استخدم بتات` and/or
`استخدم ذاكرة` runs NATIVELY on the bytecode VM (no fallback to the tree interpreter), and the VM and the interpreter print the same.

It reuses the machinery of `vm_native.py` (same detection from outside: `--vm-report` prints `native` / `fallback: REASON` on stderr, with
`LANG0_VM_TRACE=1` as the fallback signal before the flag exists; `probe` checks that flag). Expected outputs are computed here in Python.
Programs: bits alone, buffers alone, both, both with `عدّل` + short functions + `حسب` + `نوع`/enum + `حاول`, and one that ENDS with X027:
a runtime error must not push a program to the interpreter either.
Not tested (the page does not say): `--ذاكرة` / `--تقرير` keeping a program native; wasm.
Usage: mem_native.py [--engines interp,vm] [--self-check]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vm_native as V  # noqa: E402
import acc_common as A  # noqa: E402
from acc_common import main_guard  # noqa: E402

C = A.C


def popcount(n):
    return bin(n).count("1")


BYTES = [(n * 100) & 255 for n in range(1, 9)]
CHECK = 0
for _b in BYTES:
    CHECK ^= _b

BITS = """\
استخدم بتات
عرّف عدد_الآحاد ق
    ليكن ع = 0
    ليكن ك = ق
    طالما ك لا يساوي 0
        ع = ع + (بت_و ك مع 1)
        ك = أزح_يمين ك مع 1
    أرجع ع
اطبع عدد_الآحاد 255
اطبع عدد_الآحاد 1000003
اطبع عدد_الآحاد (لف (-1) إلى "ط16")
ليكن ج = 0
لكل ن من 0 إلى 63
    ج = ج + (بت_و (أزح_يمين 18446744073709551615 مع ن) مع 1)
اطبع ج
اطبع لف 300 إلى "ط8"
اطبع ضيّق 255 إلى "ط8"
اطبع عدد_البتات (أزح_يسار 1 مع 100)
اطبع بت_فرق (بت_أو 12 مع 3) مع (بت_و 12 مع 3)
"""
BITS_OUT = [str(popcount(255)), str(popcount(1000003)), "16", "64", "44", "255", "101", str((12 | 3) ^ (12 & 3))]

MEM = """\
استخدم ذاكرة
ليكن م = احجز 10 من "ط16"
لكل ن من 1 إلى 10
    ضع (ن * ن * 100) في م عند ن
عرّف مجموع_المخزن ب
    ليكن ج = 0
    لكل ع في ب
        ج = ج + ع
    أرجع ج
اطبع مجموع_المخزن م
اطبع عنصر (عدد م) من م
عدّل صفّر ب
    لكل ن من 1 إلى عدد ب
        ضع 0 في ب عند ن
ليكن نسخة = م
صفّر م
اطبع مجموع_المخزن م
اطبع مجموع_المخزن نسخة
عرّف ابنِ
    ليكن ز = احجز 3 من "ص8"
    ضع (-5) في ز عند 2
    أرجع ز
ليكن ز = ابنِ
اطبع عنصر 2 من ز
حرّر نسخة
اطبع عنصر 1 من م
"""
MEM_OUT = [str(sum(n * n * 100 for n in range(1, 11))), "10000", "0", str(sum(n * n * 100 for n in range(1, 11))), "-5", "0"]

BOTH = f"""\
استخدم بتات
استخدم ذاكرة
ليكن م = احجز 8 من "ط8"
لكل ن من 1 إلى 8
    ضع (لف (ن * 100) إلى "ط8") في م عند ن
ليكن ج = 0
لكل ع في م
    ج = بت_فرق ج مع ع
اطبع ج
اطبع عدد_البتات ج
ليكن ص = احجز 4 من "ص16"
ضع (لف 40000 إلى "ص16") في ص عند 1
ضع (ضيّق (-32768) إلى "ص16") في ص عند 4
اطبع عنصر 1 من ص
اطبع عنصر (عدد ص) من ص
"""
BOTH_OUT = [str(CHECK), str(CHECK.bit_length()), str(40000 - 65536), "-32768"]

RICH = """\
استخدم بتات
استخدم ذاكرة
عرّف قسم أ على ب
    إذا ب يساوي 0
        أرجع فشل "القسمة على صفر"
    أرجع نجاح (أ // ب)
نوع خانة له رقم و سعة
نوع وضع_بت إما صفر أو واحد
عدّل املأ_متتالي ب
    لكل ن من 1 إلى عدد ب
        ضع (لف (ن * 37) إلى "ط8") في ب عند ن
عرّف تصنيف ك
    حسب ك
        حالة 0
            أرجع صفر
        وإلا
            أرجع واحد
عرّف ثقل ب
    ليكن ج = 0
    لكل ع في ب
        ج = ج + عدد_البتات ع
    أرجع ج
ليكن م = احجز 6 من "ط8"
املأ_متتالي م
اطبع ثقل م
ليكن مضاعف = ن يعطي أزح_يسار ن مع 1
اطبع مضاعف 21
ليكن خ = خانة له رقم (عنصر 3 من م) و سعة 8
اطبع رقم خ
اطبع تصنيف (بت_و (رقم خ) مع 1)
اطبع تصنيف (بت_و 16 مع 1)
ليكن ر = قسم (عنصر 6 من م) على 5
حسب ر
    حالة نجاح ق
        اطبع "ناتج" و ق
    حالة فشل ن
        اطبع "فشل" و ن
ليكن ف = قسم 1 على 0
اطبع (ف) عند الفشل (0 - 1)
"""
_vals = [(n * 37) & 255 for n in range(1, 7)]
RICH_OUT = [str(sum(v.bit_length() for v in _vals)), "42", str(_vals[2]), "صفر" if (_vals[2] & 1) == 0 else "واحد", "صفر" if (16 & 1) == 0 else "واحد",
            f"ناتج {_vals[5] // 5}", "-1"]

PROGRAMS = [
    ("bits alone", BITS, BITS_OUT, False),
    ("buffers alone", MEM, MEM_OUT, False),
    ("both libraries", BOTH, BOTH_OUT, False),
    ("both libraries with عدّل, short functions, حسب, نوع, enum, حاول", RICH, RICH_OUT, False),
]

ERR_PROG = """\
استخدم بتات
استخدم ذاكرة
ليكن م = احجز 4 من "ط8"
اطبع "قبل"
ضع (بت_و 255 مع 255) في م عند 1
اطبع عنصر 1 من م
ضع (أزح_يسار 1 مع 8) في م عند 2
اطبع "بعد"
"""


def check_error_native(F, engines):
    """a program that ends with X027 stays native on the VM and fails the same way as the interpreter"""
    outs = {}
    if "interp" in engines:
        r = V.run(V.interp_flags(), ERR_PROG)
        outs["interp"] = r
        F.check(r is not None and r[0] != 0 and r[1] == "قبل\n255\n" and "X027" in r[2], "[interp] a program that ends with X027", f"{r}")
    if "vm" in engines:
        r = V.run([*V.vm_flags(), "--vm-report"], ERR_PROG, {"LANG0_VM_TRACE": "1"})
        if r is None:
            F.check(False, "[vm] X027 program", "TIMEOUT")
            return
        rc, out, err = r
        st, why = V.vm_status(err)
        F.check(st == "native", "[vm] a program that ends with X027 stays native (an error does not send it to the interpreter)", f"{st} {why}")
        F.check(rc != 0 and out == "قبل\n255\n" and "X027" in err, "[vm] ... and stops with X027 after printing what came before", f"rc={rc} out={out!r} err={err[:200]!r}")
        if "interp" in outs and outs["interp"]:
            F.check(out == outs["interp"][1], "[vm] the same stdout as the interpreter on the X027 program", f"{out!r} vs {outs['interp'][1]!r}")


def self_check():
    for name, src, want, _ in PROGRAMS:
        assert src.endswith("\n") and want, name
    assert BITS_OUT == ["8", "9", "16", "64", "44", "255", "101", "15"], BITS_OUT
    assert popcount(1000003) == 9 and popcount(255) == 8
    assert MEM_OUT == ["38500", "10000", "0", "38500", "-5", "0"], MEM_OUT
    assert len(BYTES) == 8 and CHECK == BYTES[0] ^ BYTES[1] ^ BYTES[2] ^ BYTES[3] ^ BYTES[4] ^ BYTES[5] ^ BYTES[6] ^ BYTES[7]
    assert BOTH_OUT[2] == "-25536" and BOTH_OUT[3] == "-32768"
    assert _vals == [37, 74, 111, 148, 185, 222] and RICH_OUT == ["44", "42", "111", "واحد", "صفر", "ناتج 44", "-1"], RICH_OUT
    # the last write of ERR_PROG is 1 << 8 = 256, which does not fit an element of ط8
    assert (1 << 8) > 255 and (255 & 255) == 255
    print(f"self-check ok ({len(PROGRAMS) + 1} programs, probe)")
    return 0


def main():
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default="interp,vm")
    ap.add_argument("--self-check", action="store_true")
    a = ap.parse_args()
    if a.self_check:
        return self_check()
    engines = C.parse_engines(a.engines)
    if any(e not in ("interp", "vm") for e in engines):
        raise C.HarnessError("the native check is about the interpreter and the VM only")
    C.require_engines(engines)
    F = C.Failures()
    if "vm" in engines:
        V.probe(F)
    for name, src, want, needs_module in PROGRAMS:
        V.check_program(F, engines, name, src, want, needs_module)
    check_error_native(F, engines)
    return F.report(f"bits and buffers run natively ({','.join(engines)}, {len(PROGRAMS) + 1} programs)")


if __name__ == "__main__":
    main_guard(main)
