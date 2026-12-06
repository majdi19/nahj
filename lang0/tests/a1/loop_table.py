#!/usr/bin/env python3
"""The range loop (stage A, criterion 3; decision page 02 «حلقة المدى»), on every engine, against Python.

  `لكل س من أ إلى ب`            ascending, both ends included, EMPTY when a > b          == range(a, b + 1)
  `لكل س من أ نزولا إلى ب`      descending, both ends included, EMPTY when a < b          == range(a, b - 1, -1)
  (`نزولًا` with the fathatan is the same word; the formatter writes that spelling.)

  * the full table a, b in -3..3 in both directions, with literal bounds, bounds held in variables, and bounds that are
    expressions (three programs per direction, 49 loops each)
  * the bounds are evaluated ONCE, before the first iteration (also when the loop is empty), start before end
  * writing to the loop variable inside the body does not change the iteration count (the next value does not depend on it)
  * a loop that reaches i64::MAX (or i64::MIN) ends instead of overflowing
  * `نزولا` is a reserved word (cannot be a variable name); nested loops of both directions; `توقف` / `تابع` inside

Usage: loop_table.py [--engines interp,vm,wasm,py] [--self-check]
"""

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a1_common as C  # noqa: E402

DOWN = ["نزولا", "نزولًا"]  # both spellings: the second has U+064B (fathatan)
RANGE = range(-3, 4)


def py_range(a, b, desc):
    return list(range(a, b - 1, -1)) if desc else list(range(a, b + 1))


def lit(n):
    return C.lit_int(n)


def grid_program(desc, mode):
    """49 loops, a marker line `-` after each. mode: lit | var | expr."""
    lines, expect = [], []
    if mode == "var":
        lines += ["ليكن أ = 0", "ليكن ب = 0"]
    n = 0
    for a in RANGE:
        for b in RANGE:
            word = (DOWN[n % 2] + " ") if desc else ""
            n += 1
            if mode == "lit":
                lines.append(f"لكل س من {lit(a)} {word}إلى {lit(b)}")
            elif mode == "var":
                lines += [f"أ = {lit(a)}", f"ب = {lit(b)}", f"لكل س من أ {word}إلى ب"]
            else:
                lines.append(f"لكل س من (0 + {lit(a)}) {word}إلى ({lit(b)} * 1)")
            lines += ["    اطبع س", 'اطبع "-"']
            expect += [str(x) for x in py_range(a, b, desc)] + ["-"]
    return "\n".join(lines) + "\n", expect


CASES = []  # (name, program, expected lines)


def add(name, prog, expect):
    CASES.append((name, prog, expect))


for desc in (False, True):
    for mode in ("lit", "var", "expr"):
        p, e = grid_program(desc, mode)
        add(f"grid {'descending' if desc else 'ascending'} / {mode} bounds (49 loops)", p, e)

# ------------------------------------------------------------------------------------ evaluated once
add(
    "ascending: bound variable written inside the loop",
    "ليكن ب = 3\nلكل س من 1 إلى ب\n    ب = 10\n    اطبع س\nاطبع ب\n",
    ["1", "2", "3", "10"],
)
add(
    "ascending: start variable written inside the loop",
    "ليكن أ = 1\nلكل س من أ إلى 3\n    أ = 100\n    اطبع س\nاطبع أ\n",
    ["1", "2", "3", "100"],
)
add(
    "descending: both bound variables written inside the loop",
    "ليكن أ = 5\nليكن ب = 3\nلكل س من أ نزولا إلى ب\n    أ = 0\n    ب = 99\n    اطبع س\nاطبع أ\nاطبع ب\n",
    ["5", "4", "3", "0", "99"],
)
add(
    "bounds are calls: each evaluated exactly once, start first (and also when the loop is empty)",
    'عرّف بداية\n    اطبع "بداية"\n    أرجع 2\nعرّف نهاية\n    اطبع "نهاية"\n    أرجع 4\nلكل س من بداية إلى نهاية\n    اطبع س\nاطبع "-"\nلكل س من بداية نزولا إلى نهاية\n    اطبع س\n',
    ["بداية", "نهاية", "2", "3", "4", "-", "بداية", "نهاية"],
)
add(
    "empty loop: from 1 to 0 (the case the page is about)",
    "ليكن ن = 0\nلكل س من 1 إلى ن\n    اطبع س\nاطبع \"تم\"\nلكل س من 1 إلى 0\n    اطبع \"أبدًا\"\nلكل س من 0 نزولا إلى 1\n    اطبع \"أبدًا\"\n",
    ["تم"],
)
add(
    "counting down to n = 0 runs once for 0 and not for -1",
    "ليكن ن = 0\nلكل س من ن نزولا إلى ن\n    اطبع س\n",
    ["0"],
)

# ------------------------------------------------------------------------------------ writes to the loop variable
for desc, a, b in ((False, 1, 3), (True, 3, 1)):
    w = (DOWN[0] + " ") if desc else ""
    seq = py_range(a, b, desc)
    add(
        f"{'descending' if desc else 'ascending'}: x = x + 10 inside does not change the count or the next value",
        f"لكل س من {a} {w}إلى {b}\n    اطبع س\n    س = س + 10\n    اطبع س\n",
        [t for x in seq for t in (str(x), str(x + 10))],
    )
    add(
        f"{'descending' if desc else 'ascending'}: x = 100 inside (a naive while-loop would stop after one round)",
        f"لكل س من {a} {w}إلى {b}\n    س = 100\n    اطبع س\n",
        ["100"] * len(seq),
    )

# ------------------------------------------------------------------------------------ the edges of i64
MAX, MIN = 2**63 - 1, -(2**63)
add(
    "ascending loop that reaches i64::MAX ends",
    "لكل س من 9223372036854775805 إلى 9223372036854775807\n    اطبع س\nاطبع \"تم\"\n",
    [str(MAX - 2), str(MAX - 1), str(MAX), "تم"],
)
add(
    "ascending loop that starts at i64::MAX runs once",
    "ليكن م = 9223372036854775807\nلكل س من م إلى م\n    اطبع س\nاطبع \"تم\"\n",
    [str(MAX), "تم"],
)
add(
    "descending loop that reaches i64::MIN ends",
    "ليكن د = -9223372036854775807 - 1\nلكل س من د + 2 نزولا إلى د\n    اطبع س\nاطبع \"تم\"\n",
    [str(MIN + 2), str(MIN + 1), str(MIN), "تم"],
)
add(
    "descending loop that starts at i64::MIN runs once",
    "ليكن د = -9223372036854775807 - 1\nلكل س من د نزولا إلى د\n    اطبع س\nاطبع \"تم\"\n",
    [str(MIN), "تم"],
)
add(
    "the whole of the top end, descending from MAX",
    "لكل س من 9223372036854775807 نزولا إلى 9223372036854775805\n    اطبع س\n",
    [str(MAX), str(MAX - 1), str(MAX - 2)],
)

# ------------------------------------------------------------------------------------ nesting, توقف, تابع
inner = []
for a in range(1, 4):
    for b in range(a, 0, -1):
        inner.append(str(a * 10 + b))
add("nested: ascending outer, descending inner", "لكل أ من 1 إلى 3\n    لكل ب من أ نزولا إلى 1\n        اطبع أ * 10 + ب\n", inner)
add(
    "descending with توقف and تابع",
    "لكل س من 9 نزولا إلى 1\n    إذا س يساوي 7\n        تابع\n    إذا س يساوي 4\n        توقف\n    اطبع س\n",
    ["9", "8", "6", "5"],
)
add(
    "descending loop inside a function, early return",
    "عرّف زوجي_نازل ك\n    لكل س من ك نزولا إلى 1\n        إذا س % 2 يساوي 0\n            أرجع س\n    أرجع 0\nاطبع زوجي_نازل 9\nاطبع زوجي_نازل 1\n",
    ["8", "0"],
)
add(
    "the sum from the page, counted downwards and upwards",
    "ليكن ج = 0\nلكل س من 1 إلى 10\n    ج = ج + س\nاطبع ج\nليكن ك = 0\nلكل س من 10 نزولا إلى 1\n    ك = ك + س\nاطبع ك\n",
    ["55", "55"],
)

# ------------------------------------------------------------------------------------ the reserved word
RESERVED = [
    ("a variable called نزولا", "ليكن نزولا = 1\nاطبع نزولا\n"),
    ("a function called نزولا", "عرّف نزولا ن\n    أرجع ن\nاطبع نزولا 1\n"),
]


def run(engines, F):
    for e in engines:
        progs = [c[1] for c in CASES]
        results = C.run_many(e, progs, timeout=60)
        for (name, _, expect), res in zip(CASES, results):
            if res.refused:
                F.check(False, f"[{e}] {name}", "the transpiler refused it: " + res.brief())
                continue
            got = res.lines
            ok = res.ok and got == expect
            detail = res.brief()
            if res.ok and got != expect:
                i = next((k for k in range(max(len(got), len(expect))) if k >= len(got) or k >= len(expect) or got[k] != expect[k]), 0)
                detail = f"first difference at line {i + 1}: expected {expect[i] if i < len(expect) else '<end>'!r}, got {got[i] if i < len(got) else '<end>'!r}"
            F.check(ok, f"[{e}] {name}", detail)
        results = C.run_many(e, [p for _, p in RESERVED], timeout=30)
        for (name, _), res in zip(RESERVED, results):
            bad = res.rc in (0, None) or res.timeout or res.trap or "X000" in res.codes
            if e != "py":
                bad = bad or not any(c[0] in "PL" for c in res.codes)  # a lexer/parser error: the word is reserved
            F.check(not bad, f"[{e}] نزولا is reserved: {name}", res.brief())


def self_check():
    problems = []
    # the Python reference against the table in the page
    assert py_range(1, 0, False) == [] and py_range(0, 1, True) == [] and py_range(3, 1, True) == [3, 2, 1] and py_range(-1, -1, False) == [-1]
    for name, prog, expect in CASES:
        if prog.count("\n") < 1 or not expect:
            if "empty" not in name and "reserved" not in name:
                problems.append(f"no expected output for {name}")
    ascending = [p for _, p, _ in CASES if "نزولا" not in p and "نزولًا" not in p]
    bad = C.syntax_check_sources(ascending + [p for _, p in RESERVED])
    for b in bad:
        problems.append(f"syntax: {b}")
    # every descending program must differ from its ascending twin only by the word (the grid builds both with the same code)
    p_up, e_up = grid_program(False, "lit")
    p_dn, e_dn = grid_program(True, "lit")
    if len(e_up) != len(e_dn) or e_up == e_dn:
        problems.append("grid sanity")
    print(f"{len(CASES)} loop programs (+{len(RESERVED)} reserved-word programs); the grid has {len(RANGE) ** 2} pairs per direction and mode")
    print("self-check", "FAILED " + str(problems) if problems else "ok")
    return 1 if problems else 0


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
    return F.report(f"loop table ({','.join(engines)})")


if __name__ == "__main__":
    C.main_guard(main)
