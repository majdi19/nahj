#!/usr/bin/env python3
"""فحص جامع الذاكرة لـx64 (الجامع جوّا «تشغيل_x64.asm»): بيترجم برامج نهج وبيقارنها مع المحرك وبيقيس قمة الذاكرة.

  python فحص_جامع_x64.py ضغط           برامج «ضغط_جامع_x64/»: الناتج مطابق للمحرك وقمة الذاكرة تحت الحد
  python فحص_جامع_x64.py تعذيب [ن]     الـ25 وبرامج «قياس_x64/» (ومعها «إدخال») والجامع بيشتغل كل ن تخصيص (الافتراضي 1) مع سمّ بالميّت
  python فحص_جامع_x64.py عادي           نفس البرامج والجامع بوضعه العادي
  python فحص_جامع_x64.py ذاتي [ن]       المترجم بيترجم حاله بالجامع: المراحل 1 و2 و3 بايت ببايت، والوقت وقمة الذاكرة
  python فحص_جامع_x64.py ملف.nahj [ن]   برنامج واحد: الناتج ورمز الخروج وقمة الذاكرة
وضع التعذيب بيغيّر سطر «gc_stress_every» وقت البناء بس (دالة patched).
"""
import ctypes
import ctypes.wintypes as wt
import glob
import importlib
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
build = importlib.import_module("ابنِ_x64")
driver = importlib.import_module("ترجم_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-gc/out'
STRESS = 0
plain_read = build.m.read


def swap(text, old, new):
    if text.count(old) != 1:
        raise SystemExit("قطعة الوصل طلعت %d مرة: %r" % (text.count(old), old[:60]))
    return text.replace(old, new)


def patched(path):
    """«تشغيل_x64.asm» بوضع التعذيب: الجامع بيشتغل كل STRESS تخصيص وبيسمّم الميّت. غير هيك الملفات متل ما هي."""
    text = plain_read(path)
    if STRESS and os.path.basename(path) == "تشغيل_x64.asm":
        return swap(text, "gc_stress_every:\ndq 0\n", "gc_stress_every:\ndq %d\n" % STRESS)
    return text


build.m.read = patched


class Counters(ctypes.Structure):
    _fields_ = [("cb", wt.DWORD), ("faults", wt.DWORD)] + [(n, ctypes.c_size_t) for n in (
        "peak", "ws", "a", "b", "c", "d", "pagefile", "peak_pagefile")]


def run(args, timeout=600, data=None):
    """(رمز الخروج، stdout، stderr، قمة الذاكرة بالميجا)"""
    p = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                         stdin=subprocess.DEVNULL if data is None else subprocess.PIPE)
    try:
        out, err = p.communicate(data, timeout=timeout)
    except subprocess.TimeoutExpired:
        p.kill()
        p.communicate()
        return None, b"", b"timeout", 0
    c = Counters()
    c.cb = ctypes.sizeof(c)
    ctypes.windll.psapi.GetProcessMemoryInfo(wt.HANDLE(int(p._handle)), ctypes.byref(c), c.cb)
    return p.returncode, out, err, c.peak / 1048576


def check(path, limit_mb=None):
    exe = os.path.join(OUT, os.path.splitext(os.path.basename(path))[0] + ("-s%d" % STRESS if STRESS else "") + ".exe")
    ok, message = driver.compile_file(path, exe)
    if not ok:
        return "مرفوض", message.strip().split("\n")[0][:100]
    # حالات «اسأل»: جنبها ملف «.in» هو stdin
    feed = os.path.splitext(path)[0] + ".in"
    data = open(feed, "rb").read() if os.path.exists(feed) else b""
    want = subprocess.run([driver.ENGINE, path], capture_output=True, timeout=900, input=data)
    rc, out, err, peak = run([exe], data=data)
    note = "قمة %.0f ميجا" % peak
    if (rc, out) != (want.returncode, want.stdout):
        return "مختلف", "رمز %s مقابل %d | %s | %s" % (rc, want.returncode, err.decode("utf-8", "replace").strip()[:120], note)
    if limit_mb and peak > limit_mb:
        return "ذاكرة", note + " فوق الحد %d" % limit_mb
    return "مطابق", note


def many(paths, limit_mb=None):
    counts = {}
    for path in paths:
        state, detail = check(path, limit_mb)
        counts[state] = counts.get(state, 0) + 1
        print("%s  %s  %s" % (state, os.path.basename(path), detail), flush=True)
    print("المجموع:", "، ".join("%s %d" % kv for kv in counts.items()))
    return counts.get("مختلف", 0) + counts.get("ذاكرة", 0)


def usual():
    names = [l.strip() for l in plain_read(os.path.join(HERE, "البرامج-الـ25.txt")).split("\n") if l.strip() and not l.startswith("#")]
    root = os.path.dirname(HERE)
    paths = [os.path.join(root, n) if not os.path.isabs(n) else n for n in names]
    return [p for p in paths if os.path.exists(p)] + sorted(glob.glob(os.path.join(HERE, "قياس_x64", "*.nahj"))) \
        + sorted(glob.glob(os.path.join(HERE, "قياس_x64", "إدخال", "*.nahj")))


def selfhost():
    """المترجم المستقل مبني بالجامع، وبيترجم مصدره مرتين: كل المراحل لازم تطلع نفس البايتات."""
    import hashlib
    import time
    tag = "-s%d" % STRESS if STRESS else ""
    source = os.path.join(OUT, "مترجم_x64%s.nahj" % tag)
    build.m.write_bytes(source, build.compiler_source().encode("utf-8"))
    stages = [os.path.join(OUT, "stage%d%s.exe" % (i, tag)) for i in (1, 2, 3)]
    ok, message = driver.compile_file(source, stages[0], timeout=1800)
    if not ok:
        print("المرحلة 1 انرفضت:", message[:300])
        return 1
    for i in (1, 2):
        if os.path.exists(stages[i]):
            os.remove(stages[i])
        began = time.time()
        rc, out, err, peak = run([stages[i - 1], source, stages[i]], 3000)
        print("المرحلة %d: رمز %s، %.1f ث، قمة %.0f ميجا %s" % (i + 1, rc, time.time() - began, peak, err.decode("utf-8", "replace").strip()[:200]), flush=True)
        if rc != 0 or not os.path.exists(stages[i]):
            return 1
    sums = [hashlib.sha256(open(s, "rb").read()).hexdigest()[:12] for s in stages]
    same = len(set(sums)) == 1
    print("البصمات:", " ".join(sums), "| متطابقة" if same else "| مختلفة")
    return 0 if same else 1


def main(argv):
    global STRESS
    sys.stdout.reconfigure(encoding="utf-8")
    os.makedirs(OUT, exist_ok=True)
    mode = argv[1] if len(argv) > 1 else "ضغط"
    if mode == "ضغط":
        return many(sorted(glob.glob(os.path.join(HERE, "ضغط_جامع_x64", "*.nahj"))), 400)
    if mode in ("تعذيب", "عادي"):
        STRESS = (int(argv[2]) if len(argv) > 2 else 1) if mode == "تعذيب" else 0
        return many(usual())
    STRESS = int(argv[2]) if len(argv) > 2 else 0
    if mode == "ذاتي":
        return selfhost()
    return many([mode])


if __name__ == "__main__":
    sys.exit(1 if main(sys.argv) else 0)
