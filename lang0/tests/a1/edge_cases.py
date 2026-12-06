#!/usr/bin/env python3
"""The edge of the integer size limit (stage A1; «حسم الفجوات» item 3, written by the builder after the spec was settled).

The rule: the length of |result| in bits must be <= 1,000,000 (`C.MAX_BITS`). A result over it is X004, a result at it is exact.
  * multiplication is refused BEFORE the work when (bits(a) + bits(b) - 1) is already over the limit; otherwise it is computed
    and its exact length is checked (so a product of lengths 500000 and 500001 can still be refused, or accepted)
  * power is refused before the work when (bits(a) - 1) * e + 1 is over the limit; 0, 1 and -1 to ANY exponent are exact
  * addition and subtraction are computed, then checked
Every row is checked against Python, which has no limit, so "accepted" rows compare the digit count and the last digits of the exact
value, and "refused" rows must fail with X004 (the generated Python only has to fail with a clear message).

Generated Python (`py`) checks `*` and `^` in helpers; a huge result is a `_NahjBig`, an int that checks its own `+` and `-`.

Usage: edge_cases.py [--engines interp,vm,wasm,py] [--self-check]
"""

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a1_common as C  # noqa: E402

MAX = C.MAX_BITS


def acc(name, expr, value, add=False):
    """An accepted row: prints the digit count and the last 20 digits."""
    s = str(abs(value))
    return dict(name=name, add=add, ok=True, expect=[str(len(s)), s[-20:]],
                prog=f"ليكن ك = {expr}\nاطبع طول (نص (ك * (ك * 0 + 1)) if false else 0)\n")


def build_rows():
    rows = []

    def accept(name, expr, value, add=False):
        # print the digit count of |value| and its last 20 digits (as a whole text, so the program stays small)
        s = str(abs(value))
        prog = f"ليكن ك = {expr}\nليكن ن = نص (مطلق ك)\nاطبع طول ن\nاطبع (ن عنصر -1)\n"
        # the last 20 digits: take them with a single arithmetic expression instead of a text slice
        prog = f"ليكن ك = {expr}\nاطبع طول (نص (مطلق ك))\nاطبع (مطلق ك) % 100000000000000000000\n"
        rows.append(dict(name=name, add=add, ok=True, expect=[str(len(s)), str(abs(value) % 10**20)], prog=prog))

    def refuse(name, expr, add=False):
        rows.append(dict(name=name, add=add, ok=False, prog=f"اطبع 1\nليكن ك = {expr}\nاطبع 2\n"))

    # ---- power
    accept("2^999999 (999,999+1 bits) is accepted", "2 ^ 999999", 2**999999)
    refuse("2^1000000 (1,000,001 bits) is refused", "2 ^ 1000000")
    accept("(-2)^999999 is accepted (|result| has 1,000,000 bits)", "(-2) ^ 999999", (-2) ** 999999)
    refuse("(-2)^1000000 is refused", "(-2) ^ 1000000")
    accept("3^630000 is accepted (998,5xx bits, computed and checked)", "3 ^ 630000", 3**630000)
    refuse("3^631000 is refused after the computation (the certain check does not catch it)", "3 ^ 631000")
    refuse("(2^500000)^2 is refused before the work", "(2 ^ 500000) ^ 2")
    accept("(2^499999)^2 is accepted", "(2 ^ 499999) ^ 2", (2**499999) ** 2)
    accept("0 ^ any exponent is exact", "0 ^ (10 ^ 30)", 0)
    accept("1 ^ any exponent is exact", "1 ^ (10 ^ 30)", 1)
    accept("(-1) ^ an odd huge exponent is exact", "(-1) ^ (10 ^ 30 + 1)", -1)
    accept("(-1) ^ an even huge exponent is exact", "(-1) ^ (10 ^ 30)", 1)
    accept("any number ^ 1 is itself", "(2 ^ 999999) ^ 1", 2**999999)
    accept("any number ^ 0 is 1", "(2 ^ 999999) ^ 0", 1)
    # ---- multiplication
    accept("2^499999 * 2^500000 = 2^999999 is accepted", "(2 ^ 499999) * (2 ^ 500000)", 2**999999)
    refuse("2^500000 * 2^500000 = 2^1000000 is refused (the certain check)", "(2 ^ 500000) * (2 ^ 500000)")
    a, b = 2**500000 - 1, 2**500001 - 1
    assert a.bit_length() + b.bit_length() - 1 <= MAX < (a * b).bit_length()
    refuse("(2^500000-1) * (2^500001-1): lengths pass the certain check, the exact length does not", "(2 ^ 500000 - 1) * (2 ^ 500001 - 1)")
    a, b = 2**500000 - 1, 2**500000
    assert (a * b).bit_length() == MAX
    accept("(2^500000-1) * 2^500000 has exactly 1,000,000 bits and is accepted", "(2 ^ 500000 - 1) * (2 ^ 500000)", a * b)
    accept("a big number times 0 is 0", "(2 ^ 999999) * 0", 0)
    accept("a big number times 1 is itself", "(2 ^ 999999) * 1", 2**999999)
    # ---- addition and subtraction (computed, then checked)
    accept("2^999999 - 1 + 2^999999 = 2^1000000 - 1 is accepted (1,000,000 bits)", "(2 ^ 999999 - 1) + (2 ^ 999999)", 2**1000000 - 1, add=True)
    refuse("2^999999 + 2^999999 = 2^1000000 is refused", "(2 ^ 999999) + (2 ^ 999999)", add=True)
    refuse("-(2^999999) - 2^999999 is refused", "(0 - (2 ^ 999999)) - (2 ^ 999999)", add=True)
    accept("2^999999 - 2^999999 + 5 = 5", "(2 ^ 999999) - (2 ^ 999999) + 5", 5, add=True)
    accept("negative edge: -(2^999999) is accepted", "0 - (2 ^ 999999)", -(2**999999))
    return rows


def run(engines, F):
    rows = build_rows()
    for e in engines:
        for r in rows:
            res = C.run_one(e, r["prog"], timeout=120)
            if r["ok"]:
                F.check(res.ok and res.lines == r["expect"], f"[{e}] {r['name']}", res.brief() + f" out={res.out[:80]!r} want={r['expect']}")
            else:
                clear = res.rc not in (0, None) and not res.trap and not res.timeout and res.lines[:1] == ["1"] and (e == "py" or "X004" in res.codes)
                F.check(clear, f"[{e}] {r['name']}", res.brief() + f" out={res.out[:40]!r}")


def self_check():
    for r in build_rows():
        if r["ok"]:
            assert len(r["expect"]) == 2
    assert (2**999999).bit_length() == MAX
    assert (2**1000000).bit_length() == MAX + 1
    print("self-check ok")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default="interp,vm,wasm,py")
    ap.add_argument("--self-check", action="store_true")
    a = ap.parse_args()
    if a.self_check:
        return self_check()
    engines = C.parse_engines(a.engines)
    C.require_engines(engines)
    F = C.Failures()
    run(engines, F)
    return F.report(f"edge of the size limit ({','.join(engines)})")


if __name__ == "__main__":
    C.main_guard(main)
