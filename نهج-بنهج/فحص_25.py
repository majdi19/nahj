#!/usr/bin/env python3
"""يقارن الـ25 المثبّتة: تشغيل مباشر على lang0 مقابل تشغيلها بالمفسر المكتوب بنهج على نفس المحرك.

المطلوب: stdout ورمز الخروج متطابقين حرفيًا. بيطبع N/25 وأول سطر مختلف لكل فشل، والأزمنة.
"""
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, HERE)

import importlib

run = importlib.import_module("شغّل")
LIST = os.path.join(HERE, "البرامج-الـ25.txt")


def programs():
    with open(LIST, encoding="utf-8-sig") as f:
        return [line.strip() for line in f if line.strip() and not line.startswith("#")]


def first_difference(want, got):
    a = want.decode("utf-8", "replace").split("\n")
    b = got.decode("utf-8", "replace").split("\n")
    for i in range(max(len(a), len(b))):
        x = a[i] if i < len(a) else "<ما في سطر>"
        y = b[i] if i < len(b) else "<ما في سطر>"
        if x != y:
            return "سطر %d: المطلوب %r، الطالع %r" % (i + 1, x, y)
    return "نفس الأسطر لكن البايتات مختلفة"


def timed(fn, *args):
    t = time.perf_counter()
    r = fn(*args)
    return r, time.perf_counter() - t


def main():
    passed = 0
    total_direct = 0.0
    total_interp = 0.0
    names = programs()
    verbose = "-v" in sys.argv
    for rel in names:
        path = os.path.join(ROOT, rel)
        direct, td = timed(run.run_file, path, 60)
        interp, ti = timed(run.run_interpreted, run.read(path), 120)
        total_direct += td
        total_interp += ti
        ok = direct.stdout == interp.stdout and direct.returncode == interp.returncode
        passed += ok
        if verbose or not ok:
            print("%s %-45s مباشر %.3fs  بالمفسر %.3fs" % ("نجح" if ok else "فشل", rel, td, ti))
        if not ok:
            print("     رمز الخروج: المطلوب %d، الطالع %d" % (direct.returncode, interp.returncode))
            if direct.stdout != interp.stdout:
                print("     " + first_difference(direct.stdout, interp.stdout))
            err = interp.stderr.decode("utf-8", "replace").strip()
            if err:
                print("     stderr: " + "\n             ".join(err.split("\n")[:6]))
    print("النتيجة: %d/%d" % (passed, len(names)))
    print(
        "الزمن الكلي (مع إقلاع العملية): مباشر %.2fs، بالمفسر %.2fs، البطء %.1f ضعف"
        % (total_direct, total_interp, total_interp / total_direct)
    )
    return 0 if passed == len(names) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
