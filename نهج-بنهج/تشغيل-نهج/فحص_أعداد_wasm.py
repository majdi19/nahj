#!/usr/bin/env python3
"""برامج حساب عشوائية: المحرك مقابل wasm بوحدة التشغيل المكتوبة بنهج. NAHJ_EXE=... python فحص_أعداد_wasm.py [بذور]
(قبلها: python ابنِ.py --wasm ثم python ابنِ.py --rtmode)"""
import importlib
import os
import random
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, ROOT)
sys.stdout.reconfigure(encoding="utf-8")
import مشترك as m  # noqa: E402

wasm = importlib.import_module("فحص_wasm_25")


def number(r):
    k = r.random()
    if k < 0.3:
        return "%.*f" % (r.randrange(1, 5), r.uniform(-500, 500))
    n = r.randrange(10 ** r.choice([1, 2, 5, 9, 10, 16, 19, 25, 40]))
    return str(-n if r.random() < 0.4 else n)


def line(r):
    a, b = number(r), number(r)
    op = r.choice(["+", "-", "*", "/", "//", "%", "^", "neg"])
    if op == "^":
        return f"اطبع ({r.randrange(-12, 13)}) ^ ({r.randrange(0, 30)})"
    if op == "neg":
        return f"اطبع -({a})"
    if op in ("/", "//", "%") and float(b) == 0:
        b = "7"
    return f"اطبع ({a}) {op} ({b})"


def main():
    seeds = int(sys.argv[1]) if len(sys.argv) > 1 else 4
    env = dict(os.environ, NAHJ_RUNTIME_WASM=os.path.join(ROOT, "تشغيل_أعداد.nw"))
    bad = total = 0
    for seed in range(1, seeds + 1):
        r = random.Random(seed)
        src = "\n".join(line(r) for _ in range(150)) + "\n"
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "ح.nahj")
            open(p, "w", encoding="utf-8").write(src)
            want_rc, want = m.run_nahj_file(p)
            rc, code, err = wasm.compile_wasm(src)
            assert rc == 0, err.decode("utf-8", "replace")[:500]
            out = os.path.join(d, "ح.nw")
            open(out, "wb").write(code)
            got = subprocess.run(["node", wasm.RUNNER, out], capture_output=True, env=env, timeout=120)
        total += 150
        if (got.returncode, got.stdout) != (want_rc, want):
            a, b = want.decode().split("\n"), got.stdout.decode("utf-8", "replace").split("\n")
            wrong = [i for i in range(len(a)) if i >= len(b) or a[i] != b[i]]
            bad += max(1, len(wrong))
            print("بذرة", seed, "رمز", want_rc, got.returncode, got.stderr.decode("utf-8", "replace")[:200])
            for i in wrong[:3]:
                print(" ", src.split("\n")[i], "| المطلوب", a[i][:80], "| الطالع", b[i][:80] if i < len(b) else "-")
    print(f"النتيجة: {total - bad}/{total} سطر")
    sys.exit(1 if bad else 0)


main()
