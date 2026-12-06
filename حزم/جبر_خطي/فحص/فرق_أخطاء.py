# -*- coding: utf-8 -*-
"""أخطاء الاستعمال: كل حالة ببرنامج لحالها: سطر «خطأ جبر: …» على المخرج القياسي،
رمز خروج مش صفر، والسطر اللي بعده ما بيتنفّذ."""
import random
import sys
import time

from فرق import DEADLINE, PREFIX, START, finish, flit, record, run

INF = "((10.0 ^ 308) * 10.0)"
NINF = "(0.0 - ((10.0 ^ 308) * 10.0))"
BIG = flit(1e308)


def mat(*rows):
    """صفوف من تعابير نهج جاهزة."""
    return "(مصفوفة (قائمة " + " و ".join(
        "(قائمة " + " و ".join(r) + ")" if r else "(قائمة فارغة)" for r in rows) + "))"


def ints(*rows):
    return mat(*[[f"({v})" if str(v).startswith("-") else str(v) for v in r] for r in rows])


def lst(*xs):
    return "(قائمة " + " و ".join(xs) + ")" if xs else "(قائمة فارغة)"


HALF = '"1/2"'
KHALF = "(كسر 1 على 2)"
ONE = ints([1])
SQ = ints([1, 2], [3, 4])
REC = ints([1, 2, 3], [4, 5, 6])
FL = mat(["1.5", "2.0"], ["3.0", "4.0"])
FR = mat([HALF, "2"], ["3", "4"])
FR_K = mat([KHALF, "2"], ["3", "4"])
SING = ints([1, 2], [2, 4])


def cases():
    out = []

    def err(cat, expr, setup=()):
        out.append((cat, list(setup), expr))

    # الإنشاء
    err("قائمة فاضية", "(مصفوفة (قائمة فارغة))")
    err("صف فاضي", mat([]))
    err("صف فاضي", mat([], []))
    err("صف فاضي", mat(["1"], []))
    err("صفوف غير متساوية", ints([1, 2], [3]))
    err("صفوف غير متساوية", ints([1], [2, 3]))
    err("صفوف غير متساوية", ints([1, 2], [3, 4], [5, 6, 7]))
    err("صف مش قائمة", "(مصفوفة (قائمة 1 و 2))")
    for bad in ('"abc"', '""', '"1/0"', '"1/2/3"', "صح", "خطأ", "(قائمة 1)"):
        err("قيمة مش عدد", mat([bad]))
        err("قيمة مش عدد", mat(["1", "2"], ["3", bad]))
    for bad in (INF, NINF, f"({INF} - {INF})"):
        err("عشري لانهائي", mat([bad]))
        err("عشري لانهائي", mat(["1.0", bad]))
    err("خلط عشري وكسر", mat(["1.5", HALF]))
    err("خلط عشري وكسر", mat([HALF], ["1.5"]))
    err("خلط عشري وكسر", mat(["1.5", KHALF]))
    err("خلط عشري وكسر", mat(['"3"', "1.5"]))
    err("أكبر من 200", ints(*[[1]] * 201))
    err("أكبر من 200", ints([1] * 201))

    # خلط بين مصفوفتين
    for a, b in ((FR, FL), (FL, FR), (FR_K, FL), (FL, FR_K)):
        err("خلط نوعين بعملية", f"(زائد {a} مع {b})")
        err("خلط نوعين بعملية", f"(ناقص {a} مع {b})")
        err("خلط نوعين بعملية", f"(ضرب {a} في {b})")
    err("خلط نوعين بعملية", f"(ضرب {FL} في {KHALF})")
    err("خلط نوعين بعملية", f"(ضرب {FR} في 1.5)")
    err("خلط نوعين بعملية", f"(حل {FR} مع {lst('1.5', '2.0')})")
    err("خلط نوعين بعملية", f"(حل {FL} مع {lst(KHALF, '2')})")
    err("خلط نوعين بعملية", f"(حل {FL} مع {FR})")

    # أبعاد
    for a, b in ((SQ, REC), (REC, SQ), (SQ, ONE), (ONE, SQ), (REC, f"(منقول {REC})")):
        err("أبعاد مختلفة زائد/ناقص", f"(زائد {a} مع {b})")
        err("أبعاد مختلفة زائد/ناقص", f"(ناقص {a} مع {b})")
    for a, b in ((REC, REC), (REC, SQ), (SQ, ONE), (ints([1, 2]), ints([1, 2]))):
        err("أبعاد ضرب", f"(ضرب {a} في {b})")
    for m in (REC, f"(منقول {REC})", ints([1, 2])):
        err("مش مربعة", f"(محدد {m})")
        err("مش مربعة", f"(معكوس {m})")
        err("مش مربعة", f"(أس {m} مع 2)")
        err("مش مربعة", f"(أس {m} مع 0)")
    err("مش مربعة", f"(حل {REC} مع {lst('1', '2')})")
    err("مش مربعة", f"(حل {f'(منقول {REC})'} مع {lst('1', '2', '3')})")
    for b in (lst("1"), lst("1", "2", "3"), lst(), ints([1, 2]), ints([1], [2], [3])):
        err("طول الطرف الأيمن", f"(حل {SQ} مع {b})")

    # حدود
    for r, c in ((0, 1), (1, 0), (3, 1), (1, 3), (-1, 1), (1, -1), (100, 100)):
        err("برّا الحدود", f"(قيمة_عند {SQ} مع {f'({r})' if r < 0 else r} مع {f'({c})' if c < 0 else c})")

    # شاذة (دقيقة وعشرية)
    rng = random.Random(7)
    singular = [ints([0]), SING, ints([0, 0], [0, 0]), ints([1, 2, 3], [4, 5, 6], [7, 8, 9]),
                mat([HALF, '"1/3"'], ['"3/2"', "1"]), mat(["0.0"]), mat(["1.0", "2.0"], ["1.0", "2.0"]),
                mat(["1.0", "0.0"], ["0.0", flit(1e-17)]), mat(["0.0", "1.0"], ["0.0", "2.0"]),
                mat(["1.0", "2.0", "3.0"], ["4.0", "5.0", "6.0"], ["7.0", "8.0", "9.0"])]
    for _ in range(8):  # صف = مجموع مضاعفات صفين
        n = rng.randint(3, 5)
        rows = [[rng.randint(-5, 5) for _ in range(n)] for _ in range(n - 1)]
        rows.insert(rng.randrange(n), [2 * x - 3 * y for x, y in zip(rows[0], rows[1])])
        singular.append(ints(*rows))
    for m_index, m in enumerate(singular):
        head = [f"ليكن شاذة = {m}"]
        size = m.count("(قائمة ") - 1
        ones = [f"ليكن طرف = قائمة {' و '.join(['1'] * size)}"]
        err("شاذة: حل", "(حل شاذة مع طرف)", head + ones)
        err("شاذة: معكوس", "(معكوس شاذة)", head)
        err("شاذة: أس سالب", f"(أس شاذة مع (-{1 + m_index % 3}))", head)

    # أس
    err("أس غير مسموح", f"(أس {SQ} مع 1001)")
    err("أس غير مسموح", f"(أس {SQ} مع (-1001))")
    err("أس غير مسموح", f"(أس {SQ} مع 2.0)")
    err("أس غير مسموح", f"(أس {SQ} مع 0.5)")
    err("أس غير مسموح", f"(أس {SQ} مع {KHALF})")

    # ناتج عشري لانهائي
    huge = mat([BIG])
    err("ناتج لانهائي", f"(زائد {huge} مع {huge})")
    err("ناتج لانهائي", f"(ناقص {huge} مع {mat([f'(0.0 - {BIG})'])})")
    err("ناتج لانهائي", f"(ضرب {huge} في {huge})")
    err("ناتج لانهائي", f"(ضرب {huge} في 10)")
    err("ناتج لانهائي", f"(ضرب {huge} في 10.0)")
    err("ناتج لانهائي", f"(ضرب {mat(['1.0'])} في {INF})")
    err("ناتج لانهائي", f"(أس {mat([flit(1e200)])} مع 2)")
    err("ناتج لانهائي", f"(محدد {mat([flit(1e200), '0.0'], ['0.0', flit(1e200)])})")
    err("ناتج لانهائي", f"(معكوس {mat([flit(1e-310)])})")
    err("ناتج لانهائي", f"(حل {mat([flit(1e-300)])} مع {lst(flit(1e300))})")
    return out


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    for i, (cat, setup, expr) in enumerate(cases()):
        if time.time() - START > DEADLINE:
            record(cat, False, "not run: file deadline reached")
            continue
        lines = ["استخدم جبر_خطي", "استخدم كسور_دقيقة", 'اطبع "قبل"'] + setup + [f"ليكن ناتج = {expr}", 'اطبع "بعد"']
        rc, out, errs = run(f"e_{i}.nahj", lines, timeout=20)
        got = out.split("\n")
        ok = (rc not in (None, 0) and "قبل" in got and "بعد" not in got
              and any(l.startswith(PREFIX + " ") and len(l) > len(PREFIX) + 3 for l in got))
        record("خطأ: " + cat, ok, f"{' ؛ '.join(setup)} {expr[:300]}\n      rc={rc} stdout={out.strip()[:200]!r} "
                                  f"stderr={errs.strip()[:200]!r}")
    finish("جبر_خطي/فرق_أخطاء")


if __name__ == "__main__":
    main()
