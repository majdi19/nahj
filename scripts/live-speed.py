#!/usr/bin/env python3
"""The live piece's speed: a list of 100k, a loop of "append one, read": time per iteration with the switch off and on.

Usage: live-speed.py <lang0 binary> [--size N]
Per iteration = (the run with the loop - the run that only builds the list) / iterations, best of 3.
"""
import os
import subprocess
import sys
import tempfile
import time

BIN = sys.argv[1]
SIZE = int(sys.argv[sys.argv.index("--size") + 1]) if "--size" in sys.argv else 100_000

READS = [
    ("مجموع", "مجموع ق"),
    ("متوسط", "متوسط ق"),
    ("أكبر", "أكبر ق"),
    ("عدد التي", "عدد (ق التي أكبر من 5)"),
    ("مجموع التي", "مجموع (ق التي أكبر من 5)"),
]
BUILD = f"ليكن ق = قائمة 1\nلكل ن من 2 إلى {SIZE}\n    أضف ن إلى ق\n"


def run(src, on):
    with tempfile.NamedTemporaryFile("w", suffix=".l0", delete=False, encoding="utf-8") as f:
        f.write(src)
    args = [BIN] + (["--نحو", "حي"] if on else []) + [f.name]
    best, out = 1e9, None
    for _ in range(3):
        t = time.perf_counter()
        p = subprocess.run(args, capture_output=True, timeout=600)
        best = min(best, time.perf_counter() - t)
        if p.returncode:
            sys.exit(p.stdout.decode("utf-8", "replace") + p.stderr.decode("utf-8", "replace"))
        out = p.stdout
    os.unlink(f.name)
    return best, out


def loop(read, times):
    return BUILD + f"ليكن آخر_قراءة = {read}\nكرر {times} مرات\n    أضف 7 إلى ق\n    آخر_قراءة = {read}\nقل آخر_قراءة\n"


print(f"{'القراءة':<14}{'من جديد (µs)':>16}{'تزايدي (µs)':>16}{'الأضعاف':>12}  نفس الناتج")
worst = 1e18
for name, read in READS:
    times_off = 100 if "التي" in read else 400
    times_on = 400_000
    off = (run(loop(read, times_off), False)[0] - run(loop(read, 0), False)[0]) / times_off
    on = (run(loop(read, times_on), True)[0] - run(loop(read, 0), True)[0]) / times_on
    same = run(loop(read, times_off), False)[1] == run(loop(read, times_off), True)[1]
    ratio = off / max(on, 1e-12)
    worst = min(worst, ratio)
    print(f"{name:<14}{off * 1e6:>16.1f}{on * 1e6:>16.3f}{ratio:>12.0f}  {same}")
print(f"أسوأ نسبة: {worst:.0f}")
