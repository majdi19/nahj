#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""فحص قطعة القوائم (قوائم.nahj) مقابل lang0: نفس فكرة «فحص_نصوص.py» (برنامج أصلي بدوال المحرك، وبرنامج قطعة على البدائل).

  python فحص_قوائم.py [--عشوائي ن] [--بذرة ب]
القيم: صحيح صغير، منطقي، نص، قائمة (متداخلة). بلا عشري وبلا قواميس (قطع تانية).
"""
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import فحص_نصوص as T  # noqa: E402

MARK = T.MARK


class PD(list):
    """قاموس بصيغة أزواج [(مفتاح، قيمة), ...] (لأن True == 1 ببايثون)"""


def nlist(v):
    if isinstance(v, PD):
        return "(قاموس فارغ)" if not v else "(قاموس " + " و ".join("%s هو %s" % (nlist(k), nlist(x)) for k, x in v) + ")"
    if isinstance(v, float):
        return repr(v)
    if isinstance(v, bool):
        return "صح" if v else "خطأ"
    if isinstance(v, int):
        return str(v) if v >= 0 else "(0 - %d)" % -v
    if isinstance(v, str):
        return T.nlit(v)
    return "(قائمة فارغة)" if not v else "(قائمة " + " و ".join(nlist(x) for x in v) + ")"


def mlist(v):
    if isinstance(v, PD):
        return "(بنّ_قاموس " + ("(قائمة فارغة)" if not v else "(قائمة " + " و ".join("%s و %s" % (mlist(k), mlist(x)) for k, x in v) + ")") + ")"
    if isinstance(v, float):
        return repr(v)
    if isinstance(v, bool):
        return "صح" if v else "خطأ"
    if isinstance(v, int):
        return str(v) if v >= 0 else "(0 - %d)" % -v
    if isinstance(v, str):
        return T.blit(v)
    return "(بنّ_قائمة " + ("(قائمة فارغة)" if not v else "(قائمة " + " و ".join(mlist(x) for x in v) + ")") + ")"


DRIVER = T.DRIVER + """
عرّف بنّ_قائمة ق
    ليكن ل = قائمة_جديدة
    لكل ع في ق
        ل = قائمة_أضف ل مع ع
    أرجع ل

عرّف بنّ_قاموس ق
    ليكن د = قاموس_جديد
    ليكن أ = 1
    طالما أ < (عدد ق)
        د = قاموس_ضع_مفتاح د مع (عنصر أ من ق) مع (عنصر (أ + 1) من ق)
        أ = أ + 2
    أرجع د

عرّف نهج_من_قيمة ق
    إذا خام_هل_قاموس ق
        ليكن ن = قاموس فارغ
        ليكن أ = 0
        طالما أ < (خام_قاموس_طول ق)
            ضع (نهج_من_قيمة (خام_عنصر (خام_قاموس_قيم ق) مع أ)) في ن عند (نهج_من_قيمة (خام_عنصر (خام_قاموس_مفاتيح ق) مع أ))
            أ = أ + 1
        أرجع ن
    إذا خام_هل_قائمة ق
        ليكن ن = قائمة فارغة
        ليكن أ = 0
        طالما أ < (خام_قائمة_طول ق)
            أضف (نهج_من_قيمة (قائمة_عنصر_من ق مع أ)) إلى ن
            أ = أ + 1
        أرجع ن
    إذا نوع_القيمة ق == "منطقي" فأرجع ق
    إذا نوع_القيمة ق == "صحيح" فأرجع ق
    إذا نوع_القيمة ق == "عشري" فأرجع ق
    أرجع نهج_من_بايتات ق
"""

_n = [0]


def native_stmt(op, a):
    _n[0] += 1
    v = "ل%d" % _n[0]
    L = nlist(a[0]) if a and not isinstance(a[0], int) or (a and op in ("repeat_",)) else None
    if op == "len": return ["قل (عدد %s)" % nlist(a[0])]
    if op == "item": return ["قل (عنصر %s من %s)" % (nlist(a[0]), nlist(a[1]))]
    if op in ("first", "last", "sorted", "reversed", "sum", "avg", "max", "min"):
        name = {"first": "أول", "last": "آخر", "sorted": "مرتبة", "reversed": "معكوسة", "sum": "مجموع", "avg": "متوسط", "max": "أكبر", "min": "أصغر"}[op]
        return ["قل (%s %s)" % (name, nlist(a[0]))]
    if op == "contains": return ["قل (يحتوي %s على %s)" % (nlist(a[0]), nlist(a[1])), "قل (%s ضمن %s)" % (nlist(a[1]), nlist(a[0]))]
    if op == "cat": return ["قل (%s + %s)" % (nlist(a[0]), nlist(a[1]))]
    if op == "repeat": return ["قل (%s * %s)" % (nlist(a[0]), nlist(a[1]))]
    if op == "eq": return ["قل (%s == %s)" % (nlist(a[0]), nlist(a[1]))]
    if op == "cmp": return ["قل (%s < %s)" % (nlist(a[0]), nlist(a[1])), "قل (%s > %s)" % (nlist(a[0]), nlist(a[1]))]
    pre = "ليكن %s = %s" % (v, nlist(a[0]))
    if op == "append": return [pre, "أضف %s إلى %s" % (nlist(a[1]), v), "قل " + v]
    if op == "remove": return [pre, "ليكن ر%s = احذف %s من %s" % (v, nlist(a[1]), v), "قل ر" + v, "قل " + v]
    if op == "put": return [pre, "ضع %s في %s عند %s" % (nlist(a[2]), v, nlist(a[1])), "قل " + v]
    if op == "sortin": return [pre, "رتب " + v, "قل " + v]
    if op == "revin": return [pre, "اعكس " + v, "قل " + v]
    if op == "build": return ["قل " + nlist(a[0])]
    raise ValueError(op)


def piece_stmt(op, a):
    _n[0] += 1
    v = "ل%d" % _n[0]
    P = lambda e: "قل (نهج_من_قيمة (%s))" % e
    if op == "len": return ["قل (قائمة_طول %s)" % mlist(a[0])]
    if op == "item": return [P("قائمة_عنصر %s مع %s" % (mlist(a[0]), mlist(a[1])))]
    fns = {"first": "قائمة_أول", "last": "قائمة_آخر", "sorted": "قائمة_مرتبة", "reversed": "قائمة_معكوسة", "sum": "قائمة_مجموع", "avg": "قائمة_متوسط"}
    if op in fns: return [P("%s %s" % (fns[op], mlist(a[0])))]
    if op == "max": return [P("قائمة_أقصى %s مع 1" % mlist(a[0]))]
    if op == "min": return [P("قائمة_أقصى %s مع (0 - 1)" % mlist(a[0]))]
    if op == "contains":
        r = "قائمة_تحتوي %s مع %s" % (mlist(a[0]), mlist(a[1]))
        return ["قل (%s)" % r, "قل (%s)" % r]
    if op == "cat": return [P("قائمة_لصق %s مع %s" % (mlist(a[0]), mlist(a[1])))]
    if op == "repeat": return [P("قائمة_كرر %s مع %s" % (mlist(a[0]), mlist(a[1])))]
    if op == "eq": return ["قل (قائمة_تساوي %s مع %s)" % (mlist(a[0]), mlist(a[1]))]
    if op == "cmp": return ["قل ((قائمة_قارن %s مع %s) == (0 - 1))" % (mlist(a[0]), mlist(a[1])), "قل ((قائمة_قارن %s مع %s) == 1)" % (mlist(a[0]), mlist(a[1]))]
    pre = "ليكن %s = %s" % (v, mlist(a[0]))
    if op == "append": return [pre, "%s = قائمة_أضف %s مع %s" % (v, v, mlist(a[1])), P(v)]
    if op == "remove": return [pre, "ليكن ر%s = قائمة_عنصر %s مع %s" % (v, mlist(a[1]), v), "%s = قائمة_احذف %s مع %s" % (v, v, mlist(a[1])), P("ر" + v), P(v)]
    if op == "put": return [pre, "%s = قائمة_ضع %s مع %s مع %s" % (v, v, mlist(a[1]), mlist(a[2])), P(v)]
    if op == "sortin": return [pre, "%s = قائمة_رتّب %s" % (v, v), P(v)]
    if op == "revin": return [pre, "%s = قائمة_اعكس %s" % (v, v), P(v)]
    if op == "build": return [P(mlist(a[0]))]
    raise ValueError(op)


_CORE = None


def native_program(batch):
    lines = []
    for op, a in batch:
        lines += native_stmt(op, a) + ['قل "%s"' % MARK]
    return "\n".join(lines) + "\n"


def piece_program(batch):
    global _CORE
    if _CORE is None:
        _CORE = "\n".join([T.constants_dict(), T.read("بدائل_الاختبار.nahj"), T.read("بدائل_قوائم.nahj"), T.read("بدائل_قواميس.nahj"), T.read("جداول_نصوص.nahj"),
                           T.read("نصوص.nahj"), T.read("قوائم.nahj"), T.read("قواميس.nahj"), DRIVER])
    lines = [_CORE]
    for op, a in batch:
        lines += piece_stmt(op, a) + ['قل "%s"' % MARK]
    return "\n".join(lines) + "\n"


# ---------------------------------------------------------------- الحالات
INTS = [0, 1, -1, 2, 3, 5, 7, 10, -10, 100, 1073741823, -1073741824, 42]
WORDS = ["", "a", "b", "ab", "مرحبا", "ب", "ا", "zeta", "Alpha", "😀", "e\u0301"]


def rlist(r, kind=None):
    kind = kind or r.choice(["int", "int", "str", "list", "bool", "mix"])
    n = r.randint(0, 7)
    if kind == "int": return [r.choice(INTS) for _ in range(n)]
    if kind == "str": return [r.choice(WORDS) for _ in range(n)]
    if kind == "bool": return [r.random() < 0.5 for _ in range(n)]
    if kind == "list":
        inner = r.choice(["int", "str"])
        return [rlist(r, inner) for _ in range(n)]
    return [r.choice([r.choice(INTS), r.choice(WORDS), r.random() < 0.5, [1, 2]]) for _ in range(n)]


def hom(r):
    return rlist(r, r.choice(["int", "int", "str", "list"]))


def random_cases(seed, n):
    r = random.Random(seed)
    out = []
    ops = ["len", "item", "first", "last", "sorted", "reversed", "sum", "avg", "max", "min", "contains", "cat", "repeat", "eq", "cmp",
           "append", "remove", "put", "sortin", "revin", "build"]
    for _ in range(n):
        op = r.choice(ops)
        L = rlist(r) if op in ("len", "reversed", "cat", "contains", "eq", "append", "revin", "build", "first", "last", "item", "remove", "put") else hom(r)
        if op in ("sum", "avg"):
            L = rlist(r, "int")
        if op in ("first", "last", "max", "min", "avg") and not L:
            L = L + [r.choice(INTS)]
        if op == "item":
            L = L or [1]
            out.append((op, [r.choice([1, -1, 2, r.randint(1, len(L)), -r.randint(1, len(L))]), L])); continue
        if op == "contains": out.append((op, [L, r.choice(L) if L and r.random() < .7 else r.choice(INTS + WORDS)])); continue
        if op == "cat": out.append((op, [L, rlist(r)])); continue
        if op == "repeat": out.append((op, [L, r.choice([0, 1, 2, 3, -1])])); continue
        if op == "eq": out.append((op, [L, L if r.random() < .5 else rlist(r)])); continue
        if op == "cmp":
            M = hom(r); out.append((op, [M, M[:r.randint(0, len(M))] + ([r.choice(M)] if M and r.random() < .5 else [])])); continue
        if op == "append": out.append((op, [L, r.choice([r.choice(INTS), r.choice(WORDS), [3]])])); continue
        if op == "remove":
            L = L or [1]; out.append((op, [L, r.choice([1, -1, r.randint(1, len(L)), -r.randint(1, len(L))])])); continue
        if op == "put":
            L = L or [1]; out.append((op, [L, r.choice([1, -1, r.randint(1, len(L)), -r.randint(1, len(L))]), r.choice([r.choice(INTS), "x", [1]])])); continue
        out.append((op, [L]))
    return out


ERROR_CASES = [("item", [0, [1, 2]]), ("item", [3, [1, 2]]), ("item", [-3, [1, 2]]), ("first", [[]]), ("last", [[]]), ("avg", [[]]), ("max", [[]]),
               ("min", [[]]), ("sum", [["a"]]), ("sum", [[1, True]]), ("sorted", [[1, "a"]]), ("sorted", [[True, False]]), ("max", [[1, "a"]]),
               ("remove", [[], 1]), ("remove", [[1], 2]), ("put", [[1], 2, 5]), ("put", [[], 1, 5]), ("item", [1, []])]


def directed():
    out = [("build", [[]]), ("build", [[1, "a", [2, [3]], True]])]
    for L in [[], [3, 1, 2], [2, 2, 1, 1], [-5, 0, 5], ["b", "a", "c"], [[2], [1, 5], [1], []], [5], [True, False]]:
        out += [("len", [L]), ("reversed", [L]), ("revin", [L]), ("append", [L, 9]), ("append", [L, [1]]), ("contains", [L, 2]), ("cat", [L, L]),
                ("repeat", [L, 3]), ("repeat", [L, 0])]
        if L and not any(isinstance(x, bool) for x in L):
            out += [("sorted", [L]), ("sortin", [L]), ("max", [L]), ("min", [L])]
        if L:
            out += [("first", [L]), ("last", [L]), ("item", [1, L]), ("item", [-1, L]), ("remove", [L, 1]), ("remove", [L, -1]), ("put", [L, 1, 0])]
    out += [("sum", [[1, 2, 3]]), ("sum", [[]]), ("avg", [[1, 2]]), ("avg", [[3]]), ("max", [[1073741823, -1073741824]])]
    big = list(range(60, 0, -1)) + list(range(20))
    out += [("sorted", [big]), ("sortin", [big]), ("reversed", [big])]
    out += [("cmp", [[1, 2], [1, 3]]), ("cmp", [[1, 2], [1, 2, 0]]), ("cmp", [["a"], ["b"]]), ("eq", [[1, [2]], [1, [2]]]), ("eq", [[1], [True]])]
    return out


def main(argv):
    n = int(argv[argv.index("--عشوائي") + 1]) if "--عشوائي" in argv else 300
    seed = int(argv[argv.index("--بذرة") + 1]) if "--بذرة" in argv else 1
    allcases = directed() + random_cases(seed, n)
    ok = bad = 0
    details = []
    singles = []
    size = 40

    def run(batch):
        rc1, out1, _ = T.run_nahj(native_program(batch))
        if rc1 != 0:
            return None
        rc2, out2, err2 = T.run_nahj(piece_program(batch))
        if rc2 == 0 and out1 == out2:
            return len(batch), 0, []
        if rc2 != 0 and len(batch) > 1:
            return None
        a, b = out1.split(MARK + "\n"), out2.split(MARK + "\n")
        badl = [(c, a[i] if i < len(a) else "?", b[i] if i < len(b) else "?" + err2[:300]) for i, c in enumerate(batch) if i >= len(b) or a[i] != b[i]]
        if not badl:
            badl = [(batch[0], "rc=%d" % rc2, err2[:400])]
        return len(batch) - len(badl), len(badl), badl

    for i in range(0, len(allcases), size):
        r = run(allcases[i:i + size])
        if r is None:
            singles += allcases[i:i + size]
        else:
            ok += r[0]; bad += r[1]; details += r[2]
    for case in singles + [("E",) + c for c in []]:
        r = run([case])
        if r is None:
            rc1 = T.run_nahj(native_program([case]))[0]
            rc2 = T.run_nahj(piece_program([case]))[0]
            if rc1 != 0 and rc2 != 0:
                ok += 1
            else:
                bad += 1; details.append((case, "المحرك rc=%d" % rc1, "القطعة rc=%d" % rc2))
        else:
            ok += r[0]; bad += r[1]; details += r[2]
    eok = 0
    for case in ERROR_CASES:
        rc1, o1, _ = T.run_nahj(native_program([case]))
        rc2, o2, _ = T.run_nahj(piece_program([case]))
        if rc1 != 0 and rc2 != 0 and o1 == o2:
            eok += 1
        else:
            details.append((case, "المحرك rc=%d out=%r" % (rc1, o1), "القطعة rc=%d out=%r" % (rc2, o2)))
    for case, want, got in details[:int(os.environ.get("NUSUS_SHOW", 20))]:
        print("اختلاف:", case, "\n  المحرك:", repr(want)[:300], "\n  القطعة:", repr(got)[:300])
    print("حالات صحيحة: %d/%d" % (ok, ok + bad))
    print("حالات الخطأ المتوافق: %d/%d" % (eok, len(ERROR_CASES)))
    print("المجموع: %d/%d" % (ok + eok, ok + bad + len(ERROR_CASES)))
    return 0 if bad == 0 and eok == len(ERROR_CASES) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
