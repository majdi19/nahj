# -*- coding: utf-8 -*-
"""محدد، حل، معكوس، أس، رتبة، أكبر_باقي: مقارنة بمرجع دقيق (Fraction).

العشري: المرجع هو الحل الدقيق لنفس القيم العشرية؛ حل/معكوس بينفحصوا بس إذا رقم الشرط
κ∞ ≤ 1e8 (الباقي بينعدّ «skipped»)، والسماحية بتكبر مع κ."""
import math
import random
import sys
from fractions import Fraction as F

from فرق import (I, Case, M, dim, det_of, echelon, exact_matrix, exact_rows, finish, flit, float_close,
                 float_matrix, frm, identity, inverse, lst, matrix_case, mul, norm_inf, parse_exact,
                 parse_float, parse_rows, power, rank_of, record, run_cases, self_check, skipped, solve,
                 transpose, elem)

EPS = 2.0 ** -52
KAPPA = 10 ** 8


def low_rank(rng, r, c, k):
    """مصفوفة صحيحة رتبتها ≤ k (جداء r×k في k×c)."""
    if k == 0:
        return [[0] * c for _ in range(r)]
    a = [[rng.randint(-4, 4) for _ in range(k)] for _ in range(r)]
    b = [[rng.randint(-4, 4) for _ in range(c)] for _ in range(k)]
    return mul(a, b)


def square_exact(rng, n, singular_share=0.0):
    if rng.random() < singular_share:
        m = low_rank(rng, n, n, rng.randint(0, n - 1))
        if rng.random() < 0.4:
            m = [[F(v, rng.choice((3, 7))) for v in row] for row in m]
        return m
    return exact_matrix(rng, n, n)


def nonsingular_exact(rng, n):
    while True:
        m = exact_matrix(rng, n, n)
        if det_of(m):
            return m


def square_float(rng, n):
    r = rng.random()
    if r < 0.45:
        return float_matrix(rng, n, n)
    m = [[round(rng.uniform(-5, 5), 3) for _ in range(n)] for _ in range(n)]
    if r < 0.7:  # مسيطر قطريًا
        for i in range(n):
            m[i][i] = round((sum(abs(v) for v in m[i]) + rng.uniform(1, 5)) * rng.choice((1, -1)), 3)
    elif r < 0.85:  # محور أول صفر أو صغير جدًا: بدها مبادلة
        if n > 1:
            m[0][0] = rng.choice((0.0, 1e-18, -1e-17))
    return m


def conditioned(a):
    """(المعكوس الدقيق، κ) أو (None, None)."""
    inv = inverse(frm(a))
    if inv is None:
        return None, None
    return inv, float(norm_inf(frm(a)) * norm_inf(inv))


def hadamard(a):
    p = 1.0
    for row in a:
        p *= math.sqrt(sum(float(v) ** 2 for v in row))
    return p


def vec_rows(v):
    return [[x] for x in v]


# ---------- محدد ----------
def gen_det(rng):
    cases = []
    for i in range(1150):
        n = dim(rng, 0.04, 8)
        flt = rng.random() < 0.45
        if flt:
            a = square_float(rng, n)
            if rng.random() < 0.12 and n > 1:  # شاذة عشرية: قيمة صغيرة، مش خطأ
                a = [[float(v) for v in row] for row in low_rank(rng, n, n, n - 1)]
        else:
            a = square_exact(rng, n, 0.2)
        want = det_of(a)
        name = f"أولى{i}"
        setup = [f"ليكن {name} = {M(rng, a)}"]
        if flt:
            tol = 1e-12 * n * hadamard(a) + 1e-300

            def verify(got, want=want, tol=tol):
                return [len(got) == 1 and abs(parse_float(got[0]) - float(want)) <= tol]
        else:
            def verify(got, want=want):
                return [len(got) == 1 and parse_exact(got[0]) == want]
        cases.append(Case(["محدد"], setup, [f"(محدد {name})"], verify, f"{setup[0]} want {float(want)} ({want})"))
    return cases


# ---------- حل ----------
def number(v):
    """صحيح أو عشري أو كسر (بدون صيغة النص)."""
    if isinstance(v, float):
        return flit(v)
    if F(v).denominator == 1:
        return I(int(v))
    return f"(كسر {I(v.numerator)} على {v.denominator})"


def solve_case(rng, i, a, b_vec, b_mat, flt, inv, kappa):
    """b_vec (قائمة) أو b_mat (مصفوفة)."""
    n = len(a)
    name = f"أولى{i}"
    setup = [f"ليكن {name} = {M(rng, a)}"]
    as_vector = b_vec is not None
    if as_vector:
        rhs = vec_rows(b_vec)
        setup.append(f"ليكن طرف{i} = {lst([elem(rng, v) for v in b_vec])}")
        # نفس القيم بدون نصوص لأكبر_باقي (النصوص إلها حالة لحالها، حتى ما تحجب نتيجة «حل»)
        setup.append(f"ليكن باقي{i} = {lst([number(v) for v in b_vec])}")
    else:
        rhs = b_mat
        setup.append(f"ليكن طرف{i} = {M(rng, b_mat)}")
    want = mul(inv, frm(rhs))
    cols = len(rhs[0])
    desc = f"{' ؛ '.join(setup)} want {[[str(x) for x in r] for r in want][:5]}"
    cats = ["حل"]
    setup = setup + [f"ليكن جواب{i} = حل {name} مع طرف{i}"]
    if as_vector:
        exprs = [f"(عدد جواب{i})", f"(نص_قيم جواب{i})", f"(أكبر_باقي {name} مع جواب{i} مع باقي{i})"]
        cats.append("أكبر_باقي")
    else:
        exprs = [f"(نص جواب{i})"]
    if flt:
        xmax = max(abs(float(v)) for r in want for v in r)
        tol = (4 * n * EPS * kappa + 1e-12) * xmax + 1e-300
        bmax = max(abs(float(v)) for r in rhs for v in r)
        res_tol = 1e-12 * n * (float(norm_inf(frm(a))) * xmax + bmax) * (1 + 2 ** (n - 4)) + 1e-300

        def verify(got):
            if not as_vector:
                return [float_close(parse_rows(got, n, cols), want, tol)]
            xs = [parse_float(x) for x in got[1].split(" ")]
            ok = got[0] == str(n) and len(xs) == n and float_close(vec_rows(xs), want, tol)
            res = 0.0 if got[2] == "0" else parse_float(got[2])  # النوع مش محدد بالواجهة لما الباقي صفر
            return [ok, 0 <= res <= res_tol]
    else:
        def verify(got):
            if not as_vector:
                return [got == exact_rows(want)]
            ok = got[0] == str(n) and got[1] == " ".join(str(r[0]) for r in want)
            return [ok, parse_exact(got[2]) == 0]
    return Case(cats, setup, exprs, verify, desc)


def gen_solve(rng):
    cases, i = [], 0
    while len(cases) < 1200:
        i += 1
        n = dim(rng, 0.04, 8)
        kind = rng.choice(("exact", "exact", "float", "float", "float_intrhs", "intm_floatrhs"))
        vector = rng.random() < 0.65
        width = 1 if vector else rng.randint(1, 4)
        if kind == "exact":
            a = nonsingular_exact(rng, n)
            rhs = exact_matrix(rng, n, width)
            inv, kappa, flt = inverse(frm(a)), 0, False
        else:
            if kind == "intm_floatrhs":
                a = [[rng.randint(-9, 9) for _ in range(n)] for _ in range(n)]
                rhs = float_matrix(rng, n, width, mix_int=False)
            else:
                a = square_float(rng, n)
                rhs = float_matrix(rng, n, width)
                if kind == "float_intrhs":
                    rhs = [[rng.randint(-50, 50) for _ in range(width)] for _ in range(n)]
            inv, kappa = conditioned(a)
            flt = True
            if inv is None or kappa > KAPPA:
                skipped["حل"] += 1
                continue
        b_vec = [r[0] for r in rhs] if vector else None
        cases.append(solve_case(rng, i, a, b_vec, None if vector else rhs, flt, inv, kappa))
    return cases


def gen_residual(rng):
    """أكبر_باقي على «حلول» غلط عمدًا."""
    cases = []
    for i in range(150):
        n = dim(rng)
        a = exact_matrix(rng, n, n)
        s = [r[0] for r in exact_matrix(rng, n, 1)]
        b = [r[0] for r in exact_matrix(rng, n, 1)]
        want = max(abs(sum(F(a[r][c]) * F(s[c]) for c in range(n)) - F(b[r])) for r in range(n))
        setup = [f"ليكن أولى{i} = {M(rng, a)}"]
        expr = f"(أكبر_باقي أولى{i} مع {lst([number(v) for v in s])} مع {lst([number(v) for v in b])})"
        cases.append(Case(["أكبر_باقي"], setup, [expr], lambda g, want=want: [parse_exact(g[0]) == want],
                          f"{setup[0]} ؛ {expr} want {want}"))
    return cases


def gen_residual_text():
    """قيم نصية بقوائم أكبر_باقي، متل اللي بيقبلها حل لنفس «ب»."""
    setup = ["ليكن أولى = مصفوفة (قائمة (قائمة 2 و 0) و (قائمة 0 و 1))"]
    return [Case(["أكبر_باقي: قيم نصية بـ ب"], setup, ['(أكبر_باقي أولى مع (قائمة 1 و 2) مع (قائمة "1/2" و 1))'],
                 lambda g: [parse_exact(g[0]) == F(3, 2)], "b = [\"1/2\", 1]"),
            Case(["أكبر_باقي: قيم نصية بـ س"], setup, ['(أكبر_باقي أولى مع (قائمة "1/2" و 2) مع (قائمة 1 و 2))'],
                 lambda g: [parse_exact(g[0]) == 0], "s = [\"1/2\", 2]")]


# ---------- معكوس ----------
def gen_inverse(rng):
    cases, i = [], 0
    while len(cases) < 1100:
        i += 1
        n = dim(rng, 0.03, 8)
        flt = rng.random() < 0.45
        if flt:
            a = square_float(rng, n)
            inv, kappa = conditioned(a)
            if inv is None or kappa > KAPPA:
                skipped["معكوس"] += 1
                continue
            big = max(abs(float(v)) for r in inv for v in r)
            tol = (4 * n * EPS * kappa + 1e-12) * big
        else:
            a = nonsingular_exact(rng, n)
            inv, tol = inverse(frm(a)), 0
        setup = [f"ليكن أولى{i} = {M(rng, a)}"]
        cases.append(matrix_case("معكوس", rng, setup, f"(معكوس أولى{i})", inv, flt, tol, setup[0]))
    return cases


# ---------- أس ----------
def gen_power(rng):
    cases, i = [], 0
    while len(cases) < 1100:
        i += 1
        n = rng.choice((1, 2, 2, 3, 3, 4, 5))
        k = rng.choice((0, 1, 2, 3, -1, -2, rng.randint(-8, 12), rng.randint(-5, 8)))
        flt = rng.random() < 0.35
        if flt:
            a = [[round(rng.uniform(-2, 2), 3) for _ in range(n)] for _ in range(n)]
            base = frm(a)
            kappa = 1.0
            if k < 0:
                base, kappa = conditioned(a)
                if base is None or kappa > 10 ** 5:
                    skipped["أس"] += 1
                    continue
            want = power(a, k)
            size = float(norm_inf(base)) ** abs(k) if k else 1.0
            tol = 1e-13 * (abs(k) + 1) * n * size * (kappa if k < 0 else 1.0) + 1e-300
        else:
            a = exact_matrix(rng, n, n, "int" if rng.random() < 0.7 else "frac")
            a = [[v if abs(v) <= 1000 else v % 7 for v in row] for row in a]
            if k < 0 and not det_of(a):
                a = nonsingular_exact(rng, n)
            elif rng.random() < 0.08:
                a = low_rank(rng, n, n, max(0, n - 1))
                k = abs(k)
            want, tol = power(a, k), 0
        setup = [f"ليكن أولى{i} = {M(rng, a)}"]
        cases.append(matrix_case("أس", rng, setup, f"(أس أولى{i} مع {I(k)})", want, flt, tol,
                                 f"{setup[0]} ؛ أس {k}"))
    # أسس كبيرة (لحد ±1000)
    shear, fib = [[1, 1], [0, 1]], [[1, 1], [1, 0]]
    big = [(shear, 1000), (shear, -1000), (fib, 90), (fib, -91), (fib, 1000), ([[2]], 1000), ([[2]], -1000),
           ([[0, 1], [1, 0]], 999), ([[3, 0], [0, -1]], 301), ([[5]], 0), ([[0]], 0), ([[0, 0], [0, 0]], 7)]
    for j, (a, k) in enumerate(big):
        setup = [f"ليكن كبيرة{j} = {M(rng, a)}"]
        cases.insert(rng.randrange(len(cases)),
                     matrix_case("أس", rng, setup, f"(أس كبيرة{j} مع {I(k)})", power(a, k), False, 0,
                                 f"{setup[0]} ؛ أس {k}"))
    return cases


# ---------- رتبة ----------
def clear_float_rank(a, want):
    """هل حذف عشري بمحور جزئي وعتبة n·ε·أكبر (ونصها) بيعطي الرتبة الدقيقة؟ إذا لأ فالحالة حدّية."""
    rows, cols = len(a), len(a[0])
    big = max(abs(float(v)) for r in a for v in r)
    for factor in (0.5, 8.0):
        t = [[float(v) for v in r] for r in a]
        thr = factor * min(rows, cols) * EPS * big
        rank = 0
        for c in range(cols):
            if rank == rows:
                break
            p = max(range(rank, rows), key=lambda i: abs(t[i][c]))
            if abs(t[p][c]) <= thr:
                continue
            t[rank], t[p] = t[p], t[rank]
            for i in range(rank + 1, rows):
                f = t[i][c] / t[rank][c]
                t[i] = [x - f * y for x, y in zip(t[i], t[rank])]
            rank += 1
        if rank != want:
            return False
    return True

def gen_rank(rng):
    cases, i = [], 0

    def add(a, want, what):
        nonlocal i
        i += 1
        setup = [f"ليكن أولى{i} = {M(rng, a)}"]
        cases.append(Case(["رتبة"], setup, [f"(رتبة أولى{i})"],
                          lambda g, want=want: [g == [str(want)]], f"{what} {setup[0]} want {want}"))

    for _ in range(1100):
        r, c = dim(rng, 0.04, 8), dim(rng, 0.04, 8)
        kind = rng.choice(("exact", "low", "low", "lowfrac", "float_low", "float_full", "dup"))
        if kind == "exact":
            a = exact_matrix(rng, r, c)
        elif kind in ("low", "lowfrac", "float_low"):
            a = low_rank(rng, r, c, rng.randint(0, min(r, c)))
            if kind == "lowfrac":
                ds = [rng.choice((1, 3, 7, 11)) for _ in range(r)]
                a = [[F(v, d) for v in row] for row, d in zip(a, ds)]
            elif kind == "float_low":
                a = [[float(v) for v in row] for row in a]
        elif kind == "float_full":
            n = min(r, c)
            a = [[round(rng.uniform(-5, 5), 3) for _ in range(c)] for _ in range(r)]
            for d in range(n):  # قطر مسيطر -> رتبة كاملة وشرط منيح
                a[d][d] = round(sum(abs(v) for v in a[d]) + rng.uniform(1, 5), 3)
            if rng.random() < 0.5:
                a = a[::-1]
        else:  # صف مكرر أو مضاعف بالضبط، وعمود صفري
            a = exact_matrix(rng, r, c, "int")
            a = [[max(-9, min(9, v)) for v in row] for row in a]
            if r > 1:
                a[rng.randrange(1, r)] = [2 * v for v in a[0]]
            z = rng.randrange(c)
            for row in a:
                row[z] = 0
            if rng.random() < 0.5:
                a = [[float(v) for v in row] for row in a]
        want = rank_of(a)
        if any(isinstance(v, float) for r in a for v in r) and not clear_float_rank(a, want):
            skipped["رتبة"] += 1
            continue
        add(a, want, kind)
    add([[0.0]], 0, "zero float")
    add([[0.0, 0.0], [0.0, 0.0]], 0, "zero float")
    add([[1.0, 0.0], [0.0, 1e-17]], 1, "below pivot threshold")
    add([[1e-300, 0.0], [0.0, 1e-300]], 2, "tiny but relatively large")
    add([[0.0, 0.0, 1.0], [0.0, 0.0, 2.0]], 1, "leading zero columns")
    add([[0, 1, 2], [0, 0, 3]], 2, "leading zero column exact")
    add([[1, 2, 3], [4, 5, 6], [7, 8, 9]], 2, "classic")
    add([[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]], 2, "classic float")
    return cases


def gen_tiny():
    """مقياس صغير جدًا مش شذوذ (العتبة نسبية)."""
    m = "(مصفوفة (قائمة (قائمة " + flit(2e-200) + " و 0.0) و (قائمة 0.0 و " + flit(4e-200) + ")))"

    def verify(got):
        rows = parse_rows(got, 2, 2)
        return [abs(rows[0][0] - 5e199) <= 1e187 and abs(rows[1][1] - 2.5e199) <= 1e187
                and rows[0][1] == 0 and rows[1][0] == 0]

    swap = "(مصفوفة (قائمة (قائمة 0.0 و 1.0) و (قائمة 1.0 و 0.0)))"
    return [Case(["معكوس"], [], [f"(نص (معكوس {m}))"], verify, "tiny well-scaled inverse"),
            Case(["محدد"], [], [f"(محدد {swap})"], lambda g: [parse_float(g[0]) == -1.0], "det of swap")]


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    self_check()
    rng = random.Random(20261202)
    run_cases("det", gen_det(rng), batch=150)
    run_cases("solve", gen_solve(rng), batch=100)
    run_cases("resid", gen_residual(rng), batch=100)
    run_cases("residtext", gen_residual_text(), batch=1)
    run_cases("inv", gen_inverse(rng), batch=100)
    run_cases("pow", gen_power(rng), batch=100)
    run_cases("rank", gen_rank(rng), batch=150)
    run_cases("tiny", gen_tiny(), batch=1)
    finish("جبر_خطي/فرق_حل")


if __name__ == "__main__":
    main()
