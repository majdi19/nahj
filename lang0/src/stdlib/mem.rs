//! Page 09 (memory and low-level control): the libraries `بتات` (bit operations on unbounded integers, wrap / narrow to a
//! fixed width) and `ذاكرة` (the buffer value `مخزن`, `احجز`, `حرّر`), and the memory limit of `--ذاكرة` (X029).
//! Nothing here is a global name: the functions are members of their module and appear with `استخدم`.

use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use num_bigint::BigInt;

use super::{bad_arg, sig};
use crate::config::WIDTH_LETTERS;
use crate::diag::Diagnostic;
use crate::interp::{Interp, R};
use crate::num::{self, N};
use crate::span::Span;
use crate::value::*;

// ---------------------------------------------------------------- widths

/// `"ط8"` .. `"ص64"` -> the width code (log2 of the byte size, +4 when signed).
pub fn width_code(s: &str) -> Option<u8> {
    let mut c = s.chars();
    let first = c.next()?;
    let sign = WIDTH_LETTERS.iter().position(|l| *l == first)?;
    let k = ["8", "16", "32", "64"].iter().position(|d| *d == super::latin_digits(c.as_str()))?;
    Some(k as u8 + 4 * sign as u8)
}

pub fn width_name(w: u8) -> String {
    format!("{}{}", WIDTH_LETTERS[(w >> 2) as usize & 1], 8u32 << (w & 3))
}

pub(crate) fn width_of(fname: &str, v: Option<&Value>, span: Span) -> R<u8> {
    match v {
        Some(Value::Str(s)) => width_code(s).ok_or_else(|| {
            Diagnostic::error("X002", span, format!("«{s}» اسم عرض غير معروف."))
                .with_help(format!("الأعراض: {} بلا إشارة، و{} بإشارة.", widths_list(0), widths_list(4)))
                .into()
        }),
        Some(o) => Err(bad_arg(fname, span, o, "اسم عرض (نص مثل \"ط8\")")),
        None => Err(bad_arg(fname, span, &Value::Unit, "اسم عرض (نص مثل \"ط8\")")),
    }
}

fn widths_list(from: u8) -> String {
    (from..from + 4).map(|w| format!("\"{}\"", width_name(w))).collect::<Vec<_>>().join(" ")
}

/// The low 64 bits of an integer in two's complement.
pub(crate) fn low64(v: &Value) -> u64 {
    match v {
        Value::Int(i) => *i as u64,
        Value::Big(b) => {
            let d = b.iter_u64_digits().next().unwrap_or(0);
            if b.sign() == num_bigint::Sign::Minus { d.wrapping_neg() } else { d }
        }
        _ => 0,
    }
}

/// The value of the low bits of `low` read at width `w`.
pub(crate) fn from_low(low: u64, w: u8) -> Value {
    let sh = 64 - (8u32 << (w & 3));
    if w & 4 != 0 {
        return Value::Int(((low << sh) as i64) >> sh);
    }
    let m = (low << sh) >> sh;
    match i64::try_from(m) {
        Ok(i) => Value::Int(i),
        Err(_) => Value::from_big(BigInt::from(m)),
    }
}

pub(crate) fn fits(v: &Value, w: u8) -> bool {
    num::is_int(v) && values_eq(&from_low(low64(v), w), v)
}

pub(crate) fn x027(span: Span, v: &Value, w: u8) -> Diagnostic {
    let bits = 8u32 << (w & 3);
    let (lo, hi) = if w & 4 != 0 { (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1) } else { (0, (1i128 << bits) - 1) };
    let mut shown = display(v);
    if shown.len() > 40 {
        shown = format!("{}…", &shown[..40]);
    }
    Diagnostic::error("X027", span, format!("القيمة {shown} لا تسع في العرض «{}» (من {lo} إلى {hi}).", width_name(w)))
        .with_help(concat!("لمحاكاة التفاف القيمة كما في العتاد استعمل «", w!(lib.bits.wrap), " ... ", w!(kw.to), "» من مكتبة ", w!(mod.bits), "، أو اختر عرضًا أكبر."))
}

// ---------------------------------------------------------------- بتات

const NARROW: usize = 1;
const AND: usize = 2;
const XOR: usize = 4;
const NOT: usize = 5;
const SHL: usize = 6;
const BIT: usize = 8;

/// The preposition of the second operand of each function of `BITS_FNS` (empty: one operand).
pub const BIT_PREPS: [&str; 10] = [wn!(kw.to), wn!(kw.to), wn!(kw.with), wn!(kw.with), wn!(kw.with), "", wn!(kw.with), wn!(kw.with), wn!(kw.at), ""];

macro_rules! bits_fns {
    ($($f:ident $i:expr),*) => {
        $(fn $f(_: &mut Interp<'_>, a: Args, sp: Span) -> R<Value> { bits_op($i, a, sp) })*
    };
}
bits_fns!(b0 0, b1 1, b2 2, b3 3, b4 4, b5 5, b6 6, b7 7, b8 8, b9 9);

// written out one per line: the editor's word list reads the names from these lines (editor/scripts/gen-lang.mjs)
pub static BITS_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.bits.wrap), f: b0 },
    BuiltinFn { name: w!(lib.bits.narrow), f: b1 },
    BuiltinFn { name: w!(lib.bits.and), f: b2 },
    BuiltinFn { name: w!(lib.bits.or), f: b3 },
    BuiltinFn { name: w!(lib.bits.xor), f: b4 },
    BuiltinFn { name: w!(lib.bits.not), f: b5 },
    BuiltinFn { name: w!(lib.bits.left), f: b6 },
    BuiltinFn { name: w!(lib.bits.right), f: b7 },
    BuiltinFn { name: w!(lib.bits.bit), f: b8 },
    BuiltinFn { name: w!(lib.bits.length), f: b9 },
];

fn int_arg<'x>(fname: &str, v: Option<&'x Value>, span: Span) -> R<&'x Value> {
    match v {
        Some(v) if num::is_int(v) => Ok(v),
        Some(o) => Err(bad_arg(fname, span, o, "رقم صحيح")),
        None => Err(bad_arg(fname, span, &Value::Unit, "رقم صحيح")),
    }
}

fn big(v: &Value) -> BigInt {
    N::of(v).map(|n| n.big().into_owned()).unwrap_or_default()
}

fn bits_op(op: usize, a: Args, span: Span) -> R<Value> {
    let (name, prep) = (BITS_FNS[op].name, BIT_PREPS[op]);
    if prep.is_empty() {
        sig(name, &a, (1, 1), &[], span)?;
    } else {
        sig(name, &a, (1, 1), &[(prep, true)], span)?;
    }
    let x = int_arg(name, a.pos.first(), span)?;
    let y = a.prep(prep);
    if op <= NARROW {
        let w = width_of(name, y, span)?;
        let r = from_low(low64(x), w);
        if op == NARROW && !values_eq(&r, x) {
            return Err(x027(span, x, w).into());
        }
        return Ok(r);
    }
    let xn = N::of(x).unwrap_or(N::S(0));
    if op == NOT {
        return Ok(match x {
            Value::Int(i) => Value::Int(!*i),
            _ => Value::from_big(!big(x)),
        });
    }
    if op > BIT {
        return Ok(Value::Int(xn.bits() as i64));
    }
    let y = int_arg(name, y, span)?;
    if op <= XOR {
        if let (Value::Int(p), Value::Int(q)) = (x, y) {
            return Ok(Value::Int(match op {
                AND => p & q,
                XOR => p ^ q,
                _ => p | q,
            }));
        }
        let (p, q) = (big(x), big(y));
        return Ok(Value::from_big(match op {
            AND => p & q,
            XOR => p ^ q,
            _ => p | q,
        }));
    }
    // a shift count or a bit number: never negative; one beyond i64 is «more than any number has»
    let yn = N::of(y).unwrap_or(N::S(0));
    if yn.is_negative() {
        let what = if op == BIT { "رقم البت" } else { "عدد خانات الإزاحة" };
        return Err(Diagnostic::error("X002", span, format!("يجب أن يكون {what} في «{name}» صفرًا أو أكثر، وهو هنا سالب."))
            .with_help(concat!("تُرقّم البتات من 0. للإزاحة إلى اليمين دالة خاصة هي ", w!(lib.bits.right), "."))
            .into());
    }
    let n = match y {
        Value::Int(i) => *i as u64,
        _ => u64::MAX,
    };
    if op == SHL {
        if xn.is_zero() {
            return Ok(Value::Int(0));
        }
        // decided before any work: the result has exactly bits(x) + n bits
        if n > num::MAX_BITS || xn.bits() + n > num::MAX_BITS {
            return Err(crate::interp::overflow_diag(span).into());
        }
        return Ok(match x {
            Value::Int(i) if xn.bits() + n < 63 => Value::Int(i << n),
            _ => Value::from_big(big(x) << n),
        });
    }
    let r = match x {
        Value::Int(i) => i >> n.min(63),
        _ if n >= xn.bits() => -(xn.is_negative() as i64),
        Value::Big(b) => return Ok(if op == BIT { Value::from_big((&**b >> n) & BigInt::from(1)) } else { Value::from_big(&**b >> n) }),
        _ => 0,
    };
    Ok(Value::Int(if op == BIT { r & 1 } else { r }))
}

// ---------------------------------------------------------------- ذاكرة: the buffer value

pub static MEM_FNS: &[BuiltinFn] = &[BuiltinFn { name: w!(lib.mem.alloc), f: m_alloc }, BuiltinFn { name: w!(lib.mem.free), f: super::b_needs_place }];

/// The in-out builtin that takes a plain variable NAME only (anything else is X014).
pub const FREE: &str = w!(lib.mem.free);
/// `FREE` as the lexer hands it over (normalized).
pub const FREE_NORM: &str = wn!(lib.mem.free);

/// X014 for `حرّر` on anything but a plain name, decided before the argument is evaluated.
pub fn free_needs_name(head: &str, args: &[crate::ast::Arg]) -> Option<Span> {
    if head != FREE_NORM {
        return None;
    }
    let a = args.iter().find(|a| a.name.is_none())?;
    (!matches!(a.value.kind, crate::ast::ExprKind::Name(_))).then_some(a.value.span)
}

impl Buf {
    pub fn freed(&self) -> bool {
        self.w == BUF_FREED
    }
    pub fn len(&self) -> usize {
        self.data.len() >> (self.w & 3)
    }
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
    pub fn get(&self, k: usize) -> Value {
        let sz = 1usize << (self.w & 3);
        let mut b = [0u8; 8];
        b[..sz].copy_from_slice(&self.data[k * sz..(k + 1) * sz]);
        from_low(u64::from_le_bytes(b), self.w)
    }
    /// The elements as a list (what a loop walks: its own copy).
    pub fn to_list(&self) -> Vec<Value> {
        (0..self.len()).map(|k| self.get(k)).collect()
    }
}

pub fn fmt_buf(b: &Buf, out: &mut String) {
    if b.freed() {
        out.push_str("مخزن محرّر");
    } else {
        fmt_value(&Value::list(b.to_list()), true, out);
    }
}

/// X028: the buffer was released with `حرّر`.
pub fn x028(span: Span) -> Diagnostic {
    Diagnostic::error("X028", span, "حُرّر هذا المخزن وأُعيدت ذاكرته، فلا يمكن قراءته أو الكتابة فيه.")
        .with_help(concat!("«", w!(lib.mem.free), "» تحرّر المخزن. إن كنت لا تزال تحتاجه، فاحذف سطر «", w!(lib.mem.free), "»، أو احجز مخزنًا جديدًا هكذا ", w!(lib.mem.alloc), " 16 ", w!(kw.from), " \"ط8\"."))
}

/// The live buffer behind a value, for reading (`None`: not a buffer). A freed one is X028.
pub fn live<'x>(v: &'x Value, span: Span) -> R<Option<&'x Buf>> {
    match v {
        Value::Buf(b) if b.freed() => Err(x028(span).into()),
        Value::Buf(b) => Ok(Some(b)),
        _ => Ok(None),
    }
}

/// What `لكل ع في م` walks: the elements as a list (the loop's own copy). A freed buffer is X028.
pub fn elements(v: &Value, span: Span) -> R<Vec<Value>> {
    let b = live(v, span)?.expect("a buffer");
    reserve(b.len() * std::mem::size_of::<Value>(), span)?;
    Ok(b.to_list())
}

/// `عنصر ن من م` (the position is already checked to be an integer).
pub fn buf_item(it: &Interp<'_>, b: &Buf, n: i64, span: Span) -> R<Value> {
    match crate::interp::norm_index(n, b.len()) {
        Some(k) => Ok(b.get(k)),
        None => Err(it.x005(span, n, b.len(), "المخزن").into()),
    }
}

/// `ضع ق في م عند ن`: the position, then the value (X027 when it does not fit), then the write: in place when this is
/// the only owner, on a fresh copy otherwise.
pub fn buf_put(it: &Interp<'_>, rc: &mut Rc<Buf>, n: i64, v: &Value, span: Span) -> R<()> {
    if rc.freed() {
        return Err(x028(span).into());
    }
    let Some(k) = crate::interp::norm_index(n, rc.len()) else {
        return Err(it.x005(span, n, rc.len(), "المخزن").into());
    };
    let w = rc.w;
    if !num::is_int(v) {
        return Err(bad_arg(w!(fn.put), span, v, "رقم صحيح (عناصر المخزن أرقام صحيحة)"));
    }
    if !fits(v, w) {
        return Err(x027(span, v, w).into());
    }
    cow(rc, rc.data.len(), span)?;
    let sz = 1usize << (w & 3);
    Rc::make_mut(rc).data[k * sz..(k + 1) * sz].copy_from_slice(&low64(v).to_le_bytes()[..sz]);
    Ok(())
}

/// `حرّر م` on the variable's value: the marker takes its place; the memory goes when the last owner does.
pub fn buf_free(leaf: &mut Value, span: Span) -> R<Value> {
    match leaf {
        Value::Buf(b) if b.freed() => Err(x028(span).into()),
        Value::Buf(_) => {
            *leaf = Value::Buf(Rc::new(Buf { w: BUF_FREED, data: Vec::new() }));
            Ok(Value::Unit)
        }
        other => Err(bad_arg(FREE, span, &other.clone(), "مخزن")),
    }
}

fn m_alloc(_: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.mem.alloc), &a, (1, 1), &[(wn!(kw.from), true)], span)?;
    let w = width_of(w!(lib.mem.alloc), a.prep(wn!(kw.from)), span)?;
    let n = int_arg(w!(lib.mem.alloc), a.pos.first(), span)?;
    let bytes = match n {
        Value::Int(i) if *i >= 0 => (*i as u64).checked_mul(1 << (w & 3)).filter(|b| *b <= isize::MAX as u64),
        _ => None,
    };
    let Some(bytes) = bytes else {
        return Err(Diagnostic::error("X002", span, format!("حجم المخزن عدد عناصر غير سالب تسعه الذاكرة، والقيمة هنا {}.", display(n)))
            .with_help(concat!("مثال: ", w!(lib.mem.alloc), " 256 ", w!(kw.from), " \"ط8\""))
            .into());
    };
    let bytes = bytes as usize;
    reserve(bytes, span)?;
    let mut data: Vec<u8> = Vec::new();
    if data.try_reserve_exact(bytes).is_err() {
        return Err(x029(span, bytes, false).into());
    }
    data.resize(bytes, 0);
    Ok(Value::Buf(Rc::new(Buf { w, data })))
}

// ---------------------------------------------------------------- the memory limit (`--ذاكرة`, X029)

/// 0 = no limit. Set by the command line; the browser never sets it.
static LIMIT: AtomicUsize = AtomicUsize::new(0);
/// The counter of the host program (`main.rs` owns the counting allocator): bytes alive now. 0 = none installed.
static PROBE: AtomicUsize = AtomicUsize::new(0);

/// What was alive when the last program ended (before the engine let go of its values), for `--تقرير`.
static END_LIVE: AtomicUsize = AtomicUsize::new(0);

pub fn set_probe(live_bytes: fn() -> usize) {
    PROBE.store(live_bytes as usize, Ordering::Relaxed);
}

pub fn set_limit(bytes: usize) {
    LIMIT.store(bytes, Ordering::Relaxed);
}

fn probe() -> usize {
    let p = PROBE.load(Ordering::Relaxed);
    // SAFETY: `set_probe` is the only writer and stores a `fn() -> usize`
    if p == 0 { 0 } else { unsafe { std::mem::transmute::<usize, fn() -> usize>(p)() } }
}

pub(crate) fn note_end() {
    END_LIVE.store(probe(), Ordering::Relaxed);
}

pub fn end_live() -> usize {
    END_LIVE.load(Ordering::Relaxed)
}

/// The pre-check of a write to a value that is shared (the write copies it first).
pub fn cow<T>(rc: &Rc<T>, bytes: usize, span: Span) -> R<()> {
    if Rc::strong_count(rc) > 1 {
        reserve(bytes, span)?;
    }
    Ok(())
}

fn x029(span: Span, bytes: usize, over_limit: bool) -> Diagnostic {
    let mb = |b: usize| format!("{:.1}", b as f64 / 1048576.0);
    if over_limit {
        Diagnostic::error("X029", span, format!("تجاوز البرنامج حد الذاكرة ({} م.ب)، فتوقّف.", mb(LIMIT.load(Ordering::Relaxed))))
            .with_help(if bytes > 0 {
                format!("تحتاج هذه العملية وحدها إلى نحو {} م.ب. صغّر الحجم، أو حرّر ما لم تعد تحتاجه ({lib_mem_free} م)، أو ارفع الحد مع --ذاكرة 256م", mb(bytes), lib_mem_free = w!(lib.mem.free))
            } else {
                "حرّر ما لم تعد تحتاجه، أو ضع المخازن الكبيرة داخل دوال (لتتحرّر عند انتهائها)، أو ارفع الحد مع --ذاكرة 256م".to_string()
            })
    } else {
        Diagnostic::error("X029", span, format!("ذاكرة الجهاز لا تكفي لحجز {} م.ب.", mb(bytes))).with_help("صغّر الحجم المطلوب.")
    }
}

/// Is a limit set? (the cheap test in front of the safe points of the VM's loop)
#[inline(always)]
pub fn limited() -> bool {
    LIMIT.load(Ordering::Relaxed) != 0
}

/// The pre-check of a big operation that is about to take `extra` bytes, and (with 0) the check of a safe point.
#[inline]
pub fn reserve(extra: usize, span: Span) -> R<()> {
    let limit = LIMIT.load(Ordering::Relaxed);
    if limit == 0 {
        return Ok(());
    }
    over(limit, extra, span)
}

#[cold]
#[inline(never)]
fn over(limit: usize, extra: usize, span: Span) -> R<()> {
    if probe().saturating_add(extra) > limit {
        return Err(x029(span, extra, true).into());
    }
    Ok(())
}

#[cfg(test)]
mod names {
    #[test]
    fn the_constants_are_the_table_names() {
        assert!(super::MEM_FNS.iter().any(|b| b.name == super::FREE));
        assert_eq!(crate::lexer::normalize_ident(super::FREE), super::FREE_NORM);
        assert_eq!(super::BITS_FNS.len(), super::BIT_PREPS.len());
        use crate::stdlib::arduino as a;
        for n in [a::COUNTER, a::REG_READ, a::REG_WRITE] {
            assert!(a::ARDUINO_FNS.iter().any(|b| b.name == n), "{n}");
        }
    }
}
