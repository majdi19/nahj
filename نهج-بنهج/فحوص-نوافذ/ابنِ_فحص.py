#!/usr/bin/env python3
"""يبني برامج الفحص المخفي. المترجم الحقيقي هو اللي بيربط «استخدم نافذة» (بلا أي جسر).

  python -X utf8 ابنِ_فحص.py [--compiler-dir مجلد_نهج_بنهج] [--compiler مترجم.exe] [--out build/window-asm]

  - المثالين الحقيقيين («مكتبات/أمثلة») بيترجموا متل ما هم بالمترجم الحقيقي (البذرة).
  - برامج «برامج/» بتلمس «خام_*» مباشرة، فبيلزمها «مترجم فحص»: نسخة مؤقتة من المصادر بـ«--out» فيها بس:
      «خام_*» و«خام_ويندوز» مسموحة بكود البرنامج، و«PostMessageW» بجدول التواقيع،
      وبملف التجميع عدّاد «WM_PAINT» و«BitBlt» الناجحة وحارس «لازم مخفي».
    الربط والاستيراد و«خام_ويندوز» نفسهم ما بيتغيّروا. ملفات المشروع ما بتنلمس.
هالسكربت بيترجم بس، ولا بيشغّل أي برنامج ناتج (التشغيل بـ«شغّل_فحص.py» على سطح مكتب مخفي).
"""
import argparse
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
NAHJ = os.path.dirname(HERE)
EXAMPLES = (("مثال-ضغطة", "ضغطة-بتغيّر-اللون"), ("مثال-كرة", "كرة-متحركة"))
TESTS = ("حارس", "لازم-مخفي", "خطأ", "أوليات", "رسم")


def read(path):
    with open(path, encoding="utf-8-sig") as f:
        return f.read().replace("\r\n", "\n")


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


def replace_once(text, old, new, what):
    if text.count(old) != 1:
        raise SystemExit("التعديل «%s»: القطعة طلعت %d مرة" % (what, text.count(old)))
    return text.replace(old, new)


def run(args):
    r = subprocess.run(args, capture_output=True, timeout=500, stdin=subprocess.DEVNULL)
    if r.returncode != 0:
        raise SystemExit("فشل (%d): %s\n%s%s" % (r.returncode, " ".join(args),
                         r.stdout.decode("utf-8", "replace")[-2000:], r.stderr.decode("utf-8", "replace")[-2000:]))


def copy_sources(compiler_dir, to):
    """الملفات اللي بيقراها «--اجمع»."""
    shutil.rmtree(to, ignore_errors=True)
    recipe = "قائمة_التجميع_x64.txt"
    names = [recipe]
    for line in read(os.path.join(compiler_dir, recipe)).split("\n"):
        if not line.startswith("#"):
            names += [f for f in (x.strip() for x in line.split("|"))
                      if f not in names and os.path.isfile(os.path.join(compiler_dir, f))]
    for name in names:
        target = os.path.join(to, name)
        os.makedirs(os.path.dirname(target), exist_ok=True)
        shutil.copyfile(os.path.join(compiler_dir, name), target)


def build_compiler(seed, folder, exe):
    source = exe[:-4] + ".nahj"
    run([seed, "--اجمع", folder, source])
    run([seed, source, exe])


# عدّادات وحزام لبرامج الفحص بس
TEST_ASM = (
    "خام_ت_رسمات:\nlea rax [tx_paints]\nmov rax [rax]\nmov rdx 1\nret\n"
    "خام_ت_نسخ:\nlea rax [tx_blits]\nmov rax [rax]\nmov rdx 1\nret\n"
    # سطح مكتب «Default» ← وقوف برمز 3 حتى بلا NAHJ_TEST
    "خام_ت_لازم_مخفي:\npush rbp\nmov rbp rsp\nand rsp -16\nsub rsp 48\njmp nv_guard_desktop\n")


def patch_sources(folder):
    p = os.path.join(folder, "توليد_x64.nahj")
    text = read(p)
    for old, new, what in (
            ('إذا (قيمة "تشغيل" من بيئة) و (عنصر 1 من حلّه) != "fn" و يبدأ اسم مع "خام_"',
             'إذا (عنصر 1 من حلّه) != "fn" و يبدأ اسم مع "خام_"', "خام_ بلا وسطاء"),
            ('إذا (قيمة "تشغيل" من بيئة) و يبدأ اسم مع "خام_" فأرجع نداء_خام',
             'إذا يبدأ اسم مع "خام_" فأرجع نداء_خام', "خام_ بوسطاء"),
            ('إذا اسم == "خام_ويندوز" و (قيمة "تشغيل" من بيئة) فأرجع', 'إذا اسم == "خام_ويندوز" فأرجع', "خام_ويندوز"),
            ("user32:DispatchMessageW:1:i64", "user32:DispatchMessageW:1:i64 user32:PostMessageW:4:i32", "PostMessageW")):
        text = replace_once(text, old, new, what)
    write(p, text)
    p = os.path.join(folder, "تشغيل_نوافذ.asm")
    code, data = read(p).split(";;DATA\n")
    code = replace_once(code, "nv_paint:\n", "nv_paint:\ninc [tx_paints]\n", "عدّاد الرسم")
    code = replace_once(code, "calli iat_BitBlt\n",
                        "calli iat_BitBlt\ndb 85 c0\nje tx_noblit\ninc [tx_blits]\ntx_noblit:\n", "عدّاد النسخ")
    write(p, code + TEST_ASM + ";;DATA\n" + data + "res tx_paints 8\nres tx_blits 8\n")


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--compiler-dir", default=NAHJ)
    p.add_argument("--compiler")
    p.add_argument("--out", default=os.environ.get("NAHJ_BUILD_ROOT", "build") + '/window-asm')
    a = p.parse_args()
    os.makedirs(os.path.join(a.out, "exe"), exist_ok=True)
    real = a.compiler or os.path.join(a.compiler_dir, "بذرة_x64", "نهج_x64.exe")

    def compile_to(compiler, source, name):
        exe = os.path.join(a.out, "exe", name + ".exe")
        if os.path.exists(exe):
            os.remove(exe)
        run([compiler, source, exe])
        print("انبنى", exe, os.path.getsize(exe))

    for name, example in EXAMPLES:
        compile_to(real, os.path.join(a.compiler_dir, "مكتبات", "أمثلة", example + ".nahj"), name)
    folder = os.path.join(a.out, "testdir")
    copy_sources(a.compiler_dir, folder)
    patch_sources(folder)
    tester = os.path.join(a.out, "nahjc-test.exe")
    build_compiler(real, folder, tester)
    print("مترجم الفحص:", tester)
    for name in TESTS:
        compile_to(tester, os.path.join(HERE, "برامج", name + ".nahj"), name)


if __name__ == "__main__":
    main()
