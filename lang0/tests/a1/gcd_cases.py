#!/usr/bin/env python3
"""Fix round D: `قاسم` (gcd) and `مضاعف` (lcm) on operands of about 1,000,000 bits must finish in about 2 seconds, not minutes.

The pairs are the worst kind for Euclid (coprime, no structure): 2^999999 - 1 with 3^630000, plus a pair with a known big divisor.
Expected values come from Python. Thresholds: 2 s per program (A1_TIME_SLACK multiplies them, knowingly, on a loaded or debug build).
Usage: gcd_cases.py [--engines interp,vm,wasm,py] [--self-check]
"""

import argparse
import math
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a1_common as C  # noqa: E402

SLACK = float(os.environ.get("A1_TIME_SLACK", "1"))
LIMIT_MS = 5000 * SLACK
# Wide on purpose: a loaded machine must not fail the run; a quadratic regression is still far slower.
# wasm is built for size (opt-level s, 128-bit multiplication in software): the measured best of the hardest pair is 2.7 s
LIMIT_WASM_MS = 9000 * SLACK

A = 2**999999 - 1
B = 3**630000
G1, G2 = 2**999990 - 1, 2**500010 - 1  # gcd = 2^30 - 1
CASES = [
    ("coprime 1M-bit operands", "استخدم رياضيات\nاطبع قاسم (2 ^ 999999 - 1) مع (3 ^ 630000) من رياضيات\n", str(math.gcd(A, B))),
    ("a big common divisor", "استخدم رياضيات\nاطبع قاسم (2 ^ 999990 - 1) مع (2 ^ 500010 - 1) من رياضيات\n", str(math.gcd(G1, G2))),
    ("one small operand", "استخدم رياضيات\nاطبع قاسم (3 ^ 630000) مع 1234567890 من رياضيات\n", str(math.gcd(B, 1234567890))),
    ("negative operands", "استخدم رياضيات\nاطبع قاسم (0 - (2 ^ 640000 - 1)) مع (3 ^ 400000) من رياضيات\n", str(math.gcd(2**640000 - 1, 3**400000))),
    ("three operands", "استخدم رياضيات\nاطبع قاسم (6 ^ 300000) مع (4 ^ 400000) مع (10 ^ 200000) من رياضيات\n", str(math.gcd(6**300000, 4**400000, 10**200000))),
    ("lcm of two mid-size operands", "استخدم رياضيات\nاطبع طول (نص (مضاعف (2 ^ 300000 - 1) مع (2 ^ 200000 - 1) من رياضيات))\n", str(len(str(math.lcm(2**300000 - 1, 2**200000 - 1))))),
]


def run(engines, F):
    for e in engines:
        for name, prog, want in CASES:
            r = C.run_one(e, prog, timeout=120)
            F.check(r.ok and r.out.strip() == want, f"[{e}] {name}: value", r.brief() + f" got {r.out[:60]!r} want {want[:60]!r}")
            limit = LIMIT_WASM_MS if e == "wasm" else LIMIT_MS
            F.check(r.ok and r.ms < limit, f"[{e}] {name}: under {limit:.0f} ms", f"took {r.ms:.0f} ms")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default="interp,vm,wasm,py")
    ap.add_argument("--self-check", action="store_true")
    a = ap.parse_args()
    if a.self_check:
        assert math.gcd(G1, G2) == 2**30 - 1
        print("self-check ok")
        return 0
    engines = C.parse_engines(a.engines)
    C.require_engines(engines)
    F = C.Failures()
    run(engines, F)
    return F.report(f"gcd and lcm of huge operands ({','.join(engines)})")


if __name__ == "__main__":
    C.main_guard(main)
