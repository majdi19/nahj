# Randomized and edge checks (fixed seed). Factor table and uncertainty propagation are our own.
import math, random, re, time
from _مشترك import run, unit_error, close, parse_list, lit, Tally

rng = random.Random(20261201)
t = Tally("عشوائي")
counts = {}
START = time.time()

def D(m=0, kg=0, s=0, A=0, K=0, mol=0, cd=0):
    return (m, kg, s, A, K, mol, cd)

# ---------- our own factor table (SI brochure / NIST SP 811) ----------
LB, GN, INCH = 0.45359237, 9.80665, 0.0254
NEWTON, PASCAL, JOULE, WATT = D(1,1,-2), D(-1,1,-2), D(2,1,-2), D(2,1,-3)
PREFIXABLE_AR = {
    "متر": (1.0, D(m=1)), "غرام": (1e-3, D(kg=1)), "ثانية": (1.0, D(s=1)), "أمبير": (1.0, D(A=1)),
    "كلفن": (1.0, D(K=1)), "مول": (1.0, D(mol=1)), "نيوتن": (1.0, NEWTON), "باسكال": (1.0, PASCAL),
    "جول": (1.0, JOULE), "واط": (1.0, WATT), "هرتز": (1.0, D(s=-1)), "كولوم": (1.0, D(s=1,A=1)),
    "فولت": (1.0, D(2,1,-3,-1)), "أوم": (1.0, D(2,1,-3,-2)), "فاراد": (1.0, D(-2,-1,4,2)),
    "تسلا": (1.0, D(0,1,-2,-1)), "ويبر": (1.0, D(2,1,-2,-1)), "هنري": (1.0, D(2,1,-2,-2)),
    "لتر": (1e-3, D(m=3)),
}
PREFIX_AR = {"كيلو": 1e3, "ميغا": 1e6, "جيجا": 1e9, "غيغا": 1e9, "تيرا": 1e12, "ملي": 1e-3, "ميلي": 1e-3,
             "مايكرو": 1e-6, "ميكرو": 1e-6, "نانو": 1e-9, "بيكو": 1e-12, "سنتي": 1e-2, "ديسي": 1e-1, "هكتو": 1e2}
PLAIN = {
    "م": (1.0, D(m=1)), "سم": (1e-2, D(m=1)), "مم": (1e-3, D(m=1)), "كم": (1e3, D(m=1)),
    "كغ": (1.0, D(kg=1)), "ث": (1.0, D(s=1)), "شمعة": (1.0, D(cd=1)), "طن": (1e3, D(kg=1)),
    "دقيقة": (60.0, D(s=1)), "ساعة": (3600.0, D(s=1)), "يوم": (86400.0, D(s=1)),
    "بار": (1e5, PASCAL), "ضغط_جوي": (101325.0, PASCAL), "درجة": (math.pi/180, D()), "راديان": (1.0, D()),
    "m": (1.0, D(m=1)), "km": (1e3, D(m=1)), "mm": (1e-3, D(m=1)), "µm": (1e-6, D(m=1)),
    "kg": (1.0, D(kg=1)), "g": (1e-3, D(kg=1)), "s": (1.0, D(s=1)), "ms": (1e-3, D(s=1)),
    "min": (60.0, D(s=1)), "h": (3600.0, D(s=1)), "mol": (1.0, D(mol=1)),
    "N": (1.0, NEWTON), "kN": (1e3, NEWTON), "Pa": (1.0, PASCAL), "kPa": (1e3, PASCAL),
    "MPa": (1e6, PASCAL), "GPa": (1e9, PASCAL), "bar": (1e5, PASCAL), "atm": (101325.0, PASCAL),
    "psi": (LB*GN/INCH**2, PASCAL), "J": (1.0, JOULE), "kJ": (1e3, JOULE), "eV": (1.602176634e-19, JOULE),
    "W": (1.0, WATT), "kW": (1e3, WATT), "MW": (1e6, WATT),
}
ATOMS = dict(PLAIN)
ATOMS.update(PREFIXABLE_AR)

def random_atom():
    if rng.random() < 0.4:
        base = rng.choice(list(PREFIXABLE_AR))
        p = rng.choice(list(PREFIX_AR))
        f, d = PREFIXABLE_AR[base]
        return p + rng.choice(["", " "]) + base, f*PREFIX_AR[p], d
    name = rng.choice(list(ATOMS))
    return (name,) + ATOMS[name]

def same_dim_atom(d):
    c = [n for n, (_, dd) in ATOMS.items() if dd == d]
    pre = [n for n, (_, dd) in PREFIXABLE_AR.items() if dd == d]
    if pre and rng.random() < 0.3:
        b, p = rng.choice(pre), rng.choice(list(PREFIX_AR))
        return p + b, PREFIXABLE_AR[b][0]*PREFIX_AR[p], d
    n = rng.choice(c)
    return n, ATOMS[n][0], d

def power_text(name, p):
    if p == 1:
        return name
    forms = [f"{name}^{p}"]
    if p == 2:
        forms += [name + "²", name + " مربع"]
    if p == 3:
        forms += [name + "³", name + " مكعب"]
    return rng.choice(forms)

def compose(num, den):
    """num/den: lists of (name, factor, dims, power). Returns text, factor, dims."""
    factor, dims = 1.0, [0]*7
    for sign, group in ((1, num), (-1, den)):
        for _, f, d, p in group:
            factor *= f ** (sign*p)
            dims = [a + sign*p*b for a, b in zip(dims, d)]
    text = ""
    for i, (n, _, _, p) in enumerate(num):
        text += (rng.choice(["*", " ", "·"]) if i else "") + power_text(n, p)
    for n, _, _, p in den:
        text += rng.choice(["/", " لكل "]) + power_text(n, p)
    return text, factor, dims

def rvalue():
    return round(rng.uniform(0.5, 900), rng.randint(0, 4))

def batch(name, items, label, chunk=100):
    """items: (setup_lines, print_exprs, verify(output_lines)->bool, description)."""
    for c in range(0, len(items), chunk):
        part = items[c:c+chunk]
        body = []
        for setup, exprs, _, _ in part:
            body += setup + [f"اطبع {e}" for e in exprs]
        code, out, err = run(f"{name}_{c}", "\n".join(body))
        lines, pos = out.splitlines(), 0
        for setup, exprs, verify, desc in part:
            got = lines[pos:pos+len(exprs)]
            pos += len(exprs)
            counts[label] = counts.get(label, 0) + 1
            if len(got) < len(exprs):
                t.check(False, f"[{label}] program stopped at: {desc}: {out[-300:]!r} {err[-200:]!r}")
                break
            try:
                ok = verify(got)
            except Exception:
                ok = False
            t.check(ok, f"[{label}] {desc} -> {got}")

# ---------- 1. unit conversions ----------
items = []
for i in range(450):
    num = [random_atom() + (rng.choice([1,1,1,2,3]),) for _ in range(rng.choice([1,1,2]))]
    den = [random_atom() + (rng.choice([1,1,2]),) for _ in range(rng.choice([0,0,1,2]))]
    a, fa, dims = compose(num, den)
    b, fb, _ = compose([same_dim_atom(d) + (p,) for _, _, d, p in num],
                       [same_dim_atom(d) + (p,) for _, _, d, p in den])
    v = rvalue()
    exp = v*fa/fb
    items.append(([f'ليكن ق{i} = كمية {lit(v)} مع "{a}"'],
                  [f'(إلى_وحدة ق{i} مع "{b}")', f"(أسس_البعد ق{i})"],
                  lambda g, exp=exp, dims=dims: close(float(g[0]), exp, 1e-11) and parse_list(g[1]) == dims,
                  f'{v} "{a}" in "{b}" expected {exp} {dims}'))
batch("conv", items, "conversion")

# ---------- 2. arithmetic and exponent dimensions ----------
SI = ["m", "kg", "s", "أمبير", "كلفن", "مول", "شمعة"]
def si_text(dims):
    def term(n, p):
        p = int(p) if float(p).is_integer() else p
        return n if p == 1 else f"{n}^{p}"
    num = " ".join(term(SI[i], p) for i, p in enumerate(dims) if p > 0)
    den = "".join("/" + term(SI[i], -p) for i, p in enumerate(dims) if p < 0)
    return (num or "1") + den if den else num

def value_expr(v, dims):
    return f"(صرف {v})" if all(x == 0 for x in dims) else f'(إلى_وحدة {v} مع "{si_text(dims)}")'

def random_quantity():
    n = [random_atom() + (rng.choice([1,2]),)]
    d = [random_atom() + (1,)] if rng.random() < 0.4 else []
    text, f, dims = compose(n, d)
    v = round(rng.uniform(1, 50), 2)
    return f'(كمية {lit(v)} مع "{text}")', v*f, dims

items = []
for i in range(220):
    ea, va, da = random_quantity()
    eb, vb, db = random_quantity()
    op = rng.choice(["mul","div","pow","sqrt","third","mulnum","divnum","neg","abs"])
    if op == "mul":   e, v, d = f"(ضرب {ea} في {eb})", va*vb, [x+y for x,y in zip(da,db)]
    elif op == "div": e, v, d = f"(قسمة {ea} على {eb})", va/vb, [x-y for x,y in zip(da,db)]
    elif op == "pow":
        n = rng.choice([-2,-1,0,2,3,0.5,1.5,-0.5])
        # unit strings only spell halves up to 1.5 (see report), so keep the result spellable
        if any((x*n) % 1 and abs(x*n) > 1.5 for x in da):
            n = 2
        e, v, d = f"(أس {ea} مع {lit(n)})", va**n, [x*n for x in da]
    elif op == "sqrt": e, v, d = f"(جذر {ea})", math.sqrt(va), [x/2 for x in da]
    elif op == "third": e, v, d = f"(أس (أس {ea} مع 3) مع (1.0 / 3))", va, da
    elif op == "mulnum":
        k = rng.randint(2, 9); e, v, d = f"(ضرب {ea} في {k})", va*k, da
    elif op == "divnum":
        k = rng.randint(2, 9); e, v, d = f"(قسمة {ea} على {k})", va/k, da
    elif op == "neg": e, v, d = f"(سالب {ea})", -va, da
    else:             e, v, d = f"(مطلق (سالب {ea}))", va, da
    d = list(d)
    items.append(([f"ليكن ن{i} = {e}"], [value_expr(f"ن{i}", d), f"(أسس_البعد ن{i})"],
                  lambda g, v=v, d=d: close(float(g[0]), v, 1e-9) and parse_list(g[1]) == d,
                  f"{e} expected {v} {d}"))
batch("arith", items, "arithmetic")

# ---------- 3. comparisons across units ----------
items = []
for i in range(150):
    a = random_atom()
    b = same_dim_atom(a[2])
    v = rvalue()
    mode = rng.choice(["lt","gt","eq"])
    k = {"lt": rng.uniform(1.001, 3), "gt": rng.uniform(0.2, 0.999), "eq": 1.0}[mode]
    w = v*a[1]/b[1]*k
    if not (1e-15 < abs(w) < 1e18):
        b, w = a, v*k
    setup = [f'ليكن أ{i} = كمية {lit(v)} مع "{a[0]}"', f'ليكن ب{i} = كمية {lit(w)} مع "{b[0]}"']
    desc = f'{v} {a[0]} vs {w} {b[0]} ({mode})'
    if mode == "eq":
        items.append((setup, [f"(يقارب أ{i} مع ب{i})"], lambda g: g[0] == "صح", desc))
    else:
        exp = ["-1","صح","خطأ","خطأ"] if mode == "lt" else ["1","خطأ","صح","خطأ"]
        items.append((setup, [f"(قارن أ{i} مع ب{i})", f"(أقل_من أ{i} مع ب{i})", f"(أكبر_من أ{i} مع ب{i})",
                              f"(يقارب أ{i} مع ب{i})"], lambda g, exp=exp: g == exp, desc))
batch("cmp", items, "comparison")

# ---------- 4. uncertainty propagation (own linear implementation, correlated) ----------
class U:
    def __init__(self, v, d, g):
        self.v, self.d, self.g = v, list(d), g
    def unc(self):
        return math.sqrt(sum(x*x for x in self.g.values()))

def lin(a, ca, b, cb):
    g = {}
    for node, c in ((a, ca), (b, cb)):
        for src, x in node.g.items():
            g[src] = g.get(src, 0) + c*x
    return g

def scale(a, c):
    return {s: c*x for s, x in a.g.items()}

BASES = [("م", 1.0, D(m=1)), ("سم", 1e-2, D(m=1)), ("ث", 1.0, D(s=1)), ("دقيقة", 60.0, D(s=1)),
         ("كغ", 1.0, D(kg=1)), ("غرام", 1e-3, D(kg=1)), ("نيوتن", 1.0, NEWTON), ("", 1.0, D())]
graphs = []
for k in range(160):
    setup, nodes = [], []
    for j in range(rng.randint(2, 4)):
        unit, f, d = rng.choice(BASES[:2]) if j < 2 else rng.choice(BASES)
        v = round(rng.uniform(1, 20), 3) * rng.choice([1, 1, 1, -1])
        s = round(rng.uniform(0.001, 0.4), 4)
        name = f"ر{k}_{j}"
        setup.append(f'ليكن {name} = قراءة {lit(v)} مع {lit(s)} في "{unit}"')
        nodes.append((name, U(v*f, d, {(k, j): s*f})))
    for step in range(rng.randint(3, 6)):
        an, a = nodes[-1] if rng.random() < 0.5 else rng.choice(nodes)
        bn, b = rng.choice(nodes)
        op = rng.choice(["add","sub","mul","div","pow","sqrt","neg","abs","num","self"])
        if op in ("add","sub"):
            bn, b = rng.choice([(n, x) for n, x in nodes if x.d == a.d])
            s = 1 if op == "add" else -1
            e = f"{'زائد' if s == 1 else 'ناقص'} {an} مع {bn}"
            r = U(a.v + s*b.v, a.d, lin(a, 1, b, s))
        elif op == "mul":
            e = f"ضرب {an} في {bn}"
            r = U(a.v*b.v, [x+y for x,y in zip(a.d,b.d)], lin(a, b.v, b, a.v))
        elif op == "div":
            if abs(b.v) < 1e-2: continue
            e = f"قسمة {an} على {bn}"
            r = U(a.v/b.v, [x-y for x,y in zip(a.d,b.d)], lin(a, 1/b.v, b, -a.v/b.v**2))
        elif op == "pow":
            n = rng.choice([2, 3, -1])
            if abs(a.v) < 1e-2: continue
            e = f"أس {an} مع {lit(n)}"
            r = U(a.v**n, [x*n for x in a.d], scale(a, n*a.v**(n-1)))
        elif op == "sqrt":
            if a.v < 1e-2 or any(x % 1 for x in a.d): continue
            e = f"جذر {an}"
            r = U(math.sqrt(a.v), [x/2 for x in a.d], scale(a, 0.5/math.sqrt(a.v)))
        elif op == "neg":
            e, r = f"سالب {an}", U(-a.v, a.d, scale(a, -1))
        elif op == "abs":
            if abs(a.v) < 1e-2: continue
            e, r = f"مطلق {an}", U(abs(a.v), a.d, scale(a, math.copysign(1, a.v)))
        elif op == "num":
            c = rng.choice([2, 3, 0.25, -4])
            e, r = f"ضرب {an} في {lit(c)}", U(a.v*c, a.d, scale(a, c))
        else:  # correlated self-cancellation
            if abs(a.v) < 1e-2: continue
            if rng.random() < 0.5:
                e, r = f"ناقص {an} مع {an}", U(0.0, a.d, {})
            else:
                e, r = f"قسمة {an} على {an}", U(1.0, [0]*7, {})
        if abs(r.v) > 1e12 or any(abs(x) > 20 for x in r.d): continue
        name = f"ع{k}_{step}"
        setup.append(f"ليكن {name} = {e}")
        nodes.append((name, r))
    big = max(abs(y.v) for _, y in nodes[:4])
    checks = []
    for name, x in nodes[-3:]:
        checks.append((name, x.v, x.unc(), x.d, max(abs(x.v), big, 1.0)))
    graphs.append((setup, checks))

# one program per 20 graphs
for c in range(0, len(graphs), 20):
    part = graphs[c:c+20]
    body = []
    for setup, checks in part:
        body += setup
        for name, v, u, d, sc in checks:
            body += [f"اطبع {value_expr(name, d)}", f"اطبع (شك {name})", f"اطبع (أسس_البعد {name})"]
    code, out, err = run(f"unc_{c}", "\n".join(body))
    lines, pos = out.splitlines(), 0
    for setup, checks in part:
        for name, v, u, d, sc in checks:
            g = lines[pos:pos+3]
            pos += 3
            ok = len(g) == 3 and close(float(g[0]), v, 1e-9, 1e-10*sc) and close(float(g[1]), u, 1e-8, 1e-10) \
                 and parse_list(g[2]) == d
            counts["uncertainty"] = counts.get("uncertainty", 0) + 1
            t.check(ok, f"[uncertainty] {setup} {name}: expected v={v} u={u} d={d}, got {g} {err[:200]!r}")

items = []
for i in range(60):
    v, s = round(rng.uniform(1, 100), 3), round(rng.uniform(0.01, 1), 3)
    (ua, fa), (ub, fb) = rng.sample([("م",1.0), ("سم",1e-2), ("مم",1e-3), ("km",1e3)], 2)
    items.append(([f'ليكن ش{i} = قراءة {lit(v)} مع {lit(s)} في "{ua}"'],
                  [f'(شك ش{i} مع "{ub}")', f'(إلى_وحدة ش{i} مع "{ub}")'],
                  lambda g, a=s*fa/fb, b=v*fa/fb: close(float(g[0]), a) and close(float(g[1]), b),
                  f"{v}±{s} {ua} in {ub}"))
batch("uncu", items, "uncertainty-in-unit")

# ---------- 5. temperature ----------
items = []
for i in range(60):
    c = round(rng.uniform(-273, 2000), 3)
    f = round(rng.uniform(-459, 3000), 3)
    items.append(([f"ليكن حم{i} = من_مئوية {lit(c)}", f"ليكن حف{i} = من_فهرنهايت {lit(f)}"],
                  [f'(إلى_وحدة حم{i} مع "كلفن")', f"(مئوية حم{i})", f"(فهرنهايت حم{i})",
                   f'(إلى_وحدة حف{i} مع "K")', f"(مئوية حف{i})", f"(فهرنهايت حف{i})", f"(أسس_البعد حف{i})"],
                  lambda g, c=c, f=f: close(float(g[0]), c+273.15, 1e-12, 1e-9)
                      and close(float(g[1]), c, 1e-12, 1e-9) and close(float(g[2]), c*9/5+32, 1e-12, 1e-9)
                      and close(float(g[3]), (f-32)*5/9+273.15, 1e-12, 1e-9)
                      and close(float(g[4]), (f-32)*5/9, 1e-12, 1e-9) and close(float(g[5]), f, 1e-12, 1e-9)
                      and parse_list(g[6]) == [0,0,0,0,1,0,0],
                  f"C={c} F={f}"))
batch("temp", items, "temperature")

# ---------- 6. constants (CODATA) ----------
CONST = [("جاذبية_الأرض", (9.80665,), "m/s^2"), ("سرعة_الضوء", (299792458.0,), "m/s"),
         ("ثابت_بلانك", (6.62607015e-34,), "J s"), ("شحنة_الإلكترون", (1.602176634e-19,), "C"),
         ("ثابت_بولتزمان", (1.380649e-23,), "J/K"), ("عدد_أفوغادرو", (6.02214076e23,), "1/mol"),
         ("ثابت_الغازات", (8.31446261815324,), "J/mol/K"), ("ثابت_الجذب", (6.67430e-11,), "N m^2/kg^2"),
         ("ثابت_ستيفان", (5.670374419e-8,), "W/m^2/كلفن^4"),
         ("كتلة_الإلكترون", (9.1093837015e-31, 9.1093837139e-31), "kg"),
         ("كتلة_البروتون", (1.67262192369e-27, 1.67262192595e-27), "kg"),
         ("الضغط_الجوي", (101325.0,), "Pa"), ("كثافة_الماء", (1000.0,), "kg/m^3")]
batch("const", [([], [f'(إلى_وحدة {n} مع "{u}")'],
                 lambda g, vs=vs: any(close(float(g[0]), v, 1e-9) for v in vs), f"{n} expected {vs} {u}")
                for n, vs, u in CONST], "constant")

# ---------- 7. نص formatting: value must survive to 6 significant digits ----------
def parse_text(s):
    m = re.match(r"^(-?[0-9.]+)(?:×10\^(-?\d+))?", s)
    return float(m.group(1)) * 10.0 ** int(m.group(2) or 0)

items = []
for i in range(120):
    v = rng.choice([1,-1]) * rng.uniform(1, 9.9999999) * 10.0 ** rng.randint(-25, 25)
    items.append(([], [f'(نص (كمية {lit(v)} مع "م"))'],
                  lambda g, v=v: close(parse_text(g[0]), v, 5.1e-6) and g[0].endswith(" م"), f"نص of {v} m"))
batch("text", items, "text")

# ---------- 8. mismatched dimensions must stop the program ----------
def must_stop(i, body, label, desc):
    code, out, err = run(f"{label}_{i}", 'اطبع "بدأ"\n' + body + '\nاطبع "وصل"')
    counts[label] = counts.get(label, 0) + 1
    t.check(unit_error(code, out, err) and "بدأ" in out and "وصل" not in out.splitlines(),
            f"[{label}] {desc}: code={code} out={out.strip()[:120]!r} err={err.strip()[:80]!r}")

UNITS = ["م", "كغ", "ث", "أمبير", "كلفن", "مول", "شمعة", "نيوتن", "جول", "واط", "باسكال", "م/ث", "م^2", ""]
for i in range(64):
    a, b = rng.sample(UNITS, 2)
    op = ["add","sub","cmp","lt","gt","approx","conv","assert"][i % 8]
    if op in ("conv","assert") and b == "":
        a, b = b, a
    qa, qb = f'(كمية 3 مع "{a}")', f'(كمية 3 مع "{b}")'
    body = {"add": f"اطبع (نص (زائد {qa} مع {qb}))", "sub": f"اطبع (نص (ناقص {qa} مع {qb}))",
            "cmp": f"اطبع (قارن {qa} مع {qb})", "lt": f"اطبع (أقل_من {qa} مع {qb})",
            "gt": f"اطبع (أكبر_من {qa} مع {qb})", "approx": f"اطبع (يقارب {qa} مع {qb})",
            "conv": f'اطبع (إلى_وحدة {qa} مع "{b}")', "assert": f'اطبع (نص (تأكد_بعد {qa} مع "{b}"))'}[op]
    must_stop(i, body, "mismatch", f"{op} {a!r} vs {b!r}")
for i, u in enumerate(["م", "كغ", "ث", "جول"]):
    must_stop(i, f'اطبع (صرف (كمية 3 مع "{u}"))', "sarf", f"صرف of {u}")
    must_stop(i, f'اطبع (نص (زائد (كمية 3 مع "{u}") مع 2))', "plainnum", f"{u} + plain 2")

# ---------- 9. unknown / ambiguous unit strings must be rejected ----------
BAD = ["فلان", "xyz", "Kg", "KM", "sec", "جول/كغ*كلفن", "جول/كغ·كلفن", "J/kg K", "J/kg*K", "م/ث م",
       "م لكل ث م", "م^", "م^ث", "م^2^3", "مربع م", "10 م", "2م", "م.ث", "(م/ث)", "م^1/2",
       "مئوية", "درجة مئوية", "°C", "فهرنهايت", "كيلو مئوية", "م/مئوية", "كيلو", "م/كيلو", "م كيلو",
       "م/ث*", "م/*ث", "كيلو^2 متر"]
for i, u in enumerate(BAD):
    must_stop(i, f'اطبع (نص (كمية 1 مع "{u}"))', "badunit", f"unit string {u!r}")

# ---------- 10. malformed strings that must not be silently reinterpreted ----------
SILENT = ["كيلو/ث", "كيلو لكل متر", "م/كيلو ث", "م*كيلو/ث", "ميغا كيلو متر", "كيلو كيلو متر",
          "م/", "م*", "م·", "م لكل", "*م", "/", "*", "م/ث/", "م//ث", "م لكل لكل ث", "م**ث", "م*/ث"]
for i, u in enumerate(SILENT):
    must_stop(i, f'اطبع (نص (كمية 1 مع "{u}"))', "malformed", f"unit string {u!r}")

# ---------- 11. edge behaviour ----------
EDGE = [
    ('اطبع (نص (قسمة (كمية 3 مع "م") على 0))', "divide by zero"),
    ('اطبع (نص (جذر (كمية (-4) مع "م^2")))', "sqrt of negative"),
    ('اطبع (نص (من_مئوية (-300)))', "below absolute zero C"),
    ('اطبع (نص (من_فهرنهايت (-500)))', "below absolute zero F"),
    ('اطبع (نص (أس (كمية 2 مع "م") مع (قراءة 2.0 مع 0.5 في "")))', "uncertain exponent"),
    ('اطبع (نص (أس (كمية 8 مع "م") مع 0.333))', "0.333 is not a third"),
    ('اطبع (شك (قراءة 5.0 مع 0.1 في "م") مع "كغ")', "شك of a length expressed in kg"),
    ('اطبع (شك (كمية 5 مع "م") مع "نيوتن")', "شك of an exact length in newton"),
    ('اطبع (نص (قراءة 5.0 مع (-0.1) في "م"))', "negative standard uncertainty"),
    ('اطبع (نص (تأكد_بعد (كمية 1 مع "م^1000000") مع "كغ"))', "m^1000000 accepted as kg"),
    ('اطبع (نص (تأكد_بعد (أس (كمية 1 مع "م") مع 1000000) مع "كغ"))', "(1 m)^1000000 accepted as kg"),
]
for i, (body, desc) in enumerate(EDGE):
    must_stop(i, body, "edge", desc)

# sqrt at zero: linear propagation is undefined; an error is fine, echoing the INPUT uncertainty is not
code, out, err = run("edge_sqrt0", 'ليكن س = قراءة 0.0 مع 0.0001 في "م^2"\nاطبع (شك (جذر س))')
counts["edge"] += 1
t.check(code != 0 or not close(float(out), 0.0001),
        f"[edge] u(sqrt(0±0.0001 m^2)) reported as {out.strip()} m (the input's number); true scale is 0.01 m")

batch("fixed", [
    (['ليكن س = قراءة 5.0 مع 0.1 في "م"'], ["(شك (ناقص س مع س))", "(شك (قسمة س على س))", "(شك (زائد س مع س))"],
     lambda g: close(float(g[0]), 0, ab=1e-15) and close(float(g[1]), 0, ab=1e-15) and close(float(g[2]), 0.2),
     "x-x, x/x, x+x"),
    (['ليكن ا = قراءة 5.0 مع 0.1 في "م"', 'ليكن ب = قراءة 5.0 مع 0.1 في "م"'], ["(شك (ناقص ا مع ب))"],
     lambda g: close(float(g[0]), math.sqrt(0.02)), "independent readings"),
], "fixed")

print("counts:", ", ".join(f"{k}={v}" for k, v in counts.items()), f"| total={t.n} | {time.time()-START:.1f}s")
t.finish(60)
