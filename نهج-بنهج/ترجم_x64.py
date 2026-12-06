#!/usr/bin/env python3
"""مساعد صغير: بيشغّل المترجم (المكتوب بنهج) على المحرك، وبيحوّل الست عشري اللي طبعه لملف. ما بيعمل أي إشي تاني.

  python ترجم_x64.py برنامج.nahj ناتج.exe
رمز الخروج: 0 انكتب الملف، 2 المترجم رفض (الرسالة على stderr).
المحرك من NAHJ_EXE (وإلا build/x64/lang0.exe).
"""
import importlib
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
build = importlib.import_module("ابنِ_x64")
ENGINE = os.environ.get("NAHJ_EXE") or os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64/lang0.exe'


def compile_file(source_path, exe_path, timeout=600):
    """(نجح؟، رسالة الرفض)"""
    text = build.program(build.m.read(source_path))
    fd, path = tempfile.mkstemp(suffix=".nahj", prefix="nahj-x64-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
        r = subprocess.run([ENGINE, path], capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)
    finally:
        os.remove(path)
    if os.path.exists(exe_path):
        os.remove(exe_path)
    if r.returncode != 0:
        message = r.stdout.decode("utf-8", "replace").strip()
        return False, message or r.stderr.decode("utf-8", "replace")
    with open(exe_path, "wb") as f:
        f.write(bytes.fromhex(r.stdout.decode("ascii").strip()))
    return True, ""


def main(argv):
    if len(argv) != 3:
        print(__doc__)
        return 1
    ok, message = compile_file(argv[1], argv[2])
    if not ok:
        sys.stderr.reconfigure(encoding="utf-8")
        sys.stderr.write(message)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
