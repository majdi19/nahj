#!/usr/bin/env python3
"""برامج عشوائية بالجزء المعلن (مولّد.py، كاتبه ما شاف المفسر): المفسر المكتوب بنهج مقابل lang0.

الاستعمال:  python فحص_عشوائي.py [العدد=600] [البذرة=1201]
"""
import importlib, os, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
run = importlib.import_module("شغّل")
N = sys.argv[1] if len(sys.argv) > 1 else "600"
SEED = sys.argv[2] if len(sys.argv) > 2 else "1201"

with tempfile.TemporaryDirectory() as tmp:
    subprocess.run([sys.executable, os.path.join(HERE, "مولّد.py"), run.EXE, tmp, N, SEED], check=True, timeout=900)
    names = sorted(f for f in os.listdir(tmp) if f.endswith(".nahj"))
    bad, t0 = [], time.perf_counter()
    for name in names:
        src = run.read(os.path.join(tmp, name))
        want = open(os.path.join(tmp, name[:-5] + ".out"), "rb").read()
        try:
            got = run.run_interpreted(src, timeout=60)
        except subprocess.TimeoutExpired:
            bad.append((name, src, "مهلة"))
            continue
        if got.stdout != want or got.returncode != 0:
            bad.append((name, src, got.stdout.decode("utf-8", "replace")[-300:] + got.stderr.decode("utf-8", "replace")[:400]))
    print(f"عشوائي (بذرة {SEED}): {len(names) - len(bad)}/{len(names)} مطابقة، {time.perf_counter() - t0:.0f} ث")
    for name, src, what in bad[:3]:
        print("----", name, "----")
        print(src)
        print(">>>", what)
    sys.exit(1 if bad else 0)
