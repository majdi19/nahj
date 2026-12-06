"""كتابة متغير رئيسي من جوّا دالة: x64 لازم يطابق المحرك (stdout ورمز الخروج)، ويوقف بس لما تتنفّذ الكتابة.

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_كتابة_عام_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
HEAD = 'ليكن ق = قائمة 3 و 1\nليكن د = قاموس "أ" هو 1\nليكن ع = 5\nثابت ك = 1\n'
CALL = "اطبع \"قبل\"\nاطبع ف\nاطبع ع\n"


def fn(*body):
    return "عرّف ف\n" + "".join(f"    {line}\n" for line in body) + "    أرجع 1\n"


CASES = {
    "إسناد": fn("ع = جانبي") + 'عرّف جانبي\n    اطبع "قيمة"\n    أرجع 9\n',
    "ضع": fn('ضع 9 في د عند "ب"'),
    "احذف": fn("احذف 1 من ق"),
    "أضف": fn("أضف 2 إلى ق"),
    "رتّب": fn("رتّب ق"),
    "اعكس": fn("اعكس ق"),
    "عدّل": "عدّل زود س\n    س = س + 1\n" + fn('اطبع "داخل"', "زود ع"),
    "ثابت": fn("ك = 2"),
    "ما_بتتنفّذ": fn("إذا ع أكبر من 100", "    ع = 1"),
    "حلقة_بنفس_الاسم": fn("لكل ع من 1 إلى 2", "    اطبع ع"),
}


def run(args):
    r = subprocess.run(args, capture_output=True, timeout=120, stdin=subprocess.DEVNULL)
    return r.returncode, r.stdout.replace(b"\r\n", b"\n")


bad = 0
with tempfile.TemporaryDirectory() as tmp:
    for i, (name, body) in enumerate(CASES.items()):
        source, exe = os.path.join(tmp, f"{i}.nahj"), os.path.join(tmp, f"{i}.exe")
        open(source, "w", encoding="utf-8").write(HEAD + body + CALL)
        engine = run([ENGINE, source])
        built = run([X64, source, exe])
        got = run([exe]) if built[0] == 0 else ("رفض", built[1])
        if got != engine:
            bad += 1
            print("فشل:", name, engine, got)
print(f"فشل {bad} من {len(CASES)}" if bad else f"نجح: {len(CASES)} حالة")
sys.exit(1 if bad else 0)
