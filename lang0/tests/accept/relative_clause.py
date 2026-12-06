#!/usr/bin/env python3
"""Acceptance 1.2: `التي` with two and three conditions (`و` / `أو` / negation / precedence), with fields and with calls.

Forms (قائمة-القبول §1.2, SYNTAX.md item 11): `X التي COND`, COND = a comparison phrase applied to the element, or a NAME (a predicate:
a user function, a method, or a boolean field of the element). New: `X التي C1 و C2 [و C3 ...]` and `أو`, with `و` binding tighter than
`أو` (the same precedence as in an `إذا`), and `ليس` negating one condition. The expected lists are computed here with Python.
Assumptions (the page does not say): (1) in a `اطبع` line, `و` followed by a COMPARISON phrase continues the clause, while `و` followed by
anything else is still the item separator; a NAME after `و` is only tested inside parentheses or a `ليكن` (there it is ambiguous
with an item); (2) `ليس NAME` negates a predicate name.
Usage: relative_clause.py [--engines interp,vm,wasm,py] [--self-check]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from acc_common import case, standard_main, main_guard  # noqa: E402

N = list(range(1, 10))
HEAD = "ليكن الأرقام = قائمة 1 و 2 و 3 و 4 و 5 و 6 و 7 و 8 و 9\n"
EVEN = "عرّف زوجي ن\n    أرجع ن % 2 يساوي 0\n"
BIG = "عرّف كبير ن\n    أرجع ن أكبر من 5\n"


def fl(xs):
    return "[" + "، ".join(str(x) for x in xs) + "]"


def fs(xs):
    return "[" + "، ".join('"' + x + '"' for x in xs) + "]"


def build_cases():
    C = []

    def add(name, body, want, pre=HEAD):
        C.append(case(name, pre + body, want))

    even = lambda n: n % 2 == 0  # noqa: E731
    big = lambda n: n > 5  # noqa: E731

    # ---- the single-condition forms keep working (they are NOT failing today)
    add("one condition, comparison", "اطبع (الأرقام التي أكبر من 3)\n", [fl(x for x in N if x > 3)])
    add("one condition, negated phrase", "اطبع (الأرقام التي ليس أقل من 4)\n", [fl(x for x in N if not x < 4)])
    add("one condition, a predicate function", EVEN + "اطبع الأرقام التي زوجي\n", [fl(x for x in N if even(x))])
    add("an item separator that is not a condition is still an item",
        "اطبع عدد الأرقام التي أكبر من 3 و عدد الأرقام\n", ["6 9"])
    add("two filtered items in one اطبع", "اطبع الأرقام التي أكبر من 7 و الأرقام التي أصغر من 3\n", [fl([8, 9]) + " " + fl([1, 2])])

    # ---- two conditions
    add("two comparisons with و (let)", "ليكن م = الأرقام التي أكبر من 3 و أصغر من 8\nاطبع م\n", [fl(x for x in N if 3 < x < 8)])
    add("two comparisons with و (parenthesised اطبع)", "اطبع (الأرقام التي أكبر من 3 و أصغر من 8)\n", [fl(x for x in N if 3 < x < 8)])
    add("two comparisons with و (bare اطبع, comparison phrase after و)", "اطبع الأرقام التي أكبر من 3 و أصغر من 8\n", [fl(x for x in N if 3 < x < 8)])
    add("two comparisons with أو (bare اطبع)", "اطبع الأرقام التي أصغر من 3 أو أكبر من 8\n", [fl(x for x in N if x < 3 or x > 8)])
    add("two comparisons with أو (let)", "ليكن م = الأرقام التي أصغر من 3 أو أكبر من 8\nاطبع م\n", [fl(x for x in N if x < 3 or x > 8)])
    add("the longer comparison words", "اطبع (الأرقام التي لا تقل عن 3 و لا تزيد عن 5)\n", [fl(x for x in N if 3 <= x <= 5)])
    add("the spelling اللتي", "اطبع (الأرقام اللتي أكبر من 3 و أصغر من 6)\n", [fl(x for x in N if 3 < x < 6)])
    add("equality words", "اطبع (الأرقام التي تساوي 2 أو تساوي 4)\n", [fl(x for x in N if x in (2, 4))])
    add("strings: two equalities with أو", 'ليكن الأسماء = قائمة "أ" و "ب" و "ج"\nاطبع (الأسماء التي تساوي "أ" أو تساوي "ج")\n', [fs(["أ", "ج"])], pre="")
    add("strings: لا تساوي و لا تساوي", 'ليكن الأسماء = قائمة "أ" و "ب" و "ج"\nاطبع (الأسماء التي لا تساوي "أ" و لا تساوي "ج")\n', [fs(["ب"])], pre="")

    # ---- three conditions
    add("three with و", "ليكن م = الأرقام التي أكبر من 2 و أصغر من 9 و لا تساوي 5\nاطبع م\n", [fl(x for x in N if 2 < x < 9 and x != 5)])
    add("three with و (bare اطبع)", "اطبع الأرقام التي أكبر من 2 و أصغر من 9 و لا تساوي 5\n", [fl(x for x in N if 2 < x < 9 and x != 5)])
    add("three with أو", "ليكن م = الأرقام التي تساوي 1 أو تساوي 5 أو تساوي 9\nاطبع م\n", [fl([1, 5, 9])])
    add("three with أو (bare اطبع)", "اطبع الأرقام التي تساوي 1 أو تساوي 5 أو تساوي 9\n", [fl([1, 5, 9])])
    add("four with و", "ليكن م = الأرقام التي أكبر من 1 و أصغر من 9 و لا تساوي 4 و لا تساوي 6\nاطبع م\n",
        [fl(x for x in N if 1 < x < 9 and x not in (4, 6))])

    # ---- precedence: و binds tighter than أو (as in an إذا)
    add("precedence: أكبر من 7 أو أكبر من 2 و أصغر من 4", "ليكن م = الأرقام التي أكبر من 7 أو أكبر من 2 و أصغر من 4\nاطبع م\n",
        [fl(x for x in N if x > 7 or (x > 2 and x < 4))])
    add("precedence: أصغر من 3 و أكبر من 7 أو تساوي 5", "ليكن م = الأرقام التي أصغر من 3 و أكبر من 7 أو تساوي 5\nاطبع م\n",
        [fl(x for x in N if (x < 3 and x > 7) or x == 5)])
    add("precedence (bare اطبع)", "اطبع الأرقام التي أكبر من 7 أو أكبر من 2 و أصغر من 4\n", [fl(x for x in N if x > 7 or (x > 2 and x < 4))])

    # ---- negation
    add("negation of a phrase then و", "ليكن م = الأرقام التي ليس أقل من 4 و أصغر من 7\nاطبع م\n", [fl(x for x in N if not x < 4 and x < 7)])
    add("و then a negated phrase", "ليكن م = الأرقام التي أصغر من 7 و ليس أقل من 4\nاطبع م\n", [fl(x for x in N if x < 7 and not x < 4)])
    add("negation of a predicate name", EVEN + "ليكن م = الأرقام التي ليس زوجي\nاطبع م\n", [fl(x for x in N if not even(x))])
    add("a comparison and a negated predicate", EVEN + "ليكن م = الأرقام التي أكبر من 3 و ليس زوجي\nاطبع م\n", [fl(x for x in N if x > 3 and not even(x))])
    add("a negated predicate or a comparison", EVEN + "ليكن م = الأرقام التي ليس زوجي أو أكبر من 7\nاطبع م\n", [fl(x for x in N if not even(x) or x > 7)])

    # ---- calls: predicate functions
    add("a predicate name then a comparison", EVEN + "ليكن م = الأرقام التي زوجي و أكبر من 4\nاطبع م\n", [fl(x for x in N if even(x) and x > 4)])
    add("a comparison then a predicate name", EVEN + "ليكن م = الأرقام التي أكبر من 4 و زوجي\nاطبع م\n", [fl(x for x in N if x > 4 and even(x))])
    add("two predicate names with و", EVEN + BIG + "ليكن م = الأرقام التي زوجي و كبير\nاطبع م\n", [fl(x for x in N if even(x) and big(x))])
    add("two predicate names with أو", EVEN + BIG + "ليكن م = الأرقام التي زوجي أو كبير\nاطبع م\n", [fl(x for x in N if even(x) or big(x))])
    add("three: predicate, predicate, comparison", EVEN + BIG + "ليكن م = الأرقام التي زوجي و كبير و أصغر من 8\nاطبع م\n",
        [fl(x for x in N if even(x) and big(x) and x < 8)])
    add("predicate names inside parentheses", EVEN + BIG + "اطبع (الأرقام التي زوجي و كبير)\n", [fl(x for x in N if even(x) and big(x))])

    # ---- the filtered list used by other words
    add("عدد of a two-condition filter", "اطبع عدد (الأرقام التي أكبر من 3 و أصغر من 8)\n", [str(len([x for x in N if 3 < x < 8]))])
    add("عدد of a two-condition filter (no parentheses)", "اطبع عدد الأرقام التي أكبر من 3 و أصغر من 8\n", [str(len([x for x in N if 3 < x < 8]))])
    add("مجموع of a two-condition filter", "ليكن ج = مجموع الأرقام التي أكبر من 3 و أصغر من 8\nاطبع ج\n", [str(sum(x for x in N if 3 < x < 8))])
    add("مجموع with أو", "ليكن ج = مجموع الأرقام التي أصغر من 3 أو أكبر من 8\nاطبع ج\n", [str(sum(x for x in N if x < 3 or x > 8))])
    add("in a condition", "إذا عدد الأرقام التي أكبر من 3 و أصغر من 8 يساوي 4\n    اطبع \"أربعة\"\nوإلا\n    اطبع \"غير ذلك\"\n", ["أربعة"])
    add("as a loop source", "لكل ن في الأرقام التي أكبر من 3 و أصغر من 6\n    اطبع ن\n", ["4", "5"])
    add("a user function applied to the filter", "عرّف مربعات ق\n    أرجع طبّق (س يعطي س * س) على ق\nاطبع مربعات (الأرقام التي أكبر من 6 و أصغر من 9)\n",
        [fl([49, 64])])

    # ---- fields: methods and boolean fields of structs
    students = (
        "نوع طالب له اسم و علامة\n"
        "    عرّف ناجح\n        أرجع علامة الطالب لا تقل عن 50\n"
        "    عرّف متفوق\n        أرجع علامة الطالب لا تقل عن 80\n"
        "ليكن الطلاب = قائمة\n"
        "    طالب له اسم \"أ\" و علامة 40\n"
        "    طالب له اسم \"ب\" و علامة 60\n"
        "    طالب له اسم \"ج\" و علامة 85\n"
        "    طالب له اسم \"د\" و علامة 95\n"
    )
    names = lambda f: [n for n, g in (("أ", 40), ("ب", 60), ("ج", 85), ("د", 95)) if f(g)]  # noqa: E731
    show_names = "لكل ط في م\n    اطبع اسم ط\n"
    add("struct methods: ناجح و ليس متفوق", students + "ليكن م = الطلاب التي ناجح و ليس متفوق\n" + show_names, names(lambda g: g >= 50 and not g >= 80), pre="")
    add("struct methods: متفوق أو ليس ناجح", students + "ليكن م = الطلاب التي متفوق أو ليس ناجح\n" + show_names, names(lambda g: g >= 80 or not g >= 50), pre="")
    add("struct methods: count with و", students + "اطبع عدد (الطلاب التي ناجح و متفوق)\n", [str(len(names(lambda g: g >= 50 and g >= 80)))], pre="")
    tasks = (
        "نوع مهمة له اسم و منجزة و عاجلة\n"
        "ليكن المهام = قائمة\n"
        "    مهمة له اسم \"س\" و منجزة صح و عاجلة صح\n"
        "    مهمة له اسم \"ص\" و منجزة خطأ و عاجلة صح\n"
        "    مهمة له اسم \"ع\" و منجزة صح و عاجلة خطأ\n"
        "    مهمة له اسم \"ق\" و منجزة خطأ و عاجلة خطأ\n"
    )
    t = [("س", True, True), ("ص", False, True), ("ع", True, False), ("ق", False, False)]
    show_t = "لكل ك في م\n    اطبع اسم ك\n"
    add("boolean fields: منجزة و عاجلة", tasks + "ليكن م = المهام التي منجزة و عاجلة\n" + show_t, [n for n, d, u in t if d and u], pre="")
    add("boolean fields: منجزة أو عاجلة", tasks + "ليكن م = المهام التي منجزة أو عاجلة\n" + show_t, [n for n, d, u in t if d or u], pre="")
    add("boolean fields: ليس منجزة و عاجلة", tasks + "ليكن م = المهام التي ليس منجزة و عاجلة\n" + show_t, [n for n, d, u in t if not d and u], pre="")
    add("boolean fields: ليس منجزة و ليس عاجلة", tasks + "ليكن م = المهام التي ليس منجزة و ليس عاجلة\n" + show_t, [n for n, d, u in t if not d and not u], pre="")
    return C


if __name__ == "__main__":
    main_guard(lambda: standard_main("`التي` بشرطين (1.2)", build_cases))
