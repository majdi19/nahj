#!/usr/bin/env python3
"""مكتبة «عملية» («نفّذ») بمترجم x64. المحرك ما بيدعمها، فالمتوقع مكتوب بملفات.

  python فحص_عملية_x64.py نهج_x64.exe

بمجلد «حالات_عملية_x64»: «طابع.nahj» و«صدى_مدخل.nahj» مساعدين (بينترجموا أول، وبتناديهم الحالات)، و«اسم.nahj» ومعه «اسم.متوقع» (stdout)،
و«أخطاء.txt» (بيطبع «قبل» وبعدين خطأ تشغيل فيه النص اللي بعد «|»)، و«رفض.txt» (المترجم لازم يرفض ورسالته فيها النص).
"""
import glob
import io
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CASES = os.path.join(HERE, "حالات_عملية_x64")
HELPERS = {"طابع.nahj", "صدى_مدخل.nahj"}


def read(path):
    return io.open(path, encoding="utf-8-sig").read().replace("\r\n", "\n")


def run(args, cwd, timeout=60):
    p = subprocess.run(args, cwd=cwd, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)
    return p.returncode, p.stdout.decode("utf-8", "replace").replace("\r\n", "\n"), p.stderr.decode("utf-8", "replace")


def cases(name):
    for block in re.split(r"(?m)^=== ", read(os.path.join(CASES, name)))[1:]:
        head, _, body = block.partition("\n")
        title, _, need = head.partition("|")
        yield title.strip(), need.strip(), body


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    compiler = os.path.abspath(sys.argv[1])
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        def build(body, name):
            src, exe = name + ".nahj", name + ".exe"
            io.open(os.path.join(tmp, src), "w", encoding="utf-8", newline="\n").write(body)
            rc, out, err = run([compiler, src, exe], tmp, 300)
            return rc, os.path.join(tmp, exe), out + err

        for helper in HELPERS:
            rc, _, message = build(read(os.path.join(CASES, helper)), helper[:-5])
            if rc != 0:
                raise SystemExit("المساعد %s ما انترجم: %s" % (helper, message.strip()[:300]))
        number = 0
        for path in sorted(glob.glob(os.path.join(CASES, "*.nahj"))):
            if os.path.basename(path) in HELPERS:
                continue
            number += 1
            rc, exe, message = build(read(path), "c%d" % number)
            problem = None
            if rc != 0:
                problem = "ما انترجم: " + message.strip()[:400]
            else:
                xrc, out, err = run([exe], tmp)
                want = read(path[:-5] + ".متوقع")
                if xrc != 0 or out != want:
                    problem = "رمز %d، الناتج %r (%s)" % (xrc, out, err.strip()[:300])
            results.append((os.path.basename(path), problem))
        for title, need, body in cases("أخطاء.txt"):
            number += 1
            rc, exe, message = build(body, "c%d" % number)
            problem = None
            if rc != 0:
                problem = "ما انترجم: " + message.strip()[:300]
            else:
                xrc, out, err = run([exe], tmp)
                if xrc == 0 or out != "قبل\n" or need not in err:
                    problem = "رمز %d، %r، %r" % (xrc, out, err.strip()[:300])
            results.append(("خطأ: " + title, problem))
        for title, need, body in cases("رفض.txt"):
            number += 1
            rc, exe, message = build(body, "c%d" % number)
            problem = None
            if rc == 0 or os.path.exists(exe) or need not in message:
                problem = "رمز %d، %r" % (rc, message.strip()[:300])
            results.append(("رفض: " + title, problem))
    bad = [r for r in results if r[1]]
    for name, problem in results:
        print(("سقط  " if problem else "تمام ") + name + ("" if not problem else ": " + problem))
    print("النتيجة: %d من %d" % (len(results) - len(bad), len(results)))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
