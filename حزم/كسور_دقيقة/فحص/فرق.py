# -*- coding: utf-8 -*-
"""Differential test of the Nahj fractions library against fractions.Fraction.
Env: NAHJ = interpreter path, PACKS = directory that already holds the library."""
import math
import os
import random
import subprocess
import sys
import time
from collections import Counter
from decimal import Decimal
from fractions import Fraction as F
from pathlib import Path

SEED = 20261201
BATCH = 300
TIMEOUT = 60
NAHJ = os.environ["NAHJ"]
PACKS = Path(os.environ["PACKS"])
rng = random.Random(SEED)

passed, failed = Counter(), Counter()
mismatches = []


def record(cat, ok, detail=""):
    if ok:
        passed[cat] += 1
    else:
        failed[cat] += 1
        mismatches.append((cat, detail))


def run(name, lines):
    (PACKS / name).write_bytes(("استخدم كسور_دقيقة\n" + "\n".join(lines) + "\n").encode("utf-8"))
    try:
        p = subprocess.run([NAHJ, name], cwd=PACKS, capture_output=True, timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        return None, "", "TIMEOUT"
    return (p.returncode, p.stdout.decode("utf-8", "replace").replace("\r", ""),
            p.stderr.decode("utf-8", "replace").replace("\r", ""))


# ---------- source / expected formatting ----------
def I(n):
    return f"({n})" if n < 0 else str(n)


def K(x):
    """Nahj expression building fraction x (sometimes unreduced or with negative parts)."""
    p, q = x.numerator, x.denominator
    r = rng.random()
    if r < 0.15:
        m = rng.randint(2, 50)
        p, q = p * m, q * m
    elif r < 0.30:
        p, q = -p, -q
    return f"(كسر {I(p)} على {I(q)})"


def B(b):
    return "صح" if b else "خطأ"


def mixed(x):
    sign = "-" if x < 0 else ""
    w, r = divmod(abs(x.numerator), x.denominator)
    if r == 0:
        return f"{sign}{w}"
    if w == 0:
        return f"{sign}{r}/{x.denominator}"
    return f"{sign}{w} {r}/{x.denominator}"


def places(x, n):
    v = round(x * 10 ** n)  # half-even
    sign = "-" if v < 0 else ""
    s = str(abs(v)).rjust(n + 1, "0")
    return sign + (s if n == 0 else s[:-n] + "." + s[-n:])


# ---------- generators ----------
def big(lo=30, hi=200):
    d = rng.randint(lo, hi)
    return rng.randint(10 ** (d - 1), 10 ** d - 1) * rng.choice((1, -1))


def frac():
    k = rng.randrange(10)
    if k == 0:
        return F(0)
    if k == 1:
        return F(rng.randint(-1000, 1000))
    if k == 2:
        return F(big(), abs(big()))
    if k == 3:
        return F(big(), rng.randint(1, 99))
    if k == 4:
        return F(rng.randint(-3, 3), abs(big()))
    if k == 5:
        return F(rng.randint(-99, 99) * 2 + 1, 2)
    if k == 6:
        return F(rng.randint(-10 ** 12, 10 ** 12), 10 ** rng.randint(0, 15))
    return F(rng.randint(-200, 200), rng.randint(1, 60))


def nonzero():
    while True:
        x = frac()
        if x:
            return x


def second():
    """Second operand: fraction or integer. Returns (source, value)."""
    if rng.random() < 0.3:
        n = rng.choice((0, 1, -1, rng.randint(-1000, 1000), big()))
        return I(n), F(n)
    y = frac()
    return K(y), y


# case = (category, setup lines, print expression, expected text (may span lines))
cases = []


def add(cat, expr, expected, setup=()):
    cases.append((cat, list(setup), expr, expected))


def gen_basic():
    for _ in range(120):
        x = frac()
        add("create_ratio", f"(نص {K(x)})", str(x))
        n = rng.choice((0, -7, 12, big()))
        add("create_int", f"(نص (كسر {I(n)}))", str(n))
    for _ in range(80):
        a, b = frac(), nonzero()
        add("create_from_fractions", f"(نص (كسر {K(a)} على {K(b)}))", str(a / b))
        n = rng.choice((rng.randint(1, 50), -rng.randint(1, 50), big()))
        add("create_from_fractions", f"(نص (كسر {K(a)} على {I(n)}))", str(a / n))
        add("create_from_fractions", f"(نص (كسر {I(n)} على {K(b)}))", str(n / b))
    for i in range(120):
        x = frac()
        add("fields", f"(بسط ح{i}) و (مقام ح{i})", f"{x.numerator} {x.denominator}",
            [f"ليكن ح{i} = {K(x)}"])

    def digits(m):
        return "".join(rng.choice("0123456789") for _ in range(rng.randint(1, m)))

    for _ in range(300):
        kind = rng.randrange(3)
        sign = rng.choice(("", "-"))
        if kind == 0:
            s = sign + digits(rng.choice((3, 80)))
        elif kind == 1:
            q = digits(rng.choice((3, 60)))
            if int(q) == 0:
                q = "7"
            s = sign + digits(rng.choice((3, 60))) + "/" + q
        else:
            s = sign + digits(rng.choice((3, 40))) + "." + digits(rng.choice((3, 40)))
        want = str(F(s))
        cat = "create_text"
        if rng.random() < 0.3:
            s = s.translate(str.maketrans("0123456789", "٠١٢٣٤٥٦٧٨٩"))
            cat = "create_text_arabic_digits"
        add(cat, f'(نص (كسر "{s}"))', want)
    for s in ("3/4", "0.125", "-1.50", "5", "-0.000", "0/5", "6/8", "007", "-0"):
        add("create_text", f'(نص (كسر "{s}"))', str(F(s)))


def gen_arith():
    ops = (("زائد", "مع", lambda a, b: a + b), ("ناقص", "مع", lambda a, b: a - b),
           ("ضرب", "في", lambda a, b: a * b), ("قسمة", "على", lambda a, b: a / b))
    for _ in range(150):
        for name, prep, op in ops:
            x = frac()
            src, y = second()
            while name == "قسمة" and not y:
                src, y = second()
            add(name, f"(نص ({name} {K(x)} {prep} {src}))", str(op(x, y)))
    for _ in range(150):
        x = frac()
        small = abs(x.numerator) <= 10 ** 6 and x.denominator <= 10 ** 6
        n = rng.randint(-40, 60) if small else rng.randint(-6, 8)
        if not x:
            n = abs(n)
        add("أس", f"(نص (أس {K(x)} مع {I(n)}))", str(x ** n))
    for n in (0, 1, 5):
        add("أس", f"(نص (أس (كسر 0) مع {n}))", str(F(0) ** n))
    for _ in range(100):
        x, y = frac(), nonzero()
        add("سالب", f"(نص (سالب {K(x)}))", str(-x))
        add("مطلق", f"(نص (مطلق {K(x)}))", str(abs(x)))
        add("مقلوب", f"(نص (مقلوب {K(y)}))", str(1 / y))


def gen_compare():
    for _ in range(200):
        x = frac()
        r = rng.random()
        if r < 0.2:
            src, y = K(x), x
        elif r < 0.35:
            y = x + F(rng.choice((1, -1)), 10 ** rng.randint(20, 250))
            src = K(y)
        else:
            src, y = second()
        add("قارن", f"(قارن {K(x)} مع {src})", str((x > y) - (x < y)))
        add("أقل_من", f"(أقل_من {K(x)} مع {src})", B(x < y))
        add("أكبر_من", f"(أكبر_من {K(x)} مع {src})", B(x > y))
        z = x if rng.random() < 0.5 else y
        add("يساوي", f"({K(x)} يساوي {K(z)})", B(x == z))


def float_cases():
    """Fractions that stress correct rounding of عشري."""
    out = []
    for _ in range(100):
        m = rng.randrange(2 ** 52, 2 ** 53)
        e = rng.randint(-300, 300)
        half = F(2 * m + 1) * F(2) ** e  # exactly between two doubles
        eps = F(2) ** e / 10 ** 40
        out.append(rng.choice((1, -1)) * (half + rng.choice((0, eps, -eps))))
    for _ in range(40):  # subnormal range
        out.append(F(rng.randrange(1, 2 ** 20), 2 ** rng.choice((1074, 1075, 1076, 1080))))
        out.append(F(rng.randint(1, 10 ** 9), 10 ** rng.randint(300, 325)))
    top = F(sys.float_info.max)
    out += [F(0), top, -top, F(2 ** 53 + 1), F(2 ** 53 + 3), F(1, 3), F(-2, 3),
            F(1, 2 ** 1074), F(1, 2 ** 1075), F(3, 2 ** 1075), F(1, 10 ** 400),
            F(2 ** 54 - 1, 2), F(2 ** 54 - 1, 2 ** 1076)]
    for _ in range(150):
        out.append(F(big(1, 200), abs(big(1, 200))))
    return out


def gen_convert():
    for x in float_cases():
        v = x.numerator / x.denominator  # correctly rounded in CPython
        # printed through the exact binary value, so float formatting does not matter
        add("عشري", f"(نص (كسر (عشري {K(x)})))", str(F(v)))
    ties = [F(2 * i + 1, 2) for i in range(-6, 6)] + [F(big(30, 60) * 2 + 1, 2) for _ in range(20)]
    for x in ties + [frac() for _ in range(130)]:
        add("أرضية", f"(أرضية {K(x)})", str(math.floor(x)))
        add("سقف", f"(سقف {K(x)})", str(math.ceil(x)))
        add("صحيح", f"(صحيح {K(x)})", str(math.trunc(x)))
        add("تقريب", f"(تقريب {K(x)})", str(round(x)))
    for _ in range(300):
        n = rng.randint(-8, 12)
        if rng.random() < 0.5:  # exact tie at position n
            x = F(2 * rng.choice((rng.randint(-50, 50), big(30, 50))) + 1, 2) / F(10) ** n
        else:
            x = frac()
        want = round(x, n)
        if n == 0:
            add("تقريب_إلى_0", f"(تقريب {K(x)} إلى 0)", str(want))
        else:
            add("تقريب_إلى", f"(نص (تقريب {K(x)} إلى {I(n)}))", str(want))
    for x in ties:
        add("تقريب_إلى_0", f"(تقريب {K(x)} إلى 0)", str(round(x, 0)))
    for _ in range(250):
        x = frac()
        lim = rng.choice((1, 2, 3, rng.randint(1, 100), rng.randint(1, 10 ** 9), abs(big(30, 80))))
        add("أقرب", f"(نص (أقرب {K(x)} مع {lim}))", str(x.limit_denominator(lim)))
    for q in range(2, 13):  # small cases, including equidistant candidates
        for p in (-q - 1, -1, 1, q // 2, q + 1):
            x = F(p, q)
            for lim in (1, rng.randint(1, q - 1)):
                add("أقرب", f"(نص (أقرب {K(x)} مع {lim}))", str(x.limit_denominator(lim)))


def gen_display():
    fixed = [F(0), F(5), F(-5), F(3, 2), F(-3, 2), F(-1, 2), F(1, 2), F(-7, 7)]
    for x in fixed + [frac() for _ in range(200)]:
        add("نص", f"(نص {K(x)})", str(x))
        add("مختلط", f"(مختلط {K(x)})", mixed(x))
    for x in fixed + [F(-1, 1000), F(-1, 200), F(-3, 200), F(1, 200), F(999, 1000), F(-999, 1000)]:
        for n in (0, 1, 2, 3):
            add("منازل", f"(منازل {K(x)} مع {n})", places(x, n))
    for _ in range(250):
        n = rng.choice((0, 1, 2, 5, rng.randint(0, 60)))
        if rng.random() < 0.4:
            x = F(2 * rng.randint(-60, 60) + 1, 2 * 10 ** n)
        else:
            x = frac()
        add("منازل", f"(منازل {K(x)} مع {n})", places(x, n))


def float_literal(f):
    """Plain decimal literal that parses back to exactly f (no exponent notation)."""
    s = format(Decimal(f) if rng.random() < 0.5 else Decimal(repr(f)), "f")
    if "." not in s:
        s += ".0"
    assert float(s) == f
    return f"({s})" if s.startswith("-") else s


def gen_floats():
    vals = [0.0, 0.5, -0.5, 0.1, 1.0, -1.5, 1e-5, 1e16, 1e22, 1e23, 1e300, -1e300,
            sys.float_info.max, sys.float_info.min, 5e-324, -5e-324, 2.0 ** 53, 2.0 ** -1000]
    for _ in range(250):
        vals.append(math.ldexp(rng.randrange(2 ** 52, 2 ** 53), rng.randint(-1126, 971))
                    * rng.choice((1, -1)))
    for _ in range(100):
        vals.append(round(rng.uniform(-1000, 1000), rng.randint(0, 8)))
    for f in vals:
        add("create_float", f"(نص (كسر {float_literal(f)}))", str(F(f)))


def gen_lists():
    """Each element is printed on its own line, closed by a "." line."""
    for i in range(60):
        size = 0 if i == 0 else 1 if i == 1 else rng.randint(2, 40)
        xs = [frac() for _ in range(size)]
        if size > 3:
            xs[1] = xs[0]
        name, srt = f"ق{i}", f"م{i}"
        setup = [f"ليكن {name} = قائمة فارغة"] + [f"أضف {K(x)} إلى {name}" for x in xs]
        setup.append(f"ليكن {srt} = رتّب_كسور {name}")
        add("مجموع_كسور", f"(نص (مجموع_كسور {name}))", str(sum(xs, F(0))), setup)
        for cat, src, want in (("رتّب_كسور", srt, sorted(xs)), ("رتّب_keeps_original", name, xs)):
            add(cat, '"."', "\n".join([str(x) for x in want] + ["."]),
                [f"لكل ع في {src}", "    اطبع (نص ع)"])


# ---------- runners ----------
def run_cases(group, items):
    """Run in batches; if a program stops, record that case and resume after it.
    The program prints marker "#i" after the setup of case i, then its value."""
    start, batch_no, crashes = 0, 0, 0
    while start < len(items):
        chunk = items[start:start + BATCH]
        lines = []
        for i, (_, setup, expr, _) in enumerate(chunk):
            lines += setup + [f'اطبع "#{i}"', f"اطبع {expr}"]
        lines.append('اطبع "#end"')
        rc, out, err = run(f"t_{group}_{batch_no}.nahj", lines)
        batch_no += 1
        blocks, cur = {}, None
        for line in out.split("\n"):
            if line.startswith("#"):
                cur = line[1:]
                blocks[cur] = []
            elif cur is not None and line != "":
                blocks[cur].append(line)
        done = 0
        for i, (cat, _, expr, want) in enumerate(chunk):
            complete = str(i + 1) in blocks or (i == len(chunk) - 1 and "end" in blocks)
            if str(i) not in blocks or not complete:
                break
            got = "\n".join(blocks[str(i)])
            record(cat, got == want,
                   f"{expr[:300]}\n      want {want[:200]}\n      got  {got[:200]}")
            done += 1
        if done < len(chunk):
            cat, _, expr, want = chunk[done]
            record(cat, False, f"program stopped (rc={rc}) at {expr[:300]}\n      want {want[:200]}\n"
                               f"      output: {(out[-300:] + err[:600]).strip()}")
            done += 1
            crashes += 1
            if crashes >= 8:
                for c in items[start + done:]:
                    record(c[0], False, "not run (too many crashes)")
                return
        start += done


def run_list_cases():
    """Lists need setup that prints (loops), so compare one program's output sequentially."""
    lines = []
    for _, setup, expr, _ in cases:
        lines += setup + [f"اطبع {expr}"]
    rc, out, err = run("t_lists.nahj", lines)
    got, pos = out.split("\n"), 0
    for cat, _, _, want in cases:
        want = want.split("\n")
        part = got[pos:pos + len(want)]
        record(cat, part == want, f"want {want[:6]} got {part[:6]} rc={rc} {err[:400]}")
        pos += len(want)
    record("list_program_exit", rc == 0, f"rc={rc} {err[:400]}")


HALF = "(كسر 1 على 2)"
ERRORS = [("zero_den", s) for s in (
    "(كسر 1 على 0)", "(كسر 0 على 0)", f"(كسر {HALF} على (كسر 0))", f"(كسر {HALF} على 0)",
    '(كسر "1/0")', '(كسر "0/0")', '(كسر "١/٠")')]
ERRORS += [("div_zero", s) for s in (
    f"(قسمة {HALF} على (كسر 0))", f"(قسمة {HALF} على 0)", "(قسمة (كسر 0) على 0)")]
ERRORS += [("inverse_zero", s) for s in ("(مقلوب (كسر 0))", "(أس (كسر 0) مع (-1))")]
ERRORS += [("float_mix", f"({fn} {HALF} {prep} {v})")
           for fn, prep in (("زائد", "مع"), ("ناقص", "مع"), ("ضرب", "في"), ("قسمة", "على"))
           for v in ("0.5", "2.0")]
ERRORS += [("bad_exponent", s) for s in (
    "(أس (كسر 2) مع 0.5)", "(أس (كسر 2) مع 2.0)", f"(أس (كسر 4) مع {HALF})")]
ERRORS += [("bad_text", f'(كسر "{s}")') for s in (
    "abc", "", "1/2/3", "1.2.3", "--1", "1/", "/2", "-", ".", "1,5", "1 2", "1.5/2",
    "1/2.5", "12a", "1e", "٣/", "نص")]


def run_errors():
    for i, (cat, expr) in enumerate(ERRORS):
        rc, out, err = run(f"t_err_{i}.nahj", [f"اطبع (نص {expr})"])
        text = out + "\n" + err
        ok = rc not in (None, 0) and any(
            l.startswith("خطأ كسور:") and len(l.strip()) > len("خطأ كسور:") + 3
            for l in text.split("\n"))
        record("error_" + cat, ok, f"اطبع (نص {expr})\n      rc={rc} output: {text.strip()[:300]}")


def main():
    global cases
    t0 = time.time()
    for group, gen in (("basic", gen_basic), ("arith", gen_arith), ("compare", gen_compare),
                       ("convert", gen_convert), ("display", gen_display), ("floats", gen_floats)):
        cases = []
        gen()
        rng.shuffle(cases)
        run_cases(group, cases)
    cases = []
    gen_lists()
    run_list_cases()
    run_errors()

    for cat in sorted(set(passed) | set(failed)):
        print(f"{cat:28} pass {passed[cat]:5}  fail {failed[cat]:4}")
    print(f"TOTAL pass {sum(passed.values())}  fail {sum(failed.values())}  "
          f"seed {SEED}  time {time.time() - t0:.1f}s")
    shown = Counter()
    for cat, detail in mismatches:
        if shown[cat] < 2 and sum(shown.values()) < 20:
            shown[cat] += 1
            print(f"- [{cat}] {detail}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()
