#!/usr/bin/env python3
"""يترجم كل برنامج لـexe بالمترجم المكتوب بنهج، ويقارن stdout (بايت بايت) ورمز الخروج مع محرك Rust.

  python فحص_x64.py              الـ25 («البرامج-الـ25.txt») وبرامج «قياس_x64/»
  python فحص_x64.py ملف...       ملفات معيّنة
NAHJ_X64=مسار «نهج_x64.exe»: الترجمة بالمترجم المستقل بدل المحرك.
الملفات المبنية بتروح على build/x64-standalone/out. المحرك من NAHJ_EXE.
"""
import glob
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import importlib

driver = importlib.import_module("ترجم_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/out'


def run(args, timeout=60):
    r = subprocess.run(args, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)
    return r.returncode, r.stdout, r.stderr


def compile_file(path, exe):
    """(نجح؟، رسالة الرفض): بالمترجم المستقل إذا NAHJ_X64، وإلا على المحرك."""
    standalone = os.environ.get("NAHJ_X64")
    if not standalone:
        return driver.compile_file(path, exe)
    if os.path.exists(exe):
        os.remove(exe)
    rc, _, err = run([standalone, path, exe], 300)
    message = err.decode("utf-8", "replace")
    if rc != 0 and os.path.exists(exe):
        raise SystemExit("المترجم فشل وترك ملف: " + exe)
    return rc == 0, message


def check(path, number):
    """(الحالة، تفصيل): مطابق / مختلف / مرفوض"""
    exe = os.path.join(OUT, "p%02d-%s.exe" % (number, os.path.splitext(os.path.basename(path))[0]))
    ok, message = compile_file(path, exe)
    if not ok:
        return "مرفوض", message.strip().split("\n")[0]
    want_rc, want_out, _ = run([driver.ENGINE, path])
    try:
        rc, out, err = run([exe])
    except subprocess.TimeoutExpired:
        return "مختلف", "مهلة"
    if (rc, out) == (want_rc, want_out):
        return "مطابق", ""
    first = next((i for i, (a, b) in enumerate(zip(out, want_out)) if a != b), min(len(out), len(want_out)))
    return "مختلف", "رمز %d مقابل %d، أول فرق بالبايت %d: %r مقابل %r | %s" % (
        rc, want_rc, first, out[first - 20 if first > 20 else 0:first + 30], want_out[first - 20 if first > 20 else 0:first + 30],
        err.decode("utf-8", "replace").strip()[:120])


def group(title, paths):
    counts = {"مطابق": 0, "مختلف": 0, "مرفوض": 0}
    print("== " + title)
    for number, path in enumerate(paths, 1):
        state, detail = check(path, number)
        counts[state] += 1
        print("  %-6s %s %s" % (state, os.path.basename(path), detail))
    print("%s: مطابق %d من %d، مرفوض %d، مختلف %d" % (title, counts["مطابق"], len(paths), counts["مرفوض"], counts["مختلف"]))
    return counts["مختلف"]


def main(argv):
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    os.makedirs(OUT, exist_ok=True)
    if argv[1:]:
        return 1 if group("ملفات", argv[1:]) else 0
    root = os.path.dirname(HERE)
    with open(os.path.join(HERE, "البرامج-الـ25.txt"), encoding="utf-8-sig") as f:
        twenty_five = [os.path.join(root, line.strip()) for line in f if line.strip() and not line.startswith("#")]
    bad = group("الـ25", twenty_five)
    bad += group("قياس_x64", sorted(glob.glob(os.path.join(HERE, "قياس_x64", "*.nahj"))))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
