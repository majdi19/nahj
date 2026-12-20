#!/usr/bin/env python3
"""رقم 7 (بيتسجّل، مش شرط): وقت الإقلاع، ووقت الملف المترجَم مقابل المحرك على حلقة حساب وبرنامج قوائم.

كل زمن مع إقلاع العملية، وأقل قيمة من 3 محاولات.
"""
import hashlib
import os
import sys
import tempfile
import time

import مشترك as m

LOOP = """\
عرّف احسب ن
    ليكن مجموعه = 0
    لكل ي من 1 إلى ن
        مجموعه = (مجموعه + ي * ي) % 1000003
    أرجع مجموعه
عرّف فيبو ن
    إذا ن أصغر من 2 فأرجع ن
    أرجع (فيبو (ن - 1)) + (فيبو (ن - 2))
قل احسب 3000000
قل فيبو 25
"""

LISTS = """\
عرّف مجموع_المواضع ق
    ليكن م = 0
    لكل ي من 1 إلى عدد ق
        م = م + (عنصر ي من ق)
    أرجع م
ليكن ق = قائمة فارغة
لكل ي من 1 إلى 200000
    أضف (ي % 1000) إلى ق
لكل جولة من 1 إلى 3
    لكل ي من 1 إلى عدد ق
        ضع ((عنصر ي من ق) + جولة) في ق عند ي
    قل مجموع_المواضع ق
ليكن كومة = قائمة فارغة
لكل ي من 1 إلى 100000
    أضف ي إلى كومة
ليكن م = 0
طالما (عدد كومة) أكبر من 0
    م = م + (احذف (عدد كومة) من كومة)
قل م
ليكن د = قاموس فارغ
لكل ع في ق
    إذا ع ضمن د
        ضع ((قيمة ع من د) + 1) في د عند ع
    وإلا
        ضع 1 في د عند ع
قل عدد د و مجموع (قيم د)
قل مجموع (مرتبة ق)
"""


def best(fn, rounds=3):
    times, result = [], None
    for _ in range(rounds):
        t = time.perf_counter()
        result = fn()
        times.append(time.perf_counter() - t)
    return min(times), result


def main():
    with tempfile.TemporaryDirectory() as tmp:
        print("الإقلاع:")
        runs = [m.bootstrap(tmp) for _ in range(3)]
        times = [min(r[1][i] for r in runs) for i in range(3)]
        blobs = runs[0][2]
        print("  م1 (المترجم على المحرك) %.2f ث | م2 (python م1) %.2f ث | م3 (python م2) %.2f ث" % tuple(times))
        print("  الحجم: المصدر %d بايت، م2 %d بايت" % (len(m.read(m.COMPILER).encode("utf-8")), len(blobs[1])))
        print("  sha256 م2 = %s" % hashlib.sha256(blobs[1]).hexdigest()[:16])
        compiled = os.path.join(tmp, "م2.py")
        for title, source in (("حلقة حساب (3 ملايين + فيبو 25)", LOOP), ("قوائم وقواميس (200 ألف)", LISTS)):
            path = os.path.join(tmp, "قياس.nahj")
            m.write_bytes(path, source.encode("utf-8"))
            rc, code = m.compile_with(compiled, path)
            if rc != 0:
                raise SystemExit("الترجمة فشلت")
            engine, want = best(lambda: m.run_nahj_file(path))
            python, got = best(lambda: m.run_code(code))
            print("%s: المحرك %.2f ث | المترجَم ببايثون %.2f ث (%.1f ضعف) | الناتج %s" % (
                title, engine, python, python / engine, "مطابق" if want == got else "مختلف"))
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
