"""«بعض» و«لا شيء»: x64 لازم يطابق المحرك (stdout ورمز الخروج).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_خيار_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
CASES = {
    "طباعة": 'ليكن أ = بعض 3\nليكن ب = لا شيء\nاطبع أ و ب\nاطبع قائمة أ و ب\nاطبع "{أ} {ب}"\nاطبع بعض "نص" و بعض قائمة "ب" و بعض بعض 1 و بعض لا شيء\nاطبع قاموس "ك" هو (بعض "نص")\n',
    "مساواة": 'ليكن أ = بعض 3\nليكن ب = لا شيء\nاطبع أ يساوي (بعض 3) و ب يساوي لا شيء و أ يساوي 3 و أ يساوي ب\nاطبع (بعض 1) يساوي (نجاح 1)\n',
    "عند_الفشل": 'اطبع (لا شيء عند الفشل 7) و ((بعض 3) عند الفشل 7)\n',
    "نوع": 'اطبع نوع_القيمة (بعض 1) و نوع_القيمة (لا شيء) و نوع_القيمة (نجاح 1) و نوع_القيمة (فشل "x")\n',
    "نجح": 'اطبع نجح (بعض 1)\nاطبع نجح (لا شيء)\nاطبع نجح (نجاح 1)\nاطبع نجح (فشل "x")\n',
    "حسب": 'لكل ع في قائمة (بعض 1) و (لا شيء) و (نجاح 2) و (فشل "x") و 5\n    حسب ع\n        حالة نجاح ن\n            اطبع "ن" و ن\n        حالة فشل _\n            اطبع "ف"\n        حالة بعض ق\n            اطبع "ب" و ق\n        حالة لا شيء\n            اطبع "ل"\n        وإلا\n            اطبع "غ"\n',
    "حاول_بدالة": 'عرّف ف س\n    ليكن ق = حاول س\n    اطبع "بعد" و ق\n    أرجع بعض ق\nاطبع ف (لا شيء)\nاطبع ف (بعض 4)\nاطبع حاول ف (بعض 1)\n',
    "حاول_برا": 'اطبع "قبل"\nاطبع حاول لا شيء\n',
    "من_دالة": 'عرّف ابحث ل مع س\n    لكل ع في ل\n        إذا ع يساوي س\n            أرجع بعض ع\n    أرجع لا شيء\nلكل ن من 1 إلى 3\n    حسب ابحث (قائمة 1 و 2) مع ن\n        حالة بعض ق\n            اطبع "لقيت" و ق\n        حالة لا شيء\n            اطبع "لا"\n',
    "نسخة": 'ليكن ق = قائمة 1\nليكن خ = بعض ق\nأضف 2 إلى ق\nاطبع خ و ق\nعرّف لف س\n    أرجع بعض س\nليكن خ2 = لف ق\nأضف 3 إلى ق\nاطبع خ2 و ق\n',
    "جمع_خيار": 'اطبع "قبل"\nاطبع (بعض 1) + 1\n',
    "انتظر": 'ليكن س = 5\nانتظر 500\nانتظر س + 1\nانتظر 0\nانتظر -1\nعرّف ح\n    لكل ن من 1 إلى 2\n        انتظر ن\nح\nاطبع "بعد"\n',
    "انتظر_عشري": 'اطبع "قبل"\nانتظر 1.5\n',
    "اسم_المستخدم_بعض": 'عرّف بعض س\n    أرجع س + 1\nاطبع بعض 4\n',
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
