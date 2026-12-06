#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""الـ25 (أو برامج تانية) على wasm بوحدة التشغيل الكاملة بنهج: stdout ورمز الخروج مطابقين للمحرك.

  python ابنِ_كامل.py          (مرة، أو بعد أي تعديل بملفات التشغيل)
  python فحص_كامل_25.py [-v] [--فقط جزء] [--ملفات a.nahj b.nahj ...]
المحرك: NAHJ_EXE. بدون NAHJ_RUNTIME_WASM: بيستعمل «تشغيل_كامل.nw» جنب هالملف.
"""
import importlib
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, ROOT)
sys.stdout.reconfigure(encoding="utf-8")
import مشترك as m  # noqa: E402

wasm = importlib.import_module("فحص_wasm_25")
RUNNER = os.path.join(HERE, "شغّل_كامل.mjs")
NW = os.path.join(HERE, "تشغيل_كامل.nw")


def run_full(path, timeout=120):
    env = dict(os.environ, NAHJ_RUNTIME_WASM=NW)
    return subprocess.run(["node", RUNNER, path], stdin=subprocess.DEVNULL, capture_output=True, env=env, timeout=timeout)


def check(path, tmp, compiler):
    want_rc, want = m.run_nahj_file(path)
    rc, code, err = wasm.compile_wasm(m.read(path), compiler)
    if rc != 0:
        return False, "الترجمة فشلت: " + err.decode("utf-8", "replace")[:300]
    out = os.path.join(tmp, "ناتج.nw")
    m.write_bytes(out, code)
    try:
        r = run_full(out)
    except subprocess.TimeoutExpired:
        return False, "مهلة"
    if (r.returncode, r.stdout) == (want_rc, want):
        return True, ""
    reason = "رمز الخروج: المطلوب %d، الطالع %d" % (want_rc, r.returncode)
    if r.stdout != want:
        reason += " | " + importlib.import_module("فحص_25").first_difference(want, r.stdout)
    if r.stderr:
        reason += " | stderr: " + r.stderr.decode("utf-8", "replace").strip()[:500]
    return False, reason


def main(argv):
    verbose = "-v" in argv
    compiler = m.read(wasm.COMPILER)
    if "--ملفات" in argv:
        names = [(p, p) for p in argv[argv.index("--ملفات") + 1:]]
    else:
        names = m.programs_25()
    if "--فقط" in argv:
        names = [n for n in names if argv[argv.index("--فقط") + 1] in n[0]]
    passed = 0
    with tempfile.TemporaryDirectory() as tmp:
        for rel, path in names:
            ok, reason = check(path, tmp, compiler)
            passed += ok
            if verbose or not ok:
                print("%s %s" % ("نجح" if ok else "فشل", rel), flush=True)
            if not ok:
                print("     " + reason, flush=True)
    print("stdout ورمز الخروج: %d/%d" % (passed, len(names)))
    return 0 if passed == len(names) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
