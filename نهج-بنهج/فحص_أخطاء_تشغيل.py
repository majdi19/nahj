#!/usr/bin/env python3
"""أخطاء وقت التشغيل: «نهج-wasm.mjs» مقابل المحرك على كل برامج lang0/tests اللي المحرك بيوقف فيها بخطأ X.
المقارنة لرسالة الخطأ كلها (stderr) ورمز الخروج وstdout. NAHJ_EXE=... python فحص_أخطاء_تشغيل.py [-v]"""
import glob
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)


def first_block(text):
    lines = text.replace("\r", "").strip("\n").split("\n")
    out = []
    for i, line in enumerate(lines):
        if i and line.startswith("خطأ"):
            break
        if line.startswith("  ← "):
            line = "  ← F،" + line.split("،", 1)[1]
        out.append(line.rstrip())
    return "\n".join(out)


def main(argv):
    exe = os.environ["NAHJ_EXE"]
    env = {k: v for k, v in os.environ.items() if k not in ("NAHJ_EXE", "NAHJ_RUNTIME_WASM")}
    total, by_code, same_by_code = 0, {}, {}
    files = []
    for folder in ("cases", "vm_cases", "topy_cases"):
        files += sorted(glob.glob(os.path.join(ROOT, "lang0", "tests", folder, "*.l0")))
    for path in files:
        try:
            want = subprocess.run([exe, path], capture_output=True, timeout=20, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            continue
        err = want.stderr.decode("utf-8", "replace")
        found = re.search(r"\[(X\d+)\]", err)
        if not found:
            continue
        code = found.group(1)
        total += 1
        by_code[code] = by_code.get(code, 0) + 1
        got = subprocess.run(["node", os.path.join(HERE, "نهج-wasm.mjs")] + (["--نهج-رن"] if "--نهج-رن" in argv else []) + [path], capture_output=True, timeout=60, env=env, stdin=subprocess.DEVNULL)
        ok = got.stdout == want.stdout and got.returncode == want.returncode and first_block(got.stderr.decode("utf-8", "replace")) == first_block(err)
        if ok:
            same_by_code[code] = same_by_code.get(code, 0) + 1
        elif "-v" in argv and (code in ("X001", "X003", "X005", "X006") or "-a" in argv):
            print("فرق", os.path.basename(path), "\n   المحرك:", first_block(err).replace("\n", " | ")[:220], "\n   البذرة:", first_block(got.stderr.decode("utf-8", "replace")).replace("\n", " | ")[:220])
    for code in sorted(by_code):
        print("%s: %d/%d" % (code, same_by_code.get(code, 0), by_code[code]))
    print("المجموع: %d/%d" % (sum(same_by_code.values()), total))
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
