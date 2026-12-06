"""Speed and peak memory of ordinary programs, before and after a change.

  python scripts/compare.py --base OLD --exe NEW [--repeat 15] [--wasm-free]

Runs the two builds alternately (so both see the same machine), best of REPEAT for time; peak memory is the
`--تقرير` line (the counting allocator of the program itself).
"""

import argparse
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BENCH = ROOT / "spikes" / "bench"

# ordinary programs that touch the changed containers (many small lists, texts, dictionaries)
EXTRA = {
    "small_texts": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى 200000\n    أضف نص ك إلى ق\nليكن م = 0\nلكل س في ق\n    م = م + طول س\nقل م\n',
    "small_lists": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى 100000\n    أضف (قائمة ك و ك + 1) إلى ق\nليكن م = 0\nلكل ز في ق\n    م = م + (عنصر 1 من ز) + (عنصر 2 من ز)\nقل م\n',
    "list_index": 'ليكن ق = قائمة فارغة\nلكل ك من 1 إلى 1000\n    أضف ك إلى ق\nليكن م = 0\nلكل د من 1 إلى 500\n    لكل ك من 1 إلى 1000\n        م = م + عنصر ك من ق\nقل م\n',
    "dict_ops": 'ليكن د = قاموس فارغ\nلكل ك من 1 إلى 200000\n    ضع ك في د عند (ك % 5000)\nليكن م = 0\nلكل ك من 0 إلى 4999\n    م = م + قيمة ك من د\nقل م\n',
    "words": 'ليكن س = "مرحبا بكم في لغة نهج العربية " * 3000\nليكن د = قاموس فارغ\nلكل لف من 1 إلى 5\n    لكل ك في قسّم س عند " "\n        إذا يحتوي د على ك\n            ضع ((قيمة ك من د) + 1) في د عند ك\n        وإلا\n            ضع 1 في د عند ك\nقل د\n',
    "sort": 'ليكن م = 0\nلكل د من 1 إلى 200\n    ليكن ق = قائمة فارغة\n    لكل ك من 1 إلى 1000\n        أضف ((ك * 7919) % 1009) إلى ق\n    رتّب ق\n    م = م + عنصر 1 من ق\nقل م\n',
}


def timed(exe, path):
    t0 = time.perf_counter()
    p = subprocess.run([exe, str(path)], capture_output=True, timeout=300)
    t = time.perf_counter() - t0
    if p.returncode != 0:
        raise RuntimeError((p.stdout + p.stderr).decode("utf-8", "replace")[:400])
    return t * 1000, p.stdout


def peak(exe, path):
    p = subprocess.run([exe, "--تقرير", str(path)], capture_output=True, timeout=300)
    return p.stderr.decode("utf-8", "replace").strip().splitlines()[-1]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--exe", required=True)
    ap.add_argument("--repeat", type=int, default=15)
    a = ap.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        programs = {n: BENCH / f"{n}.l0" for n in ("fib", "loop_sum", "list_build", "str_concat")}
        for n, src in EXTRA.items():
            programs[n] = Path(tmp) / f"{n}.nahj"
            programs[n].write_text(src, encoding="utf-8")
        print(f"{'program':<14}{'before ms':>11}{'after ms':>11}{'change':>9}   memory before | after")
        for name, path in programs.items():
            best = [1e18, 1e18]
            out = [None, None]
            for r in range(a.repeat):
                for i in ((0, 1) if r % 2 == 0 else (1, 0)):
                    t, out[i] = timed((a.base, a.exe)[i], path)
                    best[i] = min(best[i], t)
            if out[0] != out[1]:
                print("OUTPUT DIFFERS:", name)
                sys.exit(1)
            change = (best[1] - best[0]) / best[0] * 100
            print(f"{name:<14}{best[0]:>11.1f}{best[1]:>11.1f}{change:>+8.1f}%   {peak(a.base, path)} | {peak(a.exe, path)}")


if __name__ == "__main__":
    for s in (sys.stdout, sys.stderr):
        s.reconfigure(encoding="utf-8", line_buffering=True)
    main()
