"""حد قمة ذاكرة مترجم x64 (قرار «قرارات/10-حد-ذاكرة-الترجمة.md»).
python نهج-بنهج/فحص_ذاكرة_ترجمة_x64.py [مترجم.exe]    (الافتراضي بذرة هالشجرة)
بالحد: قمة (Peak Working Set) ترجمة مدخل ثابت (مصدر المترجم عند 1a4f8ae)، وسيط 3.
في مستودع بلا تاريخ المراجعة، مرّر مسار المدخل الثابت في NAHJ_X64_BASELINE_SOURCE.
للمعلومة بلا حد: قمة ترجمة مصدر هالشجرة."""
import ctypes
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile

sys.stdout.reconfigure(encoding="utf-8")
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
FIXED_REV = "1a4f8ae"


class Counters(ctypes.Structure):
    _fields_ = [("cb", ctypes.c_ulong), ("faults", ctypes.c_ulong)] + [
        (n, ctypes.c_size_t) for n in ("peak_set", "set", "peak_paged", "paged", "peak_nonpaged", "nonpaged", "pagefile", "peak_pagefile")]


def peak_mb(compiler, source, out):
    p = subprocess.Popen([compiler, source, out], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
    p.wait(300)
    c = Counters()
    c.cb = ctypes.sizeof(c)
    ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(p._handle)), ctypes.byref(c), c.cb)
    if p.returncode:
        sys.exit("فشلت الترجمة (رمز %d): %s" % (p.returncode, source))
    return c.peak_set >> 20


def main():
    seed = os.path.join(HERE, "بذرة_x64", "نهج_x64.exe")
    compiler = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else seed
    with open(os.path.join(ROOT, "scripts", "budgets.json"), encoding="utf-8") as f:
        limit = json.load(f)["x64_compile_peak_mb"]
    with tempfile.TemporaryDirectory() as tmp:
        fixed = os.environ.get("NAHJ_X64_BASELINE_SOURCE")
        if not fixed:
            blob = subprocess.run(["git", "-C", ROOT, "archive", FIXED_REV, "نون-بنون"], check=True, capture_output=True).stdout
            with tarfile.open(fileobj=io.BytesIO(blob)) as archive:
                archive.extractall(tmp, filter="data")
            old = os.path.join(tmp, "نون-بنون")
            fixed = os.path.join(tmp, "fixed.noon")
            subprocess.run([os.path.join(old, "بذرة_x64", "نون_x64.exe"), "--اجمع", old, fixed], check=True, capture_output=True, timeout=120)
        own = os.path.join(tmp, "own.nahj")
        out = os.path.join(tmp, "out.exe")
        subprocess.run([compiler, "--اجمع", HERE, own], check=True, capture_output=True, timeout=120)
        a = sorted(peak_mb(compiler, fixed, out) for _ in range(3))
        b = sorted(peak_mb(compiler, own, out) for _ in range(3))
        print("x64_compile_peak_mb (مدخل ثابت): %d ميجا، الحد %d" % (a[1], limit))
        print("بمصدره (بلا حد): %d ميجا، المصدر %d ك.ب" % (b[1], os.path.getsize(own) // 1024))
    if a[1] > limit:
        sys.exit("فشل: قمة ذاكرة الترجمة فوق الحد")


main()
