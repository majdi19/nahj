# يولّد ملفات .out و .code من مرآة بايثون لكل برنامج (لا يشغّل نهج). التشغيل: python gen-expected.py
import os, math, sys
OUT = os.path.dirname(os.path.abspath(__file__))

class Ok:
    def __init__(s, v): s.v = v
class Err:
    def __init__(s, m): s.m = m

def D(v):
    if isinstance(v, bool): return "صح" if v else "خطأ"
    if isinstance(v, str): return '"' + v + '"'
    if isinstance(v, Ok): return "نجاح " + D(v.v)
    if isinstance(v, Err): return "فشل " + D(v.m)
    if isinstance(v, list): return "[" + "، ".join(D(x) for x in v) + "]"
    if isinstance(v, dict): return "{" + "، ".join(D(k) + ": " + D(x) for k, x in v.items()) + "}"
    return repr(v)

def S(v):
    return v if isinstance(v, str) else D(v)

def say(*items):
    return " ".join(S(x) for x in items)

def emit(name, lines, stdin=None, code=None):
    with open(os.path.join(OUT, name + ".out"), "w", encoding="utf-8", newline="\n") as f:
        for l in lines:
            f.write(l + "\n")
    if code:
        with open(os.path.join(OUT, name + ".code"), "w", encoding="utf-8", newline="\n") as f:
            f.write(code + "\n")

def pyfloor_div(a, b): return a // b

# ---------------- 01
L = []
p = lambda *a: L.append(say(*a))
p(7 + 3 * 2); p((7 + 3) * 2); p(10 - 2 - 3); p(7 / 2); p(8 / 2); p(7 // 2); p(-7 // 2)
p(7 % 3); p(-7 % 3); p(2 ** 10); p(2 ** 3 ** 2); p(-(2 ** 2)); p(2.5 + 1); p(1.5 * 2); p(7 + 0.5)
p(round(3.14159, 2)); p(4); p(3); p(2.0); p(3); p(12.0); p("12!")
s = 10; s = s * 2 + 1
p("س =", s); p("الإجمالي", 4 * 3)
p((5 > 3) and (2 > 4)); p((5 > 3) or (2 > 4)); p(not (5 > 3))
emit("01-arith-numbers", L)

# ---------------- 02
def fact(n): return math.factorial(n)
def fibo(n):
    a, b = 0, 1
    for _ in range(n): a, b = b, a + b
    return a
def dsum(n): return sum(int(c) for c in str(n))
L = []; p = lambda *a: L.append(say(*a))
p(fact(20)); p(fact(30)); p(2 ** 100); p(2 ** 200); p(fibo(90)); p(fibo(100))
p(9223372036854775807 + 1); p(9223372036854775807 * 9223372036854775807); p(2 ** 64 - 1)
p(10 ** 30 // 7); p(10 ** 30 % 97); p((0 - 2 ** 70) // 3); p((0 - 2 ** 70) % 1000)
p(123456789012345678901234567890 * 987654321098765432109876543210)
p(len(str(2 ** 1000))); p(dsum(2 ** 1000)); p(dsum(fact(100)))
p(10 ** 30 / 10 ** 28); p(7 ** 80 / 7 ** 79)
p(9007199254740993 > 9007199254740992.0)
emit("02-big-ints", L)

# ---------------- 03
L = []; p = lambda *a: L.append(say(*a))
for i in range(1, 6): p(i * i)
p("=====")
for i in range(5, 0, -1): p(i)
p("=====")
p("انتهت الحلقات الفارغة")
row = ""
for i in range(4):
    row += "*"; p(row)
p("لفات", 3)
for i in range(1, 101):
    if i % 35 == 0:
        p("أول مضاعف مشترك", i); break
for i in range(1, 10):
    if i % 2 == 0: continue
    p(i)
for i in range(1, 4): p([i * k for k in range(1, 5)])
k = 27; st = 0
while k != 1:
    k = k // 2 if k % 2 == 0 else 3 * k + 1
    st += 1
p("خطوات كولاتز للعدد 27", st)
emit("03-loops", L)

# ---------------- 04
L = []; p = lambda *a: L.append(say(*a))
f = ["تفاح", "موز", "عنب"]
p(f); p(len(f)); p(f[0]); p(f[-1]); p(f[1])
f.append("برتقال"); p(f); del f[0]; p(f)
p("موز" in f); p("عنب" in f); p("تفاح" in f)
a = [5, 3, 9, 1, 7]
p(sum(a)); p(sum(a) / len(a)); p(max(a)); p(min(a))
a.sort(); p(a); p(a[::-1]); p(a); a.reverse(); p(a)
b = [4, 2, 8]; p(sorted(b)); p(b)
n = ["سامي", "ليلى", "عمر"]
p("، ".join(n)); p(" و ".join(n)); p(n)
emit("04-lists-basic", L)

# ---------------- 05
L = []; p = lambda *a: L.append(say(*a))
g = [55, 92, 78, 40, 85, 67, 100]
ok = [x for x in g if x >= 60]
p(ok); p(len(ok)); p([x for x in g if x > 80]); p(len([x for x in g if x < 60]))
p(sum(x for x in g if x > 80)); p([x for x in g if x == 100])
p([x + 5 for x in g]); p([x * 2 for x in ok]); p("، ".join(str(x) for x in ok))
p([x for x in g if x % 2 == 0])
def grade(n):
    if n >= 90: return "أ"
    if n >= 80: return "ب"
    if n >= 60: return "ج"
    return "د"
for x in g: p(x, ":", grade(x))
p("الأعلى", max(g), "والأدنى", min(g))
emit("05-filter-map", L)

# ---------------- 06
L = []; p = lambda *a: L.append(say(*a))
words = "قط كلب قط فأر كلب قط".split(" ")
cnt = {}
for w in words: cnt[w] = cnt.get(w, 0) + 1
for k in sorted(cnt): p(k, cnt[k])
p(len(words)); p(len(cnt)); p(sum(cnt.values()))
pr = {"تفاح": 3, "عنب": 5, "موز": 2}
p(pr); pr["موز"] = 4; p(pr); p("عنب" in pr); p("كيوي" in pr); p(pr["موز"]); p(sum(pr.values()))
p({"ب": 1, "ج": 2})
emit("06-dict-wordcount", L)

# ---------------- 07
L = []; p = lambda *a: L.append(say(*a))
ph = "  مرحبا بكم في نهج  "
p("[" + ph.strip() + "]")
c = ph.strip()
p(len(c)); p(c.split(" ")); p(c.replace("نهج", "العربية")); p(c.startswith("مرحبا")); p(c.endswith("نهج"))
p("بكم" in c); p("شكرا" in c)
pal = lambda w: w == w[::-1]
for w in ["نهج", "ساس", "كتاب"]: p(w, pal(w))
j = "الكتاب على الطاولة"
p(len(j.split(" "))); p(" ".join(j.split(" ")[::-1]))
p("عدد الألفات", "الاستفادة العامة".count("ا"))
msg = "سطر أول\nسطر ثان\nسطر ثالث"
p(msg.split("\n"))
for i, t in enumerate(msg.split("\n"), 1): p(i, t)
p("اسمي سامي وعمري 21")
p("3 2 1 انطلق")
emit("07-text-processing", L)

# ---------------- 08
L = []; p = lambda *a: L.append(say(*a))
p(49); p(12); p(5); p(6); p(6 * 4 / 2)
p("أهلا السيد سامي"); p("أهلا الدكتورة ليلى")
p(8 * 5 + 0); p(8 * 5 + 10); p(3 * 3 + 4 * 4); p(16); p(math.gcd(84, 36))
p("======")
def isprime(n):
    if n < 2: return False
    q = 2
    while q * q <= n:
        if n % q == 0: return False
        q += 1
    return True
pl = [i for i in range(1, 31) if isprime(i)]
p(pl); p(len(pl)); p("======"); p(isprime(97)); p(isprime(91))
emit("08-functions", L)

# ---------------- 09
L = []; p = lambda *a: L.append(say(*a))
p(math.gcd(48, 18)); p(math.gcd(2 ** 64, 3 * 2 ** 40))
def fibr(n): return n if n < 2 else fibr(n - 1) + fibr(n - 2)
p(fibr(20))
def hanoi(n, a, b, c):
    if n == 0: return 0
    x = hanoi(n - 1, a, c, b)
    p("انقل القرص", n, "من", a, "إلى", b)
    y = hanoi(n - 1, c, b, a)
    return x + y + 1
cnt = hanoi(3, "أ", "ب", "ج")
p("عدد النقلات", cnt)
p(3 ** 100); p(bin(37)[2:]); p(bin(1024)[2:])
def ack(m, n):
    if m == 0: return n + 1
    if n == 0: return ack(m - 1, 1)
    return ack(m - 1, ack(m, n - 1))
p(ack(2, 3))
emit("09-recursion", L)

# ---------------- 10
L = []; p = lambda *a: L.append(say(*a))
class St:
    def __init__(s, n, g): s.n = n; s.g = g
    def show(s): return 'طالب له اسم "%s" و علامة %d' % (s.n, s.g)
    def ok(s): return s.g >= 50
    def grade(s):
        if s.g >= 90: return "ممتاز"
        if s.g >= 75: return "جيد"
        if s.g >= 50: return "مقبول"
        return "راسب"
    def bonus(s, k):
        s.g += k
        if s.g > 100: s.g = 100
sa, le, om = St("سامي", 70), St("ليلى", 45), St("عمر", 94)
p(sa.show()); p(le.n); p(le.g); p(sa.ok()); p(le.ok()); p(om.grade()); p(le.grade())
le.bonus(10); p(le.show()); sa.bonus(25); p(sa.g); sa.bonus(30); p(sa.g)
tot = 0; passed = 0; best = le
for s_ in [sa, le, om]:
    p(s_.n, s_.g, s_.grade()); tot += s_.g
    if s_.ok(): passed += 1
    if s_.g > best.g: best = s_
p("الناجحون", passed); p("المعدل", tot / 3); p("الأعلى", best.n)
x, y = 3, 4
p(math.sqrt(x * x + y * y)); x += 2
p("نقطة لها س %d و ص %d" % (x, y)); p(x)
emit("10-records-students", L)

# ---------------- 11
L = []; p = lambda *a: L.append(say(*a))
T = 3.14
p("دائرة لها نق 2"); p("نقطة"); p(T * 2 * 2); p(3 * 4); p(0); p(T * 10 * 10)
p("دائرة مساحتها", T * 2 * 2); p("مستطيل مساحته", 12); p("نقطة بلا مساحة"); p("عدد الدوائر", 1)
seq = ["حمراء", "خضراء", "صفراء"]
for i in range(5): p(seq[i % 3])
emit("11-enum-shapes", L)

# ---------------- 12
L = []; p = lambda *a: L.append(say(*a))
days = {1: "السبت", 2: "الأحد", 3: "الاثنين", 4: "الثلاثاء", 5: "الأربعاء", 6: "الخميس", 7: "الجمعة"}
for i in range(1, 9): p(i, days.get(i, "غير معروف"))
p(Ok(13)); p(Ok(-1)); p(Ok(42)); p(Ok(6 / 3)); p(Err("قسمة على صفر")); p(Err("عملية مجهولة"))
p("زوجي"); p("فردي")
for i in range(1, 16):
    if i % 15 == 0: p("فيزباز")
    elif i % 3 == 0: p("فيز")
    elif i % 5 == 0: p("باز")
    else: p(i)
emit("12-match-values", L)

# ---------------- 13
L = []; p = lambda *a: L.append(say(*a))
p(Ok(10 / 4)); p(Err("ما بنقسم على صفر")); p(Ok(1 / 4 * 100)); p(Err("ما بنقسم على صفر"))
p(0); p(9 / 3); p(True); p(False)
p(Ok(12)); p(Err("عمر غير معقول")); p(Err("عمر سالب"))
p("السعر", 5); p("السعر", 10); p("تعذر:", "عمر غير معقول")
emit("13-result-handling", L)

# ---------------- 14
L = []; p = lambda *a: L.append(say(*a))
p(3); p([5, 5, 7, 7]); p("تفاح", 1); p("موز", 3); p([1, 2]); p(2); p(0)
emit("14-mutating-functions", L)

# ---------------- 15
L = []; p = lambda *a: L.append(say(*a))
for n in [0, 15, 16, 99, 1000000]: p(math.isqrt(n))
p(55); p(0); p(7 // 2); p(100 // 7); p("قبل الخرق")
emit("15-contract-x021", L, code="X021")

# ---------------- 16
L = []; p = lambda *a: L.append(say(*a))
p(20); p(25); p(12); p(3 * 4 / 2); p(math.sqrt(25)); p(math.sqrt(169)); p((3 + 8) / 2); p(60)
p("مساحة الساحة", 144); p("نسبة المثلث", (12 * 24 / 2) / 144)
emit("16-modules", L)

# ---------------- 17
L = []; p = lambda *a: L.append(say(*a))
p("ما اسمك؟"); p("أهلا", "سامي"); p("المجموع", 240); p("المعدل", 240 / 3)
p("قرأت", 5, "أرقام"); p("مجموعها", 12 + 7 + 31 + 4 + 19); p("أكبرها", 31); p("تم الحفظ")
emit("17-input-grades", L)

# ---------------- 18
L = []; p = lambda *a: L.append(say(*a))
arr = [29, 3, 17, 8, 41, 3, 12]
srt = sorted(arr)
p(srt); p(arr); p(sorted(arr))
def lin(q, t):
    for i in range(1, len(q) + 1):
        if q[i - 1] == t: return i
    return 0
def binsearch(q, t):
    lo, hi = 1, len(q)
    while lo <= hi:
        mid = (lo + hi) // 2
        if q[mid - 1] == t: return mid
        if q[mid - 1] < t: lo = mid + 1
        else: hi = mid - 1
    return 0
p(lin(arr, 41)); p(lin(arr, 99))
for t in [17, 3, 5, 41]: p(binsearch(srt, t))
p(sorted(["ليلى", "عمر", "خالد", "سامي"])); p([1, 2, 3, 4, 5])
emit("18-sort-search", L)

# ---------------- 19
L = []; p = lambda *a: L.append(say(*a))
cells = [1 if i == 8 else 0 for i in range(1, 16)]
draw = lambda r: "".join("*" if c == 1 else "." for c in r)
def nxt(r):
    out = []
    for i in range(len(r)):
        l = r[i - 1] if i > 0 else 0
        rr = r[i + 1] if i < len(r) - 1 else 0
        out.append(0 if l == rr else 1)
    return out
p(draw(cells))
for _ in range(7):
    cells = nxt(cells); p(draw(cells))
p("الخلايا الحية", sum(cells))
emit("19-automaton", L)

# ---------------- 20
L = []; p = lambda *a: L.append(say(*a))
board = {i: "." for i in range(1, 10)}
lines = [[1,2,3],[4,5,6],[7,8,9],[1,4,7],[2,5,8],[3,6,9],[1,5,9],[3,5,7]]
def win(b):
    for l in lines:
        a, c, d = b[l[0]], b[l[1]], b[l[2]]
        if a != "." and a == c and c == d: return a
    return "."
pl = "X"; made = 0
for mv in [5, 1, 1, 3, 4, 7, 9, 2]:
    if board[mv] != ".":
        p("الخانة", mv, "مشغولة"); continue
    board[mv] = pl; made += 1
    r = win(board)
    if r != ".":
        p("فاز", r, "بعد", made, "حركات"); break
    pl = "O" if pl == "X" else "X"
for r in range(3):
    p("".join(board[r * 3 + c] for c in range(1, 4)))
emit("20-tictactoe", L)

# ---------------- 21
L = []; p = lambda *a: L.append(say(*a))
p("خمّن عددًا بين 1 و 100")
tries = 0
for gs in [50, 25, 40, 30, 37]:
    tries += 1
    if gs > 37: p(gs, "كبير")
    elif gs < 37: p(gs, "صغير")
    else: p(gs, "صح")
p("نجحت بعد", tries, "محاولات")
p("ممتاز" if tries <= 3 else "جيد" if tries <= 6 else "حاول مرة ثانية")
emit("21-guess-game", L)

# ---------------- 22
L = []; p = lambda *a: L.append(say(*a))
dd = ["سبت", "أحد", "اثنين"]
for i in range(1, 4): p(i, dd[i - 1])
p("مجموع أحرف الأسماء", sum(len(x) for x in dd)); p("الرابع:")
emit("22-error-x005", L, code="X005")

# ---------------- 23
L = []; p = lambda *a: L.append(say(*a))
p("برغي", 100); p("برغي", 80); p("فيه مسمار؟", False)
emit("23-error-x006", L, code="X006")

# ---------------- 24
L = []; p = lambda *a: L.append(say(*a))
p((10 + 20 + 30) / 3); p((5 + 6) / 2); p("يوم بلا مبيعات")
emit("24-error-x003", L, code="X003")

# ---------------- 25
L = []; p = lambda *a: L.append(say(*a))
msgb = [72, 101, 108, 108, 111]
x = 0; acc = 0; ones = 0
for b in msgb:
    x ^= b; acc = (acc + b) & 255
    for n in range(8): ones += (b >> n) & 1
comp = (0 - acc) & 255
p("XOR", x); p("المجموع بعرض 8", acc); p("المكمل", comp); p("التحقق", (acc + comp) & 255)
p("عدد الآحاد", ones); p((72).bit_length()); p(202 & 15); p(8 | 3); p(1 << 10); p(1024 >> 3); p(~5)
p(300 & 255); p(((200 + 128) & 255) - 128); p((-1) & 65535); p((2 ** 32 + 5) & 0xFFFFFFFF); p(200)
emit("25-bits-checksum", L)

# ---------------- 26
L = []; p = lambda *a: L.append(say(*a))
def desc(m):
    r = []
    if m & 1: r.append("قراءة")
    if m & 2: r.append("كتابة")
    if m & 4: r.append("تنفيذ")
    if m & 8: r.append("إدارة")
    return "+".join(r)
u = 0; u |= 1; u |= 2
p("الصلاحيات", u); p("يقرأ", bool(u & 1)); p("ينفذ", bool(u & 4)); p(desc(u))
u |= (4 | 8); p(u); p(desc(u))
u &= ~2; p(u); p(desc(u))
u ^= 1; p(u); u ^= 1; p(u)
p("البت 1", (u >> 1) & 1); p("البت 2", (u >> 2) & 1)
for m in range(1, 8): p(m, desc(m))
emit("26-bits-flags", L)

# ---------------- 27
L = []; p = lambda *a: L.append(say(*a))
def h1(data):
    h = 2166136261
    for b in data: h = ((h ^ b) * 16777619) & 0xFFFFFFFF
    return h
def h2(data):
    h = 5381
    for b in data: h = ((h << 5) + h + b) & 0xFFFFFFFF
    return h
def h3(data):
    h = 14695981039346656037
    for b in data: h = ((h ^ b) * 1099511628211) & 0xFFFFFFFFFFFFFFFF
    return h
abc = [97, 98, 99]; nahj = [110, 111, 111, 110]; anoon = [217, 134, 217, 136, 217, 134]
p("فارغ", h1([])); p("abc", h1(abc)); p("nahj", h1(nahj)); p("نهج", h1(anoon))
p("ثانية", h2(abc)); p("ثانية", h2(anoon)); p("64", h3(abc))
v = h1(abc); v = v - (1 << 32) if v >= 1 << 31 else v
p("بإشارة", v)
for w in [abc, nahj, [120]]: p("خانة", h1(w) % 8)
emit("27-bits-hash", L)

# ---------------- 28
L = []; p = lambda *a: L.append(say(*a))
lim = 60; flag = [0] * lim; primes = []
for n in range(2, lim + 1):
    if flag[n - 1] == 0:
        primes.append(n)
        m = n * n
        while m <= lim:
            flag[m - 1] = 1; m += n
p(primes); p(len(primes)); p("المشطوبة", sum(flag)); p("حجم المخزن", lim)
emit("28-buffer-sieve", L)

# ---------------- 29
L = []; p = lambda *a: L.append(say(*a))
ring = [0] * 4; pos = 1; full = 0
for v in [100, 200, 300, 400, 500, 600]:
    ring[pos - 1] = v; pos = pos % 4 + 1
    if full < 4: full += 1
    p("كتبت", v, list(ring))
order = []; q = pos
for _ in range(full):
    order.append(ring[q - 1]); q = q % 4 + 1
p("من الأقدم إلى الأحدث", order); p("المتوسط", sum(ring) / 4)
cp = list(ring); ring[0] = 0; p(cp); p(ring)
emit("29-buffer-ring", L)

# ---------------- 30
L = []; p = lambda *a: L.append(say(*a))
img = [(r * 4 + c) * 17 for r in range(4) for c in range(4)]
p("الأصلية")
for r in range(4): p(img[r * 4:(r + 1) * 4])
img = [255 - v for v in img]
p("المقلوبة")
for r in range(4): p(img[r * 4:(r + 1) * 4])
p("أول بكسل", img[0]); p("تم التحرير")
emit("30-buffer-invert-free", L, code="X028")
print("done")
