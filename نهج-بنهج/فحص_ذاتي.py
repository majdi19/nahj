#!/usr/bin/env python3
"""مفسّر جوّا مفسّر: lang0 يشغّل مفسر.nahj، وهاد يشغّل نسخة من مفسر.nahj (كبرنامج ضيف)، وهاي تشغّل برنامج صغير.

المطلوب: ناتج المستوى الثاني = ناتج التشغيل المباشر حرفيًا ورمز الخروج.
بيطبع الأزمنة الثلاثة: مباشر، طبقة وحدة، طبقتين.

  python فحص_ذاتي.py                البرنامج الصغير المدمج
  python فحص_ذاتي.py برنامج.nahj     برنامج من ملف
  python فحص_ذاتي.py --كل-25         كل الـ25 بطبقتين
"""
import importlib
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
run = importlib.import_module("شغّل")
check = importlib.import_module("فحص_25")

SMALL = """\
عرّف مضروب ن
    إذا ن يساوي 0 فأرجع 1
    أرجع ن * مضروب (ن - 1)
ليكن ل = قائمة فارغة
لكل ع من 1 إلى 10
    أضف (مضروب ع) إلى ل
قل ل
قل "المجموع {مجموع ل}" و 1 / 3
ليكن عد = قاموس فارغ
لكل ك في قسّم "ب أ ب" عند " "
    إذا ك ضمن عد
        ضع ((قيمة ك من عد) + 1) في عد عند ك
    وإلا
        ضع 1 في عد عند ك
قل عد و 2 ^ 100
"""

TIMEOUT = 600


def timed(fn, *args):
    t = time.perf_counter()
    r = fn(*args)
    return r, time.perf_counter() - t


def one(name, source, verbose=True):
    direct, td = timed(run.run_program, source, TIMEOUT)
    once, t1 = timed(run.run_interpreted, source, TIMEOUT)
    # الطبقة الثانية: الضيف هو المفسر نفسه مع نداء «فسّر» على البرنامج الصغير
    twice, t2 = timed(run.run_interpreted, run.combined(source), TIMEOUT)
    ok = direct.stdout == twice.stdout and direct.returncode == twice.returncode
    if verbose or not ok:
        print("%s %-45s مباشر %.3fs | طبقة %.3fs | طبقتين %.3fs" % ("نجح" if ok else "فشل", name, td, t1, t2))
    if not ok:
        print("     رمز الخروج: المطلوب %d، الطالع %d" % (direct.returncode, twice.returncode))
        if direct.stdout != twice.stdout:
            print("     " + check.first_difference(direct.stdout, twice.stdout))
        err = twice.stderr.decode("utf-8", "replace").strip()
        if err:
            print("     stderr: " + "\n             ".join(err.split("\n")[:8]))
    return ok, td, t1, t2, direct


def main(argv):
    if "--كل-25" in argv:
        items = [(rel, run.read(os.path.join(check.ROOT, rel))) for rel in check.programs()]
    elif len(argv) > 1:
        items = [(argv[1], run.read(argv[1]))]
    else:
        items = [("البرنامج الصغير", SMALL)]
    passed = 0
    sums = [0.0, 0.0, 0.0]
    for name, source in items:
        ok, td, t1, t2, direct = one(name, source)
        passed += ok
        sums = [a + b for a, b in zip(sums, (td, t1, t2))]
        if len(items) == 1:
            sys.stdout.write("--- الناتج ---\n" + direct.stdout.decode("utf-8", "replace"))
    print("النتيجة: %d/%d" % (passed, len(items)))
    print(
        "المجموع: مباشر %.3fs، طبقة %.3fs (%.1f ضعف)، طبقتين %.3fs (%.1f ضعف المباشر)"
        % (sums[0], sums[1], sums[1] / sums[0], sums[2], sums[2] / sums[0])
    )
    print("حجم المفسر: %d سطر" % run.read(run.CORE).count("\n"))
    return 0 if passed == len(items) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
