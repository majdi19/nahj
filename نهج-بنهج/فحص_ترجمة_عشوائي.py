#!/usr/bin/env python3
"""رقم النجاح 3 (ومعه 6): برامج «مولّد.py» العشوائية، المترجَم مقابل المحرك (stdout ورمز الخروج).

  python فحص_ترجمة_عشوائي.py البذرة [بذرة...] [--عدد 300] [--على-المحرك-كل 10]

الترجمة بالمترجم المترجَم (م2). وكل «ك»-تا برنامج بينترجم كمان بالمترجم على المحرك ولازم الملفين يتطابقوا.
المولّد بيحتفظ بس بالبرامج اللي المحرك بيشغّلها بلا خطأ (رمز 0).
"""
import ast
import os
import subprocess
import sys
import tempfile
import time

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))


def generate(directory, count, seed):
    subprocess.run([sys.executable, os.path.join(HERE, "مولّد.py"), m.EXE, directory, str(count), str(seed)],
                   check=True, timeout=1200, stdout=subprocess.DEVNULL)
    return sorted(f for f in os.listdir(directory) if f.endswith(".nahj"))


def run_seed(compiled, seed, count, every, directory):
    names = generate(directory, count, seed)
    bad, not310, engine_checked, engine_differs = [], 0, 0, 0
    t0 = time.perf_counter()
    for i, name in enumerate(names):
        path = os.path.join(directory, name)
        with open(os.path.join(directory, name[:-5] + ".out"), "rb") as f:
            want = f.read()
        rc, code = m.compile_with(compiled, path)
        if rc != 0:
            bad.append((name, "الترجمة فشلت", path))
            continue
        if every and i % every == 0:
            engine_checked += 1
            engine_differs += m.compile_on_lang0(m.read(path)) != (0, code)
        try:
            ast.parse(code.decode("utf-8"), feature_version=(3, 10))
        except SyntaxError:
            not310 += 1
        got = m.run_code(code)
        if got != (0, want):
            bad.append((name, "رمز %d، %r" % (got[0], got[1][-200:]), path))
    total = len(names)
    print("بذرة %s: %d/%d مطابقة (stdout ورمز الخروج)، مش 3.10: %d، "
          "ملف المحرك = ملف المترجَم: %d/%d، %.0f ث" % (
              seed, total - len(bad), total, not310, engine_checked - engine_differs, engine_checked,
              time.perf_counter() - t0))
    for name, why, path in bad[:3]:
        print("----", name, why)
        print(m.read(path))
    return total >= count and not bad and not not310 and not engine_differs, total, len(bad)


def main(argv):
    args = argv[1:]
    count, every = 300, 10
    for flag in ("--عدد", "--على-المحرك-كل"):
        if flag in args:
            i = args.index(flag)
            value = int(args[i + 1])
            del args[i:i + 2]
            if flag == "--عدد":
                count = value
            else:
                every = value
    seeds = args or ["1201"]
    ok = True
    total = differences = 0
    with tempfile.TemporaryDirectory() as tmp:
        compiled = m.bootstrap(tmp)[0][1]
        for seed in seeds:
            directory = os.path.join(tmp, "بذرة" + seed)
            good, n, bad = run_seed(compiled, seed, count, every, directory)
            ok = ok and good
            total += n
            differences += bad
    print("المجموع: %d برنامج، %d فرق" % (total, differences))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
