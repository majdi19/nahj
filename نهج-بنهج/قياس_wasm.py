#!/usr/bin/env python3
"""زمن العملية الكاملة (python قياس_wasm.py [عدد_المرات] [اسم_برنامج]): محرك Rust مقابل node على ناتج خلفية wasm (تشغيل JS، وتشغيل كامل بنهج)، لبرامج «قياس_wasm/».

  python قياس_wasm.py [عدد_المرات]    (الوسيط من 5 تشغيلات افتراضيًا). الترجمة برّا القياس وزمنها بينطبع.
"""
import os
import statistics
import subprocess
import sys
import tempfile
import time

import مشترك as m
import فحص_wasm_25 as w

HERE = os.path.dirname(os.path.abspath(__file__))
PROGRAMS = ["حساب", "فيبو", "قوائم"]


def measure(command, runs, env=None, limit=150):
    """وسيط الأزمنة. تشغيلة أطول من 20 ث ما بتتكرر، ويلي بتتعدّى «limit» بترجع (None، None)."""
    times, last = [], None
    for _ in range(runs):
        t = time.perf_counter()
        try:
            last = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, timeout=limit, env=env)
        except subprocess.TimeoutExpired:
            return None, None
        times.append(time.perf_counter() - t)
        if times[-1] > 20:
            break
    return statistics.median(times), (last.returncode, last.stdout)


def main(argv):
    runs = int(argv[1]) if len(argv) > 1 else 5
    compiler = m.read(w.COMPILER)
    bad = 0
    # الوضع الكامل («node نهج-wasm.mjs --نهج-رن»): مكتبة التشغيل المكتوبة بنهج من البذرة، بمحمّلها
    full_runner = os.path.join(HERE, "تشغيل-نهج", "شغّل_كامل.mjs")
    full_env = dict(os.environ, NAHJ_RUNTIME_WASM=os.path.join(HERE, "بذرة", "تشغيل_كامل.nw"))
    start, _ = measure(["node", "-e", "0"], runs)
    print("إقلاع node لحاله: %.3f ث (داخل بأزمنة wasm تحت)" % start)
    print("| البرنامج | محرك Rust (ث) | wasm على node، تشغيل JS (ث) | النسبة | wasm، تشغيل كامل بنهج (ث) | النسبة | ترجمة على المحرك (ث) |")
    print("|---|---|---|---|---|---|---|")
    with tempfile.TemporaryDirectory() as tmp:
        for name in (argv[2:] or PROGRAMS):
            path = os.path.join(HERE, "قياس_wasm", name + ".nahj")
            t = time.perf_counter()
            rc, code, err = w.compile_wasm(m.read(path), compiler)
            compile_time = time.perf_counter() - t
            if rc != 0:
                print(name, "الترجمة فشلت", err.decode("utf-8", "replace")[:500])
                bad += 1
                continue
            out = os.path.join(tmp, name + ".nw")
            m.write_bytes(out, code)
            rust, a = measure([m.EXE, path], runs)
            wasm, b = measure(["node", w.RUNNER, out], runs)
            same = a == b
            nahj, c = measure(["node", full_runner, out], runs, full_env)
            same = same and (nahj is None or a == c)
            nahj_cells = "أكثر من 150 | -" if nahj is None else "%.3f | %.1f×" % (nahj, nahj / rust)
            bad += not same
            print("| %s | %.3f | %.3f | %.1f× | %s | %.2f |%s" % (
                name, rust, wasm, wasm / rust, nahj_cells, compile_time, "" if same else " الناتج مختلف! %r %r" % (a, b)), flush=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
