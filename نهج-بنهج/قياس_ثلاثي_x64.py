#!/usr/bin/env python3
"""زمن العملية الكاملة لبرامج «قياس_x64/أداء»: x64 exe، وwasm (تشغيل كامل بنهج، وتشغيل JS)، ومحرك Rust. وزمن الترجمة.
  python قياس_ثلاثي_x64.py مترجم.exe lang0.exe [مرات]"""
import os, statistics, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
COMPILER, ENGINE = sys.argv[1], sys.argv[2]
RUNS = int(sys.argv[3]) if len(sys.argv) > 3 else 7
OUT = tempfile.mkdtemp(prefix="nahj-x64-speed-")
SEED_WASM = os.path.join(HERE, "نهج-wasm.mjs")
JS = os.path.join(HERE, "شغّل_wasm.mjs")
FULL = os.path.join(HERE, "تشغيل-نهج", "شغّل_كامل.mjs")
FULL_ENV = dict(os.environ, NAHJ_RUNTIME_WASM=os.path.join(HERE, "بذرة", "تشغيل_كامل.nw"))

def timed(command, runs=RUNS, env=None):
    """(الوسيط بالمللي ثانية أو None، stdout، سبب الفشل)"""
    times, out = [], None
    for _ in range(runs):
        t = time.perf_counter()
        try:
            r = subprocess.run(command, capture_output=True, timeout=120, stdin=subprocess.DEVNULL, env=env)
        except OSError:
            return None, None, "ما في ملف (فشلت الترجمة)"
        except subprocess.TimeoutExpired:
            return None, None, "أكثر من 120 ث"
        times.append((time.perf_counter() - t) * 1000)
        if r.returncode != 0:
            return None, None, "رمز %d: %s" % (r.returncode, r.stderr.decode("utf-8", "replace").strip()[:200])
        out = r.stdout.replace(b"\r\n", b"\n")
        if times[-1] > 20000:
            break
    return statistics.median(times), out, ""

def cell(ms):
    return "-" if ms is None else "%.0f" % ms

node = timed(["node", "-e", "0"])[0]
print("إقلاع node لحاله: %.0f م.ث. كل الأرقام بالمللي ثانية، وسيط %d تشغيلات." % (node, RUNS))
print("| البرنامج | x64 | wasm كامل | wasm JS | Rust | Rust --vm | ترجمة x64 | ترجمة wasm | حجم exe (ك.ب) |")
print("|---|---|---|---|---|---|---|---|---|")
bad = []
for number, name in enumerate(sorted(os.listdir(os.path.join(HERE, "قياس_x64", "أداء")))):
    source = os.path.join(HERE, "قياس_x64", "أداء", name)
    exe, nw = os.path.join(OUT, "p%d.exe" % number), os.path.join(OUT, "p%d.nw" % number)
    x_compile, _, why = timed([COMPILER, source, exe], 3)
    if why:
        bad.append((name, "ترجمة x64", why))
    w_compile, code, why = timed(["node", SEED_WASM, "--ترجم", source], 3)
    if why:
        bad.append((name, "ترجمة wasm", why))
    else:
        open(nw, "wb").write(code)
    results = {}
    for key, command, env in [("x64", [exe], None), ("full", ["node", FULL, nw], FULL_ENV), ("js", ["node", JS, nw], None),
                              ("rust", [ENGINE, source], None), ("vm", [ENGINE, "--vm", source], None)]:
        ms, out, why = timed(command, env=env)
        results[key] = (ms, out)
        if why:
            bad.append((name, key, why))
        elif out != results.get("x64", (0, out))[1] and results["x64"][1] is not None:
            bad.append((name, key, "ناتج مختلف %r %r" % (out[:100], results["x64"][1][:100])))
    print("| %s | %s | %s | %s | %s | %s | %s | %s | %s |" % (
        name[:-5], *[cell(results[k][0]) for k in ("x64", "full", "js", "rust", "vm")], cell(x_compile), cell(w_compile),
        "%.0f" % (os.path.getsize(exe) / 1024) if os.path.exists(exe) else "-"))
for b in bad:
    print("مشكلة:", *b)
sys.exit(1 if bad else 0)
