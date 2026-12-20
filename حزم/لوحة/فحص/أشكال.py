# كل دالة بتطبع سطرها بالضبط، و«لون» و«مزيج» بيعطوا قيم وبيرفضوا الغلط
import os
import pathlib
import subprocess
import sys

nahj, packs = os.environ["NAHJ"], pathlib.Path(os.environ["PACKS"])
failed = 0


def run(body):
    program = packs / "أشكال.nahj"
    program.write_text("استخدم لوحة\n" + body, encoding="utf-8")
    return subprocess.run([nahj, program.name], cwd=packs, capture_output=True, text=True, encoding="utf-8", timeout=60)


def same(body, want):
    global failed
    r = run(body)
    got = r.stdout.replace("\r\n", "\n")
    if r.returncode != 0 or got != want:
        failed += 1
        print("فشل", body, r.returncode, (got + r.stderr)[:300])


def refused(body):
    global failed
    r = run(body)
    if r.returncode == 0 or "خطأ لوحة" not in r.stdout + r.stderr:
        failed += 1
        print("المفروض يترفض", body, (r.stdout + r.stderr)[:300])


same("امسح_اللوحة كحلي\n", "@مسح #151b3d\n")
same("قلم ذهبي\nسماكة 3\n", "@قلم #ffd166\n@سماكة 3\n")
same("ليكن س = 100\nدائرة س مع (س + 20) على 15\nدائرة (س - 5) مع 2.5 على (س / 8)\n", "@دائرة_ق 100 120 15\n@دائرة_ق 95 2.5 12.5\n")
same("ليكن س = 100\nخط من (س - 20) مع 40 إلى (س + 20) مع 40\n", "@خط_ق 80 40 120 40\n")
same("مستطيل 0 مع 0 على 640 في 40\n", "@مستطيل_ق 0 0 640 40\n")
same('ليكن ن = 7\nكلام "نقاطك {ن}" مع 320 مع 28 على 30\n', "@كلام_ق 320 28 30 نقاطك 7\n")
same('اطبع (لون "#4d3f14") و (مزيج 77 مع 63 على 20) و (مزيج 255 مع 0 على 255)\n', "#4d3f14 #4d3f14 #ff00ff\n")
same("اطبع أحمر و أخضر و أزرق و أصفر و ذهبي و برتقالي و بنفسجي\n", "#e63946 #2a9d4f #1d6fe0 #ffe14d #ffd166 #ff9e00 #8e44ec\n")
same("اطبع وردي و سماوي و بني و أبيض و أسود و رمادي و كحلي\n", "#ff6fae #4cc9f0 #8b5a2b #ffffff #000000 #8a8f98 #151b3d\n")
for bad in ['اطبع (لون "red")', 'اطبع (لون "#12345g")', "اطبع (لون 5)", "اطبع (مزيج 256 مع 0 على 0)", "اطبع (مزيج 0 مع -1 على 0)"]:
    refused(bad + "\n")

print("أشكال:", "نجح" if not failed else f"{failed} فشل")
sys.exit(1 if failed else 0)
