#!/usr/bin/env python3
"""برامج عشوائية لميزات انضافت بعدين («ثابت»، «حسب»): exe من المترجم المستقل مقابل المحرك (stdout ورمز الخروج).

  python فحص_عشوائي_ثغرات_x64.py المترجم المحرك مجلد_الناتج [من إلى] [ثابت|حسب]
"""
import os
import random
import subprocess
import sys


def const_program(r):
    lines = ["عدّل زيد ن", "    أضف 7 إلى ن", "عرّف اقرأها ن", "    أضف 8 إلى ن", "    أرجع ن"]
    # أسماء رئيسية: [الاسم، قائمة؟]
    names = []
    for i in range(r.randint(3, 6)):
        word = r.choice(["ثابت", "ليكن", "ليكن", "ليكن"])
        is_list = r.random() < 0.5
        name = ("ق%d" if is_list else "م%d") % i
        value = "قائمة %d و %d" % (r.randint(0, 9), r.randint(0, 9)) if is_list else str(r.randint(0, 99))
        lines.append("%s %s = %s" % (word, name, value))
        names.append((name, is_list))

    def statement(pad, depth, scope):
        name, is_list = r.choice(scope)
        k = r.random()
        if depth < 2 and k < 0.2:
            lines.append(pad + r.choice(["إذا صح", "إذا خطأ", "كرر 2 مرات", "لكل ع%d من 1 إلى 2" % depth]))
            inner = list(scope)
            if r.random() < 0.6:
                word = r.choice(["ثابت", "ليكن"])
                inner_name, inner_list = r.choice(scope)
                lines.append(pad + "    %s %s = %s" % (word, inner_name, "قائمة 1" if inner_list else "1"))
            for _ in range(r.randint(1, 3)):
                statement(pad + "    ", depth + 1, inner)
        elif k < 0.6:
            lines.append(pad + "اطبع " + " و ".join(n for n, _ in scope))
        elif k < 0.68:
            other = [n for n, l in scope if l == is_list]
            copy = "ن%d" % len(lines)
            lines.append(pad + "ليكن %s = %s" % (copy, r.choice(other)))
            if is_list:
                lines.append(pad + "أضف 3 إلى " + copy)
            else:
                lines.append(pad + "%s += 3" % copy)
            lines.append(pad + "اطبع %s و %s" % (copy, name))
        elif k < 0.72 and is_list:
            lines.append(pad + "اطبع (اقرأها %s) و %s" % (name, name))
        elif k < 0.80:
            # تغيير: خطأ إذا الهدف ثابت
            if is_list:
                lines.append(pad + r.choice(["أضف 1 إلى %s", "رتّب %s", "اعكس %s", "ضع 4 في %s عند 1", "زيد %s",
                                             "ليكن حذف_ = احذف 1 من %s", "أضف (1 // 0) إلى %s", "%s = قائمة 0"]) % name)
            else:
                lines.append(pad + r.choice(["%s = 5", "%s += 2", "%s -= 1", "زد %s", "%s = %s + 1"]).replace("%s", name))
        else:
            lines.append(pad + "اطبع \"{%s}\"" % name)

    for _ in range(r.randint(8, 16)):
        statement("", 0, names)
    lines.append("اطبع " + " و ".join(n for n, _ in names))
    return "\n".join(lines) + "\n"


def match_program(r):
    values = ["0", "1", "-1", "2", "2.0", "-2.5", "123456789012345678901234567890", '"1"', '""', '"نهج"', "صح", "خطأ"]
    extra = ["قائمة 1 و 2", '(صحيح "7")', '(صحيح "س")', '(عشري "1.5")', "(2.5 * 2)", "(4 / 2)", "(10 ^ 20)"]
    patterns = values + ["نجاح ن", "فشل _", "نجاح _", "لا شيء"]
    lines = ["عرّف صنّف ق"]

    def arms(pad, depth):
        for i in range(r.randint(1, 5)):
            k = r.random()
            if k < 0.08:
                lines.append(pad + "وإلا")
            elif k < 0.16:
                lines.append(pad + "حالة ر%d" % depth)
                lines.append(pad + "    اطبع \"ربط\" و ر%d" % depth)
            else:
                lines.append(pad + "حالة " + r.choice(patterns))
                if lines[-1].endswith("نجاح ن"):
                    lines.append(pad + "    اطبع ن")
            lines.append(pad + "    اطبع \"حالة %d %d\"" % (depth, i))
            if depth < 2 and r.random() < 0.15:
                lines.append(pad + "    حسب " + r.choice(values + extra))
                arms(pad + "        ", depth + 1)

    lines.append("    حسب ق")
    arms("        ", 0)
    lines.append("    أرجع 0")
    for _ in range(r.randint(2, 7)):
        lines.append("اطبع صنّف " + r.choice(values + extra).replace("-1", "(0 - 1)").replace("-2.5", "(0 - 2.5)"))
    return "\n".join(lines) + "\n"


KINDS = {"ثابت": const_program, "حسب": match_program}


def main(argv):
    sys.stdout.reconfigure(encoding="utf-8")
    compiler, engine, out = argv[1:4]
    first, last = (int(argv[4]), int(argv[5])) if len(argv) > 5 else (0, 100)
    kinds = argv[6:] or list(KINDS)
    os.makedirs(out, exist_ok=True)
    failed = 0
    for kind in kinds:
        counts = {}
        for seed in range(first, last):
            src = os.path.join(out, "g%d.nahj" % seed)
            exe = os.path.join(out, "g%d.exe" % seed)
            with open(src, "w", encoding="utf-8", newline="\n") as f:
                f.write(KINDS[kind](random.Random(seed)))
            if os.path.exists(exe):
                os.remove(exe)
            e = subprocess.run([engine, src], capture_output=True, timeout=30, stdin=subprocess.DEVNULL)
            c = subprocess.run([compiler, src, exe], capture_output=True, timeout=300, stdin=subprocess.DEVNULL)
            if c.returncode:
                # رفض الترجمة مقبول بس إذا المحرك كمان ما طبع إشي
                result = "رفض الطرفين" if e.returncode and not e.stdout else "رفض"
                if result == "رفض":
                    failed += 1
                    print(kind, seed, "رفض:", c.stderr.decode("utf-8", "replace")[:150])
            else:
                x = subprocess.run([exe], capture_output=True, timeout=30, stdin=subprocess.DEVNULL)
                if (e.returncode, e.stdout) == (x.returncode, x.stdout):
                    result = "مطابق رمز %d" % e.returncode
                else:
                    result = "مختلف"
                    failed += 1
                    print(kind, seed, "مختلف:", e.returncode, x.returncode, x.stderr.decode("utf-8", "replace")[:150])
            counts[result] = counts.get(result, 0) + 1
        print(kind, counts)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
