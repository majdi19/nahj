#!/usr/bin/env python3
"""Acceptance 3.3: joining text is LINEAR: 200,000 joins take at most 2.5 times the time of 100,000 joins (today O(n^2): about 4x).

Patterns: the `ن = ن + "س"` loop at the top level, the same with a variable on the right (3 characters at a time), the same loop inside a
function (a local text and an in-out function), and, as a guard, building a list and joining it with `اجمع`.
Robust to load on a shared machine: every size is run several times and the BEST time counts; a round whose ratio is over the limit is
repeated (up to ROUNDS rounds, the machine may have been busy) and the test passes if ANY round is within the limit. A genuinely quadratic
implementation is about 4x in every round, so it cannot pass by luck. The output (the length, computed here) is checked on every run.
Process start-up time is inside the measurement on purpose (it can only make a quadratic run look closer to linear, never the reverse).
Usage: concat_linear.py [--engines interp,vm] [--self-check] [--limit 2.5] [--small 100000] [--runs 2] [--rounds 3]
"""

import argparse
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import acc_common as A  # noqa: E402
from acc_common import main_guard  # noqa: E402

C = A.C

PROGRAMS = {
    "top-level loop: ن = ن + \"س\"": ('ليكن ن = ""\nكرر {N} مرات\n    ن = ن + "س"\nاطبع طول ن\n', lambda n: n),
    "top-level loop with a variable on the right (3 characters)": ('ليكن ح = "ابج"\nليكن ن = ""\nكرر {N} مرات\n    ن = ن + ح\nاطبع طول ن\n', lambda n: 3 * n),
    "inside a function (a local text)": ('عرّف ابنِ ك\n    ليكن ن = ""\n    كرر ك مرات\n        ن = ن + "س"\n    أرجع طول ن\nاطبع ابنِ {N}\n', lambda n: n),
    "in-out function (عدّل) joining onto its place": ('عدّل ألصق ن مع ك\n    كرر ك مرات\n        ن = ن + "س"\nليكن ن = ""\nألصق ن مع {N}\nاطبع طول ن\n', lambda n: n),
    "inside a function, with the loop variable and an interpolation": (
        'عرّف ابنِ ك\n    ليكن ن = ""\n    لكل ي من 1 إلى ك\n        ن = ن + "{ي % 10}"\n    أرجع طول ن\nاطبع ابنِ {N}\n', lambda n: n),
    "guard: a list joined with اجمع": ('ليكن ل = قائمة فارغة\nكرر {N} مرات\n    أضف "س" إلى ل\nاطبع طول (اجمع ل مع "")\n', lambda n: n),
}


def run_once(engine, src):
    exe = str(C.find_bin())
    f = C._write_src(src)
    flags = C.split_flags("A1_VM_FLAGS", "--vm") if engine == "vm" else C.split_flags("A1_INTERP_FLAGS", "--interp")
    t0 = time.perf_counter()
    try:
        p = subprocess.run([exe, *flags, str(f)], capture_output=True, timeout=300, cwd=str(C.WORK))
    except subprocess.TimeoutExpired:
        return None, "TIMEOUT", 300.0
    dt = time.perf_counter() - t0
    return p.returncode, C._norm(p.stdout), dt


def best(engine, src, want, runs):
    ts = []
    for _ in range(runs):
        rc, out, dt = run_once(engine, src)
        if rc != 0 or out != want + "\n":
            return None, f"rc={rc} out={out[:100]!r} want {want!r}"
        ts.append(dt)
    return min(ts), ""


def check_pattern(F, engine, name, tmpl, size_of, small, runs, rounds, limit):
    n1, n2 = small, 2 * small
    last = ""
    for rnd in range(1, rounds + 1):
        t1, why1 = best(engine, tmpl.replace("{N}", str(n1)), str(size_of(n1)), runs)
        t2, why2 = best(engine, tmpl.replace("{N}", str(n2)), str(size_of(n2)), runs)
        if t1 is None or t2 is None:
            F.check(False, f"[{engine}] {name}", f"wrong output or failure: {why1 or why2}")
            return
        ratio = t2 / t1
        last = f"round {rnd}: {n1}: {t1:.3f}s, {n2}: {t2:.3f}s, ratio {ratio:.2f} (limit {limit})"
        print(f"  [{engine}] {name}: {last}")
        if ratio <= limit:
            F.check(True, name)
            return
        if ratio > 8:  # clearly quadratic: no noise explains 8x, do not burn minutes on more rounds
            break
    F.check(False, f"[{engine}] {name}: joining is not linear", last)


def self_check():
    for name, (tmpl, f) in PROGRAMS.items():
        assert "{N}" in tmpl and f(100000) >= 100000, name
    assert len(PROGRAMS) >= 6
    print(f"self-check ok ({len(PROGRAMS)} patterns)")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--engines", default="interp,vm")
    ap.add_argument("--self-check", action="store_true")
    ap.add_argument("--limit", type=float, default=2.5)
    ap.add_argument("--small", type=int, default=100000)
    ap.add_argument("--runs", type=int, default=2)
    ap.add_argument("--rounds", type=int, default=3)
    a = ap.parse_args()
    if a.self_check:
        return self_check()
    engines = C.parse_engines(a.engines)
    if any(e not in ("interp", "vm") for e in engines):
        raise C.HarnessError("3.3 runs the interpreter and the VM (wasm and py are out of scope)")
    C.require_engines(engines)
    F = C.Failures()
    for e in engines:
        for name, (tmpl, size_of) in PROGRAMS.items():
            check_pattern(F, e, name, tmpl, size_of, a.small, a.runs, a.rounds, a.limit)
    return F.report(f"linear text joining (3.3) ({','.join(engines)})")


if __name__ == "__main__":
    main_guard(main)
