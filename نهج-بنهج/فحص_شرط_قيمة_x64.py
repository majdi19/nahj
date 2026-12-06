"""«قيمة إذا شرط وإلا قيمة»: x64 لازم يطابق المحرك (stdout ورمز الخروج).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_شرط_قيمة_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
NOISY = 'عرّف يطبع س\n    اطبع "حسبت" و س\n    أرجع س\n'

CASES = {
    "أساسي": 'عرّف أكبرهم س مع ص\n    أرجع س إذا س أكبر من ص وإلا ص\nاطبع أكبرهم 3 مع 9\nاطبع أكبرهم 8 مع 2\n',
    "فرع_واحد_بينحسب": NOISY + 'اطبع (يطبع 1) إذا صح وإلا (يطبع 2)\nاطبع (يطبع 1) إذا خطأ وإلا (يطبع 2)\n',
    "متسلسل": 'لكل ع من 1 إلى 3\n    اطبع "واحد" إذا ع يساوي 1 وإلا "اتنين" إذا ع يساوي 2 وإلا "كتير"\n',
    "مساواة_وواو": 'ليكن س = 3\nليكن ن = "نعم" إذا س = 3 و س أكبر من 1 وإلا "لا"\nاطبع ن و ("أ" إذا س = 4 وإلا "ب")\n',
    "بالنص": 'ليكن س = 2\nاطبع "العدد {1 إذا س = 2 وإلا 0}"\n',
    "نسخة_من_القائمة": 'ليكن أ = قائمة 1\nليكن ب = أ إذا صح وإلا قائمة 2\nأضف 5 إلى ب\nاطبع أ و ب\nأضف 7 إلى أ\nاطبع أ و ب\n',
    "داخل_دالة_وقاموس": 'عرّف اختار د مع ش\n    ليكن ن = د إذا ش وإلا قاموس "ب" هو 2\n    ضع 9 في ن عند "ج"\n    اطبع ن\n    أرجع د\nليكن أ = قاموس "أ" هو 1\nاطبع اختار أ مع صح\nاطبع أ\n',
    "سطر_الشرط": 'ليكن س = 5\nإذا س أكبر من 1 فاطبع "ك" إذا س أكبر من 3 وإلا "ص"\n',
    "شرط_مش_منطقي": 'اطبع "قبل"\nاطبع 1 إذا 5 وإلا 2\n',
    "ناقص_وإلا": 'اطبع 1 إذا صح\n',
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
        # خطأ نحوي: المحرك بيرفض قبل التشغيل، وx64 لازم يرفض الترجمة
        ok = built[0] != 0 and engine[1] == b"" if name == "ناقص_وإلا" else got == engine
        if not ok:
            bad += 1
            print("فشل:", name, engine, got)
print(f"فشل {bad} من {len(CASES)}" if bad else f"نجح: {len(CASES)} حالة")
sys.exit(1 if bad else 0)
