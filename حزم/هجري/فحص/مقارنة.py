# -*- coding: utf-8 -*-
"""Independent test of the هجري pack. References: Windows ICU (primary), .NET calendars,
Python datetime and a local tabular-calendar formula. Env: NAHJ, PACKS.
Umm al-Qura expected values: Windows ICU and .NET UmAlQuraCalendar agree for 1420..1449 AH but not
elsewhere. HIJRI_REF=net (default, Microsoft table) or HIJRI_REF=icu; the disagreement is always printed."""
import bisect
import ctypes as C
import datetime as dt
import os
import random
import subprocess
import sys
import time

sys.stdout.reconfigure(encoding="utf-8")
NAHJ, PACKS = os.environ["NAHJ"], os.environ["PACKS"]
T0 = time.time()
rnd = random.Random(1448)

# ---------- ICU ----------
icu = C.CDLL("icu.dll")
icu.ucal_open.restype = C.c_void_p
icu.ucal_open.argtypes = [C.c_wchar_p, C.c_int32, C.c_char_p, C.c_int, C.POINTER(C.c_int)]
icu.ucal_setMillis.argtypes = [C.c_void_p, C.c_double, C.POINTER(C.c_int)]
icu.ucal_get.argtypes = [C.c_void_p, C.c_int, C.POINTER(C.c_int)]


def icu_cal(name):
    st = C.c_int(0)
    h = icu.ucal_open("UTC", -1, ("ar@calendar=" + name).encode(), 0, C.byref(st))
    assert st.value <= 0 and h
    return h


UQ, CIVIL = icu_cal("islamic-umalqura"), icu_cal("islamic-civil")
EPOCH = dt.date(1970, 1, 1).toordinal()


def icu_date(cal, o):
    st = C.c_int(0)
    icu.ucal_setMillis(cal, float((o - EPOCH) * 86400000 + 43200000), C.byref(st))
    r = (icu.ucal_get(cal, 1, C.byref(st)), icu.ucal_get(cal, 2, C.byref(st)) + 1,
         icu.ucal_get(cal, 5, C.byref(st)))
    assert st.value <= 0
    return r


# own tabular formula
LEAP = {2, 5, 7, 10, 13, 16, 18, 21, 24, 26, 29}
TEPOCH = dt.date(622, 7, 19).toordinal()  # 16 July 622 Julian = 19 July 622 proleptic Gregorian
assert dt.date.fromordinal(TEPOCH).weekday() == 4  # Friday


def tab_len(y, m):
    if m == 12:
        return 30 if ((y - 1) % 30 + 1) in LEAP else 29
    return 30 if m % 2 else 29


YSTART = []  # index y-1
acc = TEPOCH
for y in range(1, 2002):
    YSTART.append(acc)
    acc += 354 + (1 if ((y - 1) % 30 + 1) in LEAP else 0)


def tab_ord(y, m, d):
    return YSTART[y - 1] + sum(tab_len(y, k) for k in range(1, m)) + d - 1


def ord_tab(o):
    y = bisect.bisect_right(YSTART, o)
    r = o - YSTART[y - 1]
    m = 1
    while r >= tab_len(y, m):
        r -= tab_len(y, m)
        m += 1
    return (y, m, r + 1)


# ---------- Umm al-Qura ----------
LO, HI = dt.date(1900, 4, 30).toordinal(), dt.date(2077, 11, 16).toordinal()
g2h = {o: icu_date(UQ, o) for o in range(LO, HI + 1)}
# ---------- .NET ----------
PS = r"""
$u=New-Object Globalization.UmAlQuraCalendar
$h=New-Object Globalization.HijriCalendar
$d=New-Object DateTime 1900,4,30
$e=New-Object DateTime 2077,11,16
$sb=New-Object Text.StringBuilder
while($d -le $e){ [void]$sb.AppendLine("U $($u.GetYear($d)) $($u.GetMonth($d)) $($u.GetDayOfMonth($d))"); $d=$d.AddDays(1) }
[void]$sb.AppendLine("A $($h.HijriAdjustment)")
for($y=1;$y -le 2000;$y+=7){ $x=$h.ToDateTime($y,1,1,0,0,0,0); [void]$sb.AppendLine("H $y $($x.Year) $($x.Month) $($x.Day)") }
$sb.ToString()
"""
refnotes = []
net = []
try:
    out = subprocess.run(["powershell", "-NoProfile", "-Command", PS], capture_output=True, text=True, timeout=60).stdout.split("\n")
    rows = [l.split() for l in out if l.strip()]
    net = [tuple(map(int, r[1:])) for r in rows if r[0] == "U"]
    diff = [(str(dt.date.fromordinal(LO + i)), g2h[LO + i], n) for i, n in enumerate(net) if g2h[LO + i] != n]
    refnotes.append("ICU vs .NET UmAlQura: %d days compared, %d differ; first %s last %s" % (len(net), len(diff), diff[:3], diff[-1:]))
    ys = sorted({g2h[LO + i][0] for i, n in enumerate(net) if g2h[LO + i] != n})
    refnotes.append("AH years where ICU and .NET agree include all of 1420..1449: %s" % (not any(1420 <= y <= 1449 for y in ys)))
    adj = [int(r[1]) for r in rows if r[0] == "A"][0]
    hd = [r for r in rows if r[0] == "H"]
    bad = [r for r in hd if dt.date(*map(int, r[2:])).toordinal() - adj != tab_ord(int(r[1]), 1, 1)]
    refnotes.append(".NET HijriCalendar vs local tabular: %d new years, %d differ (adjustment %d) %s" % (len(hd), len(bad), adj, bad[:2]))
except Exception as ex:
    refnotes.append(".NET reference unavailable: %r" % ex)
REF = os.environ.get("HIJRI_REF", "net")
if REF == "net":
    assert len(net) == len(g2h), "need .NET for HIJRI_REF=net"
    g2h = {LO + i: n for i, n in enumerate(net)}
refnotes.append("Umm al-Qura expected values taken from: " + REF)
h2g = {h: o for o, h in g2h.items()}
mlen = {}
for (y, m, d) in h2g:
    mlen[(y, m)] = max(mlen.get((y, m), 0), d)

tsample = [rnd.randint(tab_ord(1, 1, 1), tab_ord(2000, 12, 29)) for _ in range(5000)]
bad = [o for o in tsample if icu_date(CIVIL, o) != ord_tab(o)]
refnotes.append("ICU islamic-civil vs local tabular: %d days, %d differ %s" % (len(tsample), len(bad), [(str(dt.date.fromordinal(o)), icu_date(CIVIL, o), ord_tab(o)) for o in bad[:3]]))

# ---------- running ----------
HM = "محرم|صفر|ربيع الأول|ربيع الآخر|جمادى الأولى|جمادى الآخرة|رجب|شعبان|رمضان|شوال|ذو القعدة|ذو الحجة".split("|")
GM = "كانون الثاني|شباط|آذار|نيسان|أيار|حزيران|تموز|آب|أيلول|تشرين الأول|تشرين الثاني|كانون الأول".split("|")
WD = "الاثنين|الثلاثاء|الأربعاء|الخميس|الجمعة|السبت|الأحد".split("|")


def run(body, name):
    p = os.path.join(PACKS, name + ".nahj")
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write("استخدم هجري\n" + body)
    r = subprocess.run([NAHJ, p], capture_output=True, timeout=60, cwd=PACKS)
    return r.returncode, r.stdout.decode("utf-8", "replace"), r.stderr.decode("utf-8", "replace")


counts, fails = {}, {}


def check(cat, src, got, exp):
    counts[cat] = counts.get(cat, 0) + 1
    if got != exp:
        fails.setdefault(cat, []).append((src, got, exp))


def batch(cat, items, size=300):
    """items: (setup lines using {v}, [(print expr using {v}, expected)])"""
    for start in range(0, len(items), size):
        lines, meta = [], []
        for i, (setup, checks) in enumerate(items[start:start + size]):
            v = "ت%d" % i
            lines += [s.format(v=v) for s in setup]
            for expr, exp in checks:
                lines.append("اطبع " + expr.format(v=v))
                meta.append((" ; ".join(s.format(v=v) for s in setup) + " => " + expr.format(v=v), str(exp)))
        code, out, err = run("\n".join(lines) + "\n", "دفعة_فحص")
        got = out.split("\n")
        for k, (src, exp) in enumerate(meta):
            check(cat, src, got[k].strip() if k < len(got) else "<no output>", exp)
        if code != 0:
            check(cat, "batch exit", "exit %d %s" % (code, (err or out)[-900:]), "exit 0")


def fields(y, m, d):
    return [("سنة {v}", y), ("شهر {v}", m), ("يوم {v}", d)]


def full(o, y, m, d, greg):
    names = GM if greg else HM
    return fields(y, m, d) + [
        ("نص {v}", "%d %s %d %s" % (d, names[m - 1], y, "م" if greg else "هـ")),
        ("اسم_الشهر {v}", names[m - 1]),
        ("يوم_الأسبوع {v}", WD[dt.date.fromordinal(o).weekday()]),
        ("رقم_اليوم {v}", o + 1721425)]


def G(o):
    d = dt.date.fromordinal(o)
    return (d.year, d.month, d.day)


def mk(f, *a):
    return "ليكن {v} = " + f + " %d مع %d مع %d" % a


# Umm al-Qura days: first/last, all month boundaries of chosen years, random
days = {LO, LO + 1, HI - 1, HI}
for y in [1318, 1319, 1343, 1356, 1400, 1420, 1422, 1423, 1446, 1447, 1448, 1449, 1450, 1475, 1499, 1500]:
    for m in range(1, 13):
        if (y, m, 1) in h2g:
            days.add(h2g[(y, m, 1)])
        if (y, m) in mlen and (y, m, mlen[(y, m)]) in h2g:
            days.add(h2g[(y, m, mlen[(y, m)])])
while len(days) < 2000:
    days.add(rnd.randint(LO, HI))
days = sorted(days)
batch("g2h", [([mk("إلى_هجري", *G(o))], fields(*g2h[o])) for o in days])
batch("h2g", [([mk("إلى_ميلادي", *g2h[o])], fields(*G(o))) for o in days])
some = days[::7] + [LO, HI]
batch("methods_hijri", [([mk("إلى_هجري", *G(o))], full(o, *g2h[o], False)) for o in some], 150)
batch("methods_greg", [([mk("إلى_ميلادي", *g2h[o])], full(o, *G(o), True)) for o in some], 150)
gs = [dt.date(*a).toordinal() for a in [(2000, 2, 29), (2024, 2, 29), (1900, 2, 28), (2100, 3, 1), (1, 1, 1), (1582, 10, 10)]]
gs += [rnd.randint(1, dt.date(3000, 12, 31).toordinal()) for _ in range(300)]
batch("greg_ctor", [([mk("تاريخ_ميلادي", *G(o))], full(o, *G(o), True)) for o in gs], 150)

# month lengths for all years
allm = [(y, m) for y in range(1318, 1501) for m in range(1, 13)]
missing = [k for k in allm if k not in mlen]
assert not missing, missing
batch("month_length", [([], [("طول_الشهر %d مع %d" % k, mlen[k])]) for k in allm], 600)

# after / between
items = []
for i in range(300):
    a = rnd.randint(LO, HI)
    b = rnd.randint(LO, HI) if i % 3 else min(HI, max(LO, a + rnd.randint(-40, 40)))
    n = b - a
    s = "(%d)" % n if n < 0 else str(n)
    items.append((["ليكن {v} = بعد (إلى_هجري %d مع %d مع %d) مع %s" % (G(a) + (s,))], fields(*g2h[b])))
    items.append((["ليكن {v} = بعد (تاريخ_ميلادي %d مع %d مع %d) مع %s" % (G(a) + (s,))], fields(*G(b))))
    items.append(([], [
        ("أيام_بين (تاريخ_ميلادي %d مع %d مع %d) مع (تاريخ_ميلادي %d مع %d مع %d)" % (G(a) + G(b)), n),
        ("أيام_بين (إلى_هجري %d مع %d مع %d) مع (إلى_هجري %d مع %d مع %d)" % (G(a) + G(b)), n),
        ("أيام_بين (إلى_هجري %d مع %d مع %d) مع (تاريخ_ميلادي %d مع %d مع %d)" % (G(a) + G(b)), n)]))
batch("after_between", items, 200)

# tabular
tlo, thi = tab_ord(1, 1, 1), tab_ord(2000, 12, tab_len(2000, 12))
tdays = {tlo, thi}
for y in [1, 2, 29, 30, 31, 1448, 1999, 2000] + list(range(1411, 1441, 3)):
    for m in range(1, 13):
        tdays.add(tab_ord(y, m, 1))
        tdays.add(tab_ord(y, m, tab_len(y, m)))
for y in range(1, 2001, 4):
    tdays.add(tab_ord(y, 12, tab_len(y, 12)))
while len(tdays) < 1800:
    tdays.add(rnd.randint(tlo, thi))
tdays = sorted(tdays)
tref = {o: icu_date(CIVIL, o) for o in tdays}
batch("g2tab", [([mk("إلى_حسابي", *G(o))], fields(*tref[o])) for o in tdays])
batch("tab2g", [([mk("ميلادي_من_حسابي", *tref[o])], fields(*G(o))) for o in tdays])
batch("methods_tab", [([mk("إلى_حسابي", *G(o))], full(o, *tref[o], False)) for o in tdays[::9]], 150)
items = []
for o in tdays[5:-5:17]:
    n = rnd.randint(1, 1000) * rnd.choice([1, -1])
    if not tlo <= o + n <= thi:
        n = -n
    if tlo <= o + n <= thi:
        items.append((["ليكن {v} = بعد (إلى_حسابي %d مع %d مع %d) مع (%d)" % (G(o) + (n,))], fields(*icu_date(CIVIL, o + n))))
batch("tab_after", items)


# errors
def call(f, *a):
    return f + " " + " مع ".join("(%s)" % x if str(x).startswith("-") else str(x) for x in a)


m29 = next(m for m in range(1, 13) if mlen[(1448, m)] == 29)
ty29 = next(y for y in range(1448, 1480) if tab_len(y, 12) == 29)
errs = []
for f, y in [("إلى_هجري", 2026), ("إلى_ميلادي", 1448), ("إلى_حسابي", 2026), ("ميلادي_من_حسابي", 1448), ("تاريخ_ميلادي", 2026)]:
    for m, d in [(0, 1), (13, 1), (1, 0), (1, 32), (-1, 1), (1, -1)]:
        errs.append(call(f, y, m, d))
    errs += [call(f, y + 0.5, 1, 1), call(f, y, 1.5, 1), call(f, y, 1, 1.5)]
for f in ["إلى_هجري", "تاريخ_ميلادي", "إلى_حسابي"]:
    errs += [call(f, 2023, 2, 29), call(f, 1900, 2, 29), call(f, 2100, 2, 29), call(f, 2026, 4, 31), call(f, 2024, 2, 30)]
errs += [call("إلى_ميلادي", 1448, m29, 30), call("ميلادي_من_حسابي", 1448, 2, 30), call("ميلادي_من_حسابي", ty29, 12, 30),
         call("ميلادي_من_حسابي", 1448, 1, 31),
         call("إلى_هجري", 1900, 4, 29), call("إلى_هجري", 2077, 11, 17), call("إلى_هجري", 1800, 1, 1), call("إلى_هجري", 2200, 1, 1),
         call("إلى_ميلادي", 1317, 12, 29), call("إلى_ميلادي", 1501, 1, 1), call("إلى_ميلادي", 1, 1, 1),
         call("طول_الشهر", 1317, 12), call("طول_الشهر", 1501, 1), call("طول_الشهر", 1448, 0), call("طول_الشهر", 1448, 13),
         call("طول_الشهر", 1448.5, 1), call("طول_الشهر", 1448, 1.5),
         "بعد (إلى_هجري 2077 مع 11 مع 16) مع 1", "بعد (إلى_هجري 1900 مع 4 مع 30) مع (-1)",
         "بعد (تاريخ_ميلادي 2026 مع 1 مع 1) مع 1.5",
         "بعد (إلى_هجري 2026 مع 1 مع 1) مع 1.5", "بعد (إلى_حسابي 2026 مع 1 مع 1) مع 1.5"]
for e in errs:
    code, out, err = run("ليكن ت = %s\nاطبع \"مر\" و ت\n" % e, "خطأ_فحص")
    lines = (out + "\n" + err).split("\n")
    ok = code != 0 and any(l.startswith("خطأ هجري:") for l in lines)
    check("errors", e, "ok" if ok else "exit=%d %s" % (code, (out + err).strip()[:200]), "ok")

for n in refnotes:
    print("REF:", n)
total = sum(counts.values())
nf = sum(len(v) for v in fails.values())
for c in counts:
    print("%-14s checks=%-6d fails=%d" % (c, counts[c], len(fails.get(c, []))))
for c, v in fails.items():
    for src, got, exp in v[:4]:
        print("FAIL [%s] %s\n    got=%s\n    expected=%s" % (c, src, got, exp))
print("UQ days=%d (each direction), tabular days=%d (each direction), error cases=%d" % (len(days), len(tdays), len(errs)))
print("TOTAL checks=%d fails=%d time=%.1fs" % (total, nf, time.time() - T0))
sys.exit(1 if nf else 0)
