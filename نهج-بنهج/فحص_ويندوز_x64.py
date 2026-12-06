#!/usr/bin/env python3
"""«نداء_ويندوز» (مكتبة «خطر») بمترجم x64. المحرك ما بيدعمه، فالمتوقع مكتوب بملفات.

  python فحص_ويندوز_x64.py نهج_x64.exe

بمجلد «حالات_ويندوز_x64»: «اسم.nahj» ومعه «اسم.متوقع» (stdout)، و«رفض.txt» (لازم المترجم يرفض ورسالته
تحتوي على النص اللي بعد «|»)، و«خام/» (برامج «خام_ويندوز»، بمترجم فحص بينبني من المصادر)، و«أخطاء.txt» (بيطبع «قبل» وبعدين خطأ تشغيل فيه النص اللي بعد «|»).
"""
import glob
import importlib.util
import io
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CASES = os.path.join(HERE, "حالات_ويندوز_x64")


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


def raw_compiler(compiler, tmp):
    """«مترجم فحص» من المصادر: «خام_ويندوز» مسموحة بكود البرنامج («فحوص-نوافذ/ابنِ_فحص.py»)."""
    spec = importlib.util.spec_from_file_location("window_build", os.path.join(HERE, "فحوص-نوافذ", "ابنِ_فحص.py"))
    window = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(window)
    folder, exe = os.path.join(tmp, "مصادر"), os.path.join(tmp, "مترجم_فحص.exe")
    window.copy_sources(HERE, folder)
    window.patch_sources(folder)
    window.build_compiler(compiler, folder, exe)
    return exe


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    compiler = os.path.abspath(sys.argv[1])
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        def build(body, number, compiler=compiler):
            src, exe = "c%d.nahj" % number, "c%d.exe" % number
            io.open(os.path.join(tmp, src), "w", encoding="utf-8", newline="\n").write(body)
            rc, out, err = run([compiler, src, exe], tmp, 300)
            return rc, os.path.join(tmp, exe), out + err

        number = 0
        for path in sorted(glob.glob(os.path.join(CASES, "*.nahj"))):
            number += 1
            rc, exe, message = build(read(path), number)
            problem = None
            if rc != 0:
                problem = "ما انترجم: " + message.strip()[:400]
            else:
                xrc, out, err = run([exe], tmp)
                want = read(path[:-5] + ".متوقع")
                if xrc != 0 or out != want:
                    problem = "رمز %d، الناتج %r (%s)" % (xrc, out, err.strip()[:300])
            results.append((os.path.basename(path), problem))
        raw = raw_compiler(compiler, tmp)
        for path in sorted(glob.glob(os.path.join(CASES, "خام", "*.nahj"))):
            number += 1
            rc, exe, message = build(read(path), number, raw)
            problem = None
            if rc != 0:
                problem = "ما انترجم: " + message.strip()[:400]
            else:
                xrc, out, err = run([exe], tmp)
                want = read(path[:-5] + ".متوقع")
                if xrc != 0 or out != want:
                    problem = "رمز %d، الناتج %r (%s)" % (xrc, out, err.strip()[:300])
            results.append(("خام/" + os.path.basename(path), problem))
        for title, need, body in cases("رفض.txt"):
            number += 1
            rc, exe, message = build(body, number)
            problem = None
            if rc == 0 or os.path.exists(exe):
                problem = "المترجم ما رفض"
            elif need not in message:
                problem = "رسالة الرفض: " + message.strip()[:300]
            results.append(("رفض: " + title, problem))
        for title, need, body in cases("أخطاء.txt"):
            number += 1
            rc, exe, message = build(body, number)
            problem = None
            if rc != 0:
                problem = "ما انترجم: " + message.strip()[:300]
            else:
                xrc, out, err = run([exe], tmp)
                if xrc == 0 or out != "قبل\n" or need not in err:
                    problem = "رمز %d، الناتج %r، %s" % (xrc, out, err.strip()[:300])
            results.append(("خطأ: " + title, problem))
    failed = [(name, problem) for name, problem in results if problem]
    for name, problem in failed:
        print("فشل %s -> %s" % (name, problem))
    print("ويندوز x64: %d نجح، %d فشل" % (len(results) - len(failed), len(failed)))
    sys.exit(1 if failed or not results else 0)


if __name__ == "__main__":
    main()
