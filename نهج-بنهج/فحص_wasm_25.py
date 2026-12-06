#!/usr/bin/env python3
"""فحص خلفية wasm على الـ25 المثبّتة.

لكل برنامج: «مترجم_wasm.nahj» (على المحرك) بيترجمه، وnode بيشغّل الناتج، ولازم stdout ورمز الخروج يطابقوا
تشغيل البرنامج مباشرة على المحرك.

  python فحص_wasm_25.py [-v] [--فقط جزء_من_الاسم]
  python فحص_wasm_25.py --برنامج ملف.nahj      يترجم برنامج واحد ويشغّله ويقارن

المحرك من NAHJ_EXE (متل «شغّل.py»).
"""
import os
import subprocess
import sys
import tempfile
import time

import مشترك as m

HERE = os.path.dirname(os.path.abspath(__file__))
COMPILER = os.path.join(HERE, "مترجم_wasm.nahj")
RUNNER = os.path.join(HERE, "شغّل_wasm.mjs")


def compile_wasm(source, compiler=None, timeout=120):
    """مترجم wasm على المحرك: (رمز الخروج، نص NOONWASM1، stderr)."""
    if compiler is None:
        compiler = m.read(COMPILER)
    r = m.host.run_program(m.lang0_program(source, compiler), timeout)
    return r.returncode, r.stdout, r.stderr


def run_wasm(path, args=(), timeout=60):
    return subprocess.run(["node", RUNNER, path, *args], stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout)


def check(path, tmp, compiler):
    """(نجح، سبب، زمن الترجمة، زمن التشغيل)"""
    want_rc, want = m.run_nahj_file(path)
    t = time.perf_counter()
    rc, code, err = compile_wasm(m.read(path), compiler)
    compile_time = time.perf_counter() - t
    if rc != 0:
        return False, "الترجمة فشلت: " + err.decode("utf-8", "replace").strip()[:600], compile_time, 0.0
    out = os.path.join(tmp, "ناتج.nw")
    m.write_bytes(out, code)
    t = time.perf_counter()
    try:
        r = run_wasm(out)
    except subprocess.TimeoutExpired:
        return False, "التشغيل تعدّى المهلة", compile_time, 60.0
    run_time = time.perf_counter() - t
    if (r.returncode, r.stdout) == (want_rc, want):
        return True, "", compile_time, run_time
    reason = "رمز الخروج: المطلوب %d، الطالع %d" % (want_rc, r.returncode)
    if r.stdout != want:
        reason += " | " + __import__("فحص_25").first_difference(want, r.stdout)
    if r.stderr:
        reason += " | stderr: " + r.stderr.decode("utf-8", "replace").strip()[:600]
    return False, reason, compile_time, run_time


def main(argv):
    verbose = "-v" in argv
    compiler = m.read(COMPILER)
    if "--برنامج" in argv:
        names = [(argv[argv.index("--برنامج") + 1],) * 2]
    else:
        names = m.programs_25()
    if "--فقط" in argv:
        wanted = argv[argv.index("--فقط") + 1]
        names = [n for n in names if wanted in n[0]]
    passed = 0
    with tempfile.TemporaryDirectory() as tmp:
        for rel, path in names:
            ok, reason, tc, tr = check(path, tmp, compiler)
            passed += ok
            if verbose or not ok:
                print("%s %-45s ترجمة %.2fs تشغيل %.3fs" % ("نجح" if ok else "فشل", rel, tc, tr), flush=True)
            if not ok:
                print("     " + reason, flush=True)
    print("stdout ورمز الخروج: %d/%d" % (passed, len(names)))
    return 0 if passed == len(names) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
