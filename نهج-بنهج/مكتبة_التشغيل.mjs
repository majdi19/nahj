// Nahj runtime for the wasm backend. Mirrors مكتبة_التشغيل.py (same semantics, same limits).
// Values (anyref at the wasm boundary): int = number (safe integer) or bigint (outside it); float = F; text = string;
// bool = boolean; فراغ = undefined; list = L; dict = D; result = R. null = "unset" / missing argument.
// Value semantics: a container that gains a second holder gets .s = true; mutation goes through own(), which copies.
import fs from "node:fs";

class Stop extends Error {}
class F { constructor(v) { this.v = v; } }
class L { constructor(a) { this.a = a; this.s = false; } }
class D { constructor(m) { this.m = m; this.s = false; } }
class R { constructor(ok, v) { this.ok = ok; this.v = v; } }

const fail = (msg) => { throw new Stop(msg); };
// `info`: what the Arabic message of the engine needs (أخطاء_التشغيل.mjs)
const failWith = (msg, info) => { const e = new Stop(msg); e.info = info; throw e; };
const MAX = Number.MAX_SAFE_INTEGER;
const BMAX = BigInt(MAX);
const LIMIT = 1000000;
const BIG = 1n << BigInt(LIMIT);
const LOW = -BIG;

const isInt = (x) => typeof x === "number" || typeof x === "bigint";
const isNum = (x) => typeof x === "number" || typeof x === "bigint" || x instanceof F;

// canonical int from a bigint
function norm(r) {
  if (r <= BMAX && r >= -BMAX) return Number(r);
  if (r < BIG && r > LOW) return r;
  fail("the result is over the size limit");
}
function toFloat(x) {
  if (typeof x === "number") return x;
  if (x instanceof F) return x.v;
  const f = Number(x);
  if (!Number.isFinite(f)) fail("int too large to convert to float");
  return f;
}
function bitLen(a) {
  if (a < 0) a = -a;
  if (typeof a === "number") a = BigInt(a);
  if (a === 0n) return 0;
  const h = a.toString(16);
  return (h.length - 1) * 4 + (32 - Math.clz32(parseInt(h[0], 16)));
}

// ---------------------------------------------------------------- display

function ff(f) {
  if (f !== f) return "غير_رقم";
  if (f === Infinity) return "∞";
  if (f === -Infinity) return "-∞";
  if (Number.isInteger(f)) return Object.is(f, -0) ? "-0.0" : BigInt(f).toString() + ".0";
  const r = String(f);
  const e = r.indexOf("e");
  if (e < 0) return r;
  let mant = r.slice(0, e);
  const exp = parseInt(r.slice(e + 1), 10);
  let sign = "";
  if (mant[0] === "-") { sign = "-"; mant = mant.slice(1); }
  let dot = mant.indexOf(".");
  if (dot < 0) dot = mant.length;
  const digits = mant.replace(".", "");
  const point = dot + exp;
  if (point <= 0) return sign + "0." + "0".repeat(-point) + digits;
  if (point >= digits.length) return sign + digits + "0".repeat(point - digits.length) + ".0";
  return sign + digits.slice(0, point) + "." + digits.slice(point);
}

function disp(v, quoted) {
  switch (typeof v) {
    case "string": return quoted ? '"' + v + '"' : v;
    case "boolean": return v ? "صح" : "خطأ";
    case "number":
    case "bigint": return String(v);
    case "undefined": return "فراغ";
  }
  if (v instanceof F) return ff(v.v);
  if (v instanceof L) return "[" + v.a.map((x) => disp(x, true)).join("، ") + "]";
  if (v instanceof D) {
    const parts = [];
    for (const [k, x] of v.m) parts.push(disp(k, true) + ": " + disp(x, true));
    return "{" + parts.join("، ") + "}";
  }
  if (v instanceof R) return (v.ok ? "نجاح " : "فشل ") + disp(v.v, true);
  fail("cannot print this value");
}

let outText = "";
function writeAll(fd, text) {
  const buf = Buffer.from(text, "utf8");
  let at = 0;
  while (at < buf.length) {
    try { at += fs.writeSync(fd, buf, at); } catch (e) { if (e.code !== "EAGAIN") throw e; }
  }
}
export function flush() {
  if (outText) { const t = outText; outText = ""; writeAll(1, t); }
}
export function reportError(e) {
  writeAll(2, "error: " + e.constructor.name + ": " + String(e.message).slice(0, 200) + "\n");
}

// ---------------------------------------------------------------- logic and comparison

// 1 and 0 stand for the two truth values (floats are objects of their own, so 1.0 is not one of them)
const b = (x) => (x === true || x === 1 || x === 1n ? 1 : x === false || x === 0 || x === 0n ? 0 : failWith("the condition must be true or false", { code: "X018", value: x, type: typename(x) }));
const s = (x) => { if (x instanceof L || x instanceof D) x.s = true; return x; };

function eq(a, b2) {
  if (typeof a === "number") {
    if (typeof b2 === "number") return a === b2;
    if (b2 instanceof F) return a === b2.v;
    return false; // a canonical bigint never equals a safe integer
  }
  if (typeof a === "bigint") {
    if (typeof b2 === "bigint") return a === b2;
    if (b2 instanceof F) return a == b2.v;
    return false;
  }
  if (typeof a !== "object") return a === b2;
  if (a instanceof F) {
    if (b2 instanceof F) return a.v === b2.v;
    if (isInt(b2)) return b2 == a.v;
    return false;
  }
  if (a instanceof L) {
    if (!(b2 instanceof L)) return false;
    if (a === b2) return true;
    if (a.a.length !== b2.a.length) return false;
    for (let i = 0; i < a.a.length; i++) if (!eq(a.a[i], b2.a[i])) return false;
    return true;
  }
  if (a instanceof D) {
    if (!(b2 instanceof D)) return false;
    if (a === b2) return true;
    if (a.m.size !== b2.m.size) return false;
    for (const [k, x] of a.m) if (!b2.m.has(k) || !eq(x, b2.m.get(k))) return false;
    return true;
  }
  if (a instanceof R) return b2 instanceof R && a.ok === b2.ok && eq(a.v, b2.v);
  return a === b2;
}

// Python compares texts by code point, JavaScript by UTF-16 unit
function cmpText(a, b2) {
  if (a === b2) return 0;
  const n = Math.min(a.length, b2.length);
  for (let i = 0; i < n; i++) {
    let x = a.charCodeAt(i), y = b2.charCodeAt(i);
    if (x !== y) {
      if (x >= 0xd800 && y >= 0xd800) {
        x = x >= 0xe000 ? x - 0x800 : x + 0x2000;
        y = y >= 0xe000 ? y - 0x800 : y + 0x2000;
      }
      return x < y ? -1 : 1;
    }
  }
  return a.length < b2.length ? -1 : 1;
}
function cmp(a, b2) {
  if (isNum(a) && isNum(b2)) {
    const x = a instanceof F ? a.v : a;
    const y = b2 instanceof F ? b2.v : b2;
    if (x < y) return -1;
    if (x > y) return 1;
    if (x == y) return 0;
    return null;
  }
  if (typeof a === "string" && typeof b2 === "string") return cmpText(a, b2);
  if (a instanceof L && b2 instanceof L) {
    const n = Math.min(a.a.length, b2.a.length);
    for (let i = 0; i < n; i++) {
      const o = cmp(a.a[i], b2.a[i]);
      if (o === null) return null;
      if (o) return o;
    }
    return a.a.length < b2.a.length ? -1 : a.a.length > b2.a.length ? 1 : 0;
  }
  return null;
}
function order(a, b2) {
  const o = cmp(a, b2);
  if (o === null) {
    if (isNum(a) && isNum(b2)) return null;
    fail("cannot compare these values");
  }
  return o;
}
function clt(a, c) {
  if (typeof a === "number" && typeof c === "number") return a < c ? 1 : 0;
  const o = order(a, c);
  return o !== null && o < 0 ? 1 : 0;
}
function cle(a, c) {
  if (typeof a === "number" && typeof c === "number") return a <= c ? 1 : 0;
  const o = order(a, c);
  return o !== null && o <= 0 ? 1 : 0;
}
function cgt(a, c) {
  if (typeof a === "number" && typeof c === "number") return a > c ? 1 : 0;
  const o = order(a, c);
  return o !== null && o > 0 ? 1 : 0;
}
function cge(a, c) {
  if (typeof a === "number" && typeof c === "number") return a >= c ? 1 : 0;
  const o = order(a, c);
  return o !== null && o >= 0 ? 1 : 0;
}
const look = (k) => (typeof k === "string" || typeof k === "boolean" || isInt(k) ? k : null);
function cin(a, c) {
  if (c instanceof L) {
    for (const x of c.a) if (eq(x, a)) return 1;
    return 0;
  }
  if (typeof c === "string") {
    if (typeof a !== "string") fail("only a text can be inside a text");
    return has(c, a) ? 1 : 0;
  }
  if (c instanceof D) return c.m.has(look(a)) ? 1 : 0;
  fail("cannot search in this value");
}
const ceq = (a, c) => (eq(a, c) ? 1 : 0);
const cne = (a, c) => (eq(a, c) ? 0 : 1);

// ---------------------------------------------------------------- arithmetic

function needNumbers(a, c) {
  if (!(isNum(a) && isNum(c))) fail("this operation needs numbers");
}
function add(a, c) {
  if (typeof a === "number" && typeof c === "number") {
    const r = a + c;
    return r <= MAX && r >= -MAX ? r : norm(BigInt(a) + BigInt(c));
  }
  if (isInt(a) && isInt(c)) return norm(BigInt(a) + BigInt(c));
  if (typeof a === "string" && typeof c === "string") return a + c;
  if (a instanceof L && c instanceof L) return new L(a.a.concat(c.a));
  needNumbers(a, c);
  return new F(toFloat(a) + toFloat(c));
}
function sub(a, c) {
  if (typeof a === "number" && typeof c === "number") {
    const r = a - c;
    return r <= MAX && r >= -MAX ? r : norm(BigInt(a) - BigInt(c));
  }
  if (isInt(a) && isInt(c)) return norm(BigInt(a) - BigInt(c));
  needNumbers(a, c);
  return new F(toFloat(a) - toFloat(c));
}
function repeat(seq, n) {
  if (typeof n === "bigint" && !(n >= -9223372036854775808n && n <= 9223372036854775807n)) fail("repeat count too large");
  let k = Number(n);
  if (k < 0) k = 0;
  if (typeof seq === "string") {
    if (!seq) return "";
    if (Buffer.byteLength(seq, "utf8") * k > 2 ** 30) fail("the result is over the size limit");
    return seq.repeat(k);
  }
  if (!seq.a.length) return new L([]);
  if (seq.a.length * k > 2 ** 26) fail("the result is over the size limit");
  const out = [];
  for (let i = 0; i < k; i++) for (const x of seq.a) out.push(x);
  return new L(out);
}
function mul(a, c) {
  if (typeof a === "number" && typeof c === "number") {
    const r = a * c;
    return r <= MAX && r >= -MAX ? r + 0 : norm(BigInt(a) * BigInt(c));
  }
  if (isInt(a) && isInt(c)) {
    if (a && c && bitLen(a) + bitLen(c) - 1 > LIMIT) fail("the result is over the size limit");
    return norm(BigInt(a) * BigInt(c));
  }
  if ((typeof a === "string" || a instanceof L) && isInt(c)) return repeat(a, c);
  if (isInt(a) && (typeof c === "string" || c instanceof L)) return repeat(c, a);
  needNumbers(a, c);
  return new F(toFloat(a) * toFloat(c));
}
// correctly rounded int / int, like Python's true division
function intDiv(a, c) {
  if (!c) fail("division by zero");
  if (typeof a === "number" && typeof c === "number") return a / c;
  let x = BigInt(a), y = BigInt(c);
  const neg = (x < 0n) !== (y < 0n);
  if (x < 0n) x = -x;
  if (y < 0n) y = -y;
  if (x === 0n) return neg ? -0 : 0;
  const shift = 55 - (bitLen(x) - bitLen(y));
  const n = shift >= 0 ? x << BigInt(shift) : x;
  const d = shift >= 0 ? y : y << BigInt(-shift);
  let q = n / d;
  if (n % d !== 0n) q |= 1n;
  const half = Math.trunc(-shift / 2);
  const f = Number(q) * 2 ** half * 2 ** (-shift - half);
  if (!Number.isFinite(f)) fail("integer division result too large for a float");
  return neg ? -f : f;
}
function div(a, c) {
  if (isInt(a) && isInt(c)) return new F(intDiv(a, c));
  needNumbers(a, c);
  const x = toFloat(a), y = toFloat(c);
  if (y === 0) fail("division by zero");
  return new F(x / y);
}
function floorF(q) {
  if (!Number.isFinite(q)) return q;
  const r = Math.floor(q);
  if (r === 0) return q < 0 || Object.is(q, -0) ? -0 : 0;
  return r;
}
function fdiv(a, c) {
  if (typeof a === "number" && typeof c === "number") {
    if (!c) fail("division by zero");
    let r = a % c;
    if (r !== 0 && r < 0 !== c < 0) r += c;
    // r may round when the signs differ; fall back to bigint near the edge
    if (Math.abs(a) < 2 ** 52 && Math.abs(c) < 2 ** 52) return (a - r) / c + 0;
  }
  if (isInt(a) && isInt(c)) {
    if (!c) fail("division by zero");
    const x = BigInt(a), y = BigInt(c);
    let q = x / y;
    if (x % y !== 0n && x < 0n !== y < 0n) q -= 1n;
    return norm(q);
  }
  needNumbers(a, c);
  const x = toFloat(a), y = toFloat(c);
  if (y === 0) fail("division by zero");
  return new F(floorF(x / y));
}
function mod(a, c) {
  if (typeof a === "number" && typeof c === "number") {
    if (!c) fail("division by zero");
    let r = a % c;
    if (r !== 0 && r < 0 !== c < 0) r += c;
    return r + 0;
  }
  if (isInt(a) && isInt(c)) {
    if (!c) fail("division by zero");
    const y = BigInt(c);
    let r = BigInt(a) % y;
    if (r !== 0n && r < 0n !== y < 0n) r += y;
    return norm(r);
  }
  needNumbers(a, c);
  const x = toFloat(a), y = toFloat(c);
  if (y === 0) fail("division by zero");
  return new F(x - y * floorF(x / y));
}
function fpow(x, y) {
  if (x === 1 || y === 0) return 1;
  if (x === -1 && (y === Infinity || y === -Infinity)) return 1;
  return Math.pow(x, y);
}
function pow(a, c) {
  if (isInt(a) && isInt(c)) {
    if (c < 0) {
      if (!a) fail("division by zero");
      return new F(fpow(toFloat(a), toFloat(c)));
    }
    if (a === 0) return c === 0 ? 1 : 0;
    if (a === 1) return 1;
    if (a === -1) return BigInt(c) % 2n ? -1 : 1;
    if (c > LIMIT || (bitLen(a) - 1) * Number(c) + 1 > LIMIT) fail("the result is over the size limit");
    return norm(BigInt(a) ** BigInt(c));
  }
  needNumbers(a, c);
  return new F(fpow(toFloat(a), toFloat(c)));
}
function neg(a) {
  if (typeof a === "number") return 0 - a;
  if (typeof a === "bigint") return -a;
  if (a instanceof F) return new F(-a.v);
  fail("cannot negate this value");
}

// ---------------------------------------------------------------- grapheme clusters (same tables as the Python runtime)

let tables = null;
function readTables() {
  const text = fs.readFileSync(new URL("./" + encodeURIComponent("جداول_العناقيد.txt"), import.meta.url), "utf8");
  const sets = {};
  for (const line of text.split(/\r?\n/)) {
    if (!line) continue;
    const [name, ranges] = line.split(" ");
    const set = new Set();
    for (const part of ranges.split(",")) {
      const [lo, hi] = part.split("-");
      for (let c = parseInt(lo, 16), end = parseInt(hi || lo, 16); c <= end; c++) set.add(c);
    }
    sets[name] = set;
  }
  return sets;
}
function klass(c) {
  if (c === 13) return "CR";
  if (c === 10) return "LF";
  if (c < 32 || tables.CTRL.has(c)) return "C";
  if (c === 0x200d) return "Z";
  if (tables.EXT.has(c)) return "E";
  if (tables.PRE.has(c)) return "P";
  if (tables.PICT.has(c)) return "X";
  if (c >= 0x1f1e6 && c <= 0x1f1ff) return "R";
  if ((c >= 0x1100 && c <= 0x115f) || (c >= 0xa960 && c <= 0xa97c)) return "L";
  if ((c >= 0x1160 && c <= 0x11a7) || (c >= 0xd7b0 && c <= 0xd7c6)) return "V";
  if ((c >= 0x11a8 && c <= 0x11ff) || (c >= 0xd7cb && c <= 0xd7fb)) return "T";
  if (c >= 0xac00 && c <= 0xd7a3) return (c - 0xac00) % 28 ? "LVT" : "LV";
  return "O";
}
const PLAIN = /^[\x00-\x0c\x0e-\x7f]*$/; // ascii without CR
function gr(text) {
  if (PLAIN.test(text)) return text.split("");
  if (!tables) tables = readTables();
  const out = [];
  let cur = "", prev = "", pict = 0, flags = 0;
  for (const ch of text) {
    const k = klass(ch.codePointAt(0));
    let join;
    if (!cur) join = false;
    else if (prev === "CR" && k === "LF") join = true;
    else if (prev === "CR" || prev === "LF" || prev === "C" || k === "CR" || k === "LF" || k === "C") join = false;
    else if (prev === "L" && (k === "L" || k === "V" || k === "LV" || k === "LVT")) join = true;
    else if ((prev === "LV" || prev === "V") && (k === "V" || k === "T")) join = true;
    else if ((prev === "LVT" || prev === "T") && k === "T") join = true;
    else if (k === "E" || k === "Z" || prev === "P") join = true;
    else if (k === "X" && pict === 2) join = true;
    else if (k === "R" && prev === "R") join = flags % 2 === 1;
    else join = false;
    if (join) cur += ch;
    else {
      if (cur) out.push(cur);
      cur = ch;
    }
    if (k === "X") pict = 1;
    else if (k === "Z" && pict === 1) pict = 2;
    else if (k !== "E" || pict !== 1) pict = 0;
    flags = k === "R" ? flags + 1 : 0;
    prev = k;
  }
  if (cur) out.push(cur);
  return out;
}

// ---------------------------------------------------------------- built-ins

// length and positions, as the engine counts them: an all-ASCII text counts its bytes (CR and LF are two there)
const units = (s) => (/^[ -]*$/.test(s) ? s.split("") : gr(s));

const textArg = (x) => (typeof x === "string" ? x : fail("this built-in needs a text"));
const listArg = (x) => (x instanceof L ? x : fail("this built-in needs a list"));
const dictArg = (x) => (x instanceof D ? x : fail("this built-in needs a dict"));
function int64(x) {
  if (typeof x === "number") return x;
  if (typeof x === "bigint" && x >= -9223372036854775808n && x <= 9223372036854775807n) return x;
  fail("this needs a small integer");
}
function index(i, n, what = "القائمة") {
  i = Number(i);
  const k = i < 0 ? n + i : i - 1;
  if (i !== 0 && k >= 0 && k < n) return k;
  failWith("position out of range", { code: "X005", i, n, what });
}
function len(x) {
  if (typeof x === "string") return units(x).length;
  if (x instanceof L) return x.a.length;
  if (x instanceof D) return x.m.size;
  fail("this value has no length");
}
function item(n, from) {
  const i = int64(n);
  if (from instanceof L) return from.a[index(i, from.a.length)];
  const parts = units(textArg(from));
  return parts[index(i, parts.length, "النص")];
}
const isKey = (k) => typeof k === "string" || typeof k === "boolean" || isInt(k);
const key = (k) => (isKey(k) ? k : fail("bad dict key"));
function value(k, from) {
  const d = dictArg(from);
  const kk = key(k);
  if (!d.m.has(kk)) failWith("missing dict key", { code: "X006", key: kk });
  return d.m.get(kk);
}
function contains(x, on) {
  if (x instanceof L) return cin(on, x) === 1;
  if (typeof x === "string") return has(x, textArg(on));
  if (x instanceof D) return x.m.has(look(on));
  fail("cannot search in this value");
}
// the whole-letter rule of the engine: a match starts and ends at a letter boundary (CR|LF counts as one)
function cuts(x) {
  const set = new Set([0]);
  let n = 0;
  for (const g of gr(x)) { n += g.length; set.add(n); }
  for (let i = 1; i < x.length; i++) if (x[i - 1] === "\r" && x[i] === "\n") set.add(i);
  return set;
}
const ASCII = /^[\x00-\x7f]*$/;
function plainStart(sep) {
  const first = String.fromCodePoint(sep.codePointAt(0));
  return !ASCII.test(first) && gr("a" + first).length === 1;
}
function parts(x, sep) {
  if (ASCII.test(x) || !x.includes(sep) || plainStart(sep)) return x.split(sep);
  const set = cuts(x);
  const out = [];
  let last = 0, start = 0;
  for (;;) {
    const at = x.indexOf(sep, start);
    if (at < 0) break;
    const end = at + sep.length;
    if (set.has(at) && set.has(end)) {
      out.push(x.slice(last, at));
      last = start = end;
    } else start = at + 1;
  }
  out.push(x.slice(last));
  return out;
}
const has = (x, n) => !n || (x.includes(n) && parts(x, n).length > 1);
function replace(x, from, to) {
  textArg(x); textArg(from); textArg(to);
  if (!from) return x;
  return parts(x, from).join(to);
}
function chr(x) {
  if (!isInt(x) || !(x >= 0 && x <= 0x10ffff) || (x >= 0xd800 && x <= 0xdfff)) fail("a code point number is needed");
  return String.fromCodePoint(Number(x));
}
const chars = (x) => new L(gr(textArg(x)));
const SPACE = new Set("\t\n\x0b\x0c\r \x85\xa0                　");
function strip(x) {
  let a = 0, z = x.length;
  while (a < z && SPACE.has(x[a])) a++;
  while (z > a && SPACE.has(x[z - 1])) z--;
  return x.slice(a, z);
}
function latin(t) {
  return t.replace(/[٠-٩۰-۹٫−]/g, (ch) => {
    const c = ch.charCodeAt(0);
    if (c >= 0x660 && c <= 0x669) return String(c - 0x660);
    if (c >= 0x6f0 && c <= 0x6f9) return String(c - 0x6f0);
    return c === 0x66b ? "." : "-";
  });
}
function toint(x) {
  if (isInt(x)) return x;
  if (typeof x === "boolean") return x ? 1 : 0;
  if (x instanceof F) {
    if (!Number.isFinite(x.v)) fail("cannot convert to an integer");
    return norm(BigInt(Math.trunc(x.v)));
  }
  if (typeof x === "string") {
    const t = latin(strip(x));
    const body = t[0] === "+" || t[0] === "-" ? t.slice(1) : t;
    if (/^[0-9]+$/.test(body) && body.length <= 302002) {
      let n = BigInt(body);
      if (t[0] === "-") n = -n;
      if (n < BIG && n > LOW) return new R(true, norm(n));
    }
    return new R(false, "«" + x + "» ليس عددًا صحيحًا");
  }
  fail("this needs a number or a text");
}
function tofloat(x) {
  if (isNum(x)) return new F(toFloat(x));
  if (typeof x === "string") {
    const t = latin(strip(x));
    if (t && /^[0-9.+-]*$/.test(t) && /[0-9]/.test(t)) {
      const f = Number(t);
      if (Number.isFinite(f)) return new R(true, new F(f));
    }
    return new R(false, "«" + x + "» ليس عددًا");
  }
  fail("this needs a number or a text");
}
const keys = (x) => new L([...dictArg(x).m.keys()]);
const values = (x) => { const a = [...dictArg(x).m.values()]; return new L(a); };
function split(x, at) {
  textArg(x); textArg(at);
  if (!at) return new L(gr(x));
  return new L(parts(x, at));
}
function lines(x) {
  const p = textArg(x).split("\n");
  const last = p.pop();
  const out = p.map((l) => (l.endsWith("\r") ? l.slice(0, -1) : l));
  if (last) out.push(last);
  return new L(out);
}
const trim = (x) => strip(textArg(x));
function starts(x, w) {
  textArg(x); textArg(w);
  return x.startsWith(w) && (ASCII.test(x) || cuts(x).has(w.length));
}
function ends(x, w) {
  textArg(x); textArg(w);
  if (!x.endsWith(w)) return false;
  if (ASCII.test(x) || (w && plainStart(w))) return true;
  return cuts(x).has(x.length - w.length);
}
function join(x, w) {
  listArg(x);
  const sep = w === null ? "" : textArg(w);
  return x.a.map((v) => disp(v, false)).join(sep);
}
function reversed(x) {
  if (x instanceof L) return new L(x.a.slice().reverse());
  return gr(textArg(x)).reverse().join("");
}
function sortedArray(a) {
  if (a.length) {
    const first = a[0];
    for (const v of a) if (cmp(first, v) === null || cmp(v, v) === null) fail("cannot sort values of different kinds");
  }
  return a.slice().sort((x, y) => (cmp(x, y) === -1 ? -1 : cmp(y, x) === -1 ? 1 : 0));
}
const sorted = (x) => new L(sortedArray(listArg(x).a));
function sum(x) {
  listArg(x);
  let total = 0, real = null;
  for (const v of x.a) {
    if (isInt(v)) {
      if (real === null) total = add(total, v);
      else real += toFloat(v);
    } else if (v instanceof F) {
      if (real === null) real = toFloat(total);
      real += v.v;
    } else fail("sum needs numbers only");
  }
  return real === null ? total : new F(real);
}
function avg(x) {
  if (!listArg(x).a.length) fail("average of an empty list");
  const t = sum(x);
  if (isInt(t)) return new F(intDiv(t, x.a.length));
  return new F(t.v / x.a.length);
}
function extreme(x, want) {
  const items = x instanceof L ? x.a : [x];
  if (!items.length) fail("empty list");
  let best = items[0];
  for (let i = 1; i < items.length; i++) {
    const o = cmp(items[i], best);
    if (o === null) fail("values cannot be compared");
    if (o === want) best = items[i];
  }
  return s(best);
}
const max = (x) => extreme(x, 1);
const min = (x) => extreme(x, -1);
function abs(x) {
  if (typeof x === "number") return Math.abs(x);
  if (typeof x === "bigint") return x < 0n ? -x : x;
  if (x instanceof F) return new F(Math.abs(x.v));
  fail("this needs a number");
}
function halfAway(x) {
  if (!Number.isFinite(x)) return x;
  const a = Math.abs(x);
  let r = Math.floor(a);
  if (a - r >= 0.5) r += 1;
  return x < 0 || Object.is(x, -0) ? -r : r;
}
function round(x, to) {
  const digits = to === null ? 0 : Number(int64(to));
  if (isInt(x)) return x;
  if (!(x instanceof F)) fail("this needs a number");
  if (digits <= 0) {
    const r = halfAway(x.v);
    if (!Number.isFinite(r)) fail("cannot convert to an integer");
    return norm(BigInt(r));
  }
  const p = Number(10n ** BigInt(Math.min(digits, 15)));
  return new F(halfAway(x.v * p) / p);
}
function edge(x, last) {
  const a = x instanceof L ? x.a : units(textArg(x));
  if (!a.length) fail("position out of range");
  return a[last ? a.length - 1 : 0];
}
const first = (x) => edge(x, false);
const last = (x) => edge(x, true);
function sqrt(x) {
  if (!isNum(x)) fail("this needs a number");
  if (typeof x === "bigint" && x < -9223372036854775808n) fail("square root of a negative number");
  const f = toFloat(x);
  if (f < 0) fail("square root of a negative number");
  return new F(Math.sqrt(f));
}
function typename(x) {
  if (typeof x === "boolean") return "منطقي";
  if (isInt(x)) return "صحيح";
  if (x instanceof F) return "عشري";
  if (typeof x === "string") return "نص";
  if (x instanceof L) return "قائمة";
  if (x instanceof D) return "قاموس";
  if (x instanceof R) return "نتيجة";
  return "فراغ";
}

// ---------------------------------------------------------------- mutating built-ins (the target is already owned)

function append(v, t) { listArg(t).a.push(s(v)); }
function remove(v, t) {
  if (t instanceof L) {
    const at = index(int64(v), t.a.length);
    if (at === t.a.length - 1) return t.a.pop();
    return t.a.splice(at, 1)[0];
  }
  const k = key(v);
  if (!dictArg(t).m.has(k)) failWith("missing dict key", { code: "X006", key: k });
  const out = t.m.get(k);
  t.m.delete(k);
  return out;
}
function put(v, at, t) {
  if (t instanceof D) t.m.set(key(at), s(v));
  else {
    listArg(t);
    t.a[index(int64(at), t.a.length)] = s(v);
  }
}
function sortin(t) { t.a = sortedArray(listArg(t).a); }
function revin(t) { listArg(t).a.reverse(); }

// ---------------------------------------------------------------- containers, loops, entry

function own(x) {
  if (x instanceof L) return x.s ? new L(x.a.slice()) : x;
  if (x instanceof D) return x.s ? new D(new Map(x.m)) : x;
  fail("this operation needs a list or a dict");
}
function lst(...items) {
  for (const x of items) s(x);
  return new L(items);
}
function lpush(list, x) { list.a.push(s(x)); return list; }
function dct(...pairs) {
  const m = new Map();
  for (let i = 0; i < pairs.length; i += 2) m.set(pairs[i], s(pairs[i + 1]));
  return new D(m);
}
function dpush(d, k, v) { d.m.set(k, s(v)); return d; }
function each(x) {
  if (x instanceof L) { x.s = true; return x.a; }
  if (typeof x === "string") return gr(x);
  if (x instanceof D) return [...x.m.keys()];
  fail("cannot loop over this value");
}

function source() {
  const data = process.argv.length > 3 ? fs.readFileSync(process.argv[3]) : fs.readFileSync(0);
  let t = new TextDecoder("utf-8", { fatal: true }).decode(data);
  return t.replace(/\r\n/g, "\n").replace(/\r/g, "\n");
}

export const makeFloat = (v) => new F(v);
// for the raw operations of a runtime module (raw_numbers.mjs)
export const isFloat = (v) => v instanceof F;
export const isList = (v) => v instanceof L;
export const stop = fail;

export const runtime = {
  add, sub, mul, div, fdiv, mod, pow, neg,
  eq: (a, c) => eq(a, c),
  ne: (a, c) => !eq(a, c),
  lt: (a, c) => clt(a, c) === 1,
  le: (a, c) => cle(a, c) === 1,
  gt: (a, c) => cgt(a, c) === 1,
  ge: (a, c) => cge(a, c) === 1,
  in: (a, c) => cin(a, c) === 1,
  ceq, cne, clt, cle, cgt, cge, cin,
  b,
  bool: (x) => x !== 0,
  s, own, key, lst, lpush, dct, dpush,
  cat: (...v) => v.map((x) => disp(x, false)).join(""),
  say: (...v) => {
    outText += v.map((x) => disp(x, false)).join(" ") + "\n";
    if (outText.length > 1 << 16) flush();
  },
  die: () => fail("runtime error"),
  fail_depth: () => fail("recursion deeper than the limit"),
  unset: () => fail("name used before it has a value"),
  toi: (x) => BigInt(int64(x)),
  fromi: (v) => norm(v),
  each,
  alen: (a) => a.length,
  aget: (a, i) => a[i],
  source,
  len, item, value, text: (x) => disp(x, false), contains, replace, chars, toint, tofloat, keys, values, split,
  lines, trim, starts, ends, join, reversed, sorted, sum, avg, max, min, abs, round, first, last, sqrt,
  typename, chr, append, remove, put, sortin, revin,
};
