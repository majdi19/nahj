#!/usr/bin/env python3
"""يولّد برنامج = مفسر.nahj + نداء «فسّر» على مصدر البرنامج الضيف كنص، وبيشغّله على lang0.

الاستعمال:  python شغّل.py برنامج.nahj [--اطبع-الملف مسار]
مسار المحرك من متغير البيئة NAHJ_EXE (وإلا المبني من المستودع نفسه: lang0/target/release، ابنِه بعد أي تغيير بـlang0).
"""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
CORE = os.path.join(HERE, "مفسر.nahj")
EXE = os.environ.get("NAHJ_EXE") or os.path.join(HERE, "..", "lang0", "target", "release", "lang0.exe")
ENTRY = "فسّر"


def read(path):
    # universal newlines: CRLF -> LF; utf-8-sig drops a BOM
    with open(path, encoding="utf-8-sig") as f:
        return f.read()


def literal(text):
    """نص نهج حرفي: الشرطة وعلامة التنصيص وسطر جديد والأقواس { } (لأنها استبدال)."""
    out = []
    for c in text:
        if c in '\\"{}':
            out.append("\\" + c)
        elif c == "\n":
            out.append("\\n")
        elif c == "\t":
            out.append("\\t")
        elif c == "\r":
            continue
        else:
            out.append(c)
    return '"' + "".join(out) + '"'


def combined(guest_source, core_source=None):
    if core_source is None:
        core_source = read(CORE)
    return core_source + "\n" + ENTRY + " " + literal(guest_source) + "\n"


def run_file(path, timeout=60):
    return subprocess.run([EXE, path], capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)


def run_program(program_text, timeout=60):
    """يكتب النص بملف مؤقت ويشغّله، ويمسح الملف."""
    fd, path = tempfile.mkstemp(suffix=".nahj", prefix="nahj-self-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as f:
            f.write(program_text)
        return run_file(path, timeout)
    finally:
        os.remove(path)


def run_interpreted(guest_source, timeout=60):
    return run_program(combined(guest_source), timeout)


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    program = combined(read(argv[1]))
    if len(argv) > 3 and argv[2] == "--اطبع-الملف":
        with open(argv[3], "w", encoding="utf-8", newline="\n") as f:
            f.write(program)
    r = run_program(program)
    sys.stdout.buffer.write(r.stdout)
    sys.stderr.buffer.write(r.stderr)
    return r.returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv))
