"""المضروب «5!» وسلسلة «ثم»: x64 لازم يطابق المحرك (stdout ورمز الخروج).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_أنبوب_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
STEPS = 'عرّف ضعف ن\n    أرجع ن * 2\nعرّف زيد ن مع م\n    أرجع ن + م\n'
CASES = {
    'مضروب': 'اطبع 5!\nليكن ن = 20\nاطبع ن! + 1\nاطبع (ن - 15)!!\nاطبع 25!\nاطبع 0! و 1!\nاطبع "{ن!} و{3!}"\nاطبع قائمة 3! و 4!\nإذا 3! != 6\n    اطبع "غلط"\nإذا 3! == 6 فقل "صح"\n',
    'مضروب_سالب': 'اطبع "قبل"\nاطبع (0 - 3)!\n',
    'مضروب_عشري': 'اطبع "قبل"\nاطبع 2.5!\n',
    'مضروب_كبير': 'اطبع "قبل"\nاطبع 100000!\n',
    'أنبوب': STEPS + 'اطبع (5 ثم ضعف ثم زيد مع 3)\nليكن ق = 4 + 1 ثم ضعف\n    ثم ضعف\nاطبع ق\n7 ثم قل\nق ثم ضعف ثم قل\nعرّف خمسة\n    أرجع 5 ثم ضعف\nاطبع خمسة + 0\nإذا صح\n    8 ثم ضعف\n        ثم قل\n    اطبع "بعد"\nاطبع "{4 ثم ضعف}"\nاطبع (3! ثم ضعف)\n',
    'ثم_اسم': 'ليكن ثم = 3\nاطبع ثم + 1\n',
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
        if got != engine:
            bad += 1
            print("فشل:", name, engine, got)
        else:
            print("نجح:", name, engine[0])
print(f"فشل {bad} من {len(CASES)}" if bad else f"نجح: {len(CASES)} حالة")
sys.exit(1 if bad else 0)
