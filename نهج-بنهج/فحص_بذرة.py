#!/usr/bin/env python3
"""فحص البذرة: نهج بلا Rust. (بايثون هون سكربت فحص بس؛ ما بيستعمل lang0.)

  1. البذرة بتعيد إنتاج حالها: البذرة على «مترجم_wasm.nahj» = البذرة بايت ببايت.
  2. وحدة الأعداد بتنبني من البذرة (مترجم rtmode ← وحدة التشغيل) = «بذرة/تشغيل_أعداد.nw».
  3. الـ25 بـ«نهج-wasm.mjs» (مع وحدة الأعداد وبدونها) مطابقة لـ«بذرة/المتوقع_25».

  python فحص_بذرة.py
  python فحص_بذرة.py --جدّد        يعيد بناء البذرة ووحدة الأعداد من البذرة الحالية (بلا Rust)
  NAHJ_EXE=... python فحص_بذرة.py --متوقع   يكتب «المتوقع_25» من المحرك (مرة وحدة، لما تتغير الـ25)
"""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SEED_DIR = os.path.join(HERE, "بذرة")
SEED = os.path.join(SEED_DIR, "مترجم.nw")
FULL = os.path.join(SEED_DIR, "تشغيل_كامل.nw")
DIAGNOSER = os.path.join(SEED_DIR, "تشخيص.nw")
EXPECTED = os.path.join(SEED_DIR, "المتوقع_25")
sys.path.insert(0, HERE)
import ابنِ as build  # noqa: E402
sys.path.insert(0, os.path.join(HERE, "تشغيل-نهج"))
import ابنِ_كامل as full_build  # noqa: E402


def node(program, *args):
    env = dict(os.environ)
    env.pop("NAHJ_RUNTIME_WASM", None)
    r = subprocess.run(["node", os.path.join(HERE, "شغّل_wasm.mjs"), program, *args], capture_output=True, env=env, timeout=300)
    if r.returncode != 0:
        raise SystemExit("node فشل: " + r.stderr.decode("utf-8", "replace")[:800])
    return r.stdout


def write(path, data):
    with open(path, "wb") as f:
        f.write(data)


def read(path):
    with open(path, "rb") as f:
        return f.read()


def text(path):
    with open(path, encoding="utf-8-sig") as f:
        return f.read()


def from_seed(seed, tmp):
    """(المترجم الجديد، وحدة التشغيل الكاملة) مبنيين من البذرة «seed»"""
    source = os.path.join(tmp, "المترجم.nahj")
    write(source, text(os.path.join(HERE, "مترجم_wasm.nahj")).encode("utf-8"))
    compiler = node(seed, source)
    rt_source = os.path.join(tmp, "مترجم_تشغيل.nahj")
    base = build.build_wasm()
    rt_text = base[: -len(build.ENTRY) - 1] + full_build.patched_rt_generator() + "\nقل ترجم_تشغيل " + build.m.ENTRY_INPUT + "\n"
    write(rt_source, rt_text.encode("utf-8"))
    rt_compiler = os.path.join(tmp, "مترجم_تشغيل.nw")
    write(rt_compiler, node(seed, rt_source))
    files = os.path.join(tmp, "ملفات_التشغيل.nahj")
    write(files, "\n".join(text(os.path.join(HERE, "تشغيل-نهج", n)) for n in full_build.FILES).encode("utf-8"))
    return compiler, node(rt_compiler, files)


def programs():
    listing = text(os.path.join(HERE, "البرامج-الـ25.txt"))
    root = os.path.dirname(HERE)
    names = [line.strip() for line in listing.splitlines() if line.strip() and not line.startswith("#")]
    return [(rel, os.path.join(root, rel)) for rel in names]


def expected_name(rel):
    return os.path.join(EXPECTED, rel.replace("/", "__") + ".out")


def main(argv):
    if "--متوقع" in argv:
        exe = os.environ["NAHJ_EXE"]
        os.makedirs(EXPECTED, exist_ok=True)
        for rel, path in programs():
            r = subprocess.run([exe, path], capture_output=True, stdin=subprocess.DEVNULL, timeout=60)
            write(expected_name(rel), str(r.returncode).encode() + b"\n" + r.stdout)
        print("انكتب المتوقع للـ%d" % len(programs()))
        return 0
    with tempfile.TemporaryDirectory() as tmp:
        compiler, numbers = from_seed(SEED, tmp)
        if "--جدّد" in argv:
            # مرحلتين: البذرة الجديدة لازم تعيد إنتاج حالها
            write(SEED, compiler)
            again, numbers = from_seed(SEED, tmp)
            write(SEED, again)
            write(FULL, numbers)
            write(DIAGNOSER, node(SEED, os.path.join(HERE, "تشخيص.nahj")))
            compiler = again
        same = compiler == read(SEED)
        same_numbers = numbers == read(FULL)
        same_diagnoser = node(SEED, os.path.join(HERE, "تشخيص.nahj")) == read(DIAGNOSER)
    print("البذرة بتعيد إنتاج حالها: %s (%d بايت)" % ("نعم" if same else "لا", len(compiler)))
    print("وحدة التشغيل بنهج من البذرة مطابقة: %s (%d بايت)" % ("نعم" if same_numbers else "لا", len(numbers)))
    print("المشخّص من البذرة مطابق: %s" % ("نعم" if same_diagnoser else "لا"))
    ok = {False: 0, True: 0}
    for rel, path in programs():
        want = read(expected_name(rel))
        for with_numbers in (False, True):
            env = {k: v for k, v in os.environ.items() if k not in ("NAHJ_EXE", "NAHJ_RUNTIME_WASM")}
            cmd = ["node", os.path.join(HERE, "نهج-wasm.mjs")] + (["--نهج-رن"] if with_numbers else []) + [path]
            r = subprocess.run(cmd, capture_output=True, stdin=subprocess.DEVNULL, env=env, timeout=120)
            got = str(r.returncode).encode() + b"\n" + r.stdout
            if got == want:
                ok[with_numbers] += 1
            else:
                print("فشل %s%s: %s" % (rel, " (نهج-رن)" if with_numbers else "", r.stderr.decode("utf-8", "replace")[:300]))
    total = len(programs())
    print("الـ%d بالأمر الجديد: %d/%d، ومع تشغيل نهج: %d/%d" % (total, ok[False], total, ok[True], total))
    return 0 if same and same_numbers and same_diagnoser and ok[False] == ok[True] == total else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
