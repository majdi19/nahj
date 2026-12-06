"""الدوال الداخلية: x64 لازم يطابق المحرك (stdout ورمز الخروج).

  NAHJ_EXE=lang0.exe NAHJ_X64=نهج_x64.exe python فحص_داخلية_x64.py
"""
import os
import subprocess
import sys
import tempfile

ENGINE, X64 = os.environ["NAHJ_EXE"], os.environ["NAHJ_X64"]
CASES = {
    'capture_hoist_a_call_before_f2': 'ليكن س = 1000\nعرّف خارج ن\n    عرّف ف1 ك\n        أرجع ف2 ك\n    ليكن س = 7\n    ليكن ر = ف1 1\n    عرّف ف2 ك\n        أرجع ك + س\n    أرجع ر\nاطبع خارج 5\n',
    'capture_hoist_c_reassign': 'ليكن س = 1000\nعرّف خارج ن\n    ليكن س = 7\n    عرّف ف1 ك\n        أرجع ف2 ك\n    س = 8\n    ليكن ر = ف1 1\n    عرّف ف2 ك\n        أرجع ك + س\n    س = 9\n    أرجع ر × 1000 + ف1 1\nاطبع خارج 5\n',
    'capture_hoist_d_call_after': 'ليكن س = 1000\nعرّف خارج ن\n    عرّف ف1 ك\n        أرجع ف2 ك\n    ليكن س = 7\n    عرّف ف2 ك\n        أرجع ك + س\n    س = 9\n    أرجع ف1 1\nاطبع خارج 5\n',
    'capture_hoist_e_param_reassign': 'ليكن س = 1000\nعرّف خارج ن\n    عرّف ف1 ك\n        أرجع ف2 ك\n    ن = ن + 1\n    ليكن ر = ف1 1\n    عرّف ف2 ك\n        أرجع ك + ن\n    أرجع ر × 1000 + ف1 1\nاطبع خارج 5\n',
    'capture_hoist_f_f1_early_only': 'ليكن س = 1000\nعرّف خارج ن\n    ليكن ر = ف2 1\n    ليكن س = 7\n    عرّف ف2 ك\n        أرجع ك + س\n    أرجع ر × 1000 + ف2 1\nاطبع خارج 5\n',
    'capture_hoist_g_selfonly': 'ليكن س = 1000\nعرّف خارج ن\n    ليكن س = 7\n    عرّف ف1 ك\n        أرجع ف2 ك\n    ليكن ر = ف1 1\n    عرّف ف2 ك\n        أرجع ك + س\n    أرجع ر\nاطبع خارج 5\n',
    'capture_named_ret': 'ليكن ع = 3\nعرّف بناء ن\n    ليكن ع = ن\n    عرّف ف س\n        أرجع س + ع\n    ع = 500\n    أرجع ف\nليكن ق = بناء 10\nاطبع ق 1\n',
    'دالة_كقيمة': 'عرّف خ ن\n    عرّف ف س\n        أرجع س + ن\n    اطبع ف\n    أرجع ف\nليكن أ = خ 1\nليكن ب = خ 1\nاطبع أ\nاطبع أ يساوي أ و أ يساوي ب\n',
    'عام_بيتعرّف_بعدين': 'عرّف خ ن\n    ليكن ر = ف 1\n    ليكن ع = 2\n    عرّف ف ك\n        أرجع ك + ن\n    أرجع ر + (ف 1) + ع\nاطبع خ 5\n',
    'بحلقة': 'عرّف خ ن\n    ليكن مج = 0\n    لكل ي من 1 إلى 3\n        مج = مج + (ف 1)\n        عرّف ف ك\n            أرجع ك + ي\n        مج = مج + (ف 1) * 100\n    أرجع مج\nاطبع خ 0\n',
    'طبّق_داخلية': 'عرّف خ ن\n    عرّف ف س\n        أرجع س * ن\n    أرجع قائمة ف و ف\nليكن ق = خ 3\nاطبع ق\nاطبع طبّق (عنصر 1 من ق) على 4\n',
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
