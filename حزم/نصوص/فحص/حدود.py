# حدود «قطعة»: البداية والنهاية لازم يكونوا جوّا المدى حتى لو الناتج رح يطلع فاضي
# (أضافها كاتب الحزمة لما خطأ مزروع بالحد الأعلى ما انمسك).
import os
import pathlib
import subprocess
import sys

nahj, packs = os.environ["NAHJ"], pathlib.Path(os.environ["PACKS"])
failed = 0
for a, b, ok in [(4, 3, True), (1, 0, True), (5, 3, False), (5, -1, False), (0, 2, False), (1, 4, False), (-3, 3, True), (-4, 3, False), (-5, 3, False), (2, -5, False)]:
    program = packs / "حدود.nahj"
    program.write_text(f'استخدم نصوص\nقل "[" + (قطعة "abc" من ({a}) إلى ({b})) + "]"\n', encoding="utf-8")
    r = subprocess.run([nahj, program.name], cwd=packs, capture_output=True, text=True, encoding="utf-8", timeout=60)
    good = (r.returncode == 0) if ok else (r.returncode != 0 and "خطأ نصوص" in r.stdout + r.stderr)
    if not good:
        failed += 1
        print("فشل", a, b, r.returncode, (r.stdout + r.stderr)[:200])
print("حدود:", "نجح" if not failed else f"{failed} فشل")
sys.exit(1 if failed else 0)
