#@result | show
class Ok:
    ok = True
    _n = "⟦kw.success⟧"
    _b = True

    def __init__(self, value):
        self.value = value

    def __eq__(self, other):
        return type(other) is Ok and self.value == other.value

    __match_args__ = ("value",)


class Err:
    ok = False
    _n = "⟦kw.fail⟧"
    _b = True

    def __init__(self, value):
        self.value = value if isinstance(value, str) else _nahj_show(value)

    def __eq__(self, other):
        return type(other) is Err and self.value == other.value

    __match_args__ = ("value",)

#@option | show
class Some:
    ok = True
    _n = "⟦variant.some⟧"
    _b = True

    def __init__(self, value):
        self.value = value

    def __eq__(self, other):
        return type(other) is Some and self.value == other.value

    __match_args__ = ("value",)


class Nothing:
    ok = False
    value = None
    _n = "⟦kw.no⟧ ⟦ctx.nothing⟧"
    _b = True

    def __eq__(self, other):
        return type(other) is Nothing


NOTHING = Nothing()

#@ensures
def _nahj_ensures(check):
    def wrap(function):
        def checked(*args, **kwargs):
            result = function(*args, **kwargs)
            assert check(result, *args, **kwargs)
            return result

        return checked

    return wrap

#@show
def _nahj_float(f):
    if f != f:
        return "غير_رقم"
    if f in (float("inf"), float("-inf")):
        return "∞" if f > 0 else "-∞"
    s = repr(f)
    if "e" in s or "E" in s:
        from decimal import Decimal
        s = format(Decimal(s), "f")
    return s if "." in s else s + ".0"


def _nahj_show(v, q=False):
    if v is True:
        return "⟦kw.true⟧"
    if v is False:
        return "⟦kw.false⟧"
    if v is None:
        return "⟦type.unit⟧"
    t = type(v)
    if t is str:
        return '"' + v + '"' if q else v
    if t is int:
        return str(v)
    if t is float:
        return _nahj_float(v)
    if t is list or t is tuple:
        return "[" + "، ".join([_nahj_show(x, True) for x in v]) + "]"
    if t is dict:
        return "{" + "، ".join([_nahj_show(k, True) + ": " + _nahj_show(x, True) for k, x in v.items()]) + "}"
    n = getattr(v, "_n", None)
    if n is None:
        return str(v)
    if getattr(v, "_b", False):
        if getattr(v, "ok", False) or n == "⟦kw.fail⟧":
            return n + " " + _nahj_show(v.value, True)
        return n
    fs = getattr(v, "_f", ())
    if not fs:
        return n
    w = " ⟦kw.has=⟧ " if n.endswith(("ة", "ى", "اء")) else " ⟦kw.has⟧ "
    return n + w + " ⟦kw.and⟧ ".join([an + " " + _nahj_show(getattr(v, py), True) for an, py in fs])

#@num | askdigits bigprint
def _nahj_num(s):
    if len(s) < 19 and s.isascii() and s.isdigit():
        return int(s)
    t = s.strip().translate(_NAHJ_DIGITS)
    if _nahj_isint(t) and len(t) <= 301100:
        n = int(t)
        if n.bit_length() <= 1000000:
            return n
    if _NAHJ_FLT.issuperset(t) and any(c in "0123456789" for c in t):
        try:
            return float(t)
        except ValueError:
            pass
    return s

#@askzero | num askdigits
def _nahj_answer(s):
    # an answer with a superfluous leading zero (079..., 007) stays text
    t = s.strip().translate(_NAHJ_DIGITS)
    if t[:1] in ("+", "-"):
        t = t[1:]
    if t[:1] == "0" and "0" <= t[1:2] <= "9":
        return s
    return _nahj_num(s)

#@ask | askzero
def _nahj_line(prompt=""):
    return input(prompt)


def _nahj_ask(prompt=""):
    return _nahj_answer(input(prompt))

#@askfast | askzero
def _nahj_line(prompt=""):
    return sys.stdin.readline().rstrip("\r\n")


def _nahj_ask(prompt=""):
    return _nahj_answer(sys.stdin.readline().rstrip("\r\n"))

#@askdigits
_NAHJ_DIGITS = str.maketrans("٠١٢٣٤٥٦٧٨٩۰۱۲۳۴۵۶۷۸۹٫−", "01234567890123456789.-")
_NAHJ_FLT = frozenset("0123456789.+-")


def _nahj_isint(t):
    b = t[1:] if t[:1] in ("+", "-") else t
    return b.isascii() and b.isdigit()

#@asknum
def _nahj_ask_num(prompt=""):
    while True:
        v = _nahj_num(_nahj_line(prompt))
        if not isinstance(v, str):
            return v
        print("أدخل عددًا")

#@bigprint
# Nahj prints every integer up to its own size limit: lift Python's 4300-digit limit on int <-> str.
if hasattr(sys, "set_int_max_str_digits"):
    sys.set_int_max_str_digits(0)

#@toobig
_NAHJ_MAX_BITS = 1000000


def _nahj_too_big():
    sys.exit("خطأ [X004]: الناتج أكبر من المسموح: الأرقام الصحيحة لحد مليون بت (حوالي ٣٠١ ألف خانة).")

#@bigplain | toobig
def _nahj_big(r):
    if r.bit_length() > _NAHJ_MAX_BITS:
        _nahj_too_big()
    return r

#@bigadd | toobig
class _NahjBig(int):  # a huge integer checks the size limit in its own + and -
    pass


def _nahj_big(r):
    if type(r) is int and r.bit_length() > 500000:
        if r.bit_length() > _NAHJ_MAX_BITS:
            _nahj_too_big()
        return _NahjBig(r)
    return r


for _op in "add radd sub rsub mul rmul floordiv mod rmod neg abs".split():
    setattr(_NahjBig, f"__{_op}__", lambda *xs, f=getattr(int, f"__{_op}__"): _nahj_big(f(*xs)))

#@bigmath | bigplain
def _nahj_check(r):
    return _nahj_big(r)


def _nahj_fact(n):
    # n! has more than n * log2(n / e) bits: refused before any work when that is certainly over the limit
    if isinstance(n, int) and n > 20 and n * (math.log2(n) - 1.4426950408889634) > _NAHJ_MAX_BITS * 1.01:
        _nahj_too_big()
    return _nahj_check(math.factorial(n))


def _nahj_comb(n, k):
    if isinstance(n, int) and isinstance(k, int) and 0 < k <= n:
        k = min(k, n - k)
        if k > 0 and k * (math.log2(n) - math.log2(k)) > _NAHJ_MAX_BITS * 1.01:  # C(n, k) >= (n / k) ** k
            _nahj_too_big()
    return _nahj_check(math.comb(n, k))


def _nahj_perm(n, k=None):
    k = n if k is None else k
    if isinstance(n, int) and isinstance(k, int) and 0 < k <= n and k * math.log2(n - k + 1) > _NAHJ_MAX_BITS * 1.01:  # n! / (n - k)! >= (n - k + 1) ** k
        _nahj_too_big()
    return _nahj_check(math.perm(n, k))

#@i64 | toobig
def _nahj_i64(n):
    if isinstance(n, int) and not -(2 ** 63) <= n < 2 ** 63:
        _nahj_too_big()
    return n

#@bigmul | bigplain bigprint
def _nahj_mul(a, b):
    if isinstance(a, int) and isinstance(b, int):
        if a.bit_length() + b.bit_length() - 1 > _NAHJ_MAX_BITS:
            _nahj_too_big()
        r = a * b
        return _nahj_big(r) if r.bit_length() > 500000 else r
    return a * b

#@bigpow | bigmul
def _nahj_ipow(a, b):
    if isinstance(a, int) and isinstance(b, int) and b > 1 and abs(a) > 1:
        if b > _NAHJ_MAX_BITS or (abs(a).bit_length() - 1) * b + 1 > _NAHJ_MAX_BITS:
            _nahj_too_big()
        return _nahj_big(a ** b)
    return a ** b

#@fmod
def _nahj_floor(q):
    if q != q or q == 0 or q in (float("inf"), float("-inf")):
        return q
    return float(math.floor(q))


def _nahj_mod(x, y):
    if isinstance(x, int) and isinstance(y, int):
        return x % y
    # باقٍ عشري دقيق (fmod مع تصحيح الإشارة): هذا ما يفعله «%» في بايثون
    return x % y


def _nahj_floordiv(x, y):
    if isinstance(x, int) and isinstance(y, int):
        return x // y
    return _nahj_floor(x / y)

#@pow
def _nahj_pow(x, y):
    if isinstance(x, int) and isinstance(y, int):
        return x ** y
    try:
        r = float(x) ** float(y)
    except OverflowError:
        return float("inf")
    except ZeroDivisionError:
        return float("inf")
    return float("nan") if isinstance(r, complex) else r

#@sum
def _nahj_sum(xs):
    t = 0
    for x in xs:
        t += x
    return t

#@round | i64
def _nahj_round(x, n=0):
    _nahj_i64(n)
    if isinstance(x, int):
        return x
    if n <= 0:
        r = math.floor(abs(x) + 0.5)
        return int(r if x >= 0 else -r)
    p = 10.0 ** min(n, 15)
    y = x * p
    r = math.floor(abs(y) + 0.5)
    return (r if y >= 0 else -r) / p

#@toint | result askdigits bigprint bigplain
def _nahj_int(x):
    if isinstance(x, str):
        t = x.strip().translate(_NAHJ_DIGITS)
        if _nahj_isint(t) and len(t) <= 301100 and int(t).bit_length() <= 1000000:
            return Ok(_nahj_big(int(t)))  # a huge one keeps checking the limit in its + and -
        return Err("«" + x + "» ليس عددًا صحيحًا")
    return _nahj_big(int(x))

#@tofloat | result num
def _nahj_float_of(x):
    if isinstance(x, str):
        r = _nahj_num(x)
        if isinstance(r, str):
            return Err("«" + x + "» ليس عددًا")
        return Ok(float(r))
    return float(x)

#@pos
def _nahj_pos(n):
    if n < 1:
        raise IndexError("الموقع %d خارج الحدود: العد بنهج من 1" % n)
    return n - 1

#@at | pos seq
def _nahj_at(c, k):
    if isinstance(c, dict):
        return c[k]
    return _nahj_seq(c)[_nahj_pos(k)]

#@put | pos
def _nahj_put(c, k, v):
    if isinstance(c, dict):
        c[k] = v
    else:
        c[_nahj_pos(k)] = v

#@remove | pos
def _nahj_remove(c, k):
    if isinstance(c, dict):
        return c.pop(k)
    return c.pop(_nahj_pos(k))

#@graphemes
# letters as Nahj counts them (grapheme clusters, UAX 29): a letter with its marks is one
import unicodedata

def _nahj_kind(ch):
    c = ord(ch)
    if ch == "\r" or ch == "\n":
        return ch
    if 0x1F1E6 <= c <= 0x1F1FF:
        return "flag"
    if 0x1100 <= c <= 0x115F or 0xA960 <= c <= 0xA97C:
        return "L"
    if 0x1160 <= c <= 0x11A7 or 0xD7B0 <= c <= 0xD7C6:
        return "V"
    if 0x11A8 <= c <= 0x11FF or 0xD7CB <= c <= 0xD7FB:
        return "T"
    if 0xAC00 <= c <= 0xD7A3:
        return "LVT" if (c - 0xAC00) % 28 else "LV"
    if 0x600 <= c <= 0x605 or c in (0x6DD, 0x70F, 0x890, 0x891, 0x8E2, 0xD4E, 0x110BD, 0x110CD):
        return "pre"
    if c == 0x200D:
        return "zwj"
    cat = unicodedata.category(ch)
    if cat[0] == "M" or c in (0x200C, 0xE33, 0xEB3, 0xFF9E, 0xFF9F) or 0x1F3FB <= c <= 0x1F3FF or 0xE0020 <= c <= 0xE007F:
        return "ext"
    if cat in ("Cc", "Cf", "Zl", "Zp"):
        return "ctl"
    if 0x1F000 <= c <= 0x1FAFF or 0x2600 <= c <= 0x27BF or 0x2300 <= c <= 0x23FF or 0x2B00 <= c <= 0x2BFF or 0x2194 <= c <= 0x21AA or c in (0xA9, 0xAE, 0x203C, 0x2049, 0x2122, 0x2139):
        return "pic"
    return ""

def _nahj_gr(s):
    if s.isascii() and "\r" not in s:
        return list(s)
    out = []
    prev = None
    pic = flags = 0
    for ch in s:
        k = _nahj_kind(ch)
        if prev is None:
            join = False
        elif prev == "\r" and k == "\n":
            join = True
        elif prev in ("\r", "\n", "ctl") or k in ("\r", "\n", "ctl"):
            join = False
        elif k in ("ext", "zwj") or prev == "pre":
            join = True
        elif prev == "L":
            join = k in ("L", "V", "LV", "LVT")
        elif prev in ("LV", "V"):
            join = k in ("V", "T")
        elif prev in ("LVT", "T"):
            join = k == "T"
        elif k == "pic":
            join = pic == 2
        elif k == "flag":
            join = flags % 2 == 1
        else:
            join = False
        if join:
            out[-1] += ch
        else:
            out.append(ch)
        if k == "pic":
            pic = 1
        elif k == "zwj" and pic == 1:
            pic = 2
        elif k != "ext" or pic != 1:
            pic = 0
        flags = flags + 1 if k == "flag" else 0
        prev = k
    return out

#@len | graphemes
def _nahj_len(x):
    return len(_nahj_gr(x)) if isinstance(x, str) else len(x)

#@seq | graphemes
def _nahj_seq(x):
    return _nahj_gr(x) if isinstance(x, str) else x

#@reversed | graphemes
def _nahj_reversed(x):
    return "".join(_nahj_gr(x)[::-1]) if isinstance(x, str) else x[::-1]

#@match | graphemes
# a match starts and ends between whole letters (CR|LF also splits). A searched text that starts with a mark (haraka)
# matches anywhere, except at the start of a text
def _nahj_is_mark(s):
    return s != "" and not s[0].isascii() and len(_nahj_gr("a" + s[0])) == 1

def _nahj_cuts(s):
    cuts = {0}
    n = 0
    for g in _nahj_gr(s):
        n += len(g)
        cuts.add(n)
    cuts.update(i for i in range(1, len(s)) if s[i - 1] == "\r" and s[i] == "\n")
    return cuts

def _nahj_parts(s, sep):
    if s.isascii() or sep not in s or _nahj_is_mark(sep):
        return s.split(sep)
    cuts = _nahj_cuts(s)
    parts = []
    last = start = 0
    while True:
        at = s.find(sep, start)
        if at < 0:
            break
        end = at + len(sep)
        if at in cuts and end in cuts:
            parts.append(s[last:at])
            last = start = end
        else:
            start = at + 1
    parts.append(s[last:])
    return parts

#@in | match
def _nahj_in(x, c):
    if isinstance(c, str) and isinstance(x, str):
        return x == "" or (x in c and len(_nahj_parts(c, x)) > 1)
    return x in c

#@split | match
def _nahj_split(s, sep):
    return _nahj_parts(s, sep) if sep else _nahj_gr(s)

#@replace | match
def _nahj_replace(s, a, b):
    return b.join(_nahj_parts(s, a)) if a else s

#@starts | match
def _nahj_starts(s, x):
    return s.startswith(x) and (s.isascii() or len(x) in _nahj_cuts(s))

#@ends | match
def _nahj_ends(s, x):
    return s.endswith(x) and (s.isascii() or _nahj_is_mark(x) or len(s) - len(x) in _nahj_cuts(s))

#@ord
def _nahj_ord(s):
    if not isinstance(s, str) or len(s) != 1:
        raise ValueError("المطلوب حرف واحد (رمز يونيكود واحد)")
    return ord(s)

#@slice | seq
def _nahj_slice(c, a, b):
    s = _nahj_seq(c)
    if isinstance(a, bool) or isinstance(b, bool) or not isinstance(a, int) or not isinstance(b, int):
        raise TypeError("موقع المدى لازم يكون رقمًا صحيحًا")
    if a < 1 or b < a - 1 or b > len(s):
        raise IndexError("المدى من %d إلى %d خارج الحدود (عدد العناصر %d): العد بنهج من 1 والمدى شامل الطرفين" % (a, b, len(s)))
    r = s[a - 1:b]
    return "".join(r) if isinstance(c, str) else r

#@upper
def _nahj_upper(s):
    if not isinstance(s, str):
        raise TypeError("المطلوب نص")
    return s.translate(str.maketrans("abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"))

#@lower
def _nahj_lower(s):
    if not isinstance(s, str):
        raise TypeError("المطلوب نص")
    return s.translate(str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz"))

#@chr
def _nahj_chr(n):
    if isinstance(n, bool) or not isinstance(n, int) or not 0 <= n <= 0x10FFFF or 0xD800 <= n <= 0xDFFF:
        raise ValueError("رقم حرف غير صالح")
    return chr(n)

#@cond
def _nahj_cond(x):
    if x is True or x is False:
        return x
    # 1 and 0 stand for the two truth values
    if type(x) is int and (x == 0 or x == 1):
        return x == 1
    raise TypeError("يجب أن يكون الشرط ⟦kw.true⟧ أو ⟦kw.false⟧")

#@files | result
def _nahj_read(path):
    try:
        with open(path, encoding="utf-8-sig") as f:
            return Ok(f.read())
    except OSError:
        return Err("الملف «" + path + "» غير موجود")


def _nahj_write(text, path, mode="w"):
    try:
        with open(path, mode, encoding="utf-8") as f:
            f.write(text)
        return Ok(None)
    except OSError:
        return Err("تعذّرت كتابة الملف «" + path + "»")
