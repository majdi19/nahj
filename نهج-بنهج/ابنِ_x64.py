#!/usr/bin/env python3
"""يبني «مترجم_x64.nahj» (المترجم لملف exe، مكتوب بنهج) من مصادره:

أسماء المصادر وترتيبها بـ«قائمة_التجميع_x64.txt» (نفسها بيقراها «--اجمع»)، وآخرها سطر المدخل على المحرك
(المصدر من دالة «مدخل_المترجم»)، أو «مدخل_x64.nahj» للمترجم المستقل.

  python ابنِ_x64.py [ملف_الناتج]       (بلا بايثون: «نهج_x64.exe --اجمع مجلد ناتج.nahj»)
"""
import importlib
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
base = importlib.import_module("ابنِ")
m = base.m

ENTRY = "اطبع ترجم_x64 " + m.ENTRY_INPUT


# أسماء الملفات وترتيبها بملف بيانات واحد، لأنه «مدخل_x64.nahj» (التجميع بلا بايثون) بيقراه كمان
RECIPE = os.path.join(HERE, "قائمة_التجميع_x64.txt")


def read_part(name):
    return m.read(os.path.join(HERE, name))


def parser_text(name, edits):
    text = read_part(name)
    for block in read_part(edits).split("@@من\n")[1:]:
        old, new = block.split("@@إلى\n")
        if text.count(old) != 1:
            raise SystemExit("تعديل المحلّل: القطعة طلعت %d مرة: %r" % (text.count(old), old))
        text = text.replace(old, new)
    return text


def marked(text, start, end=None):
    """من العلامة (ضمنًا) لعلامة النهاية (بلا) أو لآخر الملف."""
    if start not in text:
        raise SystemExit("العلامة مش موجودة: " + start)
    rest = text.split(start)[1]
    if end:
        if end not in rest:
            raise SystemExit("العلامة مش موجودة: " + end)
        rest = rest.split(end)[0]
    return (start + rest).strip()


def function(name, text):
    return "عرّف " + name + "\n    أرجع " + m.host.literal(text) + "\n"


def build(tail=ENTRY + "\n"):
    """بينفّذ «قائمة_التجميع_x64.txt» (متل «اجمع_المصدر»)، و«tail» مكان سطر «مدخل»."""
    pieces, inner, block, lines = [], [], None, None
    for raw in m.read(RECIPE).split("\n"):
        fields = [f.strip() for f in raw.split("|")]
        command, args = fields[0], fields[1:]
        if not command or command.startswith("#"):
            continue
        if command in ("ملف", "من"):
            text = read_part(args[0])
            text = marked(text, *args[1:]) if command == "من" else text.strip()
            if block is None:
                pieces.append(text + "\n")
            else:
                inner.append(text)
        elif command == "مدخل":
            pieces.append(tail)
        elif command == "محلّل":
            lines = parser_text(*args).split("\n")
        elif command == "أسطر":
            pieces.append(base.part(lines, args[0] or None, args[1]))
        elif command == "قسمين":
            code, data = read_part(args[0]).split(";;DATA\n")
            pieces += [function(args[1], code), function(args[2], data)]
        elif command == "نص_ملف":
            pieces.append(function(args[0], read_part(args[1])))
        elif command == "نص":
            block, inner = args[0], []
        elif command == "نهاية":
            pieces.append(function(block, "\n\n".join(inner) + "\n"))
            block = None
        else:
            raise SystemExit("أمر مش معروف بوصفة التجميع: " + command)
    if block is not None:
        raise SystemExit("«نص» بلا «نهاية» بوصفة التجميع")
    return "\n".join(pieces)


def compiler_source():
    """مصدر المترجم المستقل (نفس ناتج «نهج_x64.exe --اجمع»): سطر «مدخل» بالوصفة بملفه بدل سطر المحرك."""
    for raw in m.read(RECIPE).split("\n"):
        fields = [f.strip() for f in raw.split("|")]
        if fields[0] == "مدخل":
            return build(read_part(fields[1]).strip() + "\n")
    raise SystemExit("وصفة التجميع بلا «مدخل»")


def program(source):
    """برنامج المترجم الكامل على المحرك: المصدر كنص جوّا دالة، وبعدها المترجم."""
    return "عرّف " + m.ENTRY_INPUT + "\n    أرجع " + m.host.literal(source) + "\n" + build()


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    out = sys.argv[1] if len(sys.argv) > 1 else os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/مترجم_x64.nahj'
    m.write_bytes(out, compiler_source().encode("utf-8"))
    print(out)
