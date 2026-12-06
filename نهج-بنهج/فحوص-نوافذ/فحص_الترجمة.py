#!/usr/bin/env python3
"""فحص «استخدم نافذة» و«خام_ويندوز» وقت الترجمة: الرفض برسائله، وجدول الاستيراد. ولا برنامج ناتج بيتشغّل.

  python -X utf8 فحص_الترجمة.py [--compiler مترجم.exe] [--out build/window-g1/refusals]
"""
import argparse
import os
import re
import shutil
import struct
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
NAHJ = os.path.dirname(HERE)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
from importlib import import_module

build = import_module("ابنِ_فحص")
failures = []
count = 0


def check(ok, name, detail=""):
    global count
    count += 1
    print(("  تمام  " if ok else "  سقط   ") + name + (("  [" + detail + "]") if detail else ""))
    if not ok:
        failures.append(name)


def compile_text(compiler, out, text):
    src, exe = os.path.join(out, "p.nahj"), os.path.join(out, "p.exe")
    if os.path.exists(exe):
        os.remove(exe)
    build.write(src, text)
    r = subprocess.run([compiler, src, exe], capture_output=True, timeout=120, stdin=subprocess.DEVNULL)
    said = (r.stdout + r.stderr).decode("utf-8", "replace").strip()
    return r.returncode, said, exe if os.path.exists(exe) else None


def refused(compiler, out, name, text, expect):
    code, said, exe = compile_text(compiler, out, text)
    check(code != 0 and exe is None and expect in said, name, said.replace("\n", " | ")[:160])


def imports(path):
    """(حجم دليل الاستيراد، عدد الأوصاف، [(dll، دالة)]) من ملف PE32+."""
    data = open(path, "rb").read()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    sections, optional = struct.unpack_from("<H", data, pe + 6)[0], struct.unpack_from("<H", data, pe + 20)[0]
    table = pe + 24 + optional
    maps = [struct.unpack_from("<IIII", data, table + 40 * i + 8) for i in range(sections)]

    def at(rva):
        for _, start, raw, pointer in maps:
            if start <= rva < start + raw:
                return pointer + rva - start
        raise ValueError(rva)

    def text(rva):
        i = at(rva)
        return data[i:data.index(b"\0", i)].decode("ascii")

    directory, size = struct.unpack_from("<II", data, pe + 24 + 112 + 8)
    found, n = [], 0
    while True:
        lookup, _, _, name, iat = struct.unpack_from("<IIIII", data, at(directory) + 20 * n)
        if not name:
            return size, n, found
        dll, i = text(name)[:-4], 0
        while True:
            entry = struct.unpack_from("<Q", data, at(lookup) + 8 * i)[0]
            if not entry:
                break
            if struct.unpack_from("<Q", data, at(iat) + 8 * i)[0] != entry:
                raise ValueError("IAT مش متل ILT")
            found.append((dll, text(entry + 2)))
            i += 1
        n += 1


def expected_imports():
    base = build.read(os.path.join(NAHJ, "تشغيل_x64.asm")).split(";;DATA\n")[1]
    wanted = {("kernel32", n) for n in re.findall(r"^iat_(\w+):$", base, re.M)}
    plain = set(wanted)
    for line in build.read(os.path.join(NAHJ, "تشغيل_نوافذ.asm")).split("\n"):
        if line.startswith(";;IMPORT "):
            words = line.split()[1:]
            wanted |= {(words[0], n) for n in words[1:]}
    code = "\n".join(l.split("--")[0] for l in build.read(os.path.join(NAHJ, "مكتبات", "نافذة.nahj")).split("\n"))
    wanted |= set(re.findall(r'خام_ويندوز "(\w+)" مع "(\w+)"', code))
    return plain, wanted


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--compiler", default=os.path.join(NAHJ, "بذرة_x64", "نهج_x64.exe"))
    p.add_argument("--out", default=os.environ.get("NAHJ_BUILD_ROOT", "build") + '/window-g1/refusals')
    a = p.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    out = a.out
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)

    print("== جدول التواقيع مطابق لـ«واجهات.md»")
    doc = build.read(os.path.join(NAHJ, "مكتبات", "واجهات.md"))
    rows = re.findall(r"^\| (\w+) \| (\w+) \| (\d+) \| (\w+) \|$",
                      doc.split("<!-- تواقيع:بداية -->")[1].split("<!-- تواقيع:نهاية -->")[0], re.M)
    inside = re.findall(r"\b(user32|gdi32|gdiplus|kernel32|comdlg32|shell32):(\w+):(\d+):(\w+)", build.read(os.path.join(NAHJ, "توليد_x64.nahj")))
    check(rows == inside, "التواقيع", "%d بالعقد، %d بالمترجم" % (len(rows), len(inside)))

    print("== جدول الاستيراد")
    plain, wanted = expected_imports()
    examples = os.path.join(NAHJ, "مكتبات", "أمثلة")
    for name in sorted(os.listdir(examples)):
        code, said, exe = compile_text(a.compiler, out, build.read(os.path.join(examples, name)))
        if not (code == 0 and exe):
            check(False, "المثال بينترجم: " + name, said)
            continue
        size, descriptors, found = imports(exe)
        check(len(found) == len(set(found)) and set(found) == wanted and size == 20 * (descriptors + 1),
              "استيرادات المثال " + name,
              "%d دالة، %d وصف، حجم %d، ناقص %s زايد %s" % (len(found), descriptors, size,
                                                       sorted(wanted - set(found)), sorted(set(found) - wanted)))
    code, said, exe = compile_text(a.compiler, out, 'اطبع "أهلا"\n')
    size, descriptors, found = imports(exe)
    check(set(found) == plain and size == 40 and descriptors == 1, "برنامج بلا نافذة: kernel32 بس، حجم 40",
          "%d دالة، حجم %d" % (len(found), size))

    print("== بيتقبل")
    use = "استخدم نافذة\n"
    for name, text in (
            ("«استخدم نافذة» لحالها", use),
            ("مرتين وبعد كود", 'اطبع 1\n' + use + use),
            ("سالب بعد اسم من المكتبة", use + "ارسم_دائرة -5 مع 10 مع 3\n"),
            ("دالة للبرنامج باسم داخلي «نف_»", use + "عرّف نف_صحيح ق\n    أرجع ق\nاطبع نف_صحيح 3\n"),
            ("متغير محلي باسم من المكتبة", use + "عرّف د س\n    ليكن نافذة_مفتوحة = س\n    أرجع نافذة_مفتوحة\nاطبع د 1\n"),
            ("«انتظر» بالرئيسي وجوّا دالة وكتلة", use + "عرّف د م\n    انتظر م\nإذا صح\n    انتظر 1 + 2\nد 5\nانتظر -1\n"),
            ("«انتظر» قبل سطر «استخدم»", "انتظر 5\n" + use)):
        code, said, exe = compile_text(a.compiler, out, text)
        check(code == 0 and exe is not None, name, said[:160])

    print("== رفض بكود البرنامج")
    taken = "اسم من مكتبة «نافذة»"
    for name, text, expect in (
            ("«خام_ويندوز» بالبرنامج", use + 'خام_ويندوز "gdi32" مع "GdiFlush"\n', "خام_ويندوز"),
            ("«خام_» بوسيط", use + "اطبع خام_حالة 0\n", "خام_حالة"),
            ("«خام_» بلا وسطاء", use + "خام_حارس_العرض\n", "خام_حارس_العرض"),
            ("دالة داخلية «نف_»", use + "اطبع نف_صحيح 3\n", "نف_صحيح"),
            ("دالة باسم من المكتبة", use + "عرّف اعرض_الإطار\n    أرجع 1\n", taken),
            ("متغير رئيسي باسم من المكتبة", use + "ليكن لون_من = 1\n", taken),
            ("نفس الاسم مع «ال»", use + "ليكن النافذة_مفتوحة = 1\n", taken),
            ("بلا «استخدم»", 'افتح_نافذة "x" مع 10 مع 10\n', "افتح_نافذة"),
            ("«استخدم» جوّا كتلة", "إذا صح\n    استخدم نافذة\n", "kw use"),
            ("«استخدم» لإشي تاني", "استخدم رياضيات\n", "kw use"),
            ("نداء ناقص", use + 'افتح_نافذة "x"\n', "ناقصه وسيط"),
            ("«انتظر» بلا «استخدم نافذة»", "انتظر 5\n", "kw await"),
            ("«انتظر» مش بأول السطر", use + "اطبع انتظر 5\n", "kw await"),
            ("دالة اسمها «انتظر»", use + "عرّف انتظر م\n    أرجع م\n", "اسم الدالة"),
            ("«انتظر» بلا مدة", use + "انتظر\n", "ناقصه وسيط")):
        refused(a.compiler, out, name, text, expect)

    print("== «خام_ويندوز» غلط جوّا المكتبة (مترجم من نسخة معدّلة)")
    for number, (name, old, new, expect) in enumerate((
            ("اسم دالة غلط", 'مع "GetDC" مع نافذة_', 'مع "GetDCx" مع نافذة_', "الدالة «GetDCx» من «user32» غير موجودة في جدول التواقيع"),
            ("DLL غلط", 'خام_ويندوز "gdi32" مع "DeleteDC"', 'خام_ويندوز "user32" مع "DeleteDC"', "الدالة «DeleteDC» من «user32» غير موجودة في جدول التواقيع"),
            ("وسيط زيادة", 'مع "GetDC" مع نافذة_', 'مع "GetDC" مع نافذة_ مع 0', "«GetDC» تتطلب وسيط واحد، وقد مرّرت 2"),
            ("وسيط ناقص", 'مع "ReleaseDC" مع نافذة_ مع شاشة', 'مع "ReleaseDC" مع نافذة_', "«ReleaseDC» تتطلب وسيطين، وقد مرّرت 1"),
            ("دالة صوت", 'خام_ويندوز "gdi32" مع "GdiFlush"\n    خام_ويندوز "user32"',
             'خام_ويندوز "user32" مع "MessageBeep" مع 0\n    خام_ويندوز "user32"', "الدالة «MessageBeep»"),
            ("اسم مش حرفي", 'مع "GetDC" مع نافذة_', "مع نافذة_ مع نافذة_", "نصين حرفيين"))):
        folder = os.path.join(out, "lib%d" % number)
        build.copy_sources(NAHJ, folder)
        path = os.path.join(folder, "مكتبات", "نافذة.nahj")
        build.write(path, build.replace_once(build.read(path), old, new, name))
        compiler = os.path.join(out, "lib%d.exe" % number)
        build.build_compiler(a.compiler, folder, compiler)
        refused(compiler, out, name, use, expect)

    print("انفحص %d، سقط %d" % (count, len(failures)))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
