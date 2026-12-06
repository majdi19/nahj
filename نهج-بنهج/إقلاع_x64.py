#!/usr/bin/env python3
"""الإقلاع الذاتي لمترجم x64 من الصفر على محرك Rust (بيلزم بس لعمل بذرة جديدة لما البذرة القديمة ما بتقدر؛
البناء العادي «ابنِ_x64.ps1» بلا بايثون ولا Rust).

  مرحلة 1: محرك Rust بيشغّل المترجم على مصدره فبيطبع الملف ست عشري، ومنحوّله لـ«مترجم1.exe».
  مرحلة 2: «مترجم1.exe المصدر مترجم2.exe» (بلا Rust ولا بايثون).
  مرحلة 3: «مترجم2.exe المصدر مترجم3.exe».
النجاح: التلاتة متطابقين بايت بايت، و«--اجمع» تبع المترجم بيطلع نفس مصدر «ابنِ_x64.py».

  python إقلاع_x64.py            الملفات بـbuild/x64-standalone/boot
  python إقلاع_x64.py --بذرة     وبعد النجاح بينسخ مترجم3.exe على «بذرة_x64/نهج_x64.exe»
"""
import ctypes
import hashlib
import importlib
import os
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
build = importlib.import_module("ابنِ_x64")
driver = importlib.import_module("ترجم_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/boot'
SEED = os.path.join(HERE, "بذرة_x64", "نهج_x64.exe")


class Counters(ctypes.Structure):
    _fields_ = [("cb", ctypes.c_ulong), ("faults", ctypes.c_ulong)] + [
        (name, ctypes.c_size_t)
        for name in ("peak_set", "set", "peak_paged", "paged", "peak_nonpaged", "nonpaged", "pagefile", "peak_pagefile")
    ]


def run(args, timeout=600):
    """(رمز الخروج، stdout، stderr، ثواني، ذروة الذاكرة المحجوزة م.ب)"""
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = time.perf_counter()
        p = subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=out, stderr=err)
        try:
            p.wait(timeout)
        except subprocess.TimeoutExpired:
            p.kill()
            p.wait()
        seconds = time.perf_counter() - start
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(p._handle)), ctypes.byref(counters), counters.cb)
        out.seek(0)
        err.seek(0)
        return p.returncode, out.read(), err.read(), seconds, counters.peak_pagefile // (1 << 20)


def stage(number, args):
    exe = os.path.join(OUT, "مترجم%d.exe" % number)
    if os.path.exists(exe):
        os.remove(exe)
    if number > 1:
        args = args + [exe]
    code, out, err, seconds, peak = run(args)
    print("مرحلة %d: رمز %s، %.1f ثانية، ذروة الذاكرة %d م.ب" % (number, code, seconds, peak))
    if code != 0:
        print(out.decode("utf-8", "replace")[-1500:])
        print(err.decode("utf-8", "replace")[-1500:])
        raise SystemExit(1)
    if number == 1:
        with open(exe, "wb") as f:
            f.write(bytes.fromhex(out.decode("ascii").strip()))
    with open(exe, "rb") as f:
        data = f.read()
    print("        %s: %d بايت، sha256 %s" % (os.path.basename(exe), len(data), hashlib.sha256(data).hexdigest()))
    return exe, data


def main(argv):
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    os.makedirs(OUT, exist_ok=True)
    source = build.compiler_source().encode("utf-8")
    source_path = os.path.join(OUT, "مترجم_x64.nahj")
    with open(source_path, "wb") as f:
        f.write(source)
    print("المصدر: %d سطر، %d بايت" % (source.count(b"\n"), len(source)))
    program_path = os.path.join(OUT, "مرحلة1.nahj")
    with open(program_path, "wb") as f:
        f.write(build.program(source.decode("utf-8")).encode("utf-8"))
    first, a = stage(1, [driver.ENGINE, program_path])
    second, b = stage(2, [first, source_path])
    third, c = stage(3, [second, source_path])
    same = a == b == c
    print("متطابقين بايت بايت: %s" % ("نعم" if same else "لا"))
    assembled = os.path.join(OUT, "مترجم_x64-مجمّع.nahj")
    if os.path.exists(assembled):
        os.remove(assembled)
    code, _, err, _, _ = run([third, "--اجمع", HERE, assembled])
    matches = code == 0
    if matches:
        with open(assembled, "rb") as f:
            matches = f.read() == source
    print("تجميع المترجم بلا بايثون مطابق: %s %s" % ("نعم" if matches else "لا", err.decode("utf-8", "replace").strip()))
    if os.path.exists(SEED):
        with open(SEED, "rb") as f:
            print("البذرة المحفوظة مطابقة: %s" % ("نعم" if f.read() == c else "لا"))
    if same and matches and "--بذرة" in argv:
        os.makedirs(os.path.dirname(SEED), exist_ok=True)
        shutil.copyfile(third, SEED)
        print("انكتبت البذرة: " + SEED)
    return 0 if same and matches else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
