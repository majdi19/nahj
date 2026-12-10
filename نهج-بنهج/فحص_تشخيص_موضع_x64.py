#!/usr/bin/env python3
"""«يشترط» و«يضمن» و«ينقص» و«ثابت الحلقة» بغير مكانهم: P025 متل المحرك. وموضع «عند الفشل» وقت التشغيل. و«--help» بلا خيارات داخلية.

  python فحص_تشخيص_موضع_x64.py مترجم_x64.exe lang0.exe
"""
import os
import re
import subprocess
import sys
import tempfile

CASES = {
    "يشترط": "ليكن س = 0\nاطبع س\nيشترط س > 0\n",
    "يضمن": "ليكن س = 0\nاطبع س\nيضمن س > 0\n",
    "ينقص": "ليكن س = 3\nطالما س > 0\n    س = س - 1\n    ينقص س\n",
    "ثابت الحلقة": "ليكن س = 0\nلكل ع في قائمة 3 و 4\n    س = س + ع\n    ثابت الحلقة س لا يقل عن 0\nاطبع س\n",
}


def check_fallback_location(compiler, engine, folder):
    source = "موضع-عند-الفشل.nahj"
    exe = os.path.join(folder, "موضع-عند-الفشل.exe")
    with open(os.path.join(folder, source), "w", encoding="utf-8", newline="\n") as f:
        f.write(
            'استخدم ملفات\n'
            'إذا موجود "غائب.txt"\n'
            '    اطبع "موجود"\n'
            'وإلا\n'
            '    ليكن حفظ = اكتب "مرحبًا" في "غائب.txt" عند الفشل خطأ\n'
        )
    native = subprocess.run([compiler, source, exe], cwd=folder, capture_output=True, timeout=60)
    if native.returncode != 0:
        print("عند الفشل: تعذّرت الترجمة", native.stderr.decode("utf-8", "replace"))
        return False

    reports = [
        subprocess.run(command, cwd=folder, capture_output=True, timeout=60)
        for command in ([engine, source], [exe])
    ]
    expected = ("5", "33")
    ok = True
    for label, report in zip(("المحرك", "x64"), reports):
        err = report.stderr.decode("utf-8", "replace")
        location = re.search(r"السطر (\d+)، العمود (\d+)", err)
        if report.returncode != 1 or "[X002]" not in err or not location or location.groups() != expected:
            print(f"{label}: {err}")
            ok = False
    print("عند الفشل: " + ("نجح (السطر 5، العمود 33)" if ok else "فشل"))
    return ok


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    compiler, engine = (os.path.abspath(a) for a in sys.argv[1:3])
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        for name, text in CASES.items():
            with open(os.path.join(tmp, "c.nahj"), "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
            e = subprocess.run([engine, "c.nahj"], cwd=tmp, capture_output=True, timeout=60)
            x = subprocess.run([compiler, "c.nahj", "c.exe"], cwd=tmp, capture_output=True, timeout=60)
            a = e.stderr.decode("utf-8", "replace").splitlines()
            b = (x.stdout + x.stderr).decode("utf-8", "replace").splitlines()
            ok = x.returncode != 0 and a and b[:len(a)] == a
            bad += not ok
            print("%s: %s%s" % (name, "نجح" if ok else "فشل", "" if ok else " المحرك %r، x64 %r" % (a, b)))
        bad += not check_fallback_location(compiler, engine, tmp)
    h = subprocess.run([compiler, "--help"], capture_output=True, timeout=60)
    out = (h.stdout + h.stderr).decode("utf-8", "replace")
    ok = h.returncode == 0 and "الاستعمال" in out and "--اجمع" not in out
    bad += not ok
    print("--help: %s" % ("نجح" if ok else "فشل %r" % out))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
