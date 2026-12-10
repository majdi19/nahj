"""إصلاحات 0.1.1 الصغيرة: x64 لازم يطابق المحرك بنص الرسالة ورمزها.

  1) «--version» بيطبع «نهج 0.1.1» متل المحرك (الرقم من «lang0/Cargo.toml»)؛
  2) «جذر س من رياضيات» لعدد سالب: X026 برسالة المحرك، و«جذر س» المجرّدة تضل X002؛
  3) «غير_آمن» اسمًا: P015 برسالة المحرك (المحرك بيبلّغ عن كل موضع، وx64 عن الأول، فبنقارن أول رسالة).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_إصدار_صغير_x64.py
"""
import os
import re
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
HERE = os.path.dirname(os.path.abspath(__file__))
MATH = "استخدم رياضيات\n"
# (اسم، مصدر، الرمز المتوقع): تنفيذ البرنامج لازم يعطي هالرمز بأول رسالة، ونفسها عند المحرك
CASES = [
    ("جذر_سالب_مؤهّل", MATH + "اطبع (جذر (-1) من رياضيات)\n", "X026"),
    ("جذر_سالب_مؤهّل_عشري", MATH + "اطبع (جذر (-1.5) من رياضيات)\n", "X026"),
    ("جذر_سالب_مؤهّل_بقيمة", MATH + "ليكن س = 0 - 4\nاطبع \"قبل\"\nليكن ن = جذر س من رياضيات\n", "X026"),
    ("جذر_سالب_مجرّد", MATH + "اطبع (جذر (0 - 1))\n", "X002"),
    ("جذر_سالب_بلا_استخدام", "اطبع (جذر (0 - 1))\n", "X002"),
    ("جذر_موجب_مؤهّل", MATH + "اطبع (جذر 16 من رياضيات)\n", None),
    ("غير_آمن_متغير", "ليكن غير_آمن = 5\nاطبع غير_آمن\n", "P015"),
    ("غير_آمن_دالة", "عرّف غير_آمن س\n    أرجع س\nاطبع (غير_آمن 3)\n", "P015"),
    ("غير_آمن_بلا_همزة", "ليكن غير_امن = 5\n", "P015"),
]


def block(text):
    """أول رسالة خطأ بس (تجاهل الباقي)، بنهاية أسطر موحّدة."""
    lines = text.replace("\r", "").strip("\n").split("\n")
    out = []
    for i, line in enumerate(lines):
        if i and line.startswith("خطأ"):
            break
        out.append(line.rstrip())
    return "\n".join(out)


def run(args, cwd):
    r = subprocess.run(args, capture_output=True, timeout=120, stdin=subprocess.DEVNULL, cwd=cwd)
    return r.returncode, r.stdout.decode("utf-8", "replace").replace("\r\n", "\n"), r.stderr.decode("utf-8", "replace").replace("\r\n", "\n")


bad = 0
total = 0


def check(name, ok, detail=""):
    global bad, total
    total += 1
    if not ok:
        bad += 1
        print("فشل:", name, detail)


# 1) الإصدار
want = re.search(r'(?m)^version = "([^"]+)"', open(os.path.join(HERE, "..", "lang0", "Cargo.toml"), encoding="utf-8").read()).group(1)
with tempfile.TemporaryDirectory() as tmp:
    # المترجم المستقل بيطبع على stderr (متل «--help»)، والمحرك على stdout: بنقارن النص
    def text(r):
        return (r[1] + r[2]).strip()
    e_ver, x_ver = run([ENGINE, "--version"], tmp), run([X64, "--version"], tmp)
    check("إصدار المحرك", text(e_ver) == "نهج " + want, repr(e_ver))
    check("إصدار x64", x_ver[0] == 0 and text(x_ver) == text(e_ver), repr(x_ver))
    for alias in ("نسخة", "version"):
        check("إصدار x64 (" + alias + ")", text(run([X64, alias], tmp)) == text(x_ver))
    # 2) و3)
    for name, body, code in CASES:
        d = os.path.join(tmp, name)
        os.makedirs(d)
        open(os.path.join(d, "برنامج.nahj"), "w", encoding="utf-8", newline="\n").write(body)
        engine = run([ENGINE, "برنامج.nahj"], d)
        built = run([X64, "برنامج.nahj", "برنامج.exe"], d)
        if built[0] == 0:
            got = run([os.path.join(d, "برنامج.exe")], d)
            text_x, rc_x, out_x = got[2], got[0], got[1]
        else:
            text_x, rc_x, out_x = built[2] + built[1], built[0], ""
        if code is None:
            check(name, engine[0] == 0 and rc_x == 0 and engine[1] == out_x, f"{engine} / {(rc_x, out_x, text_x)}")
            continue
        check(name + " (رمز المحرك)", ("[" + code + "]") in engine[2], engine[2])
        check(name + " (رمز x64)", ("[" + code + "]") in text_x, text_x)
        check(name + " (نفس الرسالة)", block(engine[2]) == block(text_x), "\n--- المحرك\n" + block(engine[2]) + "\n--- x64\n" + block(text_x))
        check(name + " (رمز الخروج)", (engine[0] != 0) == (rc_x != 0), f"{engine[0]} / {rc_x}")
print(f"فشل {bad} من {total}" if bad else f"نجح: {total} فحص")
sys.exit(1 if bad else 0)
