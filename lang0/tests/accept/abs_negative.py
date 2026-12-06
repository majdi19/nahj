#!/usr/bin/env python3
"""Acceptance 1.1: `مطلق -3` is a CALL with the argument -3; `س -3` for a variable stays a subtraction.

The rule (قائمة-القبول §1.1): a KNOWN function name (builtin or user function, not shadowed by a variable/parameter and not an `ال`
name) followed by a `-` that is stuck to the number and separated from the name = an argument. Everything else is subtraction.
Gap item 2 of المرحلة-أ: `-3` is a written number (a negative sign in front of a literal); Arabic-Indic digits too.
Every expected value is hand-computed from the rule. Usage: abs_negative.py [--engines interp,vm,wasm,py] [--self-check]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from acc_common import case, standard_main, main_guard  # noqa: E402

SQ = "عرّف مربع ن\n    أرجع ن * ن\n"
ADD = "عرّف جمع أ مع ب\n    أرجع أ + ب\n"
STUDENT = "نوع طالب له اسم و علامة\nليكن الطالب = طالب له اسم \"سامي\" و علامة 70\n"


def build_cases():
    P = []  # positives: a call with argument -3
    S = []  # negatives: stay subtraction

    def pos(name, src, want):
        P.append(case("call: " + name, src, want))

    def sub(name, src, want):
        S.append(case("subtraction: " + name, src, want))

    # ---- after اطبع, in let, as argument, nested, in conditions, builtins
    pos("اطبع مطلق -3", "اطبع مطلق -3\n", ["3"])
    pos("Arabic-Indic digit مطلق -٣", "اطبع مطلق -٣\n", ["3"])
    pos("a decimal مطلق -3.5", "اطبع مطلق -3.5\n", ["3.5"])
    pos("a decimal مطلق -0.5", "اطبع مطلق -0.5\n", ["0.5"])
    pos("in let", "ليكن س = مطلق -3\nاطبع س\n", ["3"])
    pos("assignment", "ليكن س = 0\nس = مطلق -3\nاطبع س\n", ["3"])
    pos("nested مطلق مطلق -3", "اطبع مطلق مطلق -3\n", ["3"])
    pos("nested with parentheses", "اطبع مطلق (مطلق -3)\n", ["3"])
    pos("two calls in a sum", "اطبع (مطلق (0 - 7)) + (مطلق -2)\n", ["9"])
    pos("then + 1 (application binds tighter)", "اطبع مطلق -3 + 1\n", ["4"])
    pos("then * 2", "اطبع مطلق -3 * 2\n", ["6"])
    pos("10 - مطلق -3", "اطبع 10 - مطلق -3\n", ["7"])
    pos("مطلق -3 - 1", "اطبع مطلق -3 - 1\n", ["2"])
    pos("two items, one line", "اطبع مطلق -3 و مطلق -4\n", ["3 4"])
    pos("inside a string interpolation", "اطبع \"القيمة {مطلق -3}\"\n", ["القيمة 3"])
    pos("inside a list literal", "اطبع قائمة مطلق -3 و مطلق -4\n", ["[3، 4]"])
    pos("as the argument of a user function", SQ + "اطبع مربع (مطلق -3)\n", ["9"])
    pos("returned from a function", "عرّف ف\n    أرجع مطلق -3\nاطبع ف\n", ["3"])
    pos("in an if condition", "إذا مطلق -3 يساوي 3\n    اطبع \"نعم\"\nوإلا\n    اطبع \"لا\"\n", ["نعم"])
    pos("on the right of a comparison in a while", "ليكن ن = 0\nطالما ن أصغر من مطلق -3\n    ن = ن + 1\nاطبع ن\n", ["3"])
    pos("as a loop bound", "لكل ن من 1 إلى مطلق -3\n    اطبع ن\n", ["1", "2", "3"])
    pos("as a repeat count", "كرر مطلق -2 مرات\n    اطبع \"ا\"\n", ["ا", "ا"])
    pos("in a condition joined with و", "إذا مطلق -3 يساوي 3 و مطلق -4 يساوي 4\n    اطبع \"كلاهما\"\n", ["كلاهما"])
    # builtins with other names
    pos("عشري -3", "اطبع عشري -3\n", ["-3.0"])
    pos("نص -5", "اطبع نص -5\n", ["-5"])
    pos("طول (نص -123)", "اطبع طول (نص -123)\n", ["4"])
    pos("تقريب -2.567 إلى 2 (a builtin with a preposition)", "اطبع تقريب -2.567 إلى 2\n", ["-2.57"])
    # user functions
    pos("user function: مربع -3", SQ + "اطبع مربع -3\n", ["9"])
    pos("user function with a preposition: جمع -3 مع -4", ADD + "اطبع جمع -3 مع -4\n", ["-7"])
    pos("user function nested in a builtin", SQ + "اطبع مطلق مربع -3\n", ["9"])
    pos("user function inside a condition", SQ + "إذا مربع -3 يساوي 9\n    اطبع \"تسعة\"\n", ["تسعة"])
    pos("a user function that shadows the builtin name", "عرّف مطلق ن\n    أرجع 100\nاطبع مطلق -3\n", ["100"])
    pos("user function called in its own body", "عرّف نزول ن\n    إذا ن أصغر من 0\n        أرجع 0\n    أرجع ن + نزول -1 + 1\nاطبع نزول 2\n", ["3"])

    # a parameter or a local shadows the name inside its definition only
    pos("a parameter of another function", SQ + "عرّف ثاني مربع\n    أرجع مربع\nاطبع مربع -3\n", ["9"])
    pos("a local of another function", SQ + "عرّف ثاني ن\n    ليكن مربع = ن\n    أرجع مربع -1\nاطبع مربع -3\nاطبع ثاني 5\n", ["9", "4"])
    pos("a parameter named مطلق, then the builtin outside", "عرّف ف مطلق\n    أرجع مطلق -3\nاطبع مطلق -3\nاطبع ف 10\n", ["3", "7"])

    # ---- negatives: must stay subtraction
    base = "ليكن س = 10\n"
    sub("a variable س -3", base + "اطبع س -3\n", ["7"])
    sub("a variable س - 3", base + "اطبع س - 3\n", ["7"])
    sub("a variable س-3", base + "اطبع س-3\n", ["7"])
    sub("a parenthesised variable (س) -3", base + "اطبع (س) -3\n", ["7"])
    sub("the one-letter name أ - 3", "ليكن أ = 5\nاطبع أ - 3\n", ["2"])
    sub("أ -3", "ليكن أ = 5\nاطبع أ -3\n", ["2"])
    sub("أ-3", "ليكن أ = 5\nاطبع أ-3\n", ["2"])
    sub("(أ) -3", "ليكن أ = 5\nاطبع (أ) -3\n", ["2"])
    sub("a number then -3", "اطبع 10 -3\n", ["7"])
    sub("a number then -3 without spaces", "اطبع 10-3\n", ["7"])
    sub("a closing parenthesis then -1", "اطبع (2 + 3) -1\n", ["4"])
    sub("an ال name: الرقم -3", "ليكن الرقم = 5\nاطبع الرقم -3\n", ["2"])
    sub("a variable that shadows مطلق", "ليكن مطلق = 10\nاطبع مطلق -3\n", ["7"])
    sub("a variable that shadows عدد", "ليكن عدد = 10\nاطبع عدد -3\n", ["7"])
    sub("a variable that shadows طول", "ليكن طول = 8\nاطبع طول -3\n", ["5"])
    sub("a parameter that shadows مطلق", "عرّف ف مطلق\n    أرجع مطلق -3\nاطبع ف 10\n", ["7"])
    sub("a lambda parameter", "ليكن ح = ن يعطي ن -3\nاطبع ح 10\n", ["7"])
    sub("a field read then -3", STUDENT + "اطبع علامة الطالب -3\n", ["67"])
    sub("a loop variable", "لكل ن من 5 إلى 5\n    اطبع ن -3\n", ["2"])
    sub("in a condition", base + "إذا س -3 يساوي 7\n    اطبع \"سبعة\"\n", ["سبعة"])
    sub("as a function argument, with parentheses", SQ + base + "اطبع مربع (س -3)\n", ["49"])
    return P + S


if __name__ == "__main__":
    main_guard(lambda: standard_main("`مطلق -3` (1.1)", build_cases))
