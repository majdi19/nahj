"""«اجمع» و«قيمة»: x64 لازم يطابق المحرك (stdout ورمز الخروج).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_ضم_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
CASES = {
    'ضم_قيم': 'اطبع اجمع (قائمة 1 و -2 و 2.5 و صح و "نص" و قائمة "أ" و 3 و (قاموس "ك" هو "ق") و (نجاح 1) و (بعض "x") و لا شيء) مع "|"\nاطبع اجمع قائمة فارغة مع ","\n',
    'prog_text': 'عرّف عكس_نص س\n    ليكن نتيجة_ = ""\n    لكل ح في حروف س\n        نتيجة_ = ح + نتيجة_\n    أرجع نتيجة_\nعرّف متماثل س\n    أرجع عكس_نص س يساوي س\nاطبع عكس_نص "مرحبا"\nاطبع متماثل "ريدر"\nاطبع متماثل "كتاب"\nليكن جملة = "الشمس تشرق من الشرق"\nليكن كلمات = قسّم جملة عند " "\nاطبع عدد كلمات\nليكن أطول = ""\nلكل ك في كلمات\n    إذا طول ك أكبر من طول أطول\n        أطول = ك\nاطبع "أطول كلمة:" و أطول\nليكن عدد_ش = 0\nلكل ح في حروف جملة\n    إذا ح يساوي "ش"\n        عدد_ش = عدد_ش + 1\nاطبع "ش:" و عدد_ش\nاطبع اجمع (طبّق (ك يعطي طول ك) على كلمات) مع ","\nاطبع استبدل جملة من "الش" إلى "ال"\nاطبع "{جملة}!"\n',
    'dict_and_result': 'ليكن د = قاموس "أ" هو 1 و "ب" هو 2\nاطبع د\nلكل ك في د\n    اطبع ك\nليكن ن = نجاح 5\nاطبع قيمة ن\nليكن ع = لا شيء\nاطبع ع\n',
    'قيمة_نتيجة': 'اطبع قيمة (نجاح "نص") و قيمة (بعض 4)\nليكن ق = قائمة 1\nليكن ن = نجاح ق\nليكن ط = قيمة ن\nأضف 2 إلى ط\nاطبع ط و ن و ق\n',
    'قيمة_خطأ0': 'اطبع "قبل"\nاطبع قيمة (فشل "ليش")\n',
    'قيمة_خطأ1': 'اطبع "قبل"\nاطبع قيمة (لا شيء)\n',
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
