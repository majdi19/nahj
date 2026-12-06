#!/usr/bin/env python3
"""Criteria 1 and 2 of stage A, the named cases (decision page 01):

  * `مضروب 30` is right on every engine (recursive, loop, and the native library `مضروب` of `رياضيات`)
  * division by zero stays X003 for small and big numbers
  * `10 ^ 10 ^ 10` stops in under 1 second with a clear message on all four engines (X004, never a hang)
  * the largest allowed integer (about 1,000,000 bits, ~300,000 digits) is built and printed in under 2 seconds
  * the integer limit is a size limit, not a type limit: just under it works, clearly over it is X004

Usage: limits_cases.py [--engines interp,vm,wasm,py] [--self-check]
Timing thresholds are the page's; on a loaded machine set A1_TIME_SLACK=2 (a multiplier) knowingly, never silently.
Each timed case: one warmup run that is not timed, then the MEDIAN of 5 runs must be under the threshold (it stops as soon
as 3 runs agree). A median over the threshold gets one more round, printed as a note. Every run, warmup included, must be
functionally right.
"""

import argparse
import math
import os
import re
import sys
from math import factorial
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a1_common as C  # noqa: E402

SLACK = float(os.environ.get("A1_TIME_SLACK", "1"))
LIMIT_BOMB_MS = 1000 * SLACK
PRINT_MAX_MS = 2000 * SLACK
ARABIC = re.compile(r"[؀-ۿ]")
TIMED_RUNS = 5  # odd: "the median is under the limit" == "more than half of the runs are"
TIMED_ROUNDS = 2  # the second round only happens when the first median is over the limit

FACT_RECURSIVE = """عرّف مضروب ن
    إذا ن يساوي 0
        أرجع 1
    أرجع ن * مضروب (ن - 1)
اطبع مضروب 30
اطبع مضروب 21
اطبع مضروب 20
"""

FACT_LOOP = """ليكن ح = 1
لكل س من 1 إلى 30
    ح = ح * س
    اطبع ح
"""

FACT_NATIVE = """استخدم رياضيات
اطبع مضروب 30
اطبع مضروب 21
اطبع مضروب 0
"""

EDGES = """اطبع 9223372036854775807
اطبع 9223372036854775807 + 1
اطبع -9223372036854775807 - 1
اطبع -9223372036854775807 - 2
اطبع 9223372036854775808
اطبع -9223372036854775809
اطبع 2 ^ 63
اطبع 2 ^ 64
اطبع (2 ^ 64) - (2 ^ 64) + 5
اطبع 9223372036854775807 * 9223372036854775807
"""
EDGES_OUT = [
    "9223372036854775807",
    "9223372036854775808",
    "-9223372036854775808",
    "-9223372036854775809",
    "9223372036854775808",
    "-9223372036854775809",
    "9223372036854775808",
    "18446744073709551616",
    "5",
    str((2**63 - 1) ** 2),
]

BIG_PRINTS = [
    # name, program, expected value (printed)
    ("2^999998 (999,999 bits)", "ليكن ك = 2 ^ 999998\nاطبع ك\n", 2**999998),
    ("3^600000 (950,978 bits)", "ليكن ك = 3 ^ 600000\nاطبع ك\n", 3**600000),
    ("-(10^300000) + 1", "ليكن ك = 10 ^ 300000\nاطبع (1 - ك)\n", 1 - 10**300000),
    ("product of two 450,000-bit numbers", "ليكن ك = 2 ^ 450000\nاطبع ((ك + 1) * (ك - 1))\n", (2**450000 + 1) * (2**450000 - 1)),
]

BOMBS = [
    ("10 ^ 10 ^ 10", "اطبع 10 ^ 10 ^ 10\n"),
    ("(2 ^ 600000) * (2 ^ 600000)", "اطبع (2 ^ 600000) * (2 ^ 600000)\n"),
    ("2 ^ 9223372036854775808", "اطبع 2 ^ 9223372036854775808\n"),
    ("loop doubling forever", "ليكن ك = 1\nطالما صح\n    ك = ك * ك + 1\n"),
    # fix round C: the library functions whose result is huge are refused BEFORE they are computed (Python would run for hours)
    ("factorial of 10^8", "استخدم رياضيات\nاطبع مضروب 100000000\n"),
    ("factorial of 10^8, explicit form", "استخدم رياضيات\nاطبع (مضروب 100000000 من رياضيات)\n"),
    ("comb(10^9, 5*10^8)", "استخدم رياضيات\nاطبع (توافيق 1000000000 مع 500000000 من رياضيات)\n"),
    ("perm(10^9, 10^8)", "استخدم رياضيات\nاطبع (تباديل 1000000000 مع 100000000 من رياضيات)\n"),
]

ZEROS = [
    ("small // 0", "اطبع 5 // 0\n"),
    ("small % 0", "اطبع 5 % 0\n"),
    ("small / 0", "اطبع 5 / 0\n"),
    ("big // 0", "اطبع (10 ^ 30) // 0\n"),
    ("big % 0", "اطبع (-(2 ^ 70)) % 0\n"),
    ("big / 0", "اطبع (10 ^ 400) / 0\n"),
    ("zero // zero", "اطبع 0 // 0\n"),
]


def clear_message(engine, res):
    if engine == "py":
        return "X004" in res.err or bool(ARABIC.search(res.err))
    return "X004" in res.codes and bool(res.err.strip())


def timed_run(engine, prog, limit_ms, timeout, good):
    """Warmup, then the median of TIMED_RUNS runs against limit_ms.
    Returns (result, fast, detail): `result` is the first run that is not `good` (it ends the measurement), else the last one."""
    res = C.run_one(engine, prog, timeout=timeout)  # warmup: judged for correctness, not for time
    if not good(res):
        return res, not res.timeout and res.ms < limit_ms, f"took {res.ms:.0f} ms in the warmup run (timeout={res.timeout})"
    need = TIMED_RUNS // 2 + 1
    rounds = []
    for n in range(TIMED_ROUNDS):
        times = []
        under = 0
        while under < need and len(times) - under < need:
            res = C.run_one(engine, prog, timeout=timeout)
            times.append(res.ms)
            under += res.ms < limit_ms and not res.timeout
            if not good(res):
                return res, not res.timeout and res.ms < limit_ms, f"took {res.ms:.0f} ms (timeout={res.timeout})"
        rounds.append("[" + ", ".join(f"{t:.0f}" for t in times) + "] ms")
        if under >= need:
            if n:
                print(f"  note: [{engine}] over {limit_ms:.0f} ms in the first round, under it in the second: {' then '.join(rounds)}")
            return res, True, ""
    return res, False, f"median over the limit in {TIMED_ROUNDS} rounds: {' then '.join(rounds)}"


def run(engines, F):
    # ----- factorial 30
    for e in engines:
        r = C.run_one(e, FACT_RECURSIVE)
        F.check(r.ok and r.lines == [str(factorial(30)), str(factorial(21)), str(factorial(20))], f"[{e}] مضروب 30 (recursive)", r.brief() + " " + r.out[:200])
        r = C.run_one(e, FACT_LOOP)
        F.check(r.ok and r.lines == [str(factorial(i)) for i in range(1, 31)], f"[{e}] 1..30 factorials by a loop", r.brief() + " " + r.out[:200])
        r = C.run_one(e, FACT_NATIVE)
        if r.refused:
            print(f"  note: [{e}] the transpiler refuses the native library (`استخدم رياضيات`): {r.codes}")
        else:
            F.check(r.ok and r.lines == [str(factorial(30)), str(factorial(21)), "1"], f"[{e}] مضروب 30 from رياضيات", r.brief() + " " + r.out[:200])
        r = C.run_one(e, EDGES)
        F.check(r.ok and r.lines == EDGES_OUT, f"[{e}] values around i64", r.brief() + f"\n got {r.lines}")
    # ----- division by zero
    for e in engines:
        for name, prog in ZEROS:
            r = C.run_one(e, prog)
            ok = r.rc != 0 and not r.timeout and not r.trap and (e == "py" or "X003" in r.codes)
            F.check(ok and not r.out.strip(), f"[{e}] {name} is an error (X003)", r.brief())
    # ----- the bombs: fast, clear
    for e in engines:
        for name, prog in BOMBS:
            def good(r):
                return r.rc not in (0, None) and not r.trap and clear_message(e, r) and not r.out.strip()

            r, fast, detail = timed_run(e, prog, LIMIT_BOMB_MS, 30, good)
            F.check(good(r), f"[{e}] {name} stops with X004 and a clear message", r.brief() + f" err={r.err[:160]!r}")
            F.check(fast, f"[{e}] {name} in under {LIMIT_BOMB_MS:.0f} ms", detail)
    # ----- the largest allowed integer, printed
    for e in engines:
        for name, prog, val in BIG_PRINTS:
            want = str(val)

            def good(r):
                return r.ok and r.out.strip() == want

            r, fast, detail = timed_run(e, prog, PRINT_MAX_MS, 60, good)
            F.check(good(r), f"[{e}] prints {name} ({len(want)} digits)", f"{r.brief()} got {len(r.out.strip())} chars")
            F.check(r.ok and fast, f"[{e}] {name}: run + print in under {PRINT_MAX_MS:.0f} ms", detail or r.brief())
    # ----- clearly over the limit, built step by step (not by one huge operation)
    over = "ليكن ك = 2 ^ 999998\nاطبع 1\nاطبع (ك * ك)\n"
    for e in engines:
        r = C.run_one(e, over)
        F.check(r.lines[:1] == ["1"] and r.rc != 0 and (e == "py" or "X004" in r.codes), f"[{e}] 2^999998 is fine, its square is X004", r.brief())


def self_check():
    assert factorial(30) == 265252859812191058636308480000000
    for _, _, v in BIG_PRINTS:
        assert v.bit_length() < C.MAX_BITS, "must stay strictly under the limit (the exact edge is an open question)"
    for _, p in BOMBS + ZEROS:
        pass
    bad = C.syntax_check_sources([FACT_RECURSIVE, FACT_LOOP, FACT_NATIVE, EDGES] + [p for _, p, _ in BIG_PRINTS] + [p for _, p in BOMBS + ZEROS])
    print("self-check", "FAILED " + str(bad) if bad else "ok")
    return 1 if bad else 0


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
    return F.report(f"limits ({','.join(engines)})")


if __name__ == "__main__":
    C.main_guard(main)
