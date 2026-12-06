#!/usr/bin/env python3
"""زمن العملية الكاملة: ملف exe المترجَم مقابل محرك Rust (الافتراضي و--vm)، وسيط 7 تشغيلات، وزمن الترجمة وحجم الملف."""
import importlib
import os
import statistics
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
driver = importlib.import_module("ترجم_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/perf'


def timed(args, runs=7):
    times, out = [], None
    for _ in range(runs):
        start = time.perf_counter()
        r = subprocess.run(args, capture_output=True, timeout=120, stdin=subprocess.DEVNULL)
        times.append((time.perf_counter() - start) * 1000)
        if r.returncode != 0 or (out is not None and r.stdout != out):
            raise SystemExit("تشغيل فاشل: %r %d %r" % (args, r.returncode, r.stderr[:200]))
        out = r.stdout
    return statistics.median(times), out


def main():
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    os.makedirs(OUT, exist_ok=True)
    folder = os.path.join(HERE, "قياس_x64", "أداء")
    for number, name in enumerate(sorted(os.listdir(folder)), 1):
        source = os.path.join(folder, name)
        exe = os.path.join(OUT, "perf%d.exe" % number)
        start = time.perf_counter()
        ok, message = driver.compile_file(source, exe)
        compile_ms = (time.perf_counter() - start) * 1000
        if not ok:
            raise SystemExit(message)
        native, a = timed([exe])
        rust, b = timed([driver.ENGINE, source])
        vm, c = timed([driver.ENGINE, "--vm", source])
        if not a == b == c:
            raise SystemExit("ناتج مختلف %r %r %r" % (a, b, c))
        print("%s: exe %.1f م.ث | Rust %.1f م.ث (%.1f ضعف) | Rust --vm %.1f م.ث (%.1f ضعف) | الترجمة %.0f م.ث | الحجم %d بايت | الناتج %s"
              % (name, native, rust, rust / native, vm, vm / native, compile_ms, os.path.getsize(exe), a.decode().strip()))


if __name__ == "__main__":
    main()
