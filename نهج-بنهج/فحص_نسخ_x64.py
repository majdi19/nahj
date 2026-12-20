#!/usr/bin/env python3
"""برامج عشوائية بتضرب على قيم النسخ (قوائم وقواميس متداخلة، دوال بتغيّر وسطاءها، «عدّل»، أعلام عامة)
وعلى النصوص بالحركات والقواميس الكبيرة. ملف exe مقابل محرك Rust: stdout ورمز الخروج.

  python فحص_نسخ_x64.py [من] [إلى]
"""
import importlib
import os
import random
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
drv = importlib.import_module("ترجم_x64")
OUT = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64-standalone/fuzz-copy'

LIBRARY = """عرّف زيد_عليه ق مع ع
    أضف ع إلى ق
    أرجع ق

عرّف نفسه ق
    أرجع ق

عرّف أول_منه ق
    ليكن ص = عنصر 1 من ق
    أرجع ص

عرّف غلّف ق
    ليكن صندوق = قائمة ق و ق
    أرجع صندوق

عرّف طول_بس ق
    أرجع عدد ق

عدّل كبّر ق مع ع
    أضف ع إلى ق
    أرجع عدد ق

عدّل بدّل ق مع ع
    إذا (عدد ق) أكبر من 0
        ضع ع في ق عند 1
    أرجع ق

عدّل سجّل_ س مع مفتاح مع ع
    ضع ع في س عند مفتاح
    أرجع عدد س

عدّل مرّر ق مع ع
    ليكن ن = كبّر ق مع ع
    أرجع ن

عرّف جرّب_محلي ع
    ليكن م = قائمة ع
    ليكن ن = م
    ليكن ك = كبّر م مع 7
    اطبع م و ن و ك
    أرجع م
"""

WORDS = ["", "a", "ab", "مَ", "مَرحَبا", "م", "رح", "بَ ب", "aَa", "x y z", "،", "سّ", "ا ا ا"]


def value(names, depth=0):
    r = random.random()
    if r < 0.45 and names:
        return random.choice(names)
    if r < 0.65 or depth > 1:
        return str(random.randint(0, 20))
    if r < 0.8:
        return "(قائمة %s و %s)" % (value(names, depth + 1), value(names, depth + 1))
    return "(قائمة %s)" % value(names, depth + 1)


def program(seed):
    random.seed(seed)
    lines = [LIBRARY]
    lists = ["ق1", "ق2", "ق3"]
    dicts = ["د1", "د2"]
    strings = ["ن1", "ن2"]
    lines += ["ليكن ق1 = قائمة 1 و 2", "ليكن ق2 = قائمة (قائمة 3) و 4", "ليكن ق3 = قائمة 9",
              "ليكن د1 = قاموس فارغ", "ليكن د2 = قاموس 1 هو (قائمة 1)",
              'ليكن ن1 = "%s"' % random.choice(WORDS), 'ليكن ن2 = "%s"' % random.choice(WORDS),
              "ليكن ثابتة = قائمة 5 و 6",
              "عرّف شوف_العام", "    أرجع ق1", "عرّف عدّ_العام", "    أرجع (عدد ق1) + (عدد د1)"]
    count = 0

    def new(prefix):
        nonlocal count
        count += 1
        return "%s%d_" % (prefix, count)

    for _ in range(45):
        a, b, c = random.choice(lists), random.choice(lists), random.choice(lists)
        d, e = random.choice(dicts), random.choice(dicts)
        s, t = random.choice(strings), random.choice(strings)
        kind = random.randint(0, 29)
        if kind == 0:
            lines.append("%s = %s" % (a, b))
        elif kind == 1:
            lines.append("أضف %s إلى %s" % (value(lists), a))
        elif kind == 2:
            lines.append("%s = زيد_عليه %s مع %s" % (a, b, value(lists)))
        elif kind == 3:
            v = new("ص")
            lines += ["ليكن %s = نفسه %s" % (v, a), "أضف %d إلى %s" % (count, a), "اطبع %s و %s" % (v, a)]
        elif kind == 4:
            v = new("ص")
            lines += ["ليكن %s = أول_منه (غلّف %s)" % (v, a), "أضف %d إلى %s" % (count, v), "اطبع %s و %s" % (v, a)]
        elif kind == 5:
            v = new("ص")
            lines += ["ليكن %s = غلّف %s" % (v, a), "أضف %d إلى %s" % (count, a), "اطبع %s و %s" % (v, a)]
        elif kind == 6:
            lines.append("اطبع (كبّر %s مع %s) و %s" % (a, value(lists), a))
        elif kind == 7:
            lines.append("%s = بدّل %s مع %s" % (b, a, value(lists)))
        elif kind == 8:
            lines.append("اطبع %s و (كبّر %s مع %d) و %s" % (a, a, count, a))
        elif kind == 9:
            v = new("ص")
            lines += ["ليكن %s = شوف_العام" % v, "أضف %d إلى ق1" % count, "اطبع %s و ق1 و عدّ_العام" % v]
        elif kind == 10:
            lines += ["لكل ع%d في %s" % (count, a), "    أضف ع%d إلى %s" % (count, b)]
            count += 1
            lines.append("اطبع (عدد %s)" % b)
        elif kind == 11:
            v = new("ص")
            lines += ["إذا (عدد %s) أكبر من 0" % a, "    ليكن %s = عنصر 1 من %s" % (v, a),
                      "    إذا (نوع_القيمة %s) == \"قائمة\"" % v, "        أضف %d إلى %s" % (count, v),
                      "    اطبع %s و %s" % (v, a)]
        elif kind == 12:
            lines.append("ضع %s في %s عند %d" % (value(lists), d, random.randint(1, 30)))
        elif kind == 13:
            lines.append("%s = %s" % (d, e))
        elif kind == 14:
            lines.append("اطبع (سجّل_ %s مع %d مع %s) و %s" % (d, random.randint(1, 15), value(lists), e))
        elif kind == 15:
            k = random.randint(1, 30)
            v = new("ص")
            lines += ["إذا %d ضمن %s" % (k, d), "    ليكن %s = قيمة %d من %s" % (v, k, d),
                      "    إذا (نوع_القيمة %s) == \"قائمة\"" % v, "        أضف 1 إلى %s" % v,
                      "    اطبع %s و قيمة %d من %s" % (v, k, d)]
        elif kind == 16:
            lines += ["لكل ع%d من 1 إلى %d" % (count, random.randint(1, 40)),
                      "    ضع ع%d * 2 في %s عند \"م\" + (نص ع%d)" % (count, d, count) if False else
                      "    ضع (ع%d * 2) في %s عند (\"م\" + (نص ع%d))" % (count, d, count)]
            count += 1
            lines.append("اطبع (عدد %s) و (\"م3\" ضمن %s)" % (d, d))
        elif kind == 17:
            lines.append("اطبع (مفاتيح %s) و (قيم %s)" % (d, d))
        elif kind == 18:
            lines.append("%s = %s + \"%s\"" % (s, s, random.choice(WORDS)))
        elif kind == 19:
            lines.append("اطبع (طول %s) و (يبدأ %s مع \"%s\") و (ينتهي %s مع %s) و (يحتوي %s على \"%s\")"
                         % (s, s, random.choice(WORDS[1:]), s, t, s, random.choice(WORDS[1:])))
        elif kind == 20:
            w = random.choice([" ", "a", "م", "رح", "ا "])
            lines.append("اطبع (قسّم %s عند \"%s\") و (استبدل %s من \"%s\" إلى %s)" % (s, w, s, w, t))
        elif kind == 21:
            lines += ["لكل ح%d في %s" % (count, s), "    اطبع ح%d" % count]
            count += 1
        elif kind == 22:
            lines += ["إذا (طول %s) أكبر من 0" % s, "    اطبع عنصر (طول %s) من %s و (حروف %s) و (\"%s\" ضمن %s)"
                      % (s, s, s, random.choice(WORDS[1:]), s)]
        elif kind == 23:
            lines.append("اطبع (نظّف (\" \" + %s + \" \")) و %s == %s و %s أصغر من %s" % (s, s, t, s, t))
        elif kind == 24:
            lines.append("اطبع (مرر_الطول %s)" % a if False else "اطبع (طول_بس %s) و (جرّب_محلي %d)" % (a, count))
        elif kind == 25:
            lines.append("اطبع (مرّر %s مع %d) و %s" % (a, count, a))
        elif kind == 26:
            v = new("ص")
            lines += ["ليكن %s = %s" % (v, a), "ليكن ك%d = كبّر %s مع %d" % (count, v, count), "اطبع %s و %s" % (v, a)]
        elif kind == 27:
            v = new("ص")
            lines += ["ليكن %s = قائمة %s و %s" % (v, a, d), "أضف %d إلى %s" % (count, a),
                      "ضع %d في %s عند 99" % (count, d), "اطبع %s" % v]
        elif kind == 28:
            lines += ["إذا (عدد %s) أكبر من 1" % a, "    ليكن ز%d = احذف 1 من %s" % (count, a), "    اطبع ز%d و %s" % (count, a)]
            count += 1
        else:
            lines.append("اطبع %s و %s و %s و (%s == %s)" % (a, b, c, a, b))
        # القيم المتداخلة بتكبر بسرعة: كل ما تطول بنرجّعها صغيرة
        if kind in (0, 1, 2, 6, 7, 8, 10, 25):
            for name in lists:
                lines += ["إذا (طول (نص %s)) أكبر من 200" % name, "    %s = قائمة %d" % (name, count)]
    lines.append("اطبع ق1 و ق2 و ق3 و د1 و د2 و ن1 و ن2 و ثابتة")
    return "\n".join(lines) + "\n"


def main(argv):
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    os.makedirs(OUT, exist_ok=True)
    first, last = (int(argv[1]), int(argv[2])) if len(argv) > 2 else (0, 100)
    counts = {}
    for seed in range(first, last):
        source = "%s/c%d.nahj" % (OUT, seed)
        exe = "%s/c%d.exe" % (OUT, seed)
        with open(source, "w", encoding="utf-8", newline="\n") as f:
            f.write(program(seed))
        ok, message = drv.compile_file(source, exe)
        if not ok:
            kind = "رفض بالترجمة"
            print(seed, kind, message.strip()[:200])
        else:
            want = subprocess.run([drv.ENGINE, source], capture_output=True, timeout=30)
            got = subprocess.run([exe], capture_output=True, timeout=30)
            if (want.returncode, want.stdout) == (got.returncode, got.stdout):
                kind = "مطابق (رمز %d)" % got.returncode
            elif got.returncode == 70:
                kind = "وقف برمز 70"
                print(seed, kind, got.stderr.decode("utf-8", "replace").strip()[:100])
            else:
                kind = "مختلف"
                a, b = want.stdout.split(b"\n"), got.stdout.split(b"\n")
                line = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                print(seed, kind, want.returncode, got.returncode, "سطر", line + 1,
                      b"".join(a[line:line + 1]).decode()[:150], "|", b"".join(b[line:line + 1]).decode()[:150],
                      got.stderr.decode("utf-8", "replace")[:100])
        counts[kind] = counts.get(kind, 0) + 1
    print(counts)
    return 1 if counts.get("مختلف") else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
