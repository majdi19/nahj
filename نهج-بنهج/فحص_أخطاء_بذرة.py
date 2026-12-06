#!/usr/bin/env python3
"""أخطاء الصياغة: «نهج-wasm.mjs» (بلا Rust) مقابل «lang0 افحص»، على برامج «lang0/tests/cases» الغلط وكم برنامج مبتدئ.
المقارنة لأول خطأ (المشخّص بيطلع أول واحد بس). NAHJ_EXE=... python فحص_أخطاء_بذرة.py"""
import glob
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
EXTRA = ["متغير س = 0\n", "ليكن ق = [1، 2]\n", "ليكن س = 1\nاطبع ق[0]\n", "دالة جمع\n    اطبع 1\n", "ليكن س = 1\nإذا س == 1:\n    اطبع س\n",
         "طالما صح\n    إذا صح\n    توقف\n", "اطبع 1\n\tاطبع 2\n", "اطبع \"مرحبا\n", "ليكن س = (1 + 2\nاطبع س\n"]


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


def main():
    exe = os.environ["NAHJ_EXE"]
    with tempfile.TemporaryDirectory() as tmp:
        cases = sorted(glob.glob(os.path.join(ROOT, "lang0", "tests", "cases", "parse_*.l0")) +
                       glob.glob(os.path.join(ROOT, "lang0", "tests", "cases", "lex_*.l0")))
        for i, text in enumerate(EXTRA):
            p = os.path.join(tmp, "مبتدئ_%d.nahj" % (i + 1))
            open(p, "w", encoding="utf-8", newline="\n").write(text)
            cases.append(p)
        same = code = 0
        env = {k: v for k, v in os.environ.items() if k not in ("NAHJ_EXE", "NAHJ_RUNTIME_WASM")}
        for p in cases:
            want = first_block(subprocess.run([exe, "افحص", p], capture_output=True, timeout=30).stderr.decode("utf-8", "replace"))
            r = subprocess.run(["node", os.path.join(HERE, "نهج-wasm.mjs"), p], capture_output=True, env=env, timeout=60, stdin=subprocess.DEVNULL)
            got = first_block(r.stderr.decode("utf-8", "replace"))
            if got == want:
                same += 1
            else:
                a, b = want.split("\n"), got.split("\n")
                diff = next((i for i in range(max(len(a), len(b))) if i >= len(a) or i >= len(b) or a[i] != b[i]), 0)
                print("فرق %s (رمز %d)\n   المحرك: %s\n   البذرة: %s" % (os.path.basename(p), r.returncode, a[diff] if diff < len(a) else "-", b[diff] if diff < len(b) else "-"))
            code += want.split(":")[0] == got.split(":")[0]
        print("نفس الرسالة حرفيًا: %d/%d، نفس الرمز: %d/%d" % (same, len(cases), code, len(cases)))
    return 0 if same == len(cases) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
