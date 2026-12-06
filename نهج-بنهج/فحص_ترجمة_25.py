#!/usr/bin/env python3
"""رقم النجاح 2 (ومعه 6): الـ25 المثبّتة.

لكل برنامج: يترجمه المترجم على المحرك، ويترجمه المترجم المترجَم (م2)، ولازم الملفين يتطابقوا بايت ببايت؛
وبعدين stdout ورمز خروج الملف الطالع لازم يطابقوا تشغيل البرنامج مباشرة على المحرك.
وكل ملف طالع بينقبل بـ ast.parse(feature_version=(3, 10)).
"""
import ast
import os
import sys
import tempfile
import time

import مشترك as m


def parses_310(code):
    try:
        ast.parse(code.decode("utf-8"), feature_version=(3, 10))
        return True
    except SyntaxError as e:
        print("     3.10:", e)
        return False


def main():
    same = passed = py310 = 0
    names = m.programs_25()
    verbose = "-v" in sys.argv
    t0 = time.perf_counter()
    with tempfile.TemporaryDirectory() as tmp:
        paths, _, blobs = m.bootstrap(tmp)
        compiled = paths[1]
        for rel, path in names:
            source = m.read(path)
            rc0, code0 = m.compile_on_lang0(source)
            source_path = os.path.join(tmp, "برنامج.nahj")
            m.write_bytes(source_path, source.encode("utf-8"))
            rc2, code2 = m.compile_with(compiled, source_path)
            equal = rc0 == 0 and rc2 == 0 and code0 == code2
            same += equal
            want_rc, want = m.run_nahj_file(path)
            got_rc, got = m.run_code(code2) if rc2 == 0 else (None, b"")
            ok = rc2 == 0 and (want_rc, want) == (got_rc, got)
            passed += ok
            py310 += rc2 == 0 and parses_310(code2)
            if verbose or not (ok and equal):
                print("%s %s | رمز المطلوب %s الطالع %s | ملف المرحلتين %s" % (
                    "نجح" if ok else "فشل", rel, want_rc, got_rc, "متطابق" if equal else "مختلف"))
                if not ok:
                    check = __import__("فحص_25")
                    print("     " + check.first_difference(want, got))
    print("stdout ورمز الخروج: %d/%d" % (passed, len(names)))
    print("المترجم على المحرك = المترجم المترجَم (بايت ببايت): %d/%d" % (same, len(names)))
    print("مقبول بنحو 3.10: %d/%d" % (py310, len(names)))
    print("الزمن الكلي: %.1f ث" % (time.perf_counter() - t0))
    return 0 if passed == same == py310 == len(names) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
