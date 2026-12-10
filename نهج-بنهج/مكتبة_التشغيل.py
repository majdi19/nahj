# -*- coding: utf-8 -*-
# Nahj runtime library: embedded verbatim at the top of every compiled file. Python 3.10+, only sys and math.
# Value semantics: lists and dicts are copied on write. A container that gains a second holder gets .s = True
# (set by _s / the insert helpers); every mutation goes through _own, which copies a flagged container first.
import sys
import math


class _L(list):
    s = False


class _D(dict):
    s = False


class _R:
    def __init__(self, ok, v):
        self.ok = ok
        self.v = v


class _K:
    def __init__(self, v):
        self.v = v


_BT = _K(True)
_BF = _K(False)
_M = _K(None)


class _Stop(Exception):
    pass


_LIMIT = 1000000
_BIG = 1 << _LIMIT
# computed once: negating a million-bit integer at every operation would dominate the run time
_LOW = -_BIG
_d = 0


def _fail(msg):
    raise _Stop(msg)


def _die(*values):
    raise _Stop("runtime error")


def _enter():
    global _d
    if _d >= 1999:
        _fail("recursion deeper than the limit")
    _d += 1


def _ret(v):
    global _d
    _d -= 1
    return v


def _s(x):
    if x.__class__ is _L or x.__class__ is _D:
        x.s = True
    return x


# marks a value moved into a call (the caller overwrites its variable with the result)
def _mv(x):
    return x


def _own(x):
    c = x.__class__
    if c is _L:
        return _L(x) if x.s else x
    if c is _D:
        return _D(x) if x.s else x
    _fail("this operation needs a list or a dict")


def _lst(*items):
    for x in items:
        _s(x)
    return _L(items)


def _key(k):
    c = k.__class__
    if c is str or c is int:
        return k
    if c is bool:
        return _BT if k else _BF
    _fail("bad dict key")


def _look(k):
    c = k.__class__
    if c is str or c is int:
        return k
    if c is bool:
        return _BT if k else _BF
    return _M


def _unkey(k):
    return k.v if k.__class__ is _K else k


def _dct(*pairs):
    r = _D()
    for i in range(0, len(pairs), 2):
        r[pairs[i]] = _s(pairs[i + 1])
    return r


def _I(text):
    return int(text)


# ---------------------------------------------------------------- display


def _ff(f):
    if f != f:
        return "غير_رقم"
    if f == math.inf:
        return "∞"
    if f == -math.inf:
        return "-∞"
    if f.is_integer():
        return "%.1f" % f
    r = repr(f)
    if "e" not in r:
        return r
    mant, exp = r.split("e")
    sign = ""
    if mant[0] == "-":
        sign = "-"
        mant = mant[1:]
    dot = mant.find(".")
    if dot < 0:
        dot = len(mant)
    digits = mant.replace(".", "")
    point = dot + int(exp)
    if point <= 0:
        return sign + "0." + "0" * (-point) + digits
    if point >= len(digits):
        return sign + digits + "0" * (point - len(digits)) + ".0"
    return sign + digits[:point] + "." + digits[point:]


def _disp(v, quoted):
    c = v.__class__
    if c is str:
        return '"' + v + '"' if quoted else v
    if c is bool:
        return "صح" if v else "خطأ"
    if c is int:
        return str(v)
    if c is float:
        return _ff(v)
    if v is None:
        return "فراغ"
    if c is _L:
        return "[" + "، ".join([_disp(x, True) for x in v]) + "]"
    if c is _D:
        return "{" + "، ".join([_disp(_unkey(k), True) + ": " + _disp(x, True) for k, x in v.items()]) + "}"
    if c is _R:
        return ("نجاح " if v.ok else "فشل ") + _disp(v.v, True)
    _fail("cannot print this value")


def _say(*values):
    sys.stdout.write(" ".join([_disp(x, False) for x in values]) + "\n")


def _cat(*values):
    return "".join([_disp(x, False) for x in values])


# ---------------------------------------------------------------- logic and comparison


def _b(x):
    if x is True or x is False:
        return x
    # 1 and 0 stand for the two truth values
    if x.__class__ is int and (x == 0 or x == 1):
        return x == 1
    _fail("the condition must be true or false")


def _not(x):
    return not _b(x)


def _eq(a, b):
    ca = a.__class__
    cb = b.__class__
    if ca is cb:
        if ca is _L:
            if a is b:
                return True
            if len(a) != len(b):
                return False
            for x, y in zip(a, b):
                if not _eq(x, y):
                    return False
            return True
        if ca is _D:
            if a is b:
                return True
            if len(a) != len(b):
                return False
            for k, x in a.items():
                if k not in b or not _eq(x, b[k]):
                    return False
            return True
        if ca is _R:
            return a.ok == b.ok and _eq(a.v, b.v)
        return a == b
    if (ca is int and cb is float) or (ca is float and cb is int):
        return a == b
    return False


def _ne(a, b):
    return not _eq(a, b)


def _cmp(a, b):
    ca = a.__class__
    cb = b.__class__
    if (ca is int or ca is float) and (cb is int or cb is float):
        if a < b:
            return -1
        if a > b:
            return 1
        if a == b:
            return 0
        return None
    if ca is str and cb is str:
        return -1 if a < b else (1 if a > b else 0)
    if ca is _L and cb is _L:
        for x, y in zip(a, b):
            o = _cmp(x, y)
            if o is None:
                return None
            if o:
                return o
        return -1 if len(a) < len(b) else (1 if len(a) > len(b) else 0)
    return None


def _order(a, b):
    o = _cmp(a, b)
    if o is None:
        if (a.__class__ is int or a.__class__ is float) and (b.__class__ is int or b.__class__ is float):
            return None
        _fail("cannot compare these values")
    return o


def _lt(a, b):
    if a.__class__ is int and b.__class__ is int:
        return a < b
    o = _order(a, b)
    return o is not None and o < 0


def _le(a, b):
    if a.__class__ is int and b.__class__ is int:
        return a <= b
    o = _order(a, b)
    return o is not None and o <= 0


def _gt(a, b):
    if a.__class__ is int and b.__class__ is int:
        return a > b
    o = _order(a, b)
    return o is not None and o > 0


def _ge(a, b):
    if a.__class__ is int and b.__class__ is int:
        return a >= b
    o = _order(a, b)
    return o is not None and o >= 0


def _in(a, b):
    c = b.__class__
    if c is _L:
        for x in b:
            if _eq(x, a):
                return True
        return False
    if c is str:
        if a.__class__ is not str:
            _fail("only a text can be inside a text")
        return _has(b, a)
    if c is _D:
        return _look(a) in b
    _fail("cannot search in this value")


# ---------------------------------------------------------------- arithmetic


def _size(r):
    if _LOW < r < _BIG:
        return r
    _fail("the result is over the size limit")


def _floats(a, b):
    ca = a.__class__
    cb = b.__class__
    if (ca is int or ca is float) and (cb is int or cb is float):
        return float(a), float(b)
    _fail("this operation needs numbers")


def _add(a, b):
    ca = a.__class__
    cb = b.__class__
    if ca is int and cb is int:
        r = a + b
        return r if _LOW < r < _BIG else _size(r)
    if ca is str and cb is str:
        return a + b
    if ca is _L and cb is _L:
        r = _L(a)
        r.extend(b)
        return r
    x, y = _floats(a, b)
    return x + y


def _sub(a, b):
    if a.__class__ is int and b.__class__ is int:
        r = a - b
        return r if _LOW < r < _BIG else _size(r)
    x, y = _floats(a, b)
    return x - y


def _repeat(seq, n):
    if not -9223372036854775808 <= n <= 9223372036854775807:
        _fail("repeat count too large")
    if n < 0:
        n = 0
    if seq.__class__ is str:
        if not seq:
            return ""
        if len(seq.encode("utf-8")) * n > 1 << 30:
            _fail("the result is over the size limit")
        return seq * n
    if not seq:
        return _L()
    if len(seq) * n > 1 << 26:
        _fail("the result is over the size limit")
    return _L(list(seq) * n)


def _mul(a, b):
    ca = a.__class__
    cb = b.__class__
    if ca is int and cb is int:
        if a and b and a.bit_length() + b.bit_length() - 1 > _LIMIT:
            _fail("the result is over the size limit")
        return _size(a * b)
    if (ca is str or ca is _L) and cb is int:
        return _repeat(a, b)
    if ca is int and (cb is str or cb is _L):
        return _repeat(b, a)
    x, y = _floats(a, b)
    return x * y


def _div(a, b):
    if a.__class__ is int and b.__class__ is int:
        if not b:
            _fail("division by zero")
        return a / b
    x, y = _floats(a, b)
    if y == 0.0:
        _fail("division by zero")
    return x / y


def _floor(q):
    if q != q or q == math.inf or q == -math.inf:
        return q
    r = float(math.floor(q))
    if r == 0.0:
        return math.copysign(0.0, q)
    return r


def _fdiv(a, b):
    if a.__class__ is int and b.__class__ is int:
        if not b:
            _fail("division by zero")
        return _size(a // b)
    x, y = _floats(a, b)
    if y == 0.0:
        _fail("division by zero")
    return _floor(x / y)


def _mod(a, b):
    if a.__class__ is int and b.__class__ is int:
        if not b:
            _fail("division by zero")
        return a % b
    x, y = _floats(a, b)
    if y == 0.0:
        _fail("division by zero")
    return x - y * _floor(x / y)


def _odd(y):
    return y.is_integer() and math.fmod(y, 2.0) != 0.0


def _fpow(x, y):
    try:
        return math.pow(x, y)
    except OverflowError:
        return -math.inf if x < 0 and _odd(y) else math.inf
    except ValueError:
        if x == 0.0:
            return -math.inf if math.copysign(1.0, x) < 0 and _odd(y) else math.inf
        return math.nan


def _pow(a, b):
    if a.__class__ is int and b.__class__ is int:
        if b < 0:
            if not a:
                _fail("division by zero")
            return _fpow(float(a), float(b))
        if a == 0:
            return 1 if b == 0 else 0
        if a == 1:
            return 1
        if a == -1:
            return -1 if b % 2 else 1
        if b > _LIMIT or (a.bit_length() - 1) * b + 1 > _LIMIT:
            _fail("the result is over the size limit")
        return _size(a ** b)
    x, y = _floats(a, b)
    return _fpow(x, y)


def _neg(a):
    if a.__class__ is int or a.__class__ is float:
        return -a
    _fail("cannot negate this value")


# ---------------------------------------------------------------- grapheme clusters (UAX 29, tables measured from lang0)

_EXT = "@EXT@"
_PRE = "@PRE@"
_PICT = "@PICT@"
_CTRL = "@CTRL@"
_tables = []


def _set(text):
    out = set()
    for part in text.split(","):
        lo, _, hi = part.partition("-")
        out.update(range(int(lo, 16), int(hi or lo, 16) + 1))
    return out


def _class(c):
    ext, pre, pict, ctrl = _tables
    if c == 13:
        return "CR"
    if c == 10:
        return "LF"
    if c < 32 or c in ctrl:
        return "C"
    if c == 0x200D:
        return "Z"
    if c in ext:
        return "E"
    if c in pre:
        return "P"
    if c in pict:
        return "X"
    if 0x1F1E6 <= c <= 0x1F1FF:
        return "R"
    if 0x1100 <= c <= 0x115F or 0xA960 <= c <= 0xA97C:
        return "L"
    if 0x1160 <= c <= 0x11A7 or 0xD7B0 <= c <= 0xD7C6:
        return "V"
    if 0x11A8 <= c <= 0x11FF or 0xD7CB <= c <= 0xD7FB:
        return "T"
    if 0xAC00 <= c <= 0xD7A3:
        return "LVT" if (c - 0xAC00) % 28 else "LV"
    return "O"


def _gr(s):
    if s.isascii() and "\r" not in s:
        return list(s)
    if not _tables:
        _tables.extend([_set(_EXT), _set(_PRE), _set(_PICT), _set(_CTRL)])
    out = []
    cur = ""
    prev = ""
    pict = 0
    flags = 0
    for ch in s:
        k = _class(ord(ch))
        if not cur:
            join = False
        elif prev == "CR" and k == "LF":
            join = True
        elif prev in ("CR", "LF", "C") or k in ("CR", "LF", "C"):
            join = False
        elif prev == "L" and k in ("L", "V", "LV", "LVT"):
            join = True
        elif prev in ("LV", "V") and k in ("V", "T"):
            join = True
        elif prev in ("LVT", "T") and k == "T":
            join = True
        elif k in ("E", "Z") or prev == "P":
            join = True
        elif k == "X" and pict == 2:
            join = True
        elif k == "R" and prev == "R":
            join = flags % 2 == 1
        else:
            join = False
        if join:
            cur += ch
        else:
            if cur:
                out.append(cur)
            cur = ch
        if k == "X":
            pict = 1
        elif k == "Z" and pict == 1:
            pict = 2
        elif k != "E" or pict != 1:
            pict = 0
        flags = flags + 1 if k == "R" else 0
        prev = k
    if cur:
        out.append(cur)
    return out


# ---------------------------------------------------------------- built-ins


def _text_arg(x):
    if x.__class__ is not str:
        _fail("this built-in needs a text")
    return x


def _list_arg(x):
    if x.__class__ is not _L:
        _fail("this built-in needs a list")
    return x


def _dict_arg(x):
    if x.__class__ is not _D:
        _fail("this built-in needs a dict")
    return x


def _int(x):
    if x.__class__ is not int or not -9223372036854775808 <= x <= 9223372036854775807:
        _fail("this needs a small integer")
    return x


def _index(i, n):
    k = n + i if i < 0 else i - 1
    if i != 0 and 0 <= k < n:
        return k
    _fail("position out of range")


# length and positions, as the engine counts them: an all-ASCII text counts its bytes (CR and LF are two there)
def _units(s):
    return list(s) if s.isascii() else _gr(s)


def _len(x):
    c = x.__class__
    if c is str:
        return len(_units(x))
    if c is _L or c is _D:
        return len(x)
    _fail("this value has no length")


def _item(n, p_from):
    i = _int(n)
    if p_from.__class__ is _L:
        return p_from[_index(i, len(p_from))]
    parts = _units(_text_arg(p_from))
    return parts[_index(i, len(parts))]


def _value(k, p_from):
    d = _dict_arg(p_from)
    key = _key(k)
    if key not in d:
        _fail("missing dict key")
    return d[key]


def _text(x):
    return _disp(x, False)


def _contains(x, p_on):
    c = x.__class__
    if c is _L:
        return _in(p_on, x)
    if c is str:
        return _has(x, _text_arg(p_on))
    if c is _D:
        return _look(p_on) in x
    _fail("cannot search in this value")


def _replace(x, p_from, p_to):
    _text_arg(x)
    _text_arg(p_from)
    _text_arg(p_to)
    if not p_from:
        return x
    return p_to.join(_parts(x, p_from))


def _chr(x):
    if x.__class__ is not int or not 0 <= x <= 0x10FFFF or 0xD800 <= x <= 0xDFFF:
        _fail("a code point number is needed")
    return chr(x)


def _chars(x):
    return _L(_gr(_text_arg(x)))


_SPACE = "\t\n\x0b\x0c\r \x85\xa0                　"


def _latin(s):
    out = []
    for ch in s:
        c = ord(ch)
        if 0x660 <= c <= 0x669:
            ch = chr(48 + c - 0x660)
        elif 0x6F0 <= c <= 0x6F9:
            ch = chr(48 + c - 0x6F0)
        elif c == 0x66B:
            ch = "."
        elif c == 0x2212:
            ch = "-"
        out.append(ch)
    return "".join(out)


def _digits(t):
    return bool(t) and all("0" <= ch <= "9" for ch in t)


def _toint(x):
    c = x.__class__
    if c is int:
        return x
    if c is bool:
        return 1 if x else 0
    if c is float:
        return _size(int(x))
    if c is str:
        t = _latin(x.strip(_SPACE))
        body = t[1:] if t[:1] in ("+", "-") else t
        if _digits(body) and len(body) <= 302002:
            n = int(t)
            if _LOW < n < _BIG:
                return _R(True, n)
        return _R(False, "«" + x + "» ليس عددًا صحيحًا")
    _fail("this needs a number or a text")


def _tofloat(x):
    c = x.__class__
    if c is int or c is float:
        return float(x)
    if c is str:
        t = _latin(x.strip(_SPACE))
        if t and all(ch in "0123456789.+-" for ch in t) and any("0" <= ch <= "9" for ch in t):
            try:
                f = float(t)
            except ValueError:
                f = math.inf
            if f != math.inf and f != -math.inf:
                return _R(True, f)
        return _R(False, "«" + x + "» ليس عددًا")
    _fail("this needs a number or a text")


def _keys(x):
    return _L([_unkey(k) for k in _dict_arg(x)])


def _values(x):
    return _L(_dict_arg(x).values())


def _split(x, p_at):
    _text_arg(x)
    _text_arg(p_at)
    if not p_at:
        return _L(_gr(x))
    return _L(_parts(x, p_at))


# the whole-letter rule of the engine: a match starts and ends at a letter boundary (CR|LF counts as one);
# in split, replace, contains and ends, a search text starting with a combining mark matches anywhere
def _cuts(x):
    cuts = {0}
    n = 0
    for g in _gr(x):
        n += len(g)
        cuts.add(n)
    for i in range(1, len(x)):
        if x[i - 1] == "\r" and x[i] == "\n":
            cuts.add(i)
    return cuts


def _parts(x, sep):
    if x.isascii() or sep not in x or (not sep[0].isascii() and len(_gr("a" + sep[0])) == 1):
        return x.split(sep)
    cuts = _cuts(x)
    parts = []
    last = start = 0
    while True:
        at = x.find(sep, start)
        if at < 0:
            break
        end = at + len(sep)
        if at in cuts and end in cuts:
            parts.append(x[last:at])
            last = start = end
        else:
            start = at + 1
    parts.append(x[last:])
    return parts


def _has(x, n):
    return not n or (n in x and len(_parts(x, n)) > 1)


def _lines(x):
    parts = _text_arg(x).split("\n")
    last = parts.pop()
    out = _L([p[:-1] if p.endswith("\r") else p for p in parts])
    if last:
        out.append(last)
    return out


def _trim(x):
    return _text_arg(x).strip(_SPACE)


def _starts(x, p_with):
    _text_arg(x)
    _text_arg(p_with)
    return x.startswith(p_with) and (x.isascii() or len(p_with) in _cuts(x))


def _ends(x, p_with):
    _text_arg(x)
    _text_arg(p_with)
    if not x.endswith(p_with):
        return False
    if x.isascii() or (p_with and not p_with[0].isascii() and len(_gr("a" + p_with[0])) == 1):
        return True
    return len(x) - len(p_with) in _cuts(x)


def _join(x, p_with=_M):
    _list_arg(x)
    sep = "" if p_with is _M else _text_arg(p_with)
    return sep.join([_disp(v, False) for v in x])


def _reversed(x):
    if x.__class__ is _L:
        return _L(x[::-1])
    return "".join(_gr(_text_arg(x))[::-1])


class _Key:
    def __init__(self, v):
        self.v = v

    def __lt__(self, other):
        return _cmp(self.v, other.v) == -1


def _sorted_list(x):
    if x:
        first = x[0]
        for v in x:
            if _cmp(first, v) is None or _cmp(v, v) is None:
                _fail("cannot sort values of different kinds")
    return _L(sorted(x, key=_Key))


def _sorted(x):
    return _sorted_list(_list_arg(x))


def _sum(x):
    _list_arg(x)
    total = 0
    real = None
    for v in x:
        c = v.__class__
        if c is int:
            if real is None:
                total = _size(total + v)
            else:
                real += float(v)
        elif c is float:
            if real is None:
                real = float(total)
            real += v
        else:
            _fail("sum needs numbers only")
    return total if real is None else real


def _avg(x):
    if not _list_arg(x):
        _fail("average of an empty list")
    s = _sum(x)
    if s.__class__ is int:
        return s / len(x)
    return s / float(len(x))


def _extreme(x, want):
    items = x if x.__class__ is _L else [x]
    if not items:
        _fail("empty list")
    best = items[0]
    for v in items[1:]:
        o = _cmp(v, best)
        if o is None:
            _fail("values cannot be compared")
        if o == want:
            best = v
    return _s(best)


def _max(x):
    return _extreme(x, 1)


def _min(x):
    return _extreme(x, -1)


def _abs(x):
    if x.__class__ is int or x.__class__ is float:
        return abs(x)
    _fail("this needs a number")


def _half_away(x):
    if x != x or x == math.inf or x == -math.inf:
        return x
    a = abs(x)
    r = math.floor(a)
    if a - r >= 0.5:
        r += 1
    return math.copysign(float(r), x)


def _round(x, p_to=_M):
    digits = 0 if p_to is _M else _int(p_to)
    if x.__class__ is int:
        return x
    if x.__class__ is not float:
        _fail("this needs a number")
    if digits <= 0:
        return int(_half_away(x))
    p = float(10 ** min(digits, 15))
    return _half_away(x * p) / p


def _edge(x, at):
    if x.__class__ is _L:
        if not x:
            _fail("position out of range")
        return x[at]
    parts = _units(_text_arg(x))
    if not parts:
        _fail("position out of range")
    return parts[at]


def _first(x):
    return _edge(x, 0)


def _last(x):
    return _edge(x, -1)


def _sqrt(x):
    if x.__class__ is not int and x.__class__ is not float:
        _fail("this needs a number")
    if x.__class__ is int and x < -9223372036854775808:
        _fail("square root of a negative number")
    f = float(x)
    if f < 0.0:
        _fail("square root of a negative number")
    return math.sqrt(f)


def _typename(x):
    c = x.__class__
    if c is bool:
        return "منطقي"
    if c is int:
        return "صحيح"
    if c is float:
        return "عشري"
    if c is str:
        return "نص"
    if c is _L:
        return "قائمة"
    if c is _D:
        return "قاموس"
    if c is _R:
        return "نتيجة"
    return "فراغ"


# ---------------------------------------------------------------- mutating built-ins (t is already owned)


def _append(v, t):
    _list_arg(t).append(_s(v))


def _remove(v, t):
    if t.__class__ is _L:
        return t.pop(_index(_int(v), len(t)))
    key = _key(v)
    if key not in _dict_arg(t):
        _fail("missing dict key")
    return t.pop(key)


def _put(v, at, t):
    if t.__class__ is _D:
        t[_key(at)] = _s(v)
    else:
        _list_arg(t)
        t[_index(_int(at), len(t))] = _s(v)


def _sort_in(t):
    t[:] = _sorted_list(_list_arg(t))


def _rev_in(t):
    _list_arg(t).reverse()


# ---------------------------------------------------------------- loops, input, entry


def _range(a, b, down):
    if down:
        return range(a, b - 1, -1)
    return range(a, b + 1)


def _each(x):
    c = x.__class__
    if c is _L:
        x.s = True
        return x
    if c is str:
        return _gr(x)
    if c is _D:
        return [_unkey(k) for k in x]
    _fail("cannot loop over this value")


def _source():
    if len(sys.argv) > 1:
        with open(sys.argv[1], "rb") as f:
            data = f.read()
    else:
        data = sys.stdin.buffer.read()
    return data.decode("utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")


def _run(main):
    sys.setrecursionlimit(12000)
    if hasattr(sys, "set_int_max_str_digits"):
        sys.set_int_max_str_digits(0)
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    try:
        main()
        sys.stdout.flush()
    except Exception as e:
        sys.stdout.flush()
        sys.stderr.write("error: " + type(e).__name__ + ": " + str(e)[:200] + "\n")
        sys.exit(1)


# ---------------------------------------------------------------- compiled program
