#!/usr/bin/env python3
"""Random arithmetic against Python, on every engine (stage A1, criterion 1; decision page 01 «الفحص»).

ONE script, fixed seed, 10,000 operations around +-2^53, +-2^63, +-2^64 and at large sizes, all sign combinations:
    + - * / // % ^   negation   comparison (symbols and words)   int with decimal   conversions   compound expressions.
The operations are batched into programs of ~250 statements (one printed line per operation), so a run takes seconds.
The ~100 operations that must FAIL (division by zero, X004) cannot share a program (an error stops the run), so each is
its own small program.

Semantics the expected values encode (all from Python 3, never from an old lang0):
  * `//` and `%` are floor division / floor modulo (Python's), for ints and for floats.
  * `/` between ints is the exactly rounded quotient, like Python's int/int, even above 2^53 and even when the
    operands are themselves outside the float range (10^400 / 10^390 = 1e10). A result outside the float range is X004.
  * int vs float comparison is exact (2^53+1 > 2^53 as float). No lossy conversion.
  * int with float arithmetic converts the int to the nearest float first (correct rounding); an int outside the float
    range there is X004, never infinity.
  * `/` results and float arithmetic results are checked by `== literal` (the literal is the exact shortest repr), so the
    check does not depend on how a float is printed; a moderate-size share is also printed to check the display.

Usage:
    gen_random_arith.py --self-check                    Python reference only (+ syntax check with an old lang0)
    gen_random_arith.py [--engines interp,vm,wasm,py] [--count 10000] [--wasm-count 10000]
    gen_random_arith.py --emit DIR                      write the batch programs and their expected output (for other drivers)
The only cut the decision page allows: `--wasm-count 1000`.
"""

import argparse
import math
import operator
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import a1_common as C  # noqa: E402

SEED = 20261129
MOD = 10**30 + 57  # digest modulus for results too long to print (stays far under every digit limit)
PRINT_DIGITS = 3500  # longer results are printed as `result % MOD`
BATCH = 250

POINTS = [2**53, 2**63, 2**64]
CMP_SYMBOLS = {"==": operator.eq, "!=": operator.ne, "<": operator.lt, ">": operator.gt, "<=": operator.le, ">=": operator.ge}
CMP_WORDS = {
    "يساوي": operator.eq,
    "لا يساوي": operator.ne,
    "أكبر من": operator.gt,
    "أصغر من": operator.lt,
    "لا يقل عن": operator.ge,
    "لا يزيد عن": operator.le,
}
INT_NAMES = ["أ", "ب", "ج"]
FLT_NAMES = ["ع", "ف"]


class Op:
    def __init__(self, kind, lines, expect, desc, fails=None):
        self.kind = kind
        self.lines = lines  # statements; the LAST one prints exactly one line
        self.expect = expect  # expected printed line, or None for ops that must fail
        self.desc = desc
        self.fails = fails  # for failing ops: the acceptable diagnostic codes


class Gen:
    def __init__(self, seed=SEED):
        self.r = random.Random(seed)

    # ------------------------------------------------------------------ value pools
    def boundary(self):
        r = self.r
        return r.choice([-1, 1]) * (r.choice(POINTS) + r.randint(-3, 3))

    def small(self):
        return self.r.randint(-12, 12)

    def medium(self):
        r = self.r
        return r.choice([-1, 1]) * r.randint(0, 10 ** r.randint(1, 18))

    def large(self):
        r = self.r
        k = r.random()
        bits = r.choice([65, 100, 128, 200, 500, 1000, 2000, 3500])
        if k < 0.6:
            return r.choice([-1, 1]) * r.getrandbits(bits)
        if k < 0.8:
            return r.choice([-1, 1]) * (2 ** r.randint(60, 3000) + r.randint(-5, 5))
        return r.choice([-1, 1]) * (10 ** r.randint(19, 900) + r.randint(-5, 5))

    def val(self):
        k = self.r.random()
        if k < 0.35:
            return self.boundary()
        if k < 0.50:
            return self.small()
        if k < 0.65:
            return self.medium()
        return self.large()

    def nonzero(self, gen=None):
        gen = gen or self.val
        while True:
            v = gen()
            if v != 0:
                return v

    def flt(self):
        r = self.r
        k = r.random()
        if k < 0.25:
            f = float(self.boundary())
        elif k < 0.45:
            f = float(r.randint(-50, 50)) + r.choice([0.0, 0.5, 0.25, 0.1])
        elif k < 0.65:
            f = r.uniform(-1, 1) * 10 ** r.randint(0, 20)
        elif k < 0.8:
            f = r.choice([1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e22, 1e100, 1e300, -1e300, 1.7976931348623157e308, 5e-324, 2.5e-10])
        else:
            f = math.nextafter(float(r.choice(POINTS) * r.choice([-1, 1])), r.choice([-math.inf, math.inf]))
        return f if f != 0.0 else 0.5

    # ------------------------------------------------------------------ rendering of operands
    def render(self, use_vars, template, ints=(), flts=()):
        """-> (statements, expression text). `{0}` `{1}` `{2}` = ints, `{f0}` `{f1}` = floats."""
        lines, mapping = [], {}
        for i, v in enumerate(ints):
            if use_vars:
                lines.append(f"{INT_NAMES[i]} = {C.lit_int(v)}")
                mapping[str(i)] = INT_NAMES[i]
            else:
                mapping[str(i)] = C.lit_int(v)
        for i, f in enumerate(flts):
            if use_vars:
                lines.append(f"{FLT_NAMES[i]} = {C.lit_float(f)}")
                mapping[f"f{i}"] = FLT_NAMES[i]
            else:
                mapping[f"f{i}"] = C.lit_float(f)
        expr = template
        for k, v in mapping.items():
            expr = expr.replace("{" + k + "}", v)
        return lines, expr

    def finish_int(self, kind, use_vars, template, ints, value, desc):
        """Print an int result; digest it with `% MOD` when it is too long to print."""
        if len(str(abs(value))) > PRINT_DIGITS:
            template = f"(({template}) % {MOD})"
            value = value % MOD
        lines, expr = self.render(use_vars, template, ints)
        return Op(kind, lines + [f"اطبع {expr}"], str(value), desc)

    # ------------------------------------------------------------------ operation families
    def arith(self, sym):
        r = self.r
        uv = r.random() < 0.4
        a = self.val()
        b = self.val()
        if r.random() < 0.15:
            b = -a if r.random() < 0.5 else a
        if sym in ("//", "%") and b == 0:
            b = self.nonzero()
        v = {"+": operator.add, "-": operator.sub, "*": operator.mul, "//": operator.floordiv, "%": operator.mod}[sym](a, b)
        t = f"({{0}} {sym} {{1}})"
        return self.finish_int(sym, uv, t, (a, b), v, f"{a} {sym} {b}")

    def power(self):
        r = self.r
        uv = r.random() < 0.3
        k = r.random()
        if k < 0.3:
            a = r.choice([0, 1, -1, 2, -2, 3, 10, -10, 7])
            e = r.randint(0, 4000)
        else:
            a = self.val()
            bits = max(1, abs(a).bit_length())
            e = r.randint(0, max(1, min(400, 13000 // bits)))
        v = a**e
        return self.finish_int("^", uv, "({0} ^ " + str(e) + ")", (a,), v, f"{a} ^ {e}")

    def negate(self):
        r = self.r
        a = self.boundary() if r.random() < 0.5 else self.val()
        form = r.choice(["(-{0})", "(0 - {0})", "(-(-{0}))", "(-({0} + 0))"])
        v = {"(-{0})": -a, "(0 - {0})": -a, "(-(-{0}))": a, "(-({0} + 0))": -a}[form]
        return self.finish_int("neg", r.random() < 0.5, form, (a,), v, f"neg {a} via {form}")

    def compare_int(self):
        r = self.r
        uv = r.random() < 0.4
        a = self.val()
        k = r.random()
        if k < 0.25:
            b = a
        elif k < 0.5:
            b = a + r.choice([-1, 1])
        else:
            b = self.val()
        if r.random() < 0.15:  # demotion round trip: (a + b) - b must be the very same value as a, however big the sum is
            a2 = self.boundary()
            b2 = self.val()
            lines, e = self.render(uv, "(({0} + {1}) - {1} == {0})", (a2, b2))
            return Op("roundtrip", lines + [f"اطبع {e}"], C.show(True), f"({a2} + {b2}) - {b2} == {a2}")
        if r.random() < 0.5:
            sym = r.choice(list(CMP_SYMBOLS))
            fn = CMP_SYMBOLS[sym]
        else:
            sym = r.choice(list(CMP_WORDS))
            fn = CMP_WORDS[sym]
        lines, e = self.render(uv, "({0} " + sym + " {1})", (a, b))
        return Op("cmp", lines + [f"اطبع {e}"], C.show(fn(a, b)), f"{a} {sym} {b}")

    def compare_mixed(self):
        r = self.r
        uv = r.random() < 0.4
        k = r.random()
        if k < 0.5:
            a = self.boundary() if r.random() < 0.7 else self.val()
            try:
                f = float(a)
            except OverflowError:
                f = self.flt()
            f = r.choice([f, f, math.nextafter(f, math.inf), math.nextafter(f, -math.inf)])
        else:
            a = self.val()
            f = self.flt()
        if r.random() < 0.5:
            sym = r.choice(list(CMP_SYMBOLS))
            fn = CMP_SYMBOLS[sym]
        else:
            sym = r.choice(list(CMP_WORDS))
            fn = CMP_WORDS[sym]
        if r.random() < 0.5:
            t, v = "({0} " + sym + " {f0})", fn(a, f)
        else:
            t, v = "({f0} " + sym + " {0})", fn(f, a)
        lines, e = self.render(uv, t, (a,), (f,))
        return Op("cmp_mixed", lines + [f"اطبع {e}"], C.show(v), f"{a} vs {f!r} via {t}")

    def divide(self):
        r = self.r
        uv = r.random() < 0.4
        while True:
            k = r.random()
            if k < 0.25:  # operands far outside the float range: the exact algorithm is needed
                a = r.choice([-1, 1]) * (10 ** r.randint(310, 700) + r.randint(0, 10**5))
                b = r.choice([-1, 1]) * (10 ** r.randint(300, 690) + r.randint(0, 10**5))
            elif k < 0.55:
                a, b = self.boundary(), r.choice([self.small(), self.boundary(), self.medium()])
            else:
                a, b = self.val(), self.val()
            if b == 0:
                continue
            try:
                f = a / b
            except OverflowError:
                continue
            break
        t = "({0} / {1})"
        if 1e-4 <= abs(f) < 1e15 and r.random() < 0.4:  # fixed notation in Python and in Nahj: also check the display
            lines, e = self.render(uv, t, (a, b))
            return Op("div_show", lines + [f"اطبع {e}"], C.show_float(f), f"{a} / {b}")
        lines, e = self.render(uv, "(" + t + " == " + C.lit_float(f) + ")", (a, b))
        return Op("div", lines + [f"اطبع {e}"], C.show(True), f"{a} / {b} == {f!r}")

    def mixed_arith(self):
        r = self.r
        uv = r.random() < 0.4
        # `%` and `//` with a float operand are NOT checked: «حسم الفجوات» item 5 keeps their current behaviour (outside A1),
        # which differs from Python's exact fmod for huge quotients
        sym = r.choice(["+", "-", "*", "/"])
        fn = {"+": operator.add, "-": operator.sub, "*": operator.mul, "/": operator.truediv}[sym]
        while True:
            a = self.val() if r.random() < 0.8 else self.small()
            f = self.flt()
            left_int = r.random() < 0.5
            try:
                v = fn(a, f) if left_int else fn(f, a)
            except (OverflowError, ZeroDivisionError):
                continue
            if v != v or v in (math.inf, -math.inf):
                continue
            break
        t = ("({0} " + sym + " {f0})") if left_int else ("({f0} " + sym + " {0})")
        lines, e = self.render(uv, "(" + t + " == " + C.lit_float(v) + ")", (a,), (f,))
        return Op("mixed", lines + [f"اطبع {e}"], C.show(True), f"{a} {sym} {f!r} (int on the {'left' if left_int else 'right'}) == {v!r}")

    def conversion(self):
        r = self.r
        k = r.random()
        if k < 0.3:
            a = self.val()
            return Op("int_of_text", [f'اطبع صحيح "{a}"'], f"نجاح {a}", f'صحيح "{a}"')
        if k < 0.6:
            f = self.flt()
            if r.random() < 0.5:
                f = f * r.choice([1, 1.5, 0.75]) + r.choice([0.0, 0.5, -0.25])
            if abs(f) > 1e300:
                f = f / 1e10
            return Op("int_of_float", [f"اطبع صحيح {C.lit_float(f)}"], str(int(f)), f"صحيح {f!r}")
        if k < 0.82:
            a = self.boundary() if r.random() < 0.6 else self.medium()
            f = float(a)
            lines, e = self.render(r.random() < 0.4, "((عشري {0}) == " + C.lit_float(f) + ")", (a,))
            return Op("float_of_int", lines + [f"اطبع {e}"], C.show(True), f"عشري {a} == {f!r}")
        a = self.val()
        if r.random() < 0.5 and len(str(abs(a))) <= PRINT_DIGITS:
            return Op("text_of_int", [f"اطبع نص {C.lit_int(a)}"], str(a), f"نص {a}")
        return Op("len_of_text", [f"اطبع طول (نص {C.lit_int(a)})"], str(len(str(a))), f"طول (نص {a})")

    def compound(self):
        r = self.r
        uv = False
        while True:
            try:
                k = r.random()
                if k < 0.25:  # flat, relying on precedence and associativity (same rules in Python)
                    ops = [r.choice(["+", "-", "*", "//", "%"]) for _ in range(r.randint(2, 4))]
                    vals = [self.val() if r.random() < 0.7 else self.small() for _ in range(len(ops) + 1)]
                    parts = [C.lit_int(vals[0])]
                    for o, v in zip(ops, vals[1:]):
                        parts += [o, C.lit_int(v)]
                    if any(o in ("//", "%") and v == 0 for o, v in zip(ops, vals[1:])):
                        continue
                    text = " ".join(parts)
                    value = eval(text.replace("^", "**"))
                    t = "(" + text + ")"
                elif k < 0.35:  # right-associative power chain with small numbers
                    a, b, c = r.randint(-4, 6), r.randint(0, 3), r.randint(0, 3)
                    text = f"{C.lit_int(a)} ^ {b} ^ {c}"
                    value = a ** (b**c)
                    t = "(" + text + ")"
                elif k < 0.45:  # unary minus binds looser than ^
                    a, e = r.randint(0, 9), r.randint(0, 6)
                    text = f"-{a} ^ {e}"
                    value = -(a**e)
                    t = "(" + text + ")"
                else:  # random tree with explicit parentheses
                    text, value = self.tree(3)
                    t = text
                if not isinstance(value, int):
                    continue
                if len(str(abs(value))) > PRINT_DIGITS:
                    t = f"({t} % {MOD})"
                    value = value % MOD
                return Op("compound", [f"اطبع {t}"], str(value), t)
            except (ZeroDivisionError, OverflowError):
                continue

    def tree(self, depth):
        r = self.r
        if depth == 0 or r.random() < 0.25:
            v = self.val() if r.random() < 0.7 else self.small()
            return C.lit_int(v), v
        op = r.choice(["+", "-", "*", "//", "%", "+", "-", "*"])
        lt, lv = self.tree(depth - 1)
        rt, rv = self.tree(depth - 1)
        if op in ("//", "%") and rv == 0:
            raise ZeroDivisionError
        if op == "*" and (abs(lv).bit_length() + abs(rv).bit_length()) > 12000:
            raise OverflowError
        v = {"+": operator.add, "-": operator.sub, "*": operator.mul, "//": operator.floordiv, "%": operator.mod}[op](lv, rv)
        return f"({lt} {op} {rt})", v

    # ------------------------------------------------------------------ the operations that must fail
    def failing(self, n):
        """About n single-operation programs: (lines, acceptable codes, description)."""
        ops = []
        zero_bases = [0, 5, -7, 2**63, -(2**63) - 1, 2**64, 10**40, -(10**400)]
        for a in zero_bases:
            for sym in ("//", "%", "/"):
                ops.append(Op("zero", [f"اطبع ({C.lit_int(a)} {sym} 0)"], None, f"{a} {sym} 0", ["X003"]))
        big = 10**400
        for sym in ("+", "-", "*", "/", "//", "%"):
            for f in ("0.5", "2.0", "1" + "0" * 300 + ".0"):
                ops.append(Op("conv", [f"اطبع ({big} {sym} {f})"], None, f"10^400 {sym} {f[:12]}", ["X004"]))
                ops.append(Op("conv", [f"اطبع ({f} {sym} {C.lit_int(-big)})"], None, f"{f[:12]} {sym} -10^400", ["X004"]))
        for e in ("عشري ({0})", "عشري (-{0})"):
            ops.append(Op("conv", ["اطبع " + e.format(big)], None, e.format("10^400"), ["X004"]))
        ops.append(Op("conv", [f"اطبع ({big} / 1)"], None, "10^400 / 1", ["X004"]))
        ops.append(Op("conv", [f"اطبع (({big} * {big}) / 3)"], None, "10^800 / 3", ["X004"]))
        ops.append(Op("conv", [f"اطبع ({C.lit_int(-big)} / 3)"], None, "-10^400 / 3", ["X004"]))
        sizes = [
            "10 ^ 10 ^ 10",
            "2 ^ 1000001",
            "2 ^ 9223372036854775808",
            "3 ^ 9223372036854775807",
            "10 ^ (10 ^ 30)",
            "(-3) ^ 2000000",
            "7 ^ 1000000",
            "(2 ^ 600000) * (2 ^ 600000)",
            "(10 ^ 300000) * (10 ^ 300000)",
            "((2 ^ 500000) + 1) ^ 3",
            "2 ^ (2 ^ 40)",
            "(2 ^ 700000) * (3 ^ 400000)",
        ]
        for s in sizes:
            ops.append(Op("size", [f"اطبع ({s})"], None, s, ["X004"]))
        # a value kept in a variable, then squared
        ops.append(Op("size", ["ليكن ك = 2 ^ 999998", "اطبع (ك * ك)"], None, "(2^999998)^2", ["X004"]))
        ops.append(Op("size", ["ليكن ك = 10 ^ 300000", "اطبع (ك * ك * ك)"], None, "(10^300000)^3", ["X004"]))
        return ops


def build(count, seed=SEED):
    g = Gen(seed)
    fails = g.failing(0)
    cap = max(1, count // 100)
    if len(fails) > cap:
        g.r.shuffle(fails)
        fails = fails[:cap]
    n = count - len(fails)
    plan = [
        (0.09, lambda: g.arith("+")),
        (0.09, lambda: g.arith("-")),
        (0.09, lambda: g.arith("*")),
        (0.09, lambda: g.arith("//")),
        (0.09, lambda: g.arith("%")),
        (0.05, g.power),
        (0.04, g.negate),
        (0.10, g.compare_int),
        (0.07, g.compare_mixed),
        (0.09, g.divide),
        (0.08, g.mixed_arith),
        (0.05, g.conversion),
    ]
    ops = []
    for share, fn in plan:
        ops += [fn() for _ in range(round(n * share))]
    while len(ops) < n:  # the rest (about 8%) are compound expressions
        ops.append(g.compound())
    ops = ops[:n]
    g.r.shuffle(ops)
    return ops, fails


HEADER = "ليكن أ = 0\nليكن ب = 0\nليكن ج = 0\nليكن ع = 0.5\nليكن ف = 0.5\n"


def programs(ops):
    """-> list of (source, [expected lines], [descriptions]) batches."""
    out = []
    for i in range(0, len(ops), BATCH):
        chunk = ops[i : i + BATCH]
        src = HEADER + "\n".join(line for op in chunk for line in op.lines) + "\n"
        out.append((src, [op.expect for op in chunk], [op.desc for op in chunk]))
    return out


def failing_programs(fails):
    return [(HEADER + "\n".join(op.lines) + "\n", op) for op in fails]


# ---------------------------------------------------------------------------------------------------- running
def run_engine(engine, batches, fails, F):
    r_batches = C.run_many(engine, [b[0] for b in batches], timeout=120)
    for bi, ((src, exp, desc), res) in enumerate(zip(batches, r_batches)):
        label = f"[{engine}] batch {bi}"
        if res.refused:
            F.check(False, label, f"the transpiler refused a plain arithmetic program: {res.brief()}")
            continue
        got = res.lines
        bad = [(i, exp[i], got[i] if i < len(got) else "<missing>") for i in range(len(exp)) if i >= len(got) or got[i] != exp[i]]
        if bad:
            for i, e, g in bad[:3]:
                F.check(False, f"{label} op {i}: {desc[i][:90]}", f"expected {e[:100]!r}\n     got {g[:100]!r}\n{res.brief()}")
            if len(bad) > 3:
                F.check(False, f"{label}", f"... {len(bad)} operations differ in this batch")
        else:
            F.check(res.ok and len(got) == len(exp), label, res.brief())
    fp = failing_programs(fails)
    r_fail = C.run_many(engine, [p[0] for p in fp], timeout=20)
    for (src, op), res in zip(fp, r_fail):
        label = f"[{engine}] must fail: {op.desc[:70]}"
        if res.refused:
            F.check(False, label, res.brief())
            continue
        failed = res.rc != 0 and not res.timeout and not res.trap
        # the diagnostic code is checked where the engine reports one (interp, vm, wasm); the generated Python only has to fail
        code_ok = engine == "py" or any(c in op.fails for c in res.codes)
        F.check(failed and code_ok and not res.out.strip(), label, f"wanted a failure with {op.fails}; got {res.brief()} out={res.out[:60]!r}")


def self_check(count):
    ops, fails = build(count)
    bs = programs(ops)
    kinds = {}
    for op in ops:
        kinds[op.kind] = kinds.get(op.kind, 0) + 1
    total = len(ops) + len(fails)
    print(f"generated {total} operations ({len(ops)} in {len(bs)} batch programs, {len(fails)} that must fail); kinds: {dict(sorted(kinds.items()))}")
    problems = []
    if total != count:
        problems.append(f"count {total} != {count}")
    for b in bs:
        if len(b[1]) != len(b[2]):
            problems.append("length mismatch")
    # determinism: same seed, same programs
    ops2, fails2 = build(count)
    if [p[0] for p in programs(ops2)] != [p[0] for p in bs]:
        problems.append("not deterministic")
    # sanity of the reference itself: a few hand-checked values
    assert C.show_float(1e22) == "10000000000000000000000.0" and C.show_float(0.1) == "0.1" and C.show_float(-0.0) == "-0.0"
    assert (2**53 + 1) > float(2**53) and 2**53 + 1 != float(2**53 + 1)
    assert (10**400) / (10**390) == 1e10
    sample = [b[0] for b in bs] + [p[0] for p in failing_programs(fails)]
    bad = C.syntax_check_sources(sample)
    for b in bad:
        problems.append(f"syntax check of sample program {b[0]}: {b[1]} {b[2]}")
    for p in problems:
        print("PROBLEM:", p)
    print("self-check", "FAILED" if problems else "ok")
    return 1 if problems else 0


def emit(dirpath, count):
    d = Path(dirpath)
    d.mkdir(parents=True, exist_ok=True)
    ops, fails = build(count)
    for i, (src, exp, _) in enumerate(programs(ops)):
        (d / f"arith_{i:03d}.l0").write_text(src, encoding="utf-8", newline="\n")
        (d / f"arith_{i:03d}.out").write_text("".join(e + "\n" for e in exp), encoding="utf-8", newline="\n")
    for i, (src, op) in enumerate(failing_programs(fails)):
        (d / f"arith_fail_{i:03d}.l0").write_text(src, encoding="utf-8", newline="\n")
        (d / f"arith_fail_{i:03d}.err").write_text("\n".join(op.fails) + "\n", encoding="utf-8", newline="\n")
    print(f"wrote {len(programs(ops))} batch programs and {len(fails)} failing programs to {d}")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--self-check", action="store_true")
    ap.add_argument("--engines", default="interp,vm,wasm,py")
    ap.add_argument("--count", type=int, default=10000)
    ap.add_argument("--wasm-count", type=int, default=None, help="the only cut the decision page allows: 1000")
    ap.add_argument("--emit", metavar="DIR")
    a = ap.parse_args()
    if a.self_check:
        return self_check(a.count)
    if a.emit:
        return emit(a.emit, a.count)
    engines = C.parse_engines(a.engines)
    C.require_engines(engines)
    F = C.Failures()
    for e in engines:
        cnt = (a.wasm_count if (e == "wasm" and a.wasm_count) else a.count)
        ops, fails = build(cnt)
        run_engine(e, programs(ops), fails, F)
    return F.report(f"random arithmetic ({a.count} ops; engines {','.join(engines)})")


if __name__ == "__main__":
    C.main_guard(main)
