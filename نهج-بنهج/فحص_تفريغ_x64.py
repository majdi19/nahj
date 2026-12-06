#!/usr/bin/env python3
"""«اطبع» بالبرنامج المترجم: عبر الأنبوب بيوصل فورًا، وبملف بيضل مخزّن وما بيضيع عند Ctrl+Break.

  python فحص_تفريغ_x64.py مترجم_x64.exe
"""
import os
import signal
import subprocess
import sys
import tempfile
import threading
import time

# بتطبع سطر وبعدها حساب ما بيخلص
SILENT = 'اطبع "أول سطر"\nليكن ي = 0\nطالما ي >= 0\n    ي = (ي + 1) % 1000\nاطبع "آخر سطر"\n'
# بتضل تطبع من وقت لوقت
PRINTING = 'اطبع "أول سطر"\nليكن ي = 0\nطالما ي >= 0\n    ي = (ي + 1) % 1000000\n    إذا ي == 0\n        اطبع "نبضة"\n'


def build(compiler, tmp, text):
    with open(os.path.join(tmp, "c.nahj"), "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    built = subprocess.run([compiler, "c.nahj", "c.exe"], cwd=tmp, capture_output=True, timeout=120)
    if built.returncode != 0:
        sys.exit("فشل الترجمة: " + (built.stdout + built.stderr).decode("utf-8", "replace"))
    return os.path.join(tmp, "c.exe")


def piped(exe):
    program = subprocess.Popen([exe], stdout=subprocess.PIPE, stdin=subprocess.DEVNULL)
    got = []
    reader = threading.Thread(target=lambda: got.append(program.stdout.readline()), daemon=True)
    reader.start()
    reader.join(8)
    alive = program.poll() is None
    line = got[0].decode("utf-8").rstrip("\r\n") if got else None
    program.kill()
    program.wait()
    program.stdout.close()
    ok = alive and line == "أول سطر"
    print("أنبوب: %s (السطر %r، البرنامج لسا شغّال: %s)" % ("نجح" if ok else "فشل", line, alive))
    return ok


def interrupted(exe, tmp, name):
    path = os.path.join(tmp, "o.txt")
    with open(path, "wb") as out:
        program = subprocess.Popen([exe], stdout=out, stdin=subprocess.DEVNULL,
                                   creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
        time.sleep(1.5)
        before = os.path.getsize(path)
        program.send_signal(signal.CTRL_BREAK_EVENT)
        try:
            code = program.wait(10)
        except subprocess.TimeoutExpired:
            program.kill()
            program.wait()
            code = None
    with open(path, "rb") as f:
        lines = f.read().decode("utf-8").splitlines()
    ok = code is not None and code & 0xFFFFFFFF == 0xC000013A and lines[:1] == ["أول سطر"]
    print("Ctrl+Break بملف، %s: %s (رمز %r، أسطر %d، بالملف قبله %d بايت)"
          % (name, "نجح" if ok else "فشل", code, len(lines), before))
    return ok


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    compiler = os.path.abspath(sys.argv[1])
    ok = True
    for text, name in ((SILENT, None), (SILENT, "حساب بلا طباعة"), (PRINTING, "حلقة طباعة")):
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            exe = build(compiler, tmp, text)
            ok = (piped(exe) if name is None else interrupted(exe, tmp, name)) and ok
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
