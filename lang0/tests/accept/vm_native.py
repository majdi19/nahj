#!/usr/bin/env python3
"""Acceptance 3.2: `نوع`, enums, `حسب`, short functions, `حاول`, `عدّل` and `استخدم` (a Nahj module and a native library) run NATIVELY on the
bytecode VM: a program with all of them does not fall back to the tree interpreter, and gives the same output on both.

How a native run is detected (from OUTSIDE the process, nothing here uses the Rust API):
  * today the only signal is `LANG0_VM_TRACE=1`, which makes a fallback print `[vm] fallback to the tree interpreter: REASON` on stderr
    (src/interp/mod.rs). Native = that line is absent. That alone could pass vacuously if the trace were removed, so:
  * MINIMAL CLI SURFACE TO ADD (specified here, required by `probe`): `lang0 --vm --vm-report FILE` runs FILE as usual and, after the
    run, prints ONE line on stderr: `native` when the VM ran the program, or `fallback: REASON` when the tree interpreter did. With
    `--json` it is not mixed into the JSON line (separate line before it). Once the flag exists every per-construct check requires the
    positive `native` line; before it exists the checks use the trace line and the `probe` check fails (on purpose, until it is built).
Expected outputs are written by hand from the language spec (and Python for the arithmetic). The interpreter run is a second check:
VM stdout must equal both the expected text and the interpreter's stdout.
Usage: vm_native.py [--engines interp,vm] [--self-check]   (wasm and py are out of scope of 3.2)
"""

import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import acc_common as A  # noqa: E402
from acc_common import main_guard  # noqa: E402

C = A.C

DIV = ('عرّف قسم أ على ب\n'
       '    إذا ب يساوي 0\n'
       '        أرجع فشل "القسمة على صفر"\n'
       '    أرجع نجاح (أ // ب)\n')

MODULE_NAME = "أدواتي"
MODULE_SRC = ('عرّف ضعف ن\n    أرجع ن * 2\n'
              'عرّف مجموع_مربعات ل\n    ليكن ج = 0\n    لكل ع في ل\n        ج = ج + ع * ع\n    أرجع ج\n'
              'ثابت نسبة = 3\n')

# --------------------------------------------------------------------------------------------- one program per construct
STRUCT = """\
نوع مكان له س و ص
    عرّف مجموع
        أرجع س المكان + ص المكان
    عرّف بعد_مربع
        أرجع (س المكان * س المكان) + (ص المكان * ص المكان)
    عدّل انقل
        س المكان = س المكان + 1
ليكن ن = مكان له س 3 و ص 4
اطبع مجموع ن
اطبع بعد_مربع ن
اطبع س ن
انقل ن
انقل ن
اطبع س ن
ليكن م = قائمة
    مكان له س 1 و ص 2
    مكان له س 5 و ص 6
ليكن ج = 0
لكل ق في م
    ج = ج + مجموع ق
اطبع ج
ن = مكان له س 10 و ص 20
اطبع ن
ن.ص = 0
"""
# (the last line is not valid on purpose? no: keep the program valid) -> replaced below
STRUCT = STRUCT.replace("ن.ص = 0\n", "ص ن = 21\nاطبع ن\n")
STRUCT_OUT = ["7", "25", "3", "5", "14", "مكان له س 10 و ص 20", "مكان له س 10 و ص 21"]

ENUM = """\
نوع لون إما أحمر أو أخضر أو أزرق
نوع شكل إما دائرة لها نق أو مستطيل له ع و ط أو نقطة_فقط
ليكن ل = أحمر
اطبع ل
اطبع ل يساوي أحمر
اطبع ل يساوي أخضر
ليكن ش = دائرة لها نق 2
اطبع ش
اطبع نق ش
ليكن ق = قائمة
    مستطيل له ع 3 و ط 4
    نقطة_فقط
    دائرة لها نق 7
اطبع عدد ق
لكل ع في ق
    اطبع ع
ليكن ز = أزرق
ز = أخضر
اطبع ز
"""
ENUM_OUT = ["أحمر", "صح", "خطأ", "دائرة لها نق 2", "2", "3", "مستطيل له ع 3 و ط 4", "نقطة_فقط", "دائرة لها نق 7", "أخضر"]

MATCH = """\
نوع شكل إما دائرة لها نق أو مربع له ضلع أو نقطة_فقط
عرّف عدد_كلمة ن
    حسب ن
        حالة 0
            أرجع "صفر"
        حالة 1
            أرجع "واحد"
        حالة 2
            أرجع "اثنان"
        وإلا
            أرجع "كثير"
عرّف مساحة ش
    حسب ش
        حالة دائرة
            أرجع 3 * نق ش * نق ش
        حالة مربع
            أرجع ضلع ش * ضلع ش
        حالة نقطة_فقط
            أرجع 0
عرّف رد س
    حسب س
        حالة "نعم"
            أرجع 1
        حالة "لا"
            أرجع 0
        حالة صح
            أرجع 11
        حالة خطأ
            أرجع 10
        وإلا
            أرجع 99
لكل ن في قائمة 0 و 1 و 2 و 7
    اطبع عدد_كلمة ن
اطبع مساحة (دائرة لها نق 2)
اطبع مساحة (مربع له ضلع 5)
اطبع مساحة نقطة_فقط
اطبع رد "نعم"
اطبع رد "لا"
اطبع رد صح
اطبع رد خطأ
اطبع رد "ربما"
""" + DIV + """\
ليكن ن = قسم 7 على 2
حسب ن
    حالة نجاح ق
        اطبع "ناتج" و ق
    حالة فشل ر
        اطبع "فشل" و ر
ليكن م = قسم 7 على 0
حسب م
    حالة نجاح ق
        اطبع "ناتج" و ق
    حالة فشل ر
        اطبع "فشل" و ر
ليكن ف = لا شيء
حسب ف
    حالة لا شيء
        اطبع "لا شيء"
    وإلا
        اطبع "غيره"
"""
MATCH_OUT = ["صفر", "واحد", "اثنان", "كثير", "12", "25", "0", "1", "0", "11", "10", "99", "ناتج 3", 'فشل القسمة على صفر', "لا شيء"]

SHORT = """\
ليكن ض = ن يعطي ن * 2
اطبع ض 4
اطبع طبّق ض على (قائمة 1 و 2 و 3)
عرّف جامع ك
    أرجع ن يعطي ن + ك
ليكن ز5 = جامع 5
اطبع ز5 10
ليكن ز7 = جامع 7
اطبع ز7 10
عرّف ثلاثي ن
    أرجع ن * 3
اطبع طبّق ثلاثي على (قائمة 1 و 2)
عرّف خارجي ن
    عرّف داخلي م
        أرجع م + 1
    أرجع داخلي (ن * 2)
اطبع خارجي 5
عرّف مضروب ن
    إذا ن أصغر من 2 فأرجع 1
    أرجع ن * مضروب (ن - 1)
اطبع مضروب 5
عرّف سلام
    أرجع "سلام"
اطبع سلام
عرّف جمع أ مع ب = 10
    أرجع أ + ب
اطبع جمع 1
اطبع جمع 1 مع 2
"""
SHORT_OUT = ["8", "[2، 4، 6]", "15", "17", "[3، 6]", "11", "120", "سلام", "11", "3"]

TRY = DIV + """\
عرّف تجربة ن على ك
    ليكن أ = حاول قسم ن على ك
    ليكن ب = حاول قسم أ على 3
    أرجع نجاح (ب + 1)
اطبع تجربة 12 على 2
اطبع تجربة 12 على 0
اطبع (تجربة 12 على 0) عند الفشل (0 - 1)
اطبع نجح (تجربة 36 على 2)
اطبع نجح (تجربة 36 على 0)
عرّف غلاف ن
    أرجع حاول قسم 100 على ن
اطبع غلاف 5
اطبع غلاف 0
ليكن مج = 0
لكل ن في قائمة 1 و 2 و 0 و 4
    مج = مج + ((قسم 100 على ن) عند الفشل 1000)
اطبع مج
"""
TRY_OUT = ["نجاح 3", 'فشل "القسمة على صفر"', "-1", "صح", "خطأ", "20", 'فشل "القسمة على صفر"', "1175"]

MUT = """\
عدّل ضاعف س
    س = س * 2
عدّل زد س مع ك
    س = س + ك
عدّل أضف_مرتين ل مع ع
    أضف ع إلى ل
    أضف ع إلى ل
ليكن رصيد = 5
ضاعف رصيد
ضاعف رصيد
اطبع رصيد
زد رصيد مع 7
اطبع رصيد
ليكن ق = قائمة 1 و 2
أضف_مرتين ق مع 9
اطبع ق
كرر 3 مرات
    ضاعف رصيد
اطبع رصيد
نوع كيس له كمية
ليكن ك = كيس له كمية 4
ضاعف كمية ك
اطبع ك
"""
MUT_OUT = ["20", "27", "[1، 2، 9، 9]", "216", "كيس له كمية 8"]

USE_NAHJ = ("استخدم " + MODULE_NAME + "\n"
            "اطبع ضعف 21\n"
            "اطبع مجموع_مربعات (قائمة 1 و 2 و 3)\n"
            "ليكن ث = ضعف 4\nاطبع ث\n"
            "اطبع نسبة\n"
            "ليكن ل = قائمة 1 و 2\n"
            "اطبع طبّق ضعف على ل\n")
USE_NAHJ_OUT = ["42", "14", "8", "3", "[2، 4]"]

USE_NATIVE = ("استخدم رياضيات\n"
              "اطبع (مضروب 10 من رياضيات)\n"
              "اطبع (قاسم 12 مع 18 من رياضيات)\n"
              "اطبع (وتر 3 مع 4 من رياضيات)\n"
              "اطبع (جذرصحيح 99 من رياضيات)\n"
              "اطبع (توافيق 10 مع 3 من رياضيات)\n"
              "استخدم إحصاء\n"
              "اطبع (وسيط (قائمة 1 و 2 و 3 و 4) من إحصاء)\n"
              "اطبع (متوسط (قائمة 2 و 4 و 9) من إحصاء)\n")
import math  # noqa: E402
import statistics  # noqa: E402

USE_NATIVE_OUT = [str(math.factorial(10)), str(math.gcd(12, 18)), C.show_float(math.hypot(3, 4)), str(math.isqrt(99)), str(math.comb(10, 3)),
                  C.show(statistics.median([1, 2, 3, 4])), C.show(statistics.mean([2, 4, 9]))]

# --------------------------------------------------------------------------------------------- the program with all of them
ALL = ("استخدم " + MODULE_NAME + "\nاستخدم رياضيات\n" + DIV + """\
نوع حساب له رصيد و اسم
    عرّف غني
        أرجع رصيد الحساب أكبر من 100
    عدّل أودع
        رصيد الحساب = رصيد الحساب + 50
نوع حدث إما إيداع له مبلغ أو سحب له مبلغ أو إغلاق
عدّل طبّق_حدث ح مع هـ
    حسب هـ
        حالة إيداع
            رصيد ح = رصيد ح + مبلغ هـ
        حالة سحب
            رصيد ح = رصيد ح - مبلغ هـ
        حالة إغلاق
            رصيد ح = 0
عرّف نسبة_من ا على ب
    ليكن ن = حاول قسم (ا * 100) على ب
    أرجع نجاح ن
ليكن ح = حساب له رصيد 80 و اسم "سلمى"
أودع ح
اطبع رصيد ح
اطبع غني ح
لكل هـ في قائمة (إيداع له مبلغ 20) و (سحب له مبلغ 30) و إغلاق و (إيداع له مبلغ 5)
    طبّق_حدث ح مع هـ
    اطبع رصيد ح
ليكن مضاعف = ن يعطي ضعف ن
اطبع طبّق مضاعف على (قائمة 1 و 2 و 3)
اطبع نسبة_من 1 على 4
اطبع نسبة_من 1 على 0
اطبع (نسبة_من 3 على 0) عند الفشل (0 - 1)
اطبع (مضروب 6 من رياضيات)
اطبع مجموع_مربعات (قائمة 1 و 2 و 3)
اطبع ح
""")
ALL_OUT = ["130", "صح", "150", "120", "0", "5", "[2، 4، 6]", "نجاح 25", 'فشل "القسمة على صفر"', "-1", "720", "14",
           "حساب له رصيد 5 و اسم \"سلمى\""]

PROGRAMS = [
    ("نوع (struct with methods and a عدّل method)", STRUCT, STRUCT_OUT, False),
    ("enum", ENUM, ENUM_OUT, False),
    ("حسب with patterns", MATCH, MATCH_OUT, False),
    ("short functions (lambdas, closures, nested, one-line, defaults)", SHORT, SHORT_OUT, False),
    ("حاول inside functions", TRY, TRY_OUT, False),
    ("عدّل", MUT, MUT_OUT, False),
    ("استخدم of a Nahj module", USE_NAHJ, USE_NAHJ_OUT, True),
    ("استخدم of a native library", USE_NATIVE, USE_NATIVE_OUT, False),
    ("all of them in one program", ALL, ALL_OUT, True),
]


# --------------------------------------------------------------------------------------------- running
def write_module():
    for ext in ("l0", "nahj"):  # the module is found by the configured extension; both spellings are harmless
        (C.WORK / f"{MODULE_NAME}.{ext}").write_text(MODULE_SRC, encoding="utf-8", newline="\n")


def run(flags, src, extra_env=None, timeout=120):
    exe = str(C.find_bin())
    f = C._write_src(src)
    env = dict(os.environ)
    env.update(extra_env or {})
    try:
        p = subprocess.run([exe, *flags, str(f)], capture_output=True, timeout=timeout, cwd=str(C.WORK), env=env)
    except subprocess.TimeoutExpired:
        return None
    return p.returncode, C._norm(p.stdout), C._norm(p.stderr)


def vm_status(stderr):
    """('native', '') | ('fallback', reason) | ('unknown', '') from the explicit report line or the trace line."""
    for ln in stderr.splitlines():
        s = ln.strip()
        if s == "native":
            return "native", ""
        if s.startswith("fallback:"):
            return "fallback", s[len("fallback:"):].strip()
        if s.startswith("[vm] fallback"):
            return "fallback", s.split(":", 1)[-1].strip()
    return "unknown", ""


def vm_flags():
    return C.split_flags("A1_VM_FLAGS", "--vm")


def interp_flags():
    return C.split_flags("A1_INTERP_FLAGS", "--interp")


def probe(F):
    """The explicit report exists: `--vm-report` prints `native` for a trivial program and `fallback: ...` for one the VM does not take.
    The second half needs a program outside the VM subset: a top-level name declared twice (an undefined name used to be one; since
    A2 step 3 the VM runs it and raises the X001 itself)."""
    r = run([*vm_flags(), "--vm-report"], "اطبع 1\n")
    ok = r is not None and r[0] == 0 and r[1] == "1\n" and [ln.strip() for ln in r[2].splitlines() if ln.strip()] == ["native"]
    F.check(ok, "probe: `--vm --vm-report` on `اطبع 1` prints `1` on stdout and exactly `native` on stderr", f"{r}")
    r = run([*vm_flags(), "--vm-report"], "ليكن س = 1\nليكن س = 2\nاطبع س\n")
    st = vm_status(r[2]) if r else ("unknown", "")
    F.check(r is not None and r[0] == 0 and r[1] == "2\n" and st[0] == "fallback" and st[1] != "", "probe: a program outside the subset prints `fallback: REASON` (and still runs)", f"{r}")


def check_program(F, engines, name, src, want, needs_module):
    if needs_module:
        write_module()
    want_text = "\n".join(want) + "\n"
    out_interp = None
    if "interp" in engines:
        r = run(interp_flags(), src)
        ok = r is not None and r[0] == 0 and r[1] == want_text
        F.check(ok, f"[interp] {name}: output", f"{r and (r[0], r[1][:300], r[2][:300])}\nwant {want_text[:300]!r}")
        out_interp = r[1] if r else None
    if "vm" in engines:
        r = run([*vm_flags(), "--vm-report"], src, {"LANG0_VM_TRACE": "1"})
        if r is None:
            F.check(False, f"[vm] {name}", "TIMEOUT")
            return
        rc, out, err = r
        has_report = any(ln.strip() == "native" or ln.strip().startswith("fallback:") for ln in err.splitlines())
        if not has_report:  # the flag is not built yet: run again the way that works today (the trace line only)
            r = run(vm_flags(), src, {"LANG0_VM_TRACE": "1"})
            rc, out, err = r if r else (None, "", "TIMEOUT")
        status, why = vm_status(err)
        F.check(status != "fallback", f"[vm] {name}: runs natively (no fallback to the interpreter)", f"fallback reason: {why}")
        F.check(rc == 0 and out == want_text, f"[vm] {name}: output", f"rc={rc} out={out[:300]!r}\nwant {want_text[:300]!r} err={err[:200]!r}")
        if out_interp is not None:
            F.check(out == out_interp, f"[vm] {name}: same output as the interpreter", f"vm={out[:200]!r}\ninterp={out_interp[:200]!r}")


def self_check():
    for name, src, want, _ in PROGRAMS:
        assert src.endswith("\n") and want, name
    assert vm_status("native\n") == ("native", "")
    assert vm_status("fallback: x y\n") == ("fallback", "x y")
    assert vm_status("[vm] fallback to the tree interpreter: بسبب\n") == ("fallback", "بسبب")
    assert vm_status("") == ("unknown", "")
    assert USE_NATIVE_OUT[2] == "5.0" and USE_NATIVE_OUT[5] == "2.5"
    print(f"self-check ok ({len(PROGRAMS)} programs)")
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
        raise C.HarnessError("3.2 is about the interpreter and the VM only")
    C.require_engines(engines)
    F = C.Failures()
    if "vm" in engines:
        probe(F)
    for name, src, want, needs_module in PROGRAMS:
        check_program(F, engines, name, src, want, needs_module)
    return F.report(f"native VM for the constructs (3.2) ({','.join(engines)}, {len(PROGRAMS)} programs)")


if __name__ == "__main__":
    main_guard(main)
