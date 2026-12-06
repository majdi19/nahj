#!/usr/bin/env python3
"""حالات تراجع ثابتة لخلفية wasm بالوضعين مقابل المحرك («حالات_wasm/*.nahj»)، وحد زمني لبرنامج القوائم.

  python فحص_حالات_wasm.py          المحرك: NAHJ_EXE. وحدة التشغيل بنهج: «بذرة/تشغيل_كامل.nw» (أو NAHJ_FULL_NW)
"""
import glob
import importlib
import os
import sys
import tempfile
import time

import مشترك as m
import فحص_wasm_25 as w

HERE = os.path.dirname(os.path.abspath(__file__))
random_check = importlib.import_module("فحص_wasm_عشوائي")
# برنامج القوائم (200 ألف عنصر) كان بياخد أكتر من 150 ث بالوضع الكامل بسبب نسخ تربيعي
PERF = os.path.join(HERE, "قياس_wasm", "قوائم.nahj")
PERF_SECONDS = 20
# فروق معروفة لسا مفتوحة: بتنطبع «مفتوح» وما بتفشّل الفحص (ولو صارت تنجح بتنطبع «نجح»)
KNOWN_OPEN = {("gb9c.nahj", "js"), ("gb9c_zwnj.nahj", "نهج")}


def main():
    compiler = m.read(w.COMPILER)
    cases = sorted(glob.glob(os.path.join(HERE, "حالات_wasm", "*.nahj"))) + [PERF]
    bad = total = opened = 0
    with tempfile.TemporaryDirectory() as tmp:
        out = os.path.join(tmp, "ناتج.nw")
        for path in cases:
            want = m.run_nahj_file(path)
            rc, code, err = w.compile_wasm(m.read(path), compiler)
            if rc == 0:
                m.write_bytes(out, code)
            for mode in ["js", "نهج"]:
                total += 1
                t = time.perf_counter()
                got, stderr = random_check.run_mode(mode, out) if rc == 0 else (("ترجمة", b""), err)
                spent = time.perf_counter() - t
                ok = got == want and (path != PERF or spent < PERF_SECONDS)
                known = not ok and (os.path.basename(path), mode) in KNOWN_OPEN
                bad += not ok and not known
                opened += known
                label = "نجح" if ok else "مفتوح" if known else "فشل"
                print("%s %-22s %-4s %.2f ث" % (label, os.path.basename(path), mode, spent), flush=True)
                if not ok and got != want:
                    print("     رمز المطلوب %s الطالع %s | %s" % (
                        want[0], got[0], importlib.import_module("فحص_25").first_difference(want[1], got[1])))
                    print("     " + stderr.decode("utf-8", "replace").strip()[:200])
    print("النتيجة: %d/%d، ومفتوح معروف: %d" % (total - bad - opened, total, opened))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
