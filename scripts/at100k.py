"""The two pass marks of A1 at 100,000: time before and after, once each (the old build is quadratic: capped).

  python scripts/at100k.py OLD NEW
"""
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from scaling import CASES

sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "case.nahj"
    for name in ("text_item_arabic", "list_remove_front", "dict_remove_front"):
        path.write_text(CASES[name].replace("{n}", "100000"), encoding="utf-8")
        times = []
        for exe in sys.argv[1:3]:
            t0 = time.perf_counter()
            try:
                subprocess.run([exe, str(path)], capture_output=True, check=True, timeout=600)
                times.append(time.perf_counter() - t0)
            except subprocess.TimeoutExpired:
                times.append(float("inf"))
        print(f"{name:<20}{times[0]:>9.2f} s -> {times[1]:.3f} s   x{times[0] / times[1]:.0f}")
