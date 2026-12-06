#!/usr/bin/env python3
"""Acceptance 5.1 (page 09, «البتات»): `استخدم بتات`.

  لف ق إلى "ط8"      wrap (two's complement); ضيّق ق إلى "ط8"   the same value, or X027
  بت_و أ مع ب · بت_أو · بت_فرق · بت_عكس أ · أزح_يسار أ مع ن · أزح_يمين أ مع ن (arithmetic) · بت أ عند ن · عدد_البتات أ (= bit_length)
  on unbounded integers exactly like Python (a negative number is infinite two's complement); `أزح_يسار` goes by the X004 limit BEFORE
  computing; a negative shift count is X002; bit numbers start at 0 (the one exception to counting from 1).

Every expected value comes from a Python oracle (`wrap`, `&`, `|`, `^`, `~`, `<<`, `>>`, `bit_length`) or is written by hand below
(the sanity program): the oracle is cross-checked in --self-check with ctypes, which wraps independently of the arithmetic here.
Groups: all 8 widths x the edges (min, max, one beyond, 0, -1, 2**64 +- 1, huge); the pairs of edge operands for the three binary ops;
shifts; `بت`; `عدد_البتات`; a seeded random batch of 2000 operations in 8 programs; X027 on `ضيّق` one program each (the run stops there);
X004 and X002 on the shifts; results are ordinary integers (page 01: the width is never a type).

NOT tested because the page does not say (listed in mem_README.md): the width name that does not exist, a non-integer operand, the
result TYPE of `بت` (1 / 0 or صح / خطأ: both accepted here), `بت` with a negative bit number, `أزح_يسار 0 مع ن` for a huge ن, the shift
count beyond i64 on the right shift, the Python-output behaviour of the bit operations, the wasm engine.
Usage: mem_bits.py [--engines interp,vm] [--self-check]
"""

import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mem_common as M  # noqa: E402
from mem_common import mcase, lit, wrap, rng, fits, WIDTHS  # noqa: E402

I64_MAX, I64_MIN = 2**63 - 1, -(2**63)
HEAD = "استخدم بتات\n"

# ------------------------------------------------------------------------------------------------ expressions with their oracle value


def e_wrap(v, w):
    n, b, s = next(x for x in WIDTHS if x[0] == w)
    return f'لف {lit(v)} إلى "{w}"', wrap(v, b, s)


def e_narrow(v, w):
    n, b, s = next(x for x in WIDTHS if x[0] == w)
    assert fits(v, b, s)
    return f'ضيّق {lit(v)} إلى "{w}"', v


def e_and(a, b):
    return f"بت_و {lit(a)} مع {lit(b)}", a & b


def e_or(a, b):
    return f"بت_أو {lit(a)} مع {lit(b)}", a | b


def e_xor(a, b):
    return f"بت_فرق {lit(a)} مع {lit(b)}", a ^ b


def e_not(a):
    return f"بت_عكس {lit(a)}", ~a


def e_shl(a, n):
    return f"أزح_يسار {lit(a)} مع {n}", a << n


def e_shr(a, n):
    return f"أزح_يمين {lit(a)} مع {n}", a >> n


def e_bit(a, n):
    v = (a >> n) & 1
    return f"بت {lit(a)} عند {n}", v  # shown as 1/0 (or صح/خطأ: the page leaves the type open)


def e_len(a):
    return f"عدد_البتات {lit(a)}", abs(a).bit_length()


def want_of(v, is_bit=False):
    if is_bit:
        return ("1", "صح") if v == 1 else ("0", "خطأ")
    return str(v)


def program(items):
    """items: (expr_src, value, is_bit)"""
    src = HEAD + "".join(f"اطبع {e}\n" for e, _, _ in items)
    want = [want_of(v, b) for _, v, b in items]
    return src, want


def table_case(name, items, **kw):
    src, want = program(items)
    return mcase(name, src, want, group="bits", **kw)


# ------------------------------------------------------------------------------------------------ the edge sets


def width_edges(b, s):
    lo, hi = rng(b, s)
    vals = [lo, hi, lo - 1, hi + 1, lo + 1, hi - 1, 0, 1, -1, 2**b, 2**b - 1, 2**b + 1, -(2**b), -(2**b) - 1, 2**64 - 1, 2**64, 2**64 + 1,
            I64_MAX, I64_MIN, I64_MAX + 1, I64_MIN - 1, 2**200 + 5, -(2**300) + 7, 10**30, -(10**30)]
    out = []
    for v in vals:
        if v not in out:
            out.append(v)
    return out


OPERANDS = [0, -1, 1, 255, -256, 2**63 - 1, -(2**63), 2**64 + 1, 2**200 + 12345, -(2**130) - 1]
SHIFT_BASES = [0, 1, -1, 5, -5, 255, -256, 2**63 - 1, -(2**63), 2**64 + 1, 2**200 + 12345, -(2**130) - 1]


def build_cases():
    cs = []

    # ---- 1. hand-written sanity: no oracle involved (protects the oracle itself)
    hand = [
        ('لف 256 إلى "ط8"', "0"), ('لف 300 إلى "ط8"', "44"), ('لف 200 إلى "ص8"', "-56"), ('لف (-1) إلى "ط16"', "65535"),
        ('لف 65536 إلى "ط16"', "0"), ('لف 128 إلى "ص8"', "-128"), ('لف (-129) إلى "ص8"', "127"), ('لف 4294967296 إلى "ط32"', "0"),
        ('لف 2147483648 إلى "ص32"', "-2147483648"), ('لف (-1) إلى "ط64"', "18446744073709551615"),
        ('لف 9223372036854775808 إلى "ص64"', "-9223372036854775808"), ('لف 18446744073709551616 إلى "ط64"', "0"),
        ('ضيّق 255 إلى "ط8"', "255"), ('ضيّق (-128) إلى "ص8"', "-128"), ('ضيّق 0 إلى "ط64"', "0"),
        ("بت_و 12 مع 10", "8"), ("بت_أو 12 مع 10", "14"), ("بت_فرق 12 مع 10", "6"), ("بت_عكس 5", "-6"), ("بت_عكس (-1)", "0"),
        ("بت_و (-1) مع 255", "255"), ("بت_أو (-256) مع 255", "-1"), ("بت_فرق (-1) مع 5", "-6"),
        ("أزح_يسار 1 مع 10", "1024"), ("أزح_يسار (-3) مع 2", "-12"), ("أزح_يمين 1024 مع 10", "1"), ("أزح_يمين (-8) مع 1", "-4"),
        ("أزح_يمين (-1) مع 100", "-1"), ("أزح_يمين 5 مع 100", "0"), ("أزح_يمين (-7) مع 1", "-4"),
        ("عدد_البتات 0", "0"), ("عدد_البتات 1", "1"), ("عدد_البتات 255", "8"), ("عدد_البتات 256", "9"), ("عدد_البتات (-1)", "1"),
        ("عدد_البتات (-256)", "9"), ("عدد_البتات 18446744073709551616", "65"),
    ]
    bits_hand = [("بت 5 عند 0", ("1", "صح")), ("بت 5 عند 1", ("0", "خطأ")), ("بت 5 عند 2", ("1", "صح")), ("بت 5 عند 3", ("0", "خطأ")),
                 ("بت 2 عند 0", ("0", "خطأ")), ("بت 2 عند 1", ("1", "صح")), ("بت (-1) عند 100", ("1", "صح")), ("بت 0 عند 100", ("0", "خطأ")),
                 ("بت 256 عند 8", ("1", "صح")), ("بت 256 عند 7", ("0", "خطأ"))]
    src = HEAD + "".join(f"اطبع {e}\n" for e, _ in hand) + "".join(f"اطبع {e}\n" for e, _ in bits_hand)
    cs.append(mcase("hand-written values (no oracle): wrap, narrow, and/or/xor/not, shifts, bit_length, bit numbering from 0",
                    src, [w for _, w in hand] + [w for _, w in bits_hand], group="bits"))

    # ---- 2. wrap: every width x its edges (two programs: unsigned, signed)
    for signed in (False, True):
        items = []
        for w, b, s in WIDTHS:
            if s != signed:
                continue
            for v in width_edges(b, s):
                e, val = e_wrap(v, w)
                items.append((e, val, False))
        cs.append(table_case(f"لف: {'signed' if signed else 'unsigned'} widths x edges ({len(items)} rows)", items))

    # ---- 3. narrow: the values that fit come back unchanged (all 8 widths)
    items = []
    for w, b, s in WIDTHS:
        lo, hi = rng(b, s)
        for v in dict.fromkeys([lo, hi, 0, 1, lo + 1, hi - 1, lo // 2, hi // 2]):
            if fits(v, b, s):
                e, val = e_narrow(v, w)
                items.append((e, val, False))
    cs.append(table_case(f"ضيّق: values that fit are the same value ({len(items)} rows)", items))

    # ---- 4. narrow that does not fit: X027, one program each (the run stops), nothing printed after
    for w, b, s in WIDTHS:
        lo, hi = rng(b, s)
        for tag, v in (("max+1", hi + 1), ("min-1", lo - 1), ("2**200", 2**200)):
            cs.append(M.stops_with(f"ضيّق {lit(v)} إلى {w} ({tag}) is X027", HEAD + f'اطبع "قبل"\nاطبع ضيّق {lit(v)} إلى "{w}"\nاطبع "بعد"\n', ["قبل"], "X027",
                                   group="bits"))
    cs.append(M.stops_with("ضيّق of a huge negative number to ط64", HEAD + f'اطبع 7\nاطبع ضيّق {lit(-(2**300))} إلى "ط64"\n', ["7"], "X027", group="bits"))
    # a failed narrow is not a catchable failure: the program still stops (page 05)
    cs.append(M.stops_with("X027 is not caught by `عند الفشل`", HEAD + 'اطبع "قبل"\nليكن ن = (ضيّق 300 إلى "ط8") عند الفشل 0\nاطبع "بعد"\n', ["قبل"], "X027",
                           group="bits"))

    # ---- 5. the three binary operations on every pair of edge operands (one program per operation)
    for name, fn in (("بت_و", e_and), ("بت_أو", e_or), ("بت_فرق", e_xor)):
        items = [(*fn(a, b), False) for a in OPERANDS for b in OPERANDS]
        cs.append(table_case(f"{name}: {len(OPERANDS)}x{len(OPERANDS)} edge operands", items))
    cs.append(table_case("بت_عكس: edge operands", [(*e_not(a), False) for a in SHIFT_BASES + OPERANDS[:3] + [10**30, -(10**30)]]))

    # ---- 6. shifts
    lefts = [0, 1, 7, 8, 31, 32, 33, 63, 64, 65, 100, 1000]
    rights = [0, 1, 7, 8, 63, 64, 65, 200, 300, 5000]
    cs.append(table_case("أزح_يسار: edge bases x counts", [(*e_shl(a, n), False) for a in SHIFT_BASES for n in lefts]))
    cs.append(table_case("أزح_يمين: edge bases x counts (arithmetic: the sign is kept)", [(*e_shr(a, n), False) for a in SHIFT_BASES for n in rights]))

    # ---- 7. bit access and bit_length
    bit_ns = [0, 1, 7, 8, 31, 32, 63, 64, 65, 100, 300]
    cs.append(table_case("بت أ عند ن: edge operands x bit numbers (from 0; a negative number has infinite 1s)",
                         [(*e_bit(a, n), True) for a in SHIFT_BASES + [10**30, -(10**30)] for n in bit_ns]))
    lens = [0, 1, 2, 3, 255, 256, -255, -256, -257, 2**31 - 1, 2**31, 2**32, 2**63 - 1, 2**63, -(2**63), -(2**63) - 1, 2**64 - 1, 2**64, -(2**64),
            10**30, -(10**30), 2**200, 2**200 - 1, -(2**200), 2**1000, 2**1000 - 1]
    cs.append(table_case("عدد_البتات = bit_length", [(*e_len(a), False) for a in lens]))

    # ---- 8. the results are ordinary integers
    cs.append(mcase("results are ordinary integers (no width type; page 01/03)", HEAD + (
        'ليكن أ = لف 300 إلى "ط8"\nاطبع أ + 1000\nاطبع أ * 2\nاطبع نوع_القيمة (لف 5 إلى "ص16")\n'
        'ليكن ق = قائمة (لف 257 إلى "ط8") و (بت_و 12 مع 10)\nاطبع ق\n'
        'ليكن ك = (لف 18446744073709551615 إلى "ط64") + 1\nاطبع ك\n'
        'ليكن ز = ضيّق 255 إلى "ط8"\nاطبع ز يساوي 255\n'
        'عرّف ضعف ن\n    أرجع (أزح_يسار ن مع 1) + (بت_و ن مع 1)\nاطبع ضعف 21\nاطبع ضعف (-3)\n'),
        ["1044", "88", "صحيح", "[1، 8]", "18446744073709551616", "صح", "43", "-5"], group="bits"))
    cs.append(mcase("the operations work inside loops and functions", HEAD + (
        'ليكن ج = 0\nلكل ن من 0 إلى 63\n    ج = ج + (بت_و (أزح_يمين 18446744073709551615 مع ن) مع 1)\nاطبع ج\n'
        'عرّف كم_بت ن\n    ليكن ع = 0\n    ليكن ق = ن\n    طالما ق أكبر من 0\n        ع = ع + 1\n        ق = أزح_يمين ق مع 1\n    أرجع ع\n'
        'اطبع كم_بت 1000\nاطبع عدد_البتات 1000\n'), ["64", "10", "10"], group="bits"))

    # ---- 9. X004 on the left shift (the limit is 1,000,000 bits, decided BEFORE the computation) and X002 on a negative count
    cs.append(mcase("أزح_يسار right at the limit: 1 << 999999 has exactly 1,000,000 bits", HEAD + (
        "ليكن ك = أزح_يسار 1 مع 999999\nاطبع عدد_البتات ك\nاطبع عدد_البتات (أزح_يسار (-1) مع 999999)\n"), ["1000000", "1000000"], group="bits"))
    for name, expr in (("1 << 1000000", "أزح_يسار 1 مع 1000000"), ("3 << 999999", "أزح_يسار 3 مع 999999"), ("(-1) << 1000000", "أزح_يسار (-1) مع 1000000"),
                       ("1 << 2**40 (decided before the work: must be instant)", f"أزح_يسار 1 مع {2**40}"),
                       ("2**500000 << 500001", f"أزح_يسار (أزح_يسار 1 مع 500000) مع 500001")):
        cs.append(M.stops_with(f"أزح_يسار {name} is X004", HEAD + f"اطبع 1\nليكن ك = {expr}\nاطبع 2\n", ["1"], "X004", group="bits"))
    cs.append(mcase("أزح_يسار with a count beyond i64 stops with X004 or X002 (the page does not pick)", HEAD + f"اطبع 1\nاطبع أزح_يسار 1 مع {2**70}\nاطبع 2\n", ["1"],
                    stops=True, any_of=("X004", "X002"), rc="stop", group="bits"))
    for name, expr in (("أزح_يسار 1 مع -1", "أزح_يسار 1 مع (-1)"), ("أزح_يسار 0 مع -1", "أزح_يسار 0 مع (-1)"),
                       ("أزح_يمين 8 مع -1", "أزح_يمين 8 مع (-1)"), ("أزح_يمين (-8) مع -100", "أزح_يمين (-8) مع (-100)"),
                       ("أزح_يمين 8 مع -(2**70)", f"أزح_يمين 8 مع ({-(2**70)})"), ("أزح_يسار 5 مع -(2**70)", f"أزح_يسار 5 مع ({-(2**70)})")):
        cs.append(M.stops_with(f"{name}: a negative count is X002", HEAD + f"اطبع 1\nاطبع {expr}\nاطبع 2\n", ["1"], "X002", group="bits"))

    # ---- 10. the seeded random batch: 2000 operations, 8 programs of 250 (every operation kind, widths, composition)
    r = random.Random(29112026)

    def rnd():
        nb = r.choice([0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 63, 64, 65, 100, 127, 128, 200])
        v = r.getrandbits(nb) if nb else 0
        if r.random() < 0.15:
            v = (1 << nb) + r.choice([-1, 0, 1])
        return -v if r.random() < 0.5 else v

    def one():
        k = r.random()
        if k < 0.20:
            return (*e_wrap(rnd(), r.choice(WIDTHS)[0]), False)
        if k < 0.28:
            w, b, s = r.choice(WIDTHS)
            lo, hi = rng(b, s)
            return (*e_narrow(r.choice([lo, hi, r.randint(lo, hi), r.randint(lo, hi)]), w), False)
        if k < 0.46:
            return (*r.choice([e_and, e_or, e_xor])(rnd(), rnd()), False)
        if k < 0.52:
            return (*e_not(rnd()), False)
        if k < 0.64:
            return (*e_shl(rnd(), r.randint(0, 200)), False)
        if k < 0.76:
            return (*e_shr(rnd(), r.randint(0, 300)), False)
        if k < 0.86:
            return (*e_bit(rnd(), r.randint(0, 260)), True)
        if k < 0.92:
            return (*e_len(rnd()), False)
        # composition: wrap the result of an inner operation
        a, b = rnd(), rnd()
        inner, val = r.choice([e_and, e_or, e_xor])(a, b)
        w, bb, s = r.choice(WIDTHS)
        return f'لف ({inner}) إلى "{w}"', wrap(val, bb, s), False

    total = 0
    for i in range(8):
        items = [one() for _ in range(250)]
        total += len(items)
        cs.append(table_case(f"random batch {i + 1}/8 (seed 29112026, 250 operations)", items))
    assert total == 2000
    return cs


def self_check(cases):
    assert len(cases) >= 60, len(cases)
    # the oracle against an independent implementation: ctypes truncates to the C width the way the hardware does
    import ctypes
    kinds = {("ط", 8): ctypes.c_uint8, ("ط", 16): ctypes.c_uint16, ("ط", 32): ctypes.c_uint32, ("ط", 64): ctypes.c_uint64,
             ("ص", 8): ctypes.c_int8, ("ص", 16): ctypes.c_int16, ("ص", 32): ctypes.c_int32, ("ص", 64): ctypes.c_int64}
    n = 0
    for w, b, s in WIDTHS:
        T = kinds[(w[0], b)]
        for v in width_edges(b, s) + [random.Random(b).getrandbits(300) - 2**299 for _ in range(50)]:
            # the low 64 bits decide the result for every width up to 64
            assert wrap(v, b, s) == T(v & (2**64 - 1)).value, (w, v)
            n += 1
    assert wrap(300, 8, False) == 44 and wrap(200, 8, True) == -56 and wrap(-1, 64, False) == 2**64 - 1
    # the hand-written rows agree with the oracle where they overlap
    assert e_and(12, 10)[1] == 8 and e_shr(-8, 1)[1] == -4 and e_not(5)[1] == -6 and e_len(-256)[1] == 9 and e_bit(5, 2)[1] == 1
    assert (-1 << 3) >> 3 == -1 and ((-1) >> 100) == -1
    # the X004 boundary used above
    assert (1 << 999999).bit_length() == 1_000_000 and (3 << 999999).bit_length() == 1_000_001 and (-1 << 1000000).bit_length() == 1_000_001
    random_cases = [c for c in cases if c["name"].startswith("random batch")]
    assert len(random_cases) == 8 and all(c["src"].count("\nاطبع ") == 250 for c in random_cases)
    # every table program is long enough to be a real table and its want has one line per `اطبع`
    for c in cases:
        if c["group"] == "bits" and not c["stops"]:
            n_say = c["src"].count("اطبع ")
            n_want = len(c["want"]) if c["alts"] else c["want"].count("\n")
            assert n_say >= n_want, c["name"]
    print(f"(oracle cross-checked on {n} wraps)")


if __name__ == "__main__":
    M.main_guard(lambda: M.standard_main("البتات (5.1)", build_cases, self_check))
