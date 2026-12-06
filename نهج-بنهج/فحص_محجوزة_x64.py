#!/usr/bin/env python3
"""كل كلمة محجوزة بجدول «كلمات.txt» اسمًا لدالة أو معامل: خطأ x64 لازم يطابق المحرك بالحرف (stderr كامل).

  python فحص_محجوزة_x64.py مترجم_x64.exe lang0.exe
"""
import io
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
# المحرك ما بيعدّهم محجوزين، أو x64 بيرفضهم برسالة تانية (مش من هالفحص)
SKIP = {"ولتكن", "فلتكن", "غير_آمن", "غير_امن", "اكتب~"}
SHAPES = {
    "اسم الدالة": "عرّف {w} س\n    أرجع س\n\nاطبع 1\n",
    "المعامل الأول": "عرّف ف {w}\n    أرجع 1\n\nاطبع 1\n",
    "بعد حرف الجر": "عرّف ف س عند {w}\n    أرجع س\n\nاطبع 1\n",
    "مع قيمة افتراضية": "عرّف ف س عند {w} = 200\n    أرجع س\n\nاطبع 1\n",
}


def words():
    out = []
    for line in io.open(os.path.join(HERE, "..", "lang0", "كلمات.txt"), encoding="utf-8"):
        if line.startswith("kw."):
            for column in line.split("|")[1:]:
                for word in column.split():
                    word = word.split("=")[0]
                    if "+" not in word and not word.endswith("~") and word not in SKIP and word not in out:
                        out.append(word)
    return out


def main():
    compiler, engine = (os.path.abspath(a) for a in sys.argv[1:3])
    passed = failed = 0
    with tempfile.TemporaryDirectory() as tmp:
        for shape, text in SHAPES.items():
            for word in words():
                io.open(os.path.join(tmp, "c.nahj"), "w", encoding="utf-8", newline="\n").write(text.format(w=word))
                e = subprocess.run([engine, "c.nahj"], cwd=tmp, capture_output=True, timeout=60)
                x = subprocess.run([compiler, "c.nahj", "c.exe"], cwd=tmp, capture_output=True, timeout=60)
                a = e.stderr.decode("utf-8", "replace").splitlines()
                b = x.stderr.decode("utf-8", "replace").splitlines()
                if (e.returncode == 0) == (x.returncode == 0) and a == b:
                    passed += 1
                else:
                    failed += 1
                    print("فشل %s «%s»: المحرك %r، x64 %r" % (shape, word, a[:2], b[:2]))
    print("محجوزة x64: %d نجح، %d فشل" % (passed, failed))
    sys.exit(1 if failed or not passed else 0)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
