#!/usr/bin/env python3
"""فحص المترجم المستقل «نهج_x64.exe»: مسارات عربية وبفراغات، رسائل الفشل ورمز الخروج، وإنه ما بيترك ملف ناقص.

  python فحص_مستقل_x64.py [مسار_المترجم]      الافتراضي «بذرة_x64/نهج_x64.exe»
"""
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SEED = os.path.join(HERE, "بذرة_x64", "نهج_x64.exe")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/standalone'
failures = []


def run(args):
    r = subprocess.run(args, capture_output=True, timeout=120, stdin=subprocess.DEVNULL)
    return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")


def check(name, condition, detail=""):
    print("  %s %s %s" % ("نجح " if condition else "سقط ", name, "" if condition else detail))
    if not condition:
        failures.append(name)


def write(path, data):
    with open(path, "wb") as f:
        f.write(data)


def main(argv):
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    compiler = os.path.abspath(argv[1] if len(argv) > 1 else SEED)
    shutil.rmtree(OUT, ignore_errors=True)
    folder = os.path.join(OUT, "مجلد فيه فراغ وعربي")
    os.makedirs(folder)
    source = os.path.join(folder, "برنامج التجربة.nahj")
    exe = os.path.join(folder, "الناتج النهائي.exe")
    program = 'اطبع "مرحبا"\nليكن س = 2 + 3\nاطبع س\n'.encode("utf-8")
    want = "مرحبا\n5\n"

    for label, data in (("LF", program), ("CRLF وBOM", b"\xef\xbb\xbf" + program.replace(b"\n", b"\r\n"))):
        write(source, data)
        rc, out, err = run([compiler, source, exe])
        check("ترجمة بمسار عربي (%s)" % label, rc == 0 and out == "" and err == "", repr((rc, out, err)))
        if os.path.exists(exe):
            rc, out, _ = run([exe])
            check("تشغيل الناتج (%s)" % label, (rc, out) == (0, want), repr((rc, out)))
    r = subprocess.run([compiler, os.path.basename(source), "نسبي.EXE"], cwd=folder, capture_output=True, timeout=120)
    check("مسارات نسبية", r.returncode == 0 and os.path.exists(os.path.join(folder, "نسبي.EXE")), repr(r.stderr))

    with open(exe, "rb") as f:
        good = f.read()

    def fails(name, args, expect, untouched=True):
        rc, out, err = run([compiler, *args])
        with open(exe, "rb") as f:
            same = f.read() == good
        left = [n for n in os.listdir(folder) if n.endswith(".tmp-nahj")]
        check(name, rc != 0 and out == "" and expect in err and same and not left, repr((rc, out, err, same, left)))
        print("        %s" % err.strip().replace("\n", " ⏎ ")[:200])

    fails("بلا وسطاء", [], "الاستعمال")
    fails("وسيط واحد", [source], "الاستعمال")
    fails("مصدر مش موجود", [os.path.join(folder, "ما في.nahj"), exe], "تعذّر فتح الملف")
    fails("المصدر مجلد", [folder, exe], "تعذّر فتح الملف")
    write(source, b"\xd8\xa7\xff\xfe\n")
    fails("مش UTF-8", [source, exe], "UTF-8")
    write(source, "اطبع عشوائي\n".encode("utf-8"))
    fails("إشي مش مدعوم", [source, exe], "عشوائي")
    write(source, 'اطبع "ناقص\n'.encode("utf-8"))
    fails("خطأ لفظي", [source, exe], "خطأ [L007]")
    write(source, "إذا\n    اطبع (\n".encode("utf-8"))
    fails("خطأ نحوي", [source, exe], "خطأ [P004]")
    write(source, "اطبع غير_معرف\n".encode("utf-8"))
    fails("اسم مش معروف", [source, exe], "غير_معرف")
    write(source, program)
    fails("مجلد الناتج مش موجود", [source, os.path.join(folder, "لا", "x.exe")], "تعذّر إنشاء ملف الناتج")
    fails("الناتج مش exe (ما بينكتب فوق المصدر)", [source, source], "يجب أن ينتهي اسم ملف الناتج")
    with open(source, "rb") as f:
        check("المصدر ضل متل ما هو", f.read() == program)
    os.makedirs(os.path.join(folder, "مجلد.exe"))
    fails("الناتج مجلد", [source, os.path.join(folder, "مجلد.exe")], "تعذّر وضع الناتج في مكانه")
    os.chmod(exe, 0o444)
    fails("الناتج للقراءة فقط", [source, exe], "تعذّر وضع الناتج في مكانه")
    os.chmod(exe, 0o666)

    print("سقط: %d" % len(failures))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
