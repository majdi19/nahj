#!/usr/bin/env python3
"""Acceptance 1.3: `حاول` at the TOP LEVEL works, and the variables it assigns are visible afterwards like any top-level variable.

Spec (قائمة-القبول §1.3, docs/ref/أخطاء.md): `حاول X` unwraps a `نجاح` and, on a `فشل`, hands the failure to the enclosing function; "outside a
function the failure stops the program". Today a failure there is reported as the error X012 (the success path already works), and the criterion says it must "work". After the fix:
  success  -> the value, the program goes on;
  failure  -> the program STOPS at that statement (nothing after it runs; what was printed before stays), with the failure message shown,
              and never X012.
Assumption (the page does not say what replaces X012): the failure is NOT reported under the error code X012; the tests only require
"the message text appears in stdout+stderr, no X012, no output after the failing statement" (exit code not checked). The old golden `cases/nahw/result_top_fail.*` (X012) must be replaced.
Usage: toplevel_try.py [--engines interp,vm,wasm,py] [--self-check]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from acc_common import case, standard_main, main_guard  # noqa: E402

DIV = ('عرّف قسم أ على ب\n'
       '    إذا ب يساوي 0\n'
       '        أرجع فشل "القسمة على صفر"\n'
       '    أرجع نجاح (أ // ب)\n')
# Page 05: error numbers are stable, and X012 already MEANS "a failure stopped the program at top level" (message + help).
# The author's "never X012" was an assumption made because the list did not say; the list now does (قائمة-القبول 1.3).
NOX = ()
MSG = "القسمة على صفر"


def build_cases():
    C = []

    def ok(name, src, want):
        C.append(case(name, src, want, absent_codes=NOX))

    def stop(name, src, before, msg=MSG):
        C.append(case(name, src, before, stops=True, absent_codes=NOX, contains=(msg,)))

    # ---- success
    ok("success: a نجاح literal", "ليكن ق = حاول نجاح 5\nاطبع ق\n", ["5"])
    ok("success: directly under اطبع", "اطبع حاول نجاح 7\nاطبع \"بعد\"\n", ["7", "بعد"])
    ok("success: a function result", DIV + "ليكن ك = حاول قسم 12 على 4\nاطبع ك\n", ["3"])
    ok("success: inside an expression", DIV + "اطبع (حاول قسم 12 على 4) + 1\n", ["4"])
    ok("success: as an expression statement the value is dropped", DIV + "حاول قسم 4 على 2\nاطبع \"تم\"\n", ["تم"])
    ok("success: a variable holding a نجاح (the error variable case)", "ليكن ي = نجاح 8\nاطبع حاول ي\n", ["8"])
    ok("success: the old golden program with a good value", "اطبع \"قبل\"\nليكن ن = نجاح \"موجود\"\nاطبع حاول ن\nاطبع \"بعد\"\n", ["قبل", "موجود", "بعد"])
    ok("keeps working: عند الفشل beside it", DIV + "ليكن ق = (قسم 1 على 0) عند الفشل 99\nاطبع ق\n", ["99"])

    # ---- failure stops the program, output before it stays, nothing after it runs
    stop("failure: a function returning فشل", DIV + "اطبع \"قبل\"\nليكن م = حاول قسم 3 على 0\nاطبع \"بعد\"\n", ["قبل"])
    stop("failure: directly under اطبع (the old golden)", "اطبع \"قبل\"\nليكن ن = فشل \"الملف غير موجود\"\nاطبع حاول ن\nاطبع \"بعد\"\n", ["قبل"], "الملف غير موجود")
    stop("failure: the error variable holds a فشل", "ليكن خ = فشل \"تعطّل\"\nاطبع \"قبل\"\nليكن ق = حاول خ\nاطبع \"بعد\"\n", ["قبل"], "تعطّل")
    stop("failure: as an expression statement", DIV + "اطبع 1\nحاول قسم 1 على 0\nاطبع 2\n", ["1"])
    stop("failure: inside an expression", DIV + "اطبع 1\nاطبع (حاول قسم 1 على 0) + 1\nاطبع 2\n", ["1"])
    stop("failure: a missing file", "اطبع \"أ\"\nليكن ن = حاول اقرأ \"ما-في.txt\"\nاطبع \"ب\"\n", ["أ"], "ما-في.txt")

    # ---- nested
    ok("nested: حاول of a حاول of wrapped values", "اطبع حاول (حاول (نجاح (نجاح 3)))\n", ["3"])
    nest = DIV + 'عرّف داخلي ن\n    أرجع نجاح (حاول قسم 8 على ن)\n'
    ok("nested: top-level حاول of a function that uses حاول", nest + "ليكن ر = حاول داخلي 4\nاطبع ر\n", ["2"])
    stop("nested: the failure inside the function propagates out of the top-level حاول", nest + "اطبع \"قبل\"\nليكن ر = حاول داخلي 0\nاطبع \"بعد\"\n", ["قبل"])
    two = DIV + 'عرّف أ ن\n    أرجع نجاح (حاول قسم 100 على ن)\nعرّف ب ن\n    أرجع نجاح ((حاول أ ن) + 1)\n'
    ok("nested: three levels, success", two + "اطبع حاول ب 5\n", ["21"])
    stop("nested: three levels, failure at the bottom", two + "اطبع \"قبل\"\nاطبع حاول ب 0\nاطبع \"بعد\"\n", ["قبل"])

    # ---- the variables it assigns are visible after, like the rest of the top level
    ok("visible after: let, then used by later statements", "ليكن أ = حاول نجاح 1\nليكن ب = (حاول نجاح 2) + أ\nأ = حاول نجاح 10\nاطبع أ و ب\n", ["10 3"])
    ok("visible after: from a function body", "ليكن ك = حاول نجاح 7\nعرّف أعطني\n    أرجع ك * 2\nاطبع أعطني\n", ["14"])
    ok("visible after: assigned inside an if block", "ليكن ج = 0\nإذا صح\n    ج = حاول نجاح 5\nاطبع ج\n", ["5"])
    ok("visible after: a constant", "ثابت ث = حاول نجاح 9\nاطبع ث + 1\n", ["10"])
    ok("visible after: many statements later", "ليكن م = حاول نجاح 4\nاطبع 1\nاطبع 2\nإذا م أكبر من 3\n    اطبع م\n", ["1", "2", "4"])

    # ---- in loops
    ok("loop: for, accumulating", DIV + "ليكن مج = 0\nلكل ن من 1 إلى 4\n    مج = مج + (حاول قسم 12 على ن)\nاطبع مج\n", ["25"])
    ok("loop: repeat", DIV + "ليكن ز = 0\nكرر 3 مرات\n    ز = ز + (حاول قسم 6 على 2)\nاطبع ز\n", ["9"])
    ok("loop: while", DIV + "ليكن ن = 1\nليكن ز = 0\nطالما ن أصغر من 4\n    ز = ز + (حاول قسم 6 على ن)\n    ن = ن + 1\nاطبع ز\n", ["11"])
    ok("loop: a list", DIV + "ليكن ل = قائمة 1 و 2 و 3\nلكل ن في ل\n    اطبع حاول قسم 6 على ن\n", ["6", "3", "2"])
    stop("loop: failure in the middle stops everything", DIV + "ليكن ل = قائمة 2 و 1 و 0 و 5\nلكل ن في ل\n    اطبع حاول قسم 12 على ن\n", ["6", "12"])
    stop("loop: failure in a while loop", DIV + "ليكن ن = 2\nطالما ن أكبر من -3\n    اطبع حاول قسم 10 على ن\n    ن = ن - 1\n", ["5", "10"])
    ok("loop: break after a good حاول", DIV + "لكل ن من 1 إلى 5\n    ليكن ق = حاول قسم 10 على ن\n    إذا ق أصغر من 4\n        توقف\n    اطبع ق\n", ["10", "5"])

    # ---- within a function too (this part already works: the failure goes to the caller, the program goes on)
    fn = DIV + "عرّف غلاف ن\n    أرجع حاول قسم 8 على ن\n"
    ok("function: success", fn + "اطبع غلاف 4\n", ["2"])
    ok("function: failure is returned, the caller goes on", fn + "اطبع غلاف 0\nاطبع \"بعد\"\n", ['فشل "القسمة على صفر"', "بعد"])
    ok("function: the caller keeps the result", fn + "ليكن ن = غلاف 0\nاطبع نجح ن\nاطبع \"بعد\"\n", ["خطأ", "بعد"])
    ok("function: عند الفشل on the call", fn + "اطبع (غلاف 0) عند الفشل 77\n", ["77"])
    ok("function and top level together", fn + "ليكن ك = حاول نجاح 3\nاطبع غلاف 4 + ك\n", ["5"])
    return C


if __name__ == "__main__":
    main_guard(lambda: standard_main("`حاول` بالمستوى الأعلى (1.3)", build_cases))
