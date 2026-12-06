#!/usr/bin/env python3
"""Acceptance 1.5: generated Python applies X004 to `+` and `-` (today it only checks `*` and `^`), and the edge rows that
`tests/a1/edge_cases.py` skips on `py` are no longer skipped.

`edge_cases.py` is NOT edited (the task is to extend it): this script re-runs ITS addition/subtraction rows (`add=True`) on every
engine, `py` included, with the stronger rule that the refusal on `py` names X004 (the a1 script only asks for «a clear message»), and adds
more edge rows for `+` and `-`: subtraction to the edge, mixed signs, a doubling loop that crosses the limit at the last step, a
function body, an accumulating loop, and guards that ordinary sums stay exact and `+` still joins texts on every engine.
When this passes, the builder removes the `if e == "py" and r["add"]: ... skipped` branch (and the paragraph about it in the module
docstring) from `edge_cases.py`, so that `edge_generated_python` covers the ADD rows too.
Rule (decision page 01 / «حسم الفجوات» 3): |result| in bits <= 1,000,000 is exact, above it X004; the check happens after the work for + and -.
Usage: edge_addsub.py [--engines interp,vm,wasm,py] [--self-check]
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from acc_common import case, standard_main, main_guard  # noqa: E402
import acc_common as A  # noqa: E402

C = A.C
MAX = C.MAX_BITS
sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "a1"))
import edge_cases as E  # noqa: E402  (the existing rows: reused, not edited)

TWO = "(2 ^ 999999)"


def digits_prog(expr):
    return f"ليكن ك = {expr}\nاطبع طول (نص (مطلق ك))\nاطبع (مطلق ك) % 100000000000000000000\n"


def accepted(name, expr, value):
    assert value.bit_length() <= MAX, name
    s = str(abs(value))
    return case(name, digits_prog(expr), [str(len(s)), str(abs(value) % 10**20)])


def refused(name, expr, value):
    assert value.bit_length() > MAX, name
    return case(name, f"اطبع 1\nليكن ك = {expr}\nاطبع 2\n", ["1"], stops=True, contains=("X004",))


def build_cases():
    cs = []
    # ---- the existing + and - rows of edge_cases.py, now on every engine
    for r in E.build_rows():
        if not r["add"]:
            continue
        if r["ok"]:
            cs.append(case("existing: " + r["name"], r["prog"], r["expect"]))
        else:
            cs.append(case("existing: " + r["name"], r["prog"], ["1"], stops=True, contains=("X004",)))
    # ---- addition at the edge
    cs.append(accepted("(2^999999 - 1) + 2^999999 = 2^1000000 - 1 (1,000,000 bits)", f"({TWO} - 1) + {TWO}", 2**1000000 - 1))
    cs.append(refused("2^999999 + 2^999999", f"{TWO} + {TWO}", 2**1000000))
    cs.append(refused("2^999999 + 2^999999 with the operands swapped around a small term", f"{TWO} + 0 + {TWO}", 2**1000000))
    cs.append(accepted("a huge number plus a small one stays exact", f"{TWO} + 12345", 2**999999 + 12345))
    cs.append(accepted("a huge number plus 0", f"{TWO} + 0", 2**999999))
    # ---- subtraction at the edge
    cs.append(accepted("(2^999999 - 1) - (0 - 2^999999) = 2^1000000 - 1", f"({TWO} - 1) - (0 - {TWO})", 2**1000000 - 1))
    cs.append(refused("2^999999 - (0 - 2^999999) = 2^1000000", f"{TWO} - (0 - {TWO})", 2**1000000))
    cs.append(refused("(0 - 2^999999) - 2^999999", f"(0 - {TWO}) - {TWO}", -(2**1000000)))
    cs.append(accepted("(0 - 2^999999) - (2^999999 - 1) = -(2^1000000 - 1)", f"(0 - {TWO}) - ({TWO} - 1)", -(2**1000000 - 1)))
    cs.append(accepted("a huge number minus itself is 0", f"{TWO} - {TWO}", 0))
    cs.append(accepted("a huge number minus a small one", f"{TWO} - 7", 2**999999 - 7))
    cs.append(accepted("a small number minus a huge one", f"7 - {TWO}", 7 - 2**999999))
    # ---- mixed signs
    cs.append(accepted("(0 - 2^999999) + (0 - (2^999999 - 1)) = -(2^1000000 - 1)", f"(0 - {TWO}) + (0 - ({TWO} - 1))", -(2**1000000 - 1)))
    cs.append(refused("(0 - 2^999999) + (0 - 2^999999)", f"(0 - {TWO}) + (0 - {TWO})", -(2**1000000)))
    cs.append(accepted("opposite signs never exceed", f"(0 - {TWO}) + {TWO} + 5", 5))
    # ---- inside a function body, and as an argument
    cs.append(case("refusal inside a function body (+)",
                   "عرّف ز أ مع ب\n    أرجع أ + ب\nاطبع 1\nليكن ك = ز (2 ^ 999999) مع (2 ^ 999999)\nاطبع 2\n", ["1"], stops=True, contains=("X004",)))
    cs.append(case("refusal inside a function body (-)",
                   "عرّف ن أ مع ب\n    أرجع أ - ب\nاطبع 1\nليكن ك = ن (2 ^ 999999) مع (0 - (2 ^ 999999))\nاطبع 2\n", ["1"], stops=True, contains=("X004",)))
    cs.append(case("a function that stays at the edge works",
                   "عرّف ز أ مع ب\n    أرجع أ + ب\nاطبع طول (نص (ز ((2 ^ 999999) - 1) مع (2 ^ 999999)))\n", [str(len(str(2**1000000 - 1)))]))
    # ---- a doubling loop: 2^999990 doubled 9 times is 2^999999 (fine), the 10th doubling crosses the limit
    d9 = 2**999999
    cs.append(case("doubling by + : nine times is fine",
                   "ليكن ك = 2 ^ 999990\nكرر 9 مرات\n    ك = ك + ك\nاطبع طول (نص ك)\nاطبع ك % 100000000000000000000\n",
                   [str(len(str(d9))), str(d9 % 10**20)]))
    cs.append(case("doubling by + : the tenth time is X004",
                   "ليكن ك = 2 ^ 999990\nليكن م = 0\nكرر 10 مرات\n    ك = ك + ك\n    م = م + 1\n    اطبع م\n", [str(i) for i in range(1, 10)],
                   stops=True, contains=("X004",)))
    cs.append(case("subtracting a negative doubles too (the tenth time is X004)",
                   "ليكن ك = 2 ^ 999990\nليكن م = 0\nكرر 10 مرات\n    ك = ك - (0 - ك)\n    م = م + 1\n    اطبع م\n", [str(i) for i in range(1, 10)],
                   stops=True, contains=("X004",)))
    # ---- an accumulating loop
    cs.append(case("accumulating 2^999999 in a loop: the second step is X004",
                   "ليكن ج = 0\nلكل ن من 1 إلى 3\n    ج = ج + (2 ^ 999999)\n    اطبع ن\n", ["1"], stops=True, contains=("X004",)))
    # ---- a number that came from a text keeps the limit
    big = str(2**999999)
    cs.append(case("a number read from a text: doubling it is X004",
                   f'اطبع 1\nليكن س = (صحيح "{big}") عند الفشل 0\nليكن ص = س + س\nاطبع 2\n', ["1"], stops=True, contains=("X004",)))
    cs.append(case("a number read from a text, plus another name, is X004",
                   f'اطبع 1\nليكن س = (صحيح "{big}") عند الفشل 0\nليكن ع = (صحيح "{big}") عند الفشل 0\nليكن ص = س + ع\nاطبع 2\n', ["1"], stops=True, contains=("X004",)))
    # ---- guards: ordinary arithmetic is unchanged on every engine
    cs.append(case("small sums and differences", "اطبع 2 + 3\nاطبع 7 - 10\nاطبع 0 - 5\nاطبع (0 - 5) - 5\nاطبع (0 - 5) + 5\n", ["5", "-3", "-5", "-10", "0"]))
    cs.append(case("across the i64 edge", "اطبع 9223372036854775807 + 1\nاطبع (0 - 9223372036854775807) - 2\nاطبع 9223372036854775807 - (0 - 9223372036854775807)\n",
                   [str(2**63), str(-(2**63) - 1), str(2 * (2**63 - 1))]))
    cs.append(case("a number of 300 digits", "اطبع (10 ^ 300) + 1\nاطبع (10 ^ 300) - 1\n", [str(10**300 + 1), str(10**300 - 1)]))
    cs.append(case("floats", "اطبع 0.1 + 0.2\nاطبع 1.5 - 2\nاطبع 3 + 0.5\n", [C.show_float(0.1 + 0.2), C.show_float(1.5 - 2), C.show_float(3 + 0.5)]))
    cs.append(case("+ still joins texts", 'اطبع "أ" + "ب"\nليكن ن = "س"\nن = ن + "ص"\nاطبع ن\n', ["أب", "سص"]))
    cs.append(case("+ in a long chain of small terms", "ليكن ج = 0\nلكل ن من 1 إلى 1000\n    ج = ج + ن\nاطبع ج\n", [str(sum(range(1, 1001)))]))
    return cs


def self_check(cases):
    assert len(cases) >= 30
    n_exist = sum(1 for r in E.build_rows() if r["add"])
    assert n_exist >= 4, "edge_cases.py lost its ADD rows"
    assert 2 ** 999990 * 2 ** 9 == 2**999999 and (2 ** 999990 * 2**10).bit_length() == MAX + 1


if __name__ == "__main__":
    main_guard(lambda: standard_main("X004 على + و - (1.5)", build_cases, self_check))
