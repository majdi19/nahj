#!/usr/bin/env python3
"""يفحص «أعداد_كبيرة.nahj» و«عشرية.nahj» (على lang0 ببدائل_أعداد) مقابل «مكتبة_التشغيل.py».

  NAHJ_EXE=... python فحص_أعداد.py [عدد_الحالات] [بذرة]
"""
import math
import os
import random
import struct
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
from مكتبة_التشغيل import _ff, _fdiv, _mod, _round, _add, _sub, _mul, _div, _pow, _neg, _cmp, _Stop  # noqa: E402

EXE = os.environ["NAHJ_EXE"]
CORE = "".join(open(os.path.join(HERE, n), encoding="utf-8-sig").read() + "\n" for n in ("بدائل_أعداد.nahj", "أعداد_كبيرة.nahj", "عشرية.nahj", "توزيع_أعداد.nahj"))
SHOW = """
عرّف نص_بايتات ب
    ليكن ر = ""
    لكل بايت في ب
        ر = "{ر}{بايت} "
    أرجع ر
"""


def big(n):
    s = str(abs(n))
    return f"(كبير_من_بايتات (قائمة {' و '.join(str(ord(c)) for c in s)}) مع ({-1 if n < 0 else 1}) مع 0 مع {len(s)})" if len(s) > 1 else f"(كبير_من_صحيح ({n}))"


def flt(f):
    hi, lo = struct.unpack(">II", struct.pack(">d", f))
    return f"(خام_من_نصفين {hi} مع {lo})"


def codes(b):
    return "".join(f"{x} " for x in b)


def rand_int(r):
    k = r.choice([1, 3, 6, 10, 19, 40, 90])
    n = r.randrange(0, 10 ** k)
    if r.random() < 0.15:
        n = r.choice([0, 1, 9999, 10000, 10001, 2 ** 31, 2 ** 63, 2 ** 64, 10 ** 20 - 1])
    return -n if r.random() < 0.45 else n


def rand_float(r):
    p = r.random()
    if p < 0.2:
        return r.choice([0.0, -0.0, 1.0, -1.5, 0.1, 0.2, 0.1 + 0.2, 1 / 3, 100.0, 1e22, 1e23, 5e-324, 2.2250738585072014e-308, 1.7976931348623157e308,
                         4503599627370496.0, 9007199254740993.0, 2.5, -2.5, 123456.789, 1e-7, 1e16, math.inf, -math.inf, math.nan])
    if p < 0.6:
        return round(r.uniform(-1000, 1000), r.randrange(0, 6))
    while True:
        f = struct.unpack(">d", r.getrandbits(64).to_bytes(8, "big"))[0]
        if f == f and abs(f) != math.inf and (p > 0.95 or 1e-30 < abs(f) < 1e30):
            return f


def number(r):
    """(Nahj expression of a canonical number, Python value)"""
    if r.random() < 0.35:
        f = rand_float(r)
        return flt(f), f
    n = rand_int(r)
    if r.random() < 0.2:
        n = r.choice([2 ** 30 - 1, -(2 ** 30), 2 ** 30, 2 ** 63 - 1, -(2 ** 63), 2 ** 63, 2 ** 53 + 1, 0, 1, -1])
    if -(2 ** 63) <= n < 2 ** 63:
        return f"({n})" if n > -(2 ** 63) else "(-9223372036854775807 - 1)", n
    return big(n), n


SHOW_NUM = '''
عرّف اعرض_رقم ق
    ليكن ن = خام_نوع ق
    إذا ن == 3 فأرجع "ع " + (نص_بايتات (عشري_لبايتات ق))
    إذا ن == 2 فأرجع "ص " + (نص_بايتات (كبير_لبايتات ق))
    أرجع "ص " + (نص_بايتات (كبير_لبايتات (كبير_من_صحيح ق)))
'''


def shown(v):
    return ("ع " if isinstance(v, float) else "ص ") + codes((_ff(v) if isinstance(v, float) else str(v)).encode())


def dispatch_case(r):
    (ea, a), (eb, b) = number(r), number(r)
    name, f = r.choice([("رقم_جمع", _add), ("رقم_طرح", _sub), ("رقم_ضرب", _mul), ("رقم_قسمة", _div), ("رقم_قسمة_صحيحة", _fdiv),
                        ("رقم_باقي", _mod), ("رقم_أس", _pow), ("رقم_سالب", _neg), ("رقم_قارن", _cmp)])
    if name == "رقم_أس":
        eb, b = (f"({r.randrange(-6, 40)})", None)
        b = int(eb[1:-1])
        if isinstance(a, float):
            a, ea = 7, "(7)"
        if b < 0 and a == 0:
            b, eb = 2, "(2)"
        if b < 0 and abs(a) > 10 ** 20:
            a, ea = -3, "(-3)"
    if name == "رقم_سالب":
        return f"اعرض_رقم (رقم_سالب {ea})", shown(-a)
    if name == "رقم_قارن":
        if r.random() < 0.3 and not isinstance(a, float):
            b = float(a)
            eb = flt(b)
        o = _cmp(a, b)
        return f"\"{{رقم_قارن {ea} مع {eb}}}\"", str(2 if o is None else o)
    try:
        v = f(a, b)
    except (_Stop, OverflowError, ZeroDivisionError):
        return f"اعرض_رقم (رقم_جمع {ea} مع (0))", shown(a + 0)
    # the stub of the host's pow is the engine's `^`: only the exact cases are compared
    if name == "رقم_أس" and isinstance(v, float):
        return f"\"{{1}}\"", "1"
    return f"اعرض_رقم ({name} {ea} مع {eb})", shown(v)


def case(r):
    """(Nahj expression printing a line, expected line)"""
    k = r.randrange(24)
    if k >= 14:
        return dispatch_case(r)
    a, b = rand_int(r), rand_int(r)
    if k == 0:
        op, f = r.choice([("كبير_جمع", lambda: a + b), ("كبير_طرح", lambda: a - b), ("كبير_ضرب", lambda: a * b)])
        return f"نص_بايتات (كبير_لبايتات ({op} {big(a)} مع {big(b)}))", codes(str(f()).encode())
    if k == 1:
        b = b or 7
        op, v = r.choice([("كبير_خارج", a // b), ("كبير_باقي", a % b)])
        return f"نص_بايتات (كبير_لبايتات ({op} {big(a)} مع {big(b)}))", codes(str(v).encode())
    if k == 2:
        a, n = r.randrange(-30, 31), r.randrange(0, 60)
        return f"نص_بايتات (كبير_لبايتات (كبير_أس {big(a)} مع {n}))", codes(str(a ** n).encode())
    if k == 3:
        if r.random() < 0.2:
            b = a
        return f"\"{{كبير_قارن {big(a)} مع {big(b)}}}\"", str((a > b) - (a < b))
    if k in (4, 5, 6):
        x = rand_float(r)
        return f"نص_بايتات (عشري_لبايتات {flt(x)})", codes(_ff(x).encode())
    if k == 7:
        x, y = rand_float(r), rand_float(r) or 3.0
        op, v = r.choice([("عشري_قسمة_صحيحة", _fdiv), ("عشري_باقي", _mod)])
        return f"نص_بايتات (عشري_لبايتات ({op} {flt(x)} مع {flt(y)}))", codes(_ff(v(x, y)).encode())
    if k == 8:
        x = rand_float(r)
        want = x if x != x or abs(x) == math.inf else float(_round(x)) if abs(x) < 1e300 else x
        if want == 0 and math.copysign(1, x) < 0:
            want = -0.0
        return f"نص_بايتات (عشري_لبايتات (عشري_قرّب {flt(x)}))", codes(_ff(want).encode())
    if k == 9:
        x = rand_float(r)
        if x != x or abs(x) == math.inf:
            x = -7.9
        return f"نص_بايتات (كبير_لبايتات (عشري_لكبير {flt(x)}))", codes(str(int(x)).encode())
    if k in (10, 11):
        if r.random() < 0.4:
            a = r.choice([2 ** 53 + 1, 2 ** 53 + 3, 2 ** 54 + 2, 2 ** 64 - 1, -(2 ** 53 + 1), 10 ** 40, 2 ** 70 + 2 ** 17, 2 ** 70 + 2 ** 17 + 1])
        return f"نص_بايتات (عشري_لبايتات (كبير_لعشري {big(a)}))", codes(_ff(float(a)).encode())
    if k == 12:
        n = r.choice([0, 1, -1, 2 ** 63 - 1, -(2 ** 63), r.randrange(-10 ** 18, 10 ** 18)])
        return f"نص_بايتات (كبير_لبايتات (كبير_من_صحيح ({n if n > -(2**63) else '-9223372036854775807 - 1'})))", codes(str(n).encode())
    return f"\"{{كبير_بتات {big(a)}}}\"", str(abs(a).bit_length())


def main():
    total = int(sys.argv[1]) if len(sys.argv) > 1 else 600
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    r = random.Random(seed)
    cases = [case(r) for _ in range(total)]
    bad = done = 0
    for start in range(0, total, 100):
        part = cases[start:start + 100]
        src = CORE + SHOW + SHOW_NUM + "".join(f"اطبع {e}\n" for e, _ in part)
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "ف.nahj")
            open(p, "w", encoding="utf-8").write(src)
            out = subprocess.run([EXE, p], capture_output=True, timeout=300)
        lines = out.stdout.decode("utf-8", "replace").replace("\r", "").split("\n")
        if out.returncode != 0:
            print("المحرك وقف:", out.stderr.decode("utf-8", "replace")[:700])
        for i, (e, want) in enumerate(part):
            got = lines[i] if i < len(lines) else "<ما في سطر>"
            done += 1
            if got != want:
                bad += 1
                if bad <= 8:
                    print("فشل:", e[:200], "\n  المطلوب:", want[:200], "\n  الناتج :", got[:200])
        if out.returncode != 0:
            break
    print(f"النتيجة: {done - bad}/{done} (بذرة {seed})")
    sys.exit(1 if bad or done < total else 0)


main()
