#!/usr/bin/env python3
"""فحص عشوائي فرقي لأعداد x64 (كبيرة وعشرية) ضد محرك Rust: stdout بايت بايت ورمز الخروج.

  python فحص_أعداد_x64.py [أول_بذرة] [عدد]
NAHJ_X64=المترجم المستقل (وإلا البذرة)، NAHJ_EXE=المحرك.
"""
import os
import random
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
COMPILER = os.environ.get("NAHJ_X64") or os.path.join(HERE, "بذرة_x64", "نهج_x64.exe")
ENGINE = os.environ.get("NAHJ_EXE") or os.environ.get("NAHJ_BUILD_ROOT", "build") + '/verify25-target/release/lang0.exe'


def integer(r):
    kind = r.randrange(6)
    if kind == 0:
        v = r.randrange(-20, 21)
    elif kind == 1:
        v = r.randrange(-(2 ** 31), 2 ** 31)
    elif kind == 2:
        v = r.choice([1, -1]) * (2 ** 63 + r.randrange(-3, 3))
    elif kind == 3:
        v = r.choice([1, -1]) * r.randrange(2 ** 62, 2 ** 66)
    elif kind == 4:
        v = r.choice([1, -1]) * r.randrange(10 ** 25, 10 ** 40)
    else:
        v = r.choice([0, 1, 2, 10, 2 ** 53, 2 ** 53 + 1, 10 ** 18])
    return "(%d)" % v if v >= 0 else "(0 - %d)" % -v


def floating(r):
    kind = r.randrange(5)
    if kind == 0:
        v = "%d.%d" % (r.randrange(100), r.randrange(1000))
    elif kind == 1:
        v = "0.%s%d" % ("0" * r.randrange(0, 20), r.randrange(1, 10 ** 6))
    elif kind == 2:
        v = "%d.%d" % (r.randrange(10 ** 14, 10 ** 24), r.randrange(100))
    elif kind == 3:
        v = r.choice(["0.0", "0.1", "0.5", "1.0", "2.5", "9007199254740993.0"])
    else:
        v = "%d.%017d" % (r.randrange(10), r.randrange(10 ** 17))
    return "(0.0 - %s)" % v if r.random() < 0.3 else "(%s)" % v


def number(r):
    return integer(r) if r.random() < 0.6 else floating(r)


def line(r):
    kind = r.randrange(12)
    a, b = number(r), number(r)
    if kind <= 3:
        return "اطبع %s %s %s" % (a, r.choice("+-*"), b)
    if kind == 4:
        # القاسم مش صفر
        return "اطبع %s %s %s" % (a, r.choice(["/", "//", "%"]), r.choice(["(7)", "(0 - 3)", "(2.5)", "(10 ^ 25)", "(0 - 0.001)"]))
    if kind == 5:
        base = r.choice([integer(r), floating(r), "(2)", "(10.0)"])
        return "اطبع %s ^ %s" % (base, r.choice(["(0)", "(1)", "(2)", "(7)", "(31)", "(0 - 2)"]) if base not in ("(0)", "(0.0)") else "(3)")
    if kind == 6:
        return "اطبع %s %s %s" % (a, r.choice(["==", "!=", "<", "<=", ">", ">="]), r.choice([a, b]))
    if kind == 7:
        return "اطبع %s (%s)" % (r.choice(["مطلق", "تقريب", "صحيح", "عشري", "نوع_القيمة"]), a)
    if kind == 8:
        return "اطبع تقريب (%s) إلى %d" % (floating(r), r.randrange(0, 9))
    if kind == 9:
        items = " و ".join(number(r) for _ in range(r.randrange(1, 6)))
        ops = ["مجموع ", "متوسط ", "أكبر ", "أصغر ", ""]
        return "ليكن ل = قائمة %s" % items + "".join(chr(10) + "اطبع " + op + "ل" for op in ops)
    if kind == 10:
        return "اطبع جذر (مطلق (%s))" % a
    return "ليكن س = %s\nكرر 4 مرات\n    س = س * %s + %s\nاطبع \"س = {س}\"" % (integer(r), r.choice(["(3)", "(0 - 5)", "(100000007)"]), integer(r))


def run(args, timeout=60):
    try:
        p = subprocess.run(args, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return "مهلة", b"", b""
    return p.returncode, p.stdout, p.stderr


def main(argv):
    sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
    first = int(argv[1]) if len(argv) > 1 else 0
    count = int(argv[2]) if len(argv) > 2 else 40
    bad = 0
    lines_out = 0
    with tempfile.TemporaryDirectory(prefix="nahj-x64-num-") as work:
        source, exe = os.path.join(work, "p.nahj"), os.path.join(work, "p.exe")
        for seed in range(first, first + count):
            r = random.Random(seed)
            body = [line(r) for _ in range(25)]
            # «ل» و«س» بتتعرّف أكتر من مرة: كل قطعة جوّا دالة لحالها
            program = "".join("عرّف ق%d\n%s\n    أرجع 0\nليكن ت%d = ق%d\n" % (i, "\n".join("    " + x for x in t.split("\n")), i, i)
                              for i, t in enumerate(body))
            with open(source, "w", encoding="utf-8", newline="\n") as f:
                f.write(program)
            if os.path.exists(exe):
                os.remove(exe)
            rc, _, err = run([COMPILER, source, exe], 120)
            if rc != 0:
                bad += 1
                print("بذرة %d: رفض %s" % (seed, err.decode("utf-8", "replace")[:200]))
                continue
            want = run([ENGINE, source])
            got = run([exe])
            lines_out += want[1].count(b"\n")
            if got[:2] != want[:2]:
                bad += 1
                a, b = got[1].split(b"\n"), want[1].split(b"\n")
                at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
                print("بذرة %d: رمز %s مقابل %s، سطر %d: %s مقابل %s | %s" % (
                    seed, got[0], want[0], at + 1, a[at:at + 1], b[at:at + 1], got[2].decode("utf-8", "replace")[:150]))
                keep = os.environ.get("NAHJ_BUILD_ROOT", "build") + '/x64rt/seed%d.nahj' % seed
                if os.path.isdir(os.path.dirname(keep)):
                    with open(keep, "w", encoding="utf-8", newline="\n") as f:
                        f.write(program)
    print("برامج %d، أسطر ناتج %d، فروق %d" % (count, lines_out, bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
