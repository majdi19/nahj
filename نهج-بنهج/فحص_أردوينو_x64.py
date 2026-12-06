"""محاكاة الأردوينو: x64 لازم يطابق المحرك (stdout ورمز الخروج).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_أردوينو_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
CASES = {
    "مثال_المحرر_12": 'عرّف مربع س\n    أرجع س * س\n\nعرّف متوسط أ مع ب\n    أرجع (أ + ب) / 2\n\nاضبط 2 على مخرج\nاضبط 4 على مدخل_مرفوع\nليكن مجموع = 0\nلكل ع من 1 إلى 5\n    مجموع = مجموع + مربع ع\nاطبع "مجموع المربعات" و مجموع\nاطبع "المتوسط" و متوسط 3 مع 8\n\nكل لحظة\n    إذا اقرأ من 4 يساوي 1\n        شغّل 2\n    وإلا\n        أطفئ 2\n    كرر 2 مرات\n        انتظر 100\n',
    "منافذ": 'اضبط 2 على مخرج\nاضبط 3 على مدخل\nاضبط 4 على مدخل_مرفوع\nشغّل 2\nاطبع اقرأ من 2 و اقرأ من 5\nأطفئ 2\nاطبع اقرأ من 2\nاطبع قياس من 34\nليكن م = 7\nشغّل م + 1\nليكن ق = قياس من م\nاطبع ق + 1\n',
    "كل_لحظة": 'ليكن ن = 0\nكل لحظة\n    ن = ن + 1\n    إذا ن == 2\n        تابع\n    اطبع ن\nكل لحظة\n    اطبع 1\n    توقف\nعرّف د\n    كل لحظة\n        أرجع 9\n    أرجع 0\nاطبع د\n',
    "اسماء_المستخدم": 'عرّف شغّل س\n    أرجع س + 1\nاطبع شغّل 1\nليكن كل = 4\nاطبع كل\n',
    "منفذ_مش_رقم": 'اطبع "قبل"\nشغّل "x"\n',
}


def run(args):
    r = subprocess.run(args, capture_output=True, timeout=120, stdin=subprocess.DEVNULL)
    return r.returncode, r.stdout.replace(b"\r\n", b"\n")


bad = 0
with tempfile.TemporaryDirectory() as tmp:
    for i, (name, body) in enumerate(CASES.items()):
        source, exe = os.path.join(tmp, f"{i}.nahj"), os.path.join(tmp, f"{i}.exe")
        open(source, "w", encoding="utf-8").write(body)
        engine = run([ENGINE, source])
        built = run([X64, source, exe])
        got = run([exe]) if built[0] == 0 else ("رفض", built[1])
        ok = got == engine
        if not ok:
            bad += 1
            print("فشل:", name, engine, got)
print(f"فشل {bad} من {len(CASES)}" if bad else f"نجح: {len(CASES)} حالة")
sys.exit(1 if bad else 0)
