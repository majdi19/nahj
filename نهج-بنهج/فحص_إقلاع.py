#!/usr/bin/env python3
"""رقم النجاح 1 (ومعه 6): م1 = المحرك يشغّل المترجم على مصدره، م2 = python م1، م3 = python م2.

المطلوب: م2 = م3 بايت ببايت (وبيتسجّل إذا م1 = م2). المصدر بالمراحل الثلاث هو نص «مترجم.nahj» نفسه
(UTF-8، نهايات سطر LF، بلا BOM). بيفحص كمان إنه «مترجم.nahj» مطابق لمصادره.

  python فحص_إقلاع.py [مجلد_لحفظ_م1_م2_م3]
"""
import ast
import hashlib
import importlib
import os
import sys
import tempfile

import مشترك as m

build = importlib.import_module("ابنِ")


def run(directory):
    source = m.read(m.COMPILER)
    updated = build.build() == source
    print("مترجم.nahj مطابق لمصادره: %s" % ("نعم" if updated else "لا"))
    print("sha256 المصدر  %s" % hashlib.sha256(source.encode("utf-8")).hexdigest())
    _, times, blobs = m.bootstrap(directory)
    for i, blob in enumerate(blobs, 1):
        print("sha256 م%d      %s  (%d بايت، %.2f ث)" % (i, hashlib.sha256(blob).hexdigest(), len(blob), times[i - 1]))
    print("م2 = م3: %s" % ("نعم" if blobs[1] == blobs[2] else "لا"))
    print("م1 = م2: %s" % ("نعم" if blobs[0] == blobs[1] else "لا"))
    clean = not blobs[1].startswith(b"\xef\xbb\xbf") and b"\r" not in blobs[1]
    print("بلا BOM وبلا CR: %s" % ("نعم" if clean else "لا"))
    ok310 = True
    for blob in blobs:
        try:
            ast.parse(blob.decode("utf-8"), feature_version=(3, 10))
        except SyntaxError as e:
            ok310 = False
            print("3.10:", e)
    imports = sorted({line for line in blobs[1].decode("utf-8").split("\n") if line.startswith(("import ", "from "))})
    print("مقبولة بنحو 3.10: %s | الاستيرادات: %s" % ("نعم" if ok310 else "لا", "، ".join(imports)))
    return 0 if updated and blobs[1] == blobs[2] and ok310 and clean and imports == ["import math", "import sys"] else 1


def main(argv):
    if len(argv) > 1:
        os.makedirs(argv[1], exist_ok=True)
        return run(argv[1])
    with tempfile.TemporaryDirectory() as tmp:
        return run(tmp)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
