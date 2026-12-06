# -*- coding: utf-8 -*-
"""فحص «صندوق أسود» لحزمة جبر_خطي من الواجهة المكتوبة فقط: الإنشاء والعمليات الأساسية.

المرجع: fractions.Fraction. فيه كمان الأدوات المشتركة لباقي ملفات الفحص (فرق_حل، فرق_أخطاء).
Env: NAHJ = المفسّر، PACKS = مجلد فيه الحزمة وتبعياتها."""
import math
import os
import random
import re
import subprocess
import sys
import time
from collections import Counter
from decimal import Decimal
from fractions import Fraction as F
from pathlib import Path

NAHJ = os.environ.get("NAHJ", "")
PACKS = Path(os.environ.get("PACKS", "."))
PREFIX = "خطأ جبر:"
TIMEOUT = 60
DEADLINE = 220  # ثانية: بعدها منوقف ومنسجّل «ما انفحص»
START = time.time()

passed, failed, skipped = Counter(), Counter(), Counter()
mismatches = []


def record(cat, ok, detail=""):
    if ok:
        passed[cat] += 1
    else:
        failed[cat] += 1
        mismatches.append((cat, detail))


def finish(title):
    for cat in sorted(set(passed) | set(failed) | set(skipped)):
        total = passed[cat] + failed[cat]
        extra = f"  skipped {skipped[cat]}" if skipped[cat] else ""
        print(f"{cat:34} {passed[cat]:5}/{total:<5}{extra}")
    print(f"{title}: TOTAL pass {sum(passed.values())} fail {sum(failed.values())} "
          f"skipped {sum(skipped.values())} time {time.time() - START:.1f}s")
    shown = Counter()
    for cat, detail in mismatches:
        if shown[cat] < 2 and sum(shown.values()) < 24:
            shown[cat] += 1
            print(f"- [{cat}] {detail}")
    sys.exit(1 if failed else 0)


# ---------- running ----------
def run(name, lines, timeout=TIMEOUT):
    (PACKS / name).write_bytes(("\n".join(lines) + "\n").encode("utf-8"))
    try:
        p = subprocess.run([NAHJ, name], cwd=PACKS, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, "", "TIMEOUT"
    return (p.returncode, p.stdout.decode("utf-8", "replace").replace("\r", ""),
            p.stderr.decode("utf-8", "replace").replace("\r", ""))


class Case:
    """cats: أسماء الفئات؛ verify(lines) -> قائمة منطقية بنفس طول cats."""

    def __init__(self, cats, setup, exprs, verify, desc):
        self.cats, self.setup, self.exprs, self.verify, self.desc = cats, setup, exprs, verify, desc


def run_cases(group, items, batch=100, header=("استخدم جبر_خطي", "استخدم كسور_دقيقة")):
    start, number, crashes = 0, 0, 0
    while start < len(items):
        if time.time() - START > DEADLINE:
            for c in items[start:]:
                for cat in c.cats:
                    record(cat, False, "not run: file deadline reached")
            return
        chunk = items[start:start + batch]
        lines = list(header)
        for i, c in enumerate(chunk):
            lines += c.setup + [f'اطبع "#{i}"'] + [f"اطبع {e}" for e in c.exprs]
        lines.append('اطبع "#end"')
        rc, out, err = run(f"t_{group}_{number}.nahj", lines)
        number += 1
        blocks, cur = {}, None
        for line in out.split("\n"):
            if line.startswith("#"):
                cur = line[1:]
                blocks[cur] = []
            elif cur is not None and line != "":
                blocks[cur].append(line)
        done = 0
        for i, c in enumerate(chunk):
            complete = str(i + 1) in blocks or (i == len(chunk) - 1 and "end" in blocks)
            if str(i) not in blocks or not complete:
                break
            got = blocks[str(i)]
            try:
                oks = c.verify(got)
            except Exception as e:  # ناتج ما بينقرا
                oks = [False] * len(c.cats)
                got = got + [f"<{type(e).__name__}: {e}>"]
            for cat, ok in zip(c.cats, oks):
                record(cat, ok, f"{c.desc[:700]}\n      got {str(got)[:500]}")
            done += 1
        if done < len(chunk):
            c = chunk[done]
            for cat in c.cats:
                record(cat, False, f"program stopped (rc={rc}) at {c.desc[:700]}\n      "
                                   f"output: {(out[-300:] + err[:500]).strip()}")
            done += 1
            crashes += 1
            if crashes >= 6:
                for c in items[start + done:]:
                    for cat in c.cats:
                        record(cat, False, "not run (too many crashes)")
                return
        start += done


# ---------- literals ----------
def I(n):
    return f"({n})" if n < 0 else str(n)


def flit(x):
    s = format(Decimal(repr(float(x))), "f")
    if "." not in s:
        s += ".0"
    return f"({s})" if s.startswith("-") else s


def exact_lit(rng, v):
    """v: Fraction -> تعبير نهج بإحدى الصيغ المسموحة (صحيح، نص، كسر)."""
    r = rng.random()
    if v.denominator == 1:
        if r < 0.85:
            return I(v.numerator)
        if r < 0.93:
            return f'"{v.numerator}"'
        return f"(كسر {I(v.numerator)})"
    d = v.denominator
    while d % 2 == 0:
        d //= 2
    while d % 5 == 0:
        d //= 5
    if d == 1 and r < 0.3:
        s = format(Decimal(v.numerator) / Decimal(v.denominator), "f")
        if F(s) == v:
            return f'"{s}"'
    if r < 0.7:
        return f'"{v.numerator}/{v.denominator}"'
    return f"(كسر {I(v.numerator)} على {v.denominator})"


def lst(items):
    return "(قائمة " + " و ".join(items) + ")" if items else "(قائمة فارغة)"


def is_float(m):
    return any(isinstance(v, float) for row in m for v in row)


def elem(rng, v):
    if isinstance(v, float):
        return flit(v)
    if isinstance(v, int):
        return I(v)
    return exact_lit(rng, v)


def M(rng, m):
    """تعبير ينشئ المصفوفة m (قيمها int أو float أو Fraction)."""
    return "(مصفوفة " + lst([lst([elem(rng, v) for v in row]) for row in m]) + ")"


# ---------- reference linear algebra ----------
def frm(m):
    return [[F(v) for v in row] for row in m]


def add(a, b):
    return [[x + y for x, y in zip(r, s)] for r, s in zip(a, b)]


def sub(a, b):
    return [[x - y for x, y in zip(r, s)] for r, s in zip(a, b)]


def mul(a, b):
    cols = list(zip(*b))
    return [[sum(x * y for x, y in zip(r, c)) for c in cols] for r in a]


def scale(a, k):
    return [[x * k for x in r] for r in a]


def transpose(a):
    return [list(c) for c in zip(*a)]


def identity(n):
    return [[F(int(i == j)) for j in range(n)] for i in range(n)]


def echelon(m):
    """(الرتبة، المحدد إذا مربعة) بحذف جاوس دقيق."""
    a = [list(map(F, r)) for r in m]
    rows, cols = len(a), len(a[0])
    rank, det = 0, F(1)
    for c in range(cols):
        p = next((i for i in range(rank, rows) if a[i][c]), None)
        if p is None:
            continue
        if p != rank:
            a[p], a[rank] = a[rank], a[p]
            det = -det
        det *= a[rank][c]
        for i in range(rank + 1, rows):
            if a[i][c]:
                f = a[i][c] / a[rank][c]
                a[i] = [x - f * y for x, y in zip(a[i], a[rank])]
        rank += 1
        if rank == rows:
            break
    return rank, (det if rows == cols and rank == rows else F(0))


def rank_of(m):
    return echelon(m)[0]


def det_of(m):
    return echelon(m)[1]


def solve(a, b):
    """a مربعة، b مصفوفة؛ None إذا شاذة."""
    n = len(a)
    t = [list(map(F, a[i])) + list(map(F, b[i])) for i in range(n)]
    for c in range(n):
        p = next((i for i in range(c, n) if t[i][c]), None)
        if p is None:
            return None
        t[c], t[p] = t[p], t[c]
        inv = 1 / t[c][c]
        t[c] = [x * inv for x in t[c]]
        for i in range(n):
            if i != c and t[i][c]:
                f = t[i][c]
                t[i] = [x - f * y for x, y in zip(t[i], t[c])]
    return [r[n:] for r in t]


def inverse(a):
    return solve(a, identity(len(a)))


def power(a, k):
    n = len(a)
    base = frm(a)
    if k < 0:
        base = inverse(base)
        if base is None:
            return None
        k = -k
    out = identity(n)
    while k:
        if k & 1:
            out = mul(out, base)
        k >>= 1
        if k:
            base = mul(base, base)
    return out


def norm_inf(m):
    return max(sum(abs(x) for x in r) for r in m)


# ---------- output parsing ----------
def exact_rows(m):
    return [" ".join(str(F(v)) for v in r) for r in m]


def parse_float(s):
    if "." not in s or not re.fullmatch(r"-?\d+\.\d+", s):
        raise ValueError(f"not a float: {s!r}")
    return float(s)


def parse_rows(lines, rows, cols):
    if len(lines) != rows:
        raise ValueError(f"expected {rows} lines, got {len(lines)}")
    out = [[parse_float(x) for x in line.split(" ")] for line in lines]
    if any(len(r) != cols for r in out):
        raise ValueError("wrong column count")
    return out


def parse_exact(s):
    """صحيح، أو كسر متل ما بتطبعه اطبع."""
    s = s.strip()
    if re.fullmatch(r"-?\d+", s):
        return F(int(s))
    m = re.fullmatch(r"كسري له بسط (-?\d+) و مقام (\d+)", s)
    if m:
        return F(int(m.group(1)), int(m.group(2)))
    raise ValueError(f"not an exact value: {s!r}")


def float_close(got, want, tol):
    """got: صفوف floats؛ want: صفوف Fraction/float؛ tol: رقم أو مصفوفة سماحيات."""
    for i, (g, w) in enumerate(zip(got, want)):
        for j, (x, y) in enumerate(zip(g, w)):
            t = tol[i][j] if isinstance(tol, list) else tol
            if not abs(x - float(y)) <= t:
                return False
    return True


# ---------- generators ----------
def dim(rng, big=0.04, top=9):
    if rng.random() < big:
        return rng.randint(6, top)
    return rng.choice((1, 2, 2, 3, 3, 3, 4, 4, 5))


def exact_value(rng, style):
    if style == "int":
        r = rng.random()
        if r < 0.15:
            return 0
        if r < 0.18:
            return rng.randint(-10 ** 18, 10 ** 18)
        return rng.randint(-9, 9)
    r = rng.random()
    if r < 0.15:
        return F(0)
    if r < 0.45:
        return F(rng.randint(-9, 9))
    if r < 0.55:
        return F(rng.randint(-999, 999), rng.choice((2, 4, 8, 10, 100, 1000)))
    return F(rng.randint(-20, 20), rng.randint(1, 12))


def exact_matrix(rng, r, c, style=None):
    style = style or rng.choice(("int", "int", "frac"))
    return [[exact_value(rng, style) for _ in range(c)] for _ in range(r)]


def float_value(rng):
    r = rng.random()
    if r < 0.1:
        return 0.0
    if r < 0.2:
        return float(rng.randint(-9, 9))
    if r < 0.3:
        return round(rng.uniform(-1, 1) * 10 ** rng.randint(-6, 8), 10)
    return round(rng.uniform(-10, 10), 4)


def float_matrix(rng, r, c, mix_int=True):
    m = [[float_value(rng) for _ in range(c)] for _ in range(r)]
    if mix_int:
        for i in range(r):
            for j in range(c):
                if rng.random() < 0.15:
                    m[i][j] = rng.randint(-9, 9)
    m[rng.randrange(r)][rng.randrange(c)] = round(rng.uniform(-10, 10), 4)  # على الأقل عشري
    return m


def pair_of_kinds(rng, shape_a, shape_b):
    """(A, B, float?) : دقيقة/دقيقة، عشرية/عشرية، أو عشرية مع صحيحة."""
    r = rng.random()
    if r < 0.55:
        return exact_matrix(rng, *shape_a), exact_matrix(rng, *shape_b), False
    if r < 0.85:
        return float_matrix(rng, *shape_a), float_matrix(rng, *shape_b), True
    a = float_matrix(rng, *shape_a)
    b = exact_matrix(rng, *shape_b, style="int")
    b = [[max(-1000, min(1000, v)) for v in row] for row in b]
    return (a, b, True) if rng.random() < 0.5 else (b, a, True) if shape_a == shape_b else (a, b, True)


# ---------- case builders ----------
def matrix_case(cat, rng, setup, expr, want, is_flt, tol, desc):
    """ناتج مصفوفة عبر نص؛ دقيق: مطابقة حرفية."""
    rows, cols = len(want), len(want[0])
    if is_flt:
        def verify(got):
            return [float_close(parse_rows(got, rows, cols), want, tol)]
    else:
        def verify(got):
            return [got == exact_rows(want)]
    return Case([cat], setup, [f"(نص {expr})"], verify,
                f"{desc}\n      want {[[str(v) if not is_flt else float(v) for v in r] for r in want]}"[:900])


def float_ref(op, a, b):
    """عملية عنصر بعنصر بحساب IEEE: لازم تطلع مطابقة."""
    return [[op(float(x), float(y)) for x, y in zip(r, s)] for r, s in zip(a, b)]


def gen_add_sub(rng, name, op, count):
    cases = []
    for i in range(count):
        r, c = dim(rng), dim(rng)
        a, b, flt = pair_of_kinds(rng, (r, c), (r, c))
        setup = [f"ليكن أولى{i} = {M(rng, a)}", f"ليكن تانية{i} = {M(rng, b)}"]
        if flt:
            want, tol = float_ref(op, a, b), 0.0
        else:
            want, tol = [[op(F(x), F(y)) for x, y in zip(p, q)] for p, q in zip(a, b)], 0
        cases.append(matrix_case(name, rng, setup, f"({name} أولى{i} مع تانية{i})", want, flt, tol,
                                 " ؛ ".join(setup)))
    return cases


def gen_mul(rng, count):
    cases = []
    for i in range(count):
        r, k, c = dim(rng, top=8), dim(rng, top=8), dim(rng, top=8)
        a, b, flt = pair_of_kinds(rng, (r, k), (k, c))
        setup = [f"ليكن أولى{i} = {M(rng, a)}", f"ليكن تانية{i} = {M(rng, b)}"]
        want = mul(frm(a), frm(b))
        tol = 0
        if flt:
            mags = mul([[abs(F(v)) for v in row] for row in a], [[abs(F(v)) for v in row] for row in b])
            tol = [[float(v) * 1e-13 + 1e-300 for v in row] for row in mags]
        cases.append(matrix_case("ضرب مصفوفات", rng, setup, f"(ضرب أولى{i} في تانية{i})", want, flt, tol,
                                 " ؛ ".join(setup)))
    return cases


def gen_scalar(rng, count):
    cases = []
    for i in range(count):
        r, c = dim(rng), dim(rng)
        kind = rng.choice(("exact", "exact", "float", "float_int", "int_float"))
        if kind == "exact":
            a = exact_matrix(rng, r, c)
            k = exact_value(rng, rng.choice(("int", "frac")))
            klit = I(k) if isinstance(k, int) else (
                I(k.numerator) if k.denominator == 1 and rng.random() < 0.5
                else f"(كسر {I(k.numerator)} على {k.denominator})")
        elif kind == "float":
            a, k = float_matrix(rng, r, c), float_value(rng)
            klit = flit(k)
        elif kind == "float_int":
            a, k = float_matrix(rng, r, c), rng.randint(-9, 9)
            klit = I(k)
        else:
            a = [[rng.randint(-99, 99) for _ in range(c)] for _ in range(r)]
            k = round(rng.uniform(-10, 10), 3)
            klit = flit(k)
        setup = [f"ليكن أولى{i} = {M(rng, a)}"]
        flt = kind != "exact"
        if flt:
            want, tol = [[float(x) * float(k) for x in row] for row in a], 0.0
        else:
            want, tol = scale(frm(a), F(k)), 0
        cases.append(matrix_case("ضرب بعدد", rng, setup, f"(ضرب أولى{i} في {klit})", want, flt, tol,
                                 f"{setup[0]} ؛ ضرب في {klit}"))
    return cases


def gen_transpose(rng, count):
    cases = []
    for i in range(count):
        r, c = dim(rng, 0.06, 12), dim(rng, 0.06, 12)
        flt = rng.random() < 0.4
        a = float_matrix(rng, r, c, mix_int=False) if flt else exact_matrix(rng, r, c)
        setup = [f"ليكن أولى{i} = {M(rng, a)}"]
        want = transpose(a)
        cases.append(matrix_case("منقول", rng, setup, f"(منقول أولى{i})", want, flt, 0.0, setup[0]))
    return cases


def gen_access(rng, count):
    """نص، أبعاد، قيمة_عند، يساوي."""
    cases = []
    for i in range(count):
        r, c = dim(rng), dim(rng)
        flt = rng.random() < 0.35
        a = float_matrix(rng, r, c) if flt else exact_matrix(rng, r, c)
        p, q = rng.randint(1, r), rng.randint(1, c)
        b = [list(row) for row in a]
        same = rng.random() < 0.5
        if not same:
            x, y = rng.randrange(r), rng.randrange(c)
            b[x][y] = b[x][y] + 1
        name = f"أولى{i}"
        setup = [f"ليكن {name} = {M(rng, a)}", f"ليكن تانية{i} = {M(rng, b)}"]
        exprs = [f"(أبعاد {name})", f"(قيمة_عند {name} مع {p} مع {q})", f"({name} يساوي تانية{i})",
                 f"(نص {name})"]
        v = a[p - 1][q - 1]

        def verify(got, a=a, r=r, c=c, v=v, flt=flt, same=same):
            dims = got[0] == f"[{r}، {c}]"
            if flt:
                at = parse_float(got[1]) == float(v)
                text = parse_rows(got[3:], r, c) == [[float(x) for x in row] for row in a]
            else:
                at = parse_exact(got[1]) == F(v)
                text = got[3:] == exact_rows(a)
            return [dims, at, got[2] == ("صح" if same else "خطأ"), text]

        cases.append(Case(["أبعاد", "قيمة_عند", "يساوي", "نص"], setup, exprs, verify,
                          f"{setup} at ({p},{q}) same={same}"))
    return cases


def gen_special(rng):
    cases = []
    for n in (1, 2, 3, 5, 9, 30):
        cases.append(matrix_case("محايدة", rng, [], f"(محايدة {n})", identity(n), False, 0, f"محايدة {n}"))
    for r, c in ((1, 1), (1, 4), (4, 1), (2, 3), (7, 5)):
        cases.append(matrix_case("صفرية", rng, [], f"(صفرية {r} مع {c})", [[0] * c for _ in range(r)],
                                 False, 0, f"صفرية {r} مع {c}"))
    # الحدود: 200 مسموح
    wide = [[j for j in range(200)]]
    tall = [[j] for j in range(200)]
    for m, what in ((wide, "1x200"), (tall, "200x1")):
        cases.append(matrix_case("حدود 200", rng, [], f"(منقول {M(rng, m)})", transpose(m), False, 0, what))
    # الصحيح ينقلب عشري إذا في أي عشري
    cases.append(Case(["النوع العشري"], [], ["(نص (مصفوفة (قائمة (قائمة 1 و 2.5) و (قائمة 3 و 4))))"],
                      lambda g: [g == ["1.0 2.5", "3.0 4.0"]], "mixed int/float becomes float"))
    cases.append(Case(["النوع الدقيق"], [],
                      ['(نص (مصفوفة (قائمة (قائمة "2/4" و "-3" و "0.125" و "-7" و "6/3"))))'],
                      lambda g: [g == ["1/2 -3 1/8 -7 2"]], "text values reduced"))
    return cases


def self_check():
    a = [[F(1), F(2)], [F(3), F(4)]]
    assert det_of(a) == -2 and rank_of(a) == 2
    assert inverse(a) == [[F(-2), F(1)], [F(3, 2), F(-1, 2)]]
    assert mul(a, inverse(a)) == identity(2)
    assert power(a, 2) == [[7, 10], [15, 22]] and power(a, -1) == inverse(a)
    assert rank_of([[1, 2, 3], [4, 5, 6], [7, 8, 9]]) == 2 and det_of([[0, 1], [1, 0]]) == -1
    assert inverse([[F(1), F(2)], [F(2), F(4)]]) is None


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    self_check()
    rng = random.Random(20261201)
    run_cases("special", gen_special(rng), batch=20)
    run_cases("add", gen_add_sub(rng, "زائد", lambda x, y: x + y, 1050), batch=150)
    run_cases("sub", gen_add_sub(rng, "ناقص", lambda x, y: x - y, 1050), batch=150)
    run_cases("mul", gen_mul(rng, 1100), batch=100)
    run_cases("scalar", gen_scalar(rng, 1100), batch=150)
    run_cases("transpose", gen_transpose(rng, 1050), batch=150)
    run_cases("access", gen_access(rng, 400), batch=100)
    finish("جبر_خطي/فرق")


if __name__ == "__main__":
    main()
