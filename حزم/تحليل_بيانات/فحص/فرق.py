# -*- coding: utf-8 -*-
"""فحص «صندوق أسود» لحزمة تحليل_بيانات من الواجهة المكتوبة فقط.

المرجع: statistics وfractions (دقيق). الرسوم بتنقرا بـxml.etree وبتنفحص هندسيًا.
Env: NAHJ = المفسّر، PACKS = مجلد فيه الحزمة."""
import math
import os
import random
import re
import statistics
import subprocess
import sys
import time
import xml.etree.ElementTree as ET
from collections import Counter
from decimal import Decimal
from fractions import Fraction as F
from pathlib import Path

NAHJ = os.environ.get("NAHJ", "")
PACKS = Path(os.environ.get("PACKS", "."))
PREFIX = "خطأ بيانات:"
HEADER = "استخدم تحليل_بيانات"
SVG = "{http://www.w3.org/2000/svg}"
DEADLINE = 225
START = time.time()
EPS = 2.0 ** -52
INF = "((10.0 ^ 308) * 10.0)"
NINF = "(0.0 - ((10.0 ^ 308) * 10.0))"
STATS = ("وسط", "وسيط", "تباين", "انحراف", "تباين_المجتمع", "انحراف_المجتمع")

passed, failed = Counter(), Counter()
mismatches = []


def record(cat, ok, detail=""):
    if ok:
        passed[cat] += 1
    else:
        failed[cat] += 1
        mismatches.append((cat, detail))


def run(name, lines, timeout=60):
    (PACKS / name).write_bytes(("\n".join(lines) + "\n").encode("utf-8"))
    try:
        p = subprocess.run([NAHJ, name], cwd=PACKS, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return None, "", "TIMEOUT"
    return (p.returncode, p.stdout.decode("utf-8", "replace").replace("\r", ""),
            p.stderr.decode("utf-8", "replace").replace("\r", ""))


class Case:
    def __init__(self, cats, setup, exprs, verify, desc):
        self.cats, self.setup, self.exprs, self.verify, self.desc = cats, setup, exprs, verify, desc


def run_cases(group, items, batch=100):
    start, number, crashes = 0, 0, 0
    while start < len(items):
        if time.time() - START > DEADLINE:
            for c in items[start:]:
                for cat in c.cats:
                    record(cat, False, "not run: file deadline reached")
            return
        chunk = items[start:start + batch]
        lines = [HEADER]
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
                oks, why = c.verify(got), ""
            except Exception as e:
                oks, why = [False] * len(c.cats), f" <{type(e).__name__}: {e}>"
            for cat, ok in zip(c.cats, oks):
                record(cat, ok, f"{c.desc[:600]}\n      got {str(got)[:400]}{why}")
            done += 1
        if done < len(chunk):
            c = chunk[done]
            for cat in c.cats:
                record(cat, False, f"program stopped (rc={rc}) at {c.desc[:600]}\n      "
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
def lit(x):
    if isinstance(x, int):
        s = str(x)
    else:
        s = format(Decimal(repr(x)), "f")
        if "." not in s:
            s += ".0"
    return f"({s})" if s.startswith("-") else s


def lst(items):
    return "(قائمة " + " و ".join(items) + ")" if items else "(قائمة فارغة)"


def nums(xs):
    return lst([lit(x) for x in xs])


def text(s):
    for a, b in (("\\", "\\\\"), ('"', '\\"'), ("{", "\\{"), ("}", "\\}")):
        s = s.replace(a, b)
    return f'"{s}"'


def num(s):
    if not re.fullmatch(r"-?\d+(\.\d+)?", s):
        raise ValueError(f"not a number: {s!r}")
    return float(s)


# ---------- generators ----------
def data(rng, n, style=None):
    style = style or rng.choice(("int", "int", "float", "float", "mixed", "ties", "shifted", "wide", "bigint"))
    if style == "int":
        return [rng.randint(-100, 100) for _ in range(n)]
    if style == "float":
        return [round(rng.uniform(-1000, 1000), 4) for _ in range(n)]
    if style == "mixed":
        return [rng.randint(-50, 50) if rng.random() < 0.5 else round(rng.uniform(-50, 50), 3) for _ in range(n)]
    if style == "ties":
        pool = [rng.randint(-3, 3) for _ in range(3)]
        return [rng.choice(pool) for _ in range(n)]
    if style == "shifted":  # قانون المربعات الساذج بيضيّع الدقة هون
        base = rng.choice((10 ** 9, -10 ** 9, 10 ** 8))
        return [float(base) + round(rng.uniform(0, 10), 3) for _ in range(n)]
    if style == "wide":
        return [round(rng.uniform(-1, 1) * 10 ** rng.randint(-4, 9), 6) for _ in range(n)]
    return [rng.randint(-10 ** 12, 10 ** 12) for _ in range(n)]


# ---------- إحصاءات ----------
def references(xs):
    fx = [F(x) for x in xs]
    n = len(fx)
    mean = sum(fx) / n
    ss = sum((x - mean) ** 2 for x in fx)
    srt = sorted(xs)
    median = srt[n // 2] if n % 2 else (F(srt[n // 2 - 1]) + F(srt[n // 2])) / 2
    out = {"وسط": float(mean), "وسيط": median, "تباين_المجتمع": float(ss / n),
           "انحراف_المجتمع": math.sqrt(ss / n)}
    if n > 1:
        out["تباين"] = float(ss / (n - 1))
        out["انحراف"] = math.sqrt(ss / (n - 1))
    return out


def stat_ok(name, line, xs, want):
    n = len(xs)
    big = max(abs(float(x)) for x in xs)
    got = num(line)
    if name == "وسط":
        return "." in line and abs(got - want) <= 4 * n * EPS * big + 1e-300
    if name == "وسيط":
        if n % 2:
            kinds = {isinstance(x, float) for x in xs if x == want}
            kind_ok = len(kinds) > 1 or ("." in line) == kinds.pop()
            return got == float(want) and kind_ok
        return "." in line and abs(got - float(want)) <= 2 * EPS * big
    rms = math.sqrt(sum(float(x) ** 2 for x in xs) / n)
    floor = 4 * n * EPS * big
    var = want if name.startswith("تباين") else want * want
    if var == 0:
        return 0 <= got <= (floor ** 2 if name.startswith("تباين") else floor)
    rel = 1e-10 + 4 * n * EPS * rms / math.sqrt(var)
    if not name.startswith("تباين"):
        rel /= 2
    return abs(got - want) <= rel * want


def stat_case(i, xs, names, keep=False):
    ref = references(xs)
    q = f"ق{i}"
    exprs = [f"({name} {q})" for name in names] + ([q] if keep else [])

    def verify(got):
        oks = [stat_ok(name, line, xs, ref[name]) for name, line in zip(names, got)]
        if keep:
            parts = got[len(names)].strip("[]").split("، ")
            oks.append([num(p) for p in parts] == [float(x) for x in xs])
        return oks

    return Case(list(names) + (["القائمة ما بتتغيّر"] if keep else []),
                [f"ليكن {q} = {nums(xs)}"], exprs, verify, f"{q} = {xs[:30]} (n={len(xs)}) want {ref}")


def gen_stats(rng):
    cases = []
    for i in range(1150):
        r = rng.random()
        n = 2 if r < 0.08 else 3 if r < 0.14 else rng.randint(4, 40) if r < 0.98 else rng.randint(200, 800)
        cases.append(stat_case(i, data(rng, n), STATS, keep=i % 10 == 0))
    one = ("وسط", "وسيط", "تباين_المجتمع", "انحراف_المجتمع")
    for j, v in enumerate((0, 5, -7, 2.5, -0.5, 10 ** 12)):
        cases.append(stat_case(2000 + j, [v], one))
    fixed = ([2, 2], [1, 2], [1.0, 3.0], [0.1, 0.1, 0.1], [7] * 50, [3, 1, 2], [3.0, 1.0, 2.0], [4, 1, 3, 2])
    for j, xs in enumerate(fixed):
        cases.append(stat_case(3000 + j, xs, STATS, keep=True))
    return cases


# ---------- انحدار ----------
def regression_ref(xs, ys):
    fx, fy = [F(x) for x in xs], [F(y) for y in ys]
    n = len(fx)
    mx, my = sum(fx) / n, sum(fy) / n
    sxx = sum((x - mx) ** 2 for x in fx)
    syy = sum((y - my) ** 2 for y in fy)
    sxy = sum((x - mx) * (y - my) for x, y in zip(fx, fy))
    m = sxy / sxx
    c = my - m * mx
    r = None
    if syy:
        r = math.copysign(math.sqrt(sxy * sxy / (sxx * syy)), sxy)
    return m, c, r, mx, my, math.sqrt(sxx / n), math.sqrt(syy / n)


def regression_data(rng):
    n = 2 if rng.random() < 0.08 else rng.randint(3, 40)
    ints = rng.random() < 0.4
    spread = rng.choice((1, 10, 100, 10 ** 4))
    offset = rng.choice((0, 0, spread, -spread, 100 * spread))
    while True:
        if ints:
            xs = [offset + rng.randint(-10 * spread, 10 * spread) for _ in range(n)]
        else:
            xs = [round(offset + rng.uniform(-spread, spread), 5) for _ in range(n)]
        if max(xs) - min(xs) >= spread / 10:
            break
    kind = rng.choice(("noisy", "noisy", "noisy", "line", "random", "consty"))
    slope, c = rng.randint(-9, 9), rng.randint(-50, 50)
    if kind == "line":
        ys = [slope * x + c for x in xs]
    elif kind == "noisy":
        ys = [round(slope * x + c + rng.uniform(-spread, spread), 4) for x in xs]
    elif kind == "random":
        ys = data(rng, n, rng.choice(("int", "float", "mixed")))
    else:
        v = rng.choice((0, 5, -3, 2.5))
        ys = [v] * n
    if len(set(ys)) == 1:
        kind = "consty"
    elif kind == "consty":
        kind = "noisy"
    return xs, ys, kind


def gen_regression(rng):
    cases = []
    for i in range(1250):
        xs, ys, kind = regression_data(rng)
        m, c, r, mx, my, sx, sy = regression_ref(xs, ys)
        x0 = rng.choice((rng.randint(-100, 100), round(rng.uniform(-1000, 1000), 3), xs[0]))
        pred = float(m * F(x0) + c)
        big_y = max(abs(float(y)) for y in ys)
        mf, cf = float(m), float(c)
        t_m = 1e-9 * (abs(mf) + sy / sx) + 1e-12 * big_y / sx + 1e-300
        t_c = 1e-9 * (abs(float(my)) + abs(mf * float(mx)) + sy + abs(mf) * sx) + 1e-12 * big_y + 1e-300
        t_p = t_c + t_m * (abs(float(x0)) + abs(float(mx)))
        setup = [f"ليكن س{i} = {nums(xs)}", f"ليكن ص{i} = {nums(ys)}", f"ليكن خط{i} = انحدار س{i} مع ص{i}"]
        cats = ["انحدار: ميل", "انحدار: تقاطع", "انحدار: توقع"]
        exprs = [f"(ميل خط{i})", f"(تقاطع خط{i})", f"(توقع خط{i} مع {lit(x0)})"]
        wants = [(mf, t_m), (cf, t_c), (pred, t_p)]
        if r is not None:
            cats.append("انحدار: ارتباط")
            exprs.append(f"(ارتباط خط{i})")
            wants.append((r, 1e-9))
        if r is not None and not isinstance(x0, str):
            # تأكيد إن المرجع نفسه متل statistics
            s = statistics.linear_regression(xs, ys)
            assert abs(s.slope - mf) <= 1e-6 * (abs(mf) + sy / sx), (xs, ys)
            assert abs(statistics.correlation(xs, ys) - r) <= 1e-6, (xs, ys)

        def verify(got, wants=wants):
            return [abs(num(line) - w) <= t for line, (w, t) in zip(got, wants)] if len(got) == len(wants) \
                else [False] * len(wants)

        cases.append(Case(cats, setup, exprs, verify,
                          f"{kind} x={xs[:20]} y={ys[:20]} x0={x0} want {wants}"))
    return cases


# ---------- الرسوم ----------
NASTY = ['a & b', '<عنوان>', 'قال "مرحبا"', 'x<y>z&"w"', "&amp; &lt;", "1 > 0 && 0 < 1", "</text><rect/>",
         "{أقواس}", "فاصلة، ونقطة.", "it's", "رسم بسيط", "a\\b", "]]>", "<!-- لا -->"]


def load_svg(name):
    root = ET.fromstring((PACKS / name).read_bytes())
    if root.tag != SVG + "svg":
        raise ValueError(f"root is {root.tag}")
    if root.get("viewBox", "").split() != ["0", "0", "640", "400"]:
        raise ValueError(f"viewBox={root.get('viewBox')!r}")
    transformed = set()
    for el in root.iter():
        if el.get("transform"):
            transformed.update(el.iter())
    texts = [("".join(t.itertext()).strip(), t, t in transformed) for t in root.iter(SVG + "text")]
    return root, texts, transformed


def inside(x, y):
    return -0.01 <= x <= 640.01 and -0.01 <= y <= 400.01


def linear(values, coords, sign, tol=0.75):
    """coords = a*values + b مع إشارة a المطلوبة."""
    if len(values) != len(coords):
        return False
    vals = [F(v) for v in values]
    if len(set(vals)) == 1:
        return max(coords) - min(coords) <= tol
    mv, mc = sum(vals) / len(vals), sum(coords) / len(coords)
    dv = [float(v - mv) for v in vals]
    a = sum(d * (c - mc) for d, c in zip(dv, coords)) / sum(d * d for d in dv)
    return (a * sign > 0 and max(coords) - min(coords) > 1
            and all(abs(mc + a * d - c) <= tol for d, c in zip(dv, coords)))


def has_title(texts, title):
    return title is None or any(t == title.strip() for t, _, _ in texts)


def check_line(name, xs, ys, title):
    """-> قائمة أوصاف الأخطاء (فاضية = سليم)."""
    root, texts, transformed = load_svg(name)
    bad = []
    lines = list(root.iter(SVG + "polyline"))
    if len(lines) != 1:
        return [f"polylines={len(lines)}"]
    values = [float(v) for v in re.findall(r"-?\d+(?:\.\d+)?(?:[eE]-?\d+)?", lines[0].get("points", ""))]
    pts = list(zip(values[::2], values[1::2]))
    if len(values) != 2 * len(xs):
        return [f"points={len(values) / 2} want {len(xs)}"]
    circles = [(float(c.get("cx")), float(c.get("cy"))) for c in root.iter(SVG + "circle")]
    if len(circles) != len(xs):
        bad.append(f"circles={len(circles)} want {len(xs)}")
    elif any(abs(a - c) > 0.75 or abs(b - d) > 0.75 for (a, b), (c, d) in zip(pts, circles)):
        bad.append("circles do not match polyline points in order")
    if lines[0] in transformed or any(c in transformed for c in root.iter(SVG + "circle")):
        bad.append("points are under a transform (cannot verify)")
    if not all(inside(*p) for p in pts + circles):
        bad.append("point outside viewBox")
    if not linear(xs, [p[0] for p in pts], +1):
        bad.append(f"x mapping not linear increasing: {[p[0] for p in pts][:8]}")
    if not linear(ys, [p[1] for p in pts], -1):
        bad.append(f"y mapping not linear (bigger = higher): {[p[1] for p in pts][:8]}")
    if not has_title(texts, title):
        bad.append(f"title {title!r} not in texts {[t for t, _, _ in texts][:8]}")
    return bad


def check_bars(name, names, values, title):
    root, texts, transformed = load_svg(name)
    rects = [r for r in root.iter(SVG + "rect") if r.get("class") == "عمود"]
    if len(rects) != len(values):
        return [f"bars={len(rects)} want {len(values)}"]
    bad = []
    boxes = [tuple(float(r.get(k, "0")) for k in ("x", "y", "width", "height")) for r in rects]
    if any(r in transformed for r in rects):
        bad.append("bars are under a transform (cannot verify)")
    if any(w <= 0 or h < 0 for _, _, w, h in boxes):
        bad.append("non-positive width or negative height")
    if not all(inside(x, y) and inside(x + w, y + h) for x, y, w, h in boxes):
        bad.append(f"bar outside viewBox {boxes[:5]}")
    if any(b[0] <= a[0] for a, b in zip(boxes, boxes[1:])):
        bad.append("bars not left to right")
    mags = [abs(float(v)) for v in values]
    heights = [b[3] for b in boxes]
    top = max(mags)
    if top == 0:
        if max(heights) > 1.01:
            bad.append(f"all values zero but heights {heights[:5]}")
    else:
        unit = [m / top for m in mags]
        k = sum(h * u for h, u in zip(heights, unit)) / sum(u * u for u in unit)
        if k <= 1 or any(abs(h - k * u) > 0.75 for h, u in zip(heights, unit)):
            bad.append(f"heights not proportional: {heights[:8]} for {values[:8]}")
    # خط صفر واحد: الموجب بينتهي عنده، والسالب بيبدا منه
    bases = [y + h if v > 0 else y for (x, y, w, h), v in zip(boxes, values) if v != 0]
    if bases and max(bases) - min(bases) > 1.0:
        bad.append(f"no common zero line: {[round(b, 2) for b in bases][:8]}")
    for (x, y, w, h), label in zip(boxes, names):
        want = str(label).strip()
        found = [(t, moved) for s, t, moved in texts if s == want]
        if not found:
            bad.append(f"name {want!r} missing")
            break

        def under(t, moved):
            if moved or t.get("x") is None or t.get("y") is None:
                return True
            return x - w - 2 <= float(t.get("x")) <= x + 2 * w + 2 and float(t.get("y")) >= y + h - 1

        if not any(under(t, moved) for t, moved in found):
            bad.append(f"name {want!r} not under its bar x={x} w={w} bottom={y + h}: "
                       f"{[(t.get('x'), t.get('y')) for t, _ in found][:3]}")
            break
    if not all(inside(float(t.get("x")), float(t.get("y"))) for _, t, moved in texts
               if not moved and t.get("x", "").replace(".", "").replace("-", "").isdigit()
               and t.get("y", "").replace(".", "").replace("-", "").isdigit()):
        bad.append("text anchor outside viewBox")
    if not has_title(texts, title):
        bad.append(f"title {title!r} not in texts {[t for t, _, _ in texts][:8]}")
    return bad


def chart_values(rng, n):
    kind = rng.choice(("int", "float", "neg", "mixedsign", "const", "zero", "large", "small"))
    if kind == "int":
        return [rng.randint(1, 100) for _ in range(n)]
    if kind == "float":
        return [round(rng.uniform(0, 50), 3) for _ in range(n)]
    if kind == "neg":
        return [-rng.randint(1, 100) for _ in range(n)]
    if kind == "mixedsign":
        return [round(rng.uniform(-100, 100), 2) for _ in range(n)]
    if kind == "const":
        return [rng.choice((5, -2.5, 100))] * n
    if kind == "zero":
        return [0] * n
    if kind == "large":
        return [rng.randint(-10 ** 9, 10 ** 9) for _ in range(n)]
    return [round(rng.uniform(-0.001, 0.001), 7) for _ in range(n)]


def chart_case(cat, file, setup, call, checker):
    def verify(got):
        bad = checker()
        if bad:
            raise ValueError("; ".join(bad))
        return [True]

    return Case([cat], setup + [f'اكتب {call} في "{file}"'], ['"تم"'], verify, f"{' ؛ '.join(setup)[:300]} ؛ {call[:200]}")


def line_case(i, xs, ys, title, cat="رسم_خط"):
    file = f"خط{i}.svg"
    tail = "" if title is None else f" مع {text(title)}"
    return chart_case(cat, file, [f"ليكن س{i} = {nums(xs)}", f"ليكن ص{i} = {nums(ys)}"],
                      f"(رسم_خط س{i} مع ص{i}{tail})", lambda: check_line(file, xs, ys, title))


def bar_case(i, names, values, title, cat="رسم_أعمدة"):
    file = f"أعمدة{i}.svg"
    tail = "" if title is None else f" مع {text(title)}"
    literal = lst([text(n) if isinstance(n, str) else lit(n) for n in names])
    return chart_case(cat, file, [f"ليكن أسماء{i} = {literal}", f"ليكن قيم_ر{i} = {nums(values)}"],
                      f"(رسم_أعمدة أسماء{i} مع قيم_ر{i}{tail})", lambda: check_bars(file, names, values, title))


def gen_charts(rng):
    cases = []
    for i in range(200):
        n = 1 if i % 25 == 0 else 2 if i % 25 == 1 else rng.randint(3, 40)
        xs = chart_values(rng, n)
        if rng.random() < 0.6:
            xs = sorted(set(rng.randint(-500, 500) for _ in range(n)))
            n = len(xs)
        ys = chart_values(rng, n)
        title = None if i % 7 == 0 else NASTY[i % len(NASTY)]
        cases.append(line_case(i, xs, ys, title))
    for i in range(200):
        n = 1 if i % 25 == 0 else 2 if i % 25 == 1 else rng.randint(3, 30)
        values = chart_values(rng, n)
        names = []
        for j in range(n):
            r = rng.random()
            if r < 0.3:
                names.append(f"{rng.choice(NASTY)} {j}")
            elif r < 0.4:
                names.append(7000 + j)
            elif r < 0.45:
                names.append(j + 0.5)
            else:
                names.append(f"عنصر{j}")
        title = None if i % 7 == 0 else NASTY[(i + 3) % len(NASTY)]
        cases.append(bar_case(i, names, values, title))
    for j, nasty in enumerate(NASTY):
        cases.append(line_case(900 + j, [1, 2, 3], [3, 1, 2], nasty, "تهريب النصوص"))
        cases.append(bar_case(900 + j, [nasty, "ب"], [2, -1], nasty, "تهريب النصوص"))
    return cases


def gen_big_charts():
    """الحدود المسموحة: 5000 نقطة و200 عمود."""
    xs, ys = list(range(1, 5001)), [k % 97 for k in range(1, 5001)]
    setup = ["ليكن س = قائمة فارغة", "ليكن ص = قائمة فارغة", "لكل ك من 1 إلى 5000", "    أضف ك إلى س",
             "    أضف (ك % 97) إلى ص"]
    line = chart_case("حدود: 5000 نقطة", "كبير.svg", setup, '(رسم_خط س مع ص مع "كبير")',
                      lambda: check_line("كبير.svg", xs, ys, "كبير"))
    names, values = [5000 + k for k in range(1, 201)], [k - 100 for k in range(1, 201)]
    setup = ["ليكن أسماء = قائمة فارغة", "ليكن قيم_ر = قائمة فارغة", "لكل ك من 1 إلى 200",
             "    أضف (5000 + ك) إلى أسماء", "    أضف (ك - 100) إلى قيم_ر"]
    bars = chart_case("حدود: 200 عمود", "عريض.svg", setup, '(رسم_أعمدة أسماء مع قيم_ر مع "عريض")',
                      lambda: check_bars("عريض.svg", names, values, "عريض"))
    return [line, bars]


# ---------- الأخطاء ----------
def error_cases():
    out = []

    def err(cat, expr, setup=()):
        out.append((cat, list(setup), expr))

    empty = lst([])
    for f in ("وسط", "وسيط", "تباين", "انحراف", "تباين_المجتمع", "انحراف_المجتمع"):
        err("فاضية: " + f, f"({f} {empty})")
        for bad in ('"2"', '"أ"', "صح", "(قائمة 1)"):
            err("مش عدد", f"({f} {lst(['1', bad, '3'])})")
        for bad in (INF, NINF):
            err("لانهائي", f"({f} {lst(['1', '2', bad])})")
    for f in ("تباين", "انحراف"):
        err("قيمة وحدة: " + f, f"({f} (قائمة 5))")
        err("قيمة وحدة: " + f, f"({f} (قائمة 5.5))")

    three = lst(["1", "2", "3"])
    err("انحدار: أطوال مختلفة", f"(انحدار {three} مع {lst(['1', '2'])})")
    err("انحدار: أطوال مختلفة", f"(انحدار {lst(['1', '2'])} مع {three})")
    err("انحدار: أقل من نقطتين", f"(انحدار {empty} مع {empty})")
    err("انحدار: أقل من نقطتين", "(انحدار (قائمة 1) مع (قائمة 2))")
    for xs in (["2", "2", "2"], ["2.5", "2.5"], ["0.1", "0.1", "0.1"], ["7", "7.0", "7"], ["0.7"] * 10):
        err("انحدار: س ثابتة", f"(انحدار {lst(xs)} مع {lst([str(k) for k in range(len(xs))])})")
    for bad in ('"1"', "صح", INF, NINF):
        err("انحدار: قيمة غلط", f"(انحدار {lst(['1', bad, '3'])} مع {three})")
        err("انحدار: قيمة غلط", f"(انحدار {three} مع {lst(['1', bad, '3'])})")
    for ys in (["4", "4", "4"], ["2.5", "2.5", "2.5"], ["0.1", "0.1", "0.1"], ["0.7"] * 10):
        xs = [str(k) for k in range(len(ys))]
        err("ارتباط: ص ثابتة", "(ارتباط خط)", [f"ليكن خط = انحدار {lst(xs)} مع {lst(ys)}"])

    for f, first in (("رسم_خط", three), ("رسم_أعمدة", lst(['"أ"', '"ب"', '"ج"']))):
        err(f + ": أطوال مختلفة", f'({f} {first} مع {lst(["1", "2"])} مع "ع")')
        err(f + ": أطوال مختلفة", f'({f} {first} مع {lst(["1", "2", "3", "4"])})')
        err(f + ": فاضية", f'({f} {empty} مع {empty} مع "ع")')
        for bad in ('"1"', "صح", INF, NINF):
            err(f + ": قيمة غلط", f'({f} {first} مع {lst(["1", bad, "3"])} مع "ع")')
    for bad in ('"1"', "صح", INF):
        err("رسم_خط: قيمة غلط", f'(رسم_خط {lst(["1", bad, "3"])} مع {three} مع "ع")')
    for f, limit in (("رسم_خط", 5000), ("رسم_أعمدة", 200)):
        setup = ["ليكن طويلة = قائمة فارغة", f"لكل ك من 1 إلى {limit + 1}", "    أضف ك إلى طويلة"]
        err(f + ": فوق الحد", f'({f} طويلة مع طويلة مع "ع")', setup)
    return out


def run_errors():
    for i, (cat, setup, expr) in enumerate(error_cases()):
        if time.time() - START > DEADLINE:
            record("خطأ " + cat, False, "not run: file deadline reached")
            continue
        lines = [HEADER, 'اطبع "قبل"'] + setup + [f"ليكن ناتج = {expr}", 'اطبع "بعد"']
        rc, out, err = run(f"e_{i}.nahj", lines, timeout=20)
        got = out.split("\n")
        ok = (rc not in (None, 0) and "قبل" in got and "بعد" not in got
              and any(line.startswith(PREFIX + " ") and len(line) > len(PREFIX) + 3 for line in got))
        record("خطأ " + cat, ok, f"{' ؛ '.join(setup)} {expr[:300]}\n      rc={rc} stdout={out.strip()[:200]!r} "
                                 f"stderr={err.strip()[:200]!r}")


def self_check():
    r = references([1, 2, 3, 4])
    assert r["وسط"] == 2.5 and r["وسيط"] == F(5, 2) and r["تباين_المجتمع"] == 1.25
    for xs in ([1, 2, 3, 4, 10], [1.5, 2.5, 9.0]):
        r = references(xs)
        assert math.isclose(r["تباين"], statistics.variance(xs)) and math.isclose(r["انحراف"], statistics.stdev(xs))
        assert math.isclose(r["انحراف_المجتمع"], statistics.pstdev(xs)) and r["وسيط"] == statistics.median(xs)
        assert math.isclose(r["تباين_المجتمع"], statistics.pvariance(xs))
    m, c, rr = regression_ref([1, 2, 3], [3, 5, 7])[:3]
    assert (m, c, rr) == (2, 1, 1.0)
    assert linear([1, 2, 3], [10.0, 20.0, 30.0], 1) and not linear([1, 2, 3], [10.0, 25.0, 30.0], 1)
    assert not linear([1, 2, 3], [10.0, 20.0, 30.0], -1)


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    self_check()
    rng = random.Random(20261203)
    run_cases("stats", gen_stats(rng), batch=100)
    run_cases("reg", gen_regression(rng), batch=100)
    run_cases("charts", gen_charts(rng), batch=40)
    run_cases("bigcharts", gen_big_charts(), batch=1)
    run_errors()
    for cat in sorted(set(passed) | set(failed)):
        print(f"{cat:34} {passed[cat]:5}/{passed[cat] + failed[cat]}")
    print(f"تحليل_بيانات/فرق: TOTAL pass {sum(passed.values())} fail {sum(failed.values())} "
          f"time {time.time() - START:.1f}s")
    shown = Counter()
    for cat, detail in mismatches:
        if shown[cat] < 2 and sum(shown.values()) < 24:
            shown[cat] += 1
            print(f"- [{cat}] {detail}")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
