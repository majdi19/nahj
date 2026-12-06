#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""فحص قطعة القواميس (قواميس.nahj) مقابل lang0 (نفس طريقة «فحص_قوائم.py»).

  python فحص_قواميس.py [--عشوائي ن] [--بذرة ب]
"""
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import فحص_نصوص as T  # noqa: E402
import فحص_قوائم as Lm  # noqa: E402
from فحص_قوائم import PD, nlist, mlist, MARK  # noqa: E402

_n = [0]


def native_stmt(op, a):
    _n[0] += 1
    v = "د%d" % _n[0]
    D = nlist(a[0])
    if op == "build": return ["قل " + D]
    if op == "len": return ["قل (عدد %s)" % D]
    if op == "value": return ["قل (قيمة %s من %s)" % (nlist(a[1]), D)]
    if op == "keys": return ["قل (مفاتيح %s)" % D]
    if op == "values": return ["قل (قيم %s)" % D]
    if op == "contains": return ["قل (يحتوي %s على %s)" % (D, nlist(a[1])), "قل (%s ضمن %s)" % (nlist(a[1]), D)]
    if op == "eq": return ["قل (%s == %s)" % (D, nlist(a[1]))]
    pre = "ليكن %s = %s" % (v, D)
    if op == "put": return [pre, "ضع %s في %s عند %s" % (nlist(a[2]), v, nlist(a[1])), "قل " + v]
    if op == "remove": return [pre, "ليكن ر%s = احذف %s من %s" % (v, nlist(a[1]), v), "قل ر" + v, "قل " + v]
    if op == "seq":
        out = [pre]
        for st in a[1]:
            if st[0] == "put": out.append("ضع %s في %s عند %s" % (nlist(st[2]), v, nlist(st[1])))
            else: out.append("احذف %s من %s" % (nlist(st[1]), v))
        return out + ["قل " + v, "قل (عدد %s)" % v]
    raise ValueError(op)


def piece_stmt(op, a):
    _n[0] += 1
    v = "د%d" % _n[0]
    D = mlist(a[0])
    P = lambda e: "قل (نهج_من_قيمة (%s))" % e
    if op == "build": return [P(D)]
    if op == "len": return ["قل (قاموس_طول %s)" % D]
    if op == "value": return [P("قاموس_قيمة %s مع %s" % (mlist(a[1]), D))]
    if op == "keys": return [P("قاموس_مفاتيح " + D)]
    if op == "values": return [P("قاموس_قيم " + D)]
    if op == "contains":
        r = "قاموس_يحتوي %s مع %s" % (D, mlist(a[1]))
        return ["قل (%s)" % r, "قل (%s)" % r]
    if op == "eq": return ["قل (قاموس_تساوي %s مع %s)" % (D, mlist(a[1]))]
    pre = "ليكن %s = %s" % (v, D)
    if op == "put": return [pre, "%s = قاموس_ضع %s مع %s مع %s" % (v, v, mlist(a[1]), mlist(a[2])), P(v)]
    if op == "remove": return [pre, "ليكن ر%s = قاموس_قيمة %s مع %s" % (v, mlist(a[1]), v), "%s = قاموس_احذف %s مع %s" % (v, v, mlist(a[1])), P("ر" + v), P(v)]
    if op == "seq":
        out = [pre]
        for st in a[1]:
            if st[0] == "put": out.append("%s = قاموس_ضع %s مع %s مع %s" % (v, v, mlist(st[1]), mlist(st[2])))
            else: out.append("%s = قاموس_احذف %s مع %s" % (v, v, mlist(st[1])))
        return out + [P(v), "قل (قاموس_طول %s)" % v]
    raise ValueError(op)


def native_program(batch):
    lines = []
    for op, a in batch:
        lines += native_stmt(op, a) + ['قل "%s"' % MARK]
    return "\n".join(lines) + "\n"


def piece_program(batch):
    _ = Lm.piece_program([])
    core = Lm._CORE
    lines = [core]
    for op, a in batch:
        lines += piece_stmt(op, a) + ['قل "%s"' % MARK]
    return "\n".join(lines) + "\n"


KEYS = ["a", "b", "c", "ab", "مرحبا", "ب", "x", "", "😀", "e\u0301", "key1", "key2", 0, 1, -1, 2, 42, 1073741823, -1073741824, True, False]
VALS = [0, 1, -5, "v", "قيمة", True, [1, 2], [], "", 7]


def rdict(r, n=None, nested=0):
    n = r.randint(0, 6) if n is None else n
    ks = r.sample(KEYS, min(n, len(KEYS)))
    d = PD()
    for k in ks:
        val = r.choice(VALS)
        if nested and r.random() < 0.15:
            val = rdict(r, r.randint(0, 3))
        d.append((k, val))
    return d


def bigkeys(r, n):
    ks = ["k%d" % i for i in range(n)] + list(range(100, 100 + n // 2))
    r.shuffle(ks)
    return PD((k, r.choice(VALS)) for k in ks[:n])


def random_cases(seed, n):
    r = random.Random(seed)
    out = []
    ops = ["build", "len", "value", "keys", "values", "contains", "eq", "put", "remove", "seq"]
    for _ in range(n):
        op = r.choice(ops)
        d = rdict(r, r.choice([None, None, 9, 10, 12, 15]), nested=1)
        if op in ("build", "len", "keys", "values"): out.append((op, [d])); continue
        if op == "value":
            d = d or PD([("a", 1)]); out.append((op, [d, r.choice(d)[0]])); continue
        if op == "contains":
            out.append((op, [d, r.choice([r.choice(d)[0] if d else "a", r.choice(KEYS), [1]])])); continue
        if op == "eq":
            e = PD(r.sample(d, len(d)))
            if r.random() < .4 and e: e[0] = (e[0][0], "changed")
            out.append((op, [d, e if r.random() < .8 else rdict(r)])); continue
        if op == "put": out.append((op, [d, r.choice([r.choice(d)[0] if d else "a", r.choice(KEYS)]), r.choice(VALS)])); continue
        if op == "remove":
            d = d or PD([("a", 1)]); out.append((op, [d, r.choice(d)[0]])); continue
        if op == "seq":
            base = bigkeys(r, r.choice([0, 5, 12, 30]))
            steps = []
            live = [k for k, _ in base]
            for _i in range(r.randint(1, 40)):
                if live and r.random() < 0.4:
                    k = r.choice(live); live.remove(k); steps.append(("remove", k))
                else:
                    k = r.choice(KEYS + ["n%d" % r.randint(0, 20), r.randint(200, 230)])
                    if k not in live and not any(k is x or (type(k) == type(x) and k == x) for x in live): live.append(k)
                    steps.append(("put", k, r.choice(VALS)))
            out.append((op, [base, steps]))
    return out


ERROR_CASES = [("value", [PD([("a", 1)]), "b"]), ("value", [PD(), "a"]), ("remove", [PD([("a", 1)]), "b"]), ("remove", [PD(), 1]),
               ("put", [PD(), [1], 2]), ("value", [PD([("a", 1)]), [1]]), ("value", [PD([("a", 1)]), 1.5])]


def directed():
    full = PD((("k%d" % i), i) for i in range(20))
    out = [("build", [PD()]), ("build", [PD([("a", 1), ("b", [1, 2]), (1, "x"), (True, "t"), ("1", "s")])]), ("len", [full]), ("keys", [full]), ("values", [full]),
           ("value", [full, "k13"]), ("contains", [full, "k19"]), ("contains", [full, "k20"]), ("contains", [full, [1]]), ("contains", [PD([(1, 2)]), True]),
           ("contains", [PD([(True, 2)]), 1]), ("eq", [PD([("a", 1), ("b", 2)]), PD([("b", 2), ("a", 1)])]), ("eq", [PD([("a", 1)]), PD([("a", 2)])]),
           ("eq", [PD(), PD()]), ("put", [full, "k5", "new"]), ("put", [full, "zz", 0]), ("remove", [full, "k0"]), ("remove", [full, "k19"]),
           ("build", [PD([("outer", PD([("inner", 1)]))])])]
    return out


def main(argv):
    n = int(argv[argv.index("--عشوائي") + 1]) if "--عشوائي" in argv else 300
    seed = int(argv[argv.index("--بذرة") + 1]) if "--بذرة" in argv else 1
    allcases = directed() + random_cases(seed, n)
    ok = bad = 0
    details = []
    singles = []
    size = 25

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
    for case in singles:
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
        print("اختلاف:", str(case)[:300], "\n  المحرك:", repr(want)[:300], "\n  القطعة:", repr(got)[:300])
    print("حالات صحيحة: %d/%d" % (ok, ok + bad))
    print("حالات الخطأ المتوافق: %d/%d" % (eok, len(ERROR_CASES)))
    print("المجموع: %d/%d" % (ok + eok, ok + bad + len(ERROR_CASES)))
    return 0 if bad == 0 and eok == len(ERROR_CASES) else 1


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
