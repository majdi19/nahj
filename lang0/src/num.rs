//! Unbounded integers (decision page 01).
//!
//! `Value::Int(i64)` stays the fast representation; `Value::Big(Rc<BigInt>)` exists only for values that do not fit in an
//! `i64` (the single constructor `Value::from_big` narrows, so equality and dictionary keys stay correct). Every engine
//! that needs integer arithmetic (the tree interpreter, the VM's slow path, the native libraries) calls the functions here:
//! there is ONE copy of the arithmetic.
//!
//! The size limit (X004): the length of |result| in bits must be <= `MAX_BITS`. Multiplication and power are refused
//! BEFORE the computation when the overflow is certain (so `10 ^ 10 ^ 10` stops at once); everything else is computed and
//! its exact length is checked.

use std::borrow::Cow;
use std::cmp::Ordering;

use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer;

use crate::value::Value;

/// The one constant of the integer size limit: a result of more than this many bits is X004.
pub const MAX_BITS: u64 = 1_000_000;

/// A literal longer than this many digits cannot fit `MAX_BITS` (10^301030 > 2^1,000,000): the lexer refuses it. The few literals of
/// exactly 301,030 digits that are still too big are refused (X004) when the engine builds them.
pub const MAX_LITERAL_DIGITS: usize = 301_030;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumErr {
    /// X004: the result is bigger than allowed (or does not fit the float range).
    Overflow,
    /// X003.
    DivZero,
}

pub type NumResult<T> = Result<T, NumErr>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntOp {
    Add,
    Sub,
    Mul,
    FloorDiv,
    Mod,
    Pow,
}

/// An integer operand: a machine integer or a borrowed big one.
#[derive(Clone, Copy)]
pub enum N<'a> {
    S(i64),
    B(&'a BigInt),
}

impl<'a> N<'a> {
    pub fn of(v: &'a Value) -> Option<N<'a>> {
        match v {
            Value::Int(i) => Some(N::S(*i)),
            Value::Big(b) => Some(N::B(b)),
            _ => None,
        }
    }
    pub fn big(&self) -> Cow<'a, BigInt> {
        match self {
            N::S(i) => Cow::Owned(BigInt::from(*i)),
            N::B(b) => Cow::Borrowed(b),
        }
    }
    pub fn bits(&self) -> u64 {
        match self {
            N::S(i) => 64 - i.unsigned_abs().leading_zeros() as u64,
            N::B(b) => b.bits(),
        }
    }
    pub fn is_zero(&self) -> bool {
        matches!(self, N::S(0))
    }
    pub fn is_negative(&self) -> bool {
        match self {
            N::S(i) => *i < 0,
            N::B(b) => b.sign() == Sign::Minus,
        }
    }
}

pub fn is_int(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Big(_))
}

/// Narrows (via `Value::from_big`) after checking the size limit.
pub fn finish(b: BigInt) -> NumResult<Value> {
    if b.bits() > MAX_BITS {
        Err(NumErr::Overflow)
    } else {
        Ok(Value::from_big(b))
    }
}

pub fn neg(v: &Value) -> NumResult<Value> {
    match v {
        Value::Int(i) => match i.checked_neg() {
            Some(n) => Ok(Value::Int(n)),
            None => Ok(Value::from_big(-BigInt::from(*i))),
        },
        Value::Big(b) => finish(-(&**b)),
        _ => Err(NumErr::Overflow),
    }
}

pub fn abs(v: &Value) -> NumResult<Value> {
    match v {
        Value::Int(i) => match i.checked_abs() {
            Some(n) => Ok(Value::Int(n)),
            None => Ok(Value::from_big(-BigInt::from(*i))),
        },
        Value::Big(b) => finish(if b.sign() == Sign::Minus { -(&**b) } else { (**b).clone() }),
        _ => Err(NumErr::Overflow),
    }
}

/// `+ - * // % ^` between two integers (each `Int` or `Big`). `^` with a negative exponent gives a float, like Python.
pub fn int_arith(op: IntOp, a: &Value, b: &Value) -> NumResult<Value> {
    let (Some(x), Some(y)) = (N::of(a), N::of(b)) else { return Err(NumErr::Overflow) };
    // the machine-integer fast path (the VM calls this only after `checked_*` failed, but the interpreter calls it first)
    if let (N::S(p), N::S(q)) = (x, y) {
        let r = match op {
            IntOp::Add => p.checked_add(q),
            IntOp::Sub => p.checked_sub(q),
            IntOp::Mul => p.checked_mul(q),
            IntOp::FloorDiv => {
                if q == 0 {
                    return Err(NumErr::DivZero);
                }
                p.checked_div_euclid(q).map(|_| floor_div_i64(p, q))
            }
            IntOp::Mod => {
                if q == 0 {
                    return Err(NumErr::DivZero);
                }
                if q == -1 {
                    return Ok(Value::Int(0));
                }
                Some(mod_i64(p, q))
            }
            IntOp::Pow => {
                if q >= 0 {
                    if q <= u32::MAX as i64 {
                        p.checked_pow(q as u32)
                    } else {
                        None
                    }
                } else if p == 0 {
                    return Err(NumErr::DivZero);
                } else {
                    return Ok(Value::Float((p as f64).powf(q as f64)));
                }
            }
        };
        if let Some(r) = r {
            return Ok(Value::Int(r));
        }
    }
    match op {
        IntOp::Add => finish(&*x.big() + &*y.big()),
        IntOp::Sub => finish(&*x.big() - &*y.big()),
        IntOp::Mul => {
            if x.is_zero() || y.is_zero() {
                return Ok(Value::Int(0));
            }
            if x.bits() + y.bits() - 1 > MAX_BITS {
                return Err(NumErr::Overflow);
            }
            finish(&*x.big() * &*y.big())
        }
        IntOp::FloorDiv => {
            if y.is_zero() {
                return Err(NumErr::DivZero);
            }
            finish(x.big().div_floor(&y.big()))
        }
        IntOp::Mod => {
            if y.is_zero() {
                return Err(NumErr::DivZero);
            }
            finish(x.big().mod_floor(&y.big()))
        }
        IntOp::Pow => pow(x, y),
    }
}

fn floor_div_i64(p: i64, q: i64) -> i64 {
    let d = p / q;
    if p % q != 0 && ((p < 0) != (q < 0)) {
        d - 1
    } else {
        d
    }
}

fn mod_i64(p: i64, q: i64) -> i64 {
    let r = p % q;
    if r != 0 && ((r < 0) != (q < 0)) {
        r + q
    } else {
        r
    }
}

fn pow(x: N, y: N) -> NumResult<Value> {
    if y.is_negative() {
        if x.is_zero() {
            return Err(NumErr::DivZero);
        }
        let b = to_f64_n(x)?;
        let e = to_f64_n(y)?;
        return Ok(Value::Float(b.powf(e)));
    }
    // |x| <= 1: the exponent can be any size
    match x {
        N::S(0) => return Ok(Value::Int(if y.is_zero() { 1 } else { 0 })),
        N::S(1) => return Ok(Value::Int(1)),
        N::S(-1) => {
            let odd = match y {
                N::S(e) => e % 2 != 0,
                N::B(e) => e.is_odd(),
            };
            return Ok(Value::Int(if odd { -1 } else { 1 }));
        }
        _ => {}
    }
    // |x| >= 2: a certain overflow is refused before any work
    let e = match y {
        N::S(e) if e <= MAX_BITS as i64 => e as u64,
        _ => return Err(NumErr::Overflow),
    };
    if (x.bits() - 1).saturating_mul(e) + 1 > MAX_BITS {
        return Err(NumErr::Overflow);
    }
    finish(x.big().pow(e as u32))
}

// --------------------------------------------------------------------------------------------- floats

/// Exactly rounded conversion (round half to even), like Python's `float(int)`. Out of range = `Overflow`, never infinity.
pub fn big_to_f64(b: &BigInt) -> NumResult<f64> {
    let bits = b.bits();
    let neg = b.sign() == Sign::Minus;
    let f = if bits <= 64 {
        let d = b.to_u64_digits().1;
        d.first().copied().unwrap_or(0) as f64
    } else {
        if bits > 1024 {
            return Err(NumErr::Overflow);
        }
        let shift = bits - 64;
        let top_big = b.magnitude() >> shift;
        let mut top = top_big.to_u64_digits().first().copied().unwrap_or(0);
        let sticky = b.magnitude().trailing_zeros().map_or(false, |tz| tz < shift);
        if sticky {
            top |= 1;
        }
        top as f64 * pow2(shift as i32)
    };
    if f.is_infinite() {
        return Err(NumErr::Overflow);
    }
    Ok(if neg { -f } else { f })
}

fn pow2(n: i32) -> f64 {
    debug_assert!((-1022..=1023).contains(&n));
    f64::from_bits(((n + 1023) as u64) << 52)
}

/// f * 2^n without double rounding (callers keep the final result normal).
fn scale2(mut f: f64, mut n: i32) -> f64 {
    while n > 1000 {
        f *= pow2(1000);
        n -= 1000;
    }
    while n < -1000 {
        f *= pow2(-1000);
        n += 1000;
    }
    f * pow2(n)
}

pub fn to_f64_n(n: N) -> NumResult<f64> {
    match n {
        N::S(i) => Ok(i as f64),
        N::B(b) => big_to_f64(b),
    }
}

/// Integer value -> f64 (`Overflow` outside the float range). Floats pass through.
pub fn value_to_f64(v: &Value) -> NumResult<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Big(b) => big_to_f64(b),
        Value::Float(f) => Ok(*f),
        _ => Err(NumErr::Overflow),
    }
}

/// A float with no fractional part, as an integer value (truncation toward zero for any float). `None` for NaN / infinity.
pub fn float_to_int(f: f64) -> Option<Value> {
    if !f.is_finite() {
        return None;
    }
    let t = f.trunc();
    if t.abs() < 9.0e18 {
        return Some(Value::Int(t as i64));
    }
    let bits = t.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1075;
    let mant = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let mut b = BigInt::from(mant);
    if exp > 0 {
        b <<= exp as usize;
    } else {
        b >>= (-exp) as usize;
    }
    if f < 0.0 {
        b = -b;
    }
    Some(Value::from_big(b))
}

/// The floor of a finite float as a big integer (for exact comparisons).
fn float_floor_big(f: f64) -> BigInt {
    match float_to_int(f.floor()) {
        Some(Value::Int(i)) => BigInt::from(i),
        Some(Value::Big(b)) => (*b).clone(),
        _ => BigInt::from(0),
    }
}

/// Exact comparison of an integer with a float. `None` only for NaN.
pub fn cmp_int_float(a: N, f: f64) -> Option<Ordering> {
    if f.is_nan() {
        return None;
    }
    if f.is_infinite() {
        return Some(if f > 0.0 { Ordering::Less } else { Ordering::Greater });
    }
    if let N::S(i) = a {
        if f.abs() < 9.0e18 {
            let fl = f.floor();
            let fi = fl as i64;
            return Some(match i.cmp(&fi) {
                Ordering::Equal => {
                    if f > fl {
                        Ordering::Less
                    } else {
                        Ordering::Equal
                    }
                }
                o => o,
            });
        }
    }
    let fl = float_floor_big(f);
    let ab = a.big();
    Some(match (*ab).cmp(&fl) {
        Ordering::Equal => {
            if f > f.floor() {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        }
        o => o,
    })
}

pub fn cmp_ints(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Int(_), Value::Big(y)) => Some(if y.sign() == Sign::Minus { Ordering::Greater } else { Ordering::Less }),
        (Value::Big(x), Value::Int(_)) => Some(if x.sign() == Sign::Minus { Ordering::Less } else { Ordering::Greater }),
        (Value::Big(x), Value::Big(y)) => Some(x.cmp(y)),
        _ => None,
    }
}

/// Comparison of any two numbers (integers of both kinds and floats). `None` = a NaN is involved or not both numbers.
pub fn cmp_numbers(a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
        (Value::Float(x), other) => cmp_int_float(N::of(other)?, *x).map(Ordering::reverse),
        (other, Value::Float(y)) => cmp_int_float(N::of(other)?, *y),
        _ => cmp_ints(a, b),
    }
}

/// ln of a positive integer of any size, without converting it to a float first (10^400 works).
pub fn ln_int(n: &Value) -> f64 {
    match n {
        Value::Int(i) => (*i as f64).ln(),
        Value::Big(b) => {
            let bits = b.bits();
            if bits <= 1000 {
                big_to_f64(b).map(f64::ln).unwrap_or(f64::INFINITY)
            } else {
                let shift = bits - 60;
                let top = (b.magnitude() >> shift).to_u64_digits().first().copied().unwrap_or(1) as f64;
                top.ln() + shift as f64 * std::f64::consts::LN_2
            }
        }
        _ => f64::NAN,
    }
}

/// `int / int` as the exactly rounded float, like Python. Beyond the float range = `Overflow`.
pub fn true_div(a: &Value, b: &Value) -> NumResult<f64> {
    let (Some(x), Some(y)) = (N::of(a), N::of(b)) else { return Err(NumErr::Overflow) };
    if y.is_zero() {
        return Err(NumErr::DivZero);
    }
    const EXACT: u64 = 1 << 53;
    if let (N::S(p), N::S(q)) = (x, y) {
        if p.unsigned_abs() <= EXACT && q.unsigned_abs() <= EXACT {
            return Ok(p as f64 / q as f64);
        }
    }
    let neg = x.is_negative() != y.is_negative();
    if x.is_zero() {
        return Ok(if neg { -0.0 } else { 0.0 });
    }
    let (xb, yb) = (x.big(), y.big());
    let (a, b) = (xb.magnitude(), yb.magnitude());
    let la = a.bits() as i64;
    let lb = b.bits() as i64;
    // q = floor(a * 2^s / b) has 66 or 67 bits; the remainder becomes a sticky bit
    let s = 66 - (la - lb);
    let (q, rem_nonzero) = {
        let (num, den) = if s >= 0 { (a << s as usize, b.clone()) } else { (a.clone(), b << (-s) as usize) };
        let (q, r) = num.div_rem(&den);
        (q, r.bits() > 0)
    };
    let e = q.bits() as i64 - 1 - s; // exponent of the leading bit of the result
    let mag = if e >= 1024 {
        return Err(NumErr::Overflow);
    } else if e < -1022 {
        // subnormal range: the unit is 2^-1074, so round a * 2^1074 / b to the nearest integer (ties to even)
        if e < -1076 {
            0.0
        } else {
            let (num, den) = (a << 1074usize, b.clone());
            let (m, r) = num.div_rem(&den);
            let mut m = m.to_u64_digits().first().copied().unwrap_or(0);
            let twice = r << 1usize;
            match twice.cmp(&den) {
                Ordering::Greater => m += 1,
                Ordering::Equal if m & 1 == 1 => m += 1,
                _ => {}
            }
            f64::from_bits(m)
        }
    } else {
        let mut qd = q.to_u64_digits();
        let lo = qd.first().copied().unwrap_or(0);
        let hi = qd.get(1).copied().unwrap_or(0);
        qd.clear();
        let mut q128: u128 = ((hi as u128) << 64) | lo as u128;
        if rem_nonzero {
            q128 |= 1;
        }
        let f = scale2(q128 as f64, -(s as i32));
        if f.is_infinite() {
            return Err(NumErr::Overflow);
        }
        f
    };
    Ok(if neg { -mag } else { mag })
}

// --------------------------------------------------------------------------------------------- gcd

/// The top bits of `x` from bit `s` up (fewer than 127 of them when `x` is short), as a signed 128-bit number.
fn top_bits(x: &BigUint, s: usize) -> i128 {
    let top = x >> s;
    let mut it = top.iter_u64_digits();
    let lo = it.next().unwrap_or(0) as u128;
    let hi = it.next().unwrap_or(0) as u128;
    ((hi << 64) | lo) as i128
}

/// Greatest common divisor of two magnitudes by Lehmer's algorithm: Euclid's steps are decided on the leading 126 bits and applied
/// to the whole numbers in one go (about 60 bits of progress per pass over the numbers instead of about 2). A plain Euclid or
/// Stein loop is quadratic in the number of BITS and takes a minute on two 1,000,000-bit operands.
pub fn gcd_mag(mut a: BigUint, mut b: BigUint) -> BigUint {
    loop {
        if a < b {
            std::mem::swap(&mut a, &mut b);
        }
        if b.bits() == 0 {
            return a;
        }
        if a.bits() <= 64 {
            let (mut x, mut y) = (a.iter_u64_digits().next().unwrap_or(0), b.iter_u64_digits().next().unwrap_or(0));
            while y != 0 {
                (x, y) = (y, x % y);
            }
            return BigUint::from(x);
        }
        // cofactors (ca, cb, cc, cd): the new numbers are ca*a + cb*b and cc*a + cd*b
        let s = a.bits().saturating_sub(126) as usize;
        let (mut ah, mut bh) = (top_bits(&a, s), top_bits(&b, s));
        let (mut ca, mut cb, mut cc, mut cd) = (1i128, 0i128, 0i128, 1i128);
        loop {
            let (d1, d2) = (bh + cc, bh + cd);
            if d1 == 0 || d2 == 0 {
                break;
            }
            let q = (ah + ca) / d1;
            if q != (ah + cb) / d2 {
                break;
            }
            (ca, cc) = (cc, ca - q * cc);
            (cb, cd) = (cd, cb - q * cd);
            (ah, bh) = (bh, ah - q * bh);
        }
        let combine = |x: i128, y: i128| -> Option<BigUint> {
            // x and y have opposite signs (or one is zero): the combination is |x| a - |y| b or the other way round
            if x != 0 && y != 0 && (x < 0) == (y < 0) {
                return None;
            }
            let (p, q) = (&a * BigUint::from(x.unsigned_abs()), &b * BigUint::from(y.unsigned_abs()));
            if x >= 0 {
                (p >= q).then(|| p - q)
            } else {
                (q >= p).then(|| q - p)
            }
        };
        let stepped = if cb == 0 { None } else { combine(ca, cb).zip(combine(cc, cd)) };
        match stepped {
            Some((na, nb)) => {
                a = na;
                b = nb;
            }
            // the leading bits did not decide a step (or the operands differ a lot in size): one full division
            None => {
                let r = &a % &b;
                a = b;
                b = r;
            }
        }
    }
}

/// gcd of two integers (never negative).
pub fn gcd_big(a: &BigInt, b: &BigInt) -> BigInt {
    BigInt::from(gcd_mag(a.magnitude().clone(), b.magnitude().clone()))
}

// --------------------------------------------------------------------------------------------- text

/// Decimal digits of an integer value (ASCII; the caller converts the digit style).
pub fn int_to_string(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::Big(b) => big_to_string(b),
        _ => String::new(),
    }
}

pub fn big_to_string(b: &BigInt) -> String {
    b.to_string()
}

/// Decimal digits (ASCII, no sign) -> big integer within the size limit.
pub fn parse_big(digits: &str) -> Option<BigInt> {
    // الأصفار البادئة لا تزيد القيمة: تُشطب قبل فحص الطول (ولا شيء بعدها يعني الصفر)
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() && !digits.is_empty() {
        return Some(BigInt::from(0));
    }
    let digits = if digits.is_empty() { digits } else { trimmed };
    // a decimal digit carries log2(10) = 3.3219 bits: refuse before the quadratic conversion when it is certain to be too long
    if digits.len() as u64 > MAX_BITS * 302_000 / 1_000_000 + 2 {
        return None;
    }
    let b = BigInt::parse_bytes(digits.as_bytes(), 10)?;
    if b.bits() > MAX_BITS {
        return None;
    }
    Some(b)
}

/// `[-]digits` (ASCII) -> integer value. `None` when it is not an integer or longer than the size limit.
pub fn parse_int(text: &str) -> Option<Value> {
    let (neg, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if digits.len() <= 18 {
        let v: i64 = digits.parse().ok()?;
        return Some(Value::Int(if neg { -v } else { v }));
    }
    let b = parse_big(digits)?;
    Some(Value::from_big(if neg { -b } else { b }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn td(a: i64, b: i64) -> f64 {
        true_div(&Value::Int(a), &Value::Int(b)).unwrap()
    }

    fn big(shift: usize, add: i64) -> Value {
        Value::from_big((BigInt::from(1) << shift) + BigInt::from(add))
    }

    #[test]
    fn lehmer_gcd_agrees_with_euclid() {
        fn euclid(a: &BigInt, b: &BigInt) -> BigInt {
            let (mut a, mut b) = (a.magnitude().clone(), b.magnitude().clone());
            while b.bits() > 0 {
                let r = &a % &b;
                a = b;
                b = r;
            }
            BigInt::from(a)
        }
        // a small xorshift stream: numbers of every size from 1 to 700 bits, some sharing a big factor
        let mut x: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut rnd = |bits: usize| -> BigInt {
            let mut v = BigInt::from(0);
            for _ in 0..bits / 64 + 1 {
                v = (v << 64usize) + BigInt::from(next());
            }
            v >> ((bits / 64 + 1) * 64 - bits.max(1))
        };
        for i in 0..400usize {
            let (ba, bb) = (1 + (i * 37) % 700, 1 + (i * 91) % 700);
            let (mut a, mut b) = (rnd(ba), rnd(bb));
            if i % 3 == 0 {
                let f = rnd(1 + (i * 13) % 200);
                a = a * &f;
                b = b * &f;
            }
            assert_eq!(gcd_big(&a, &b), euclid(&a, &b), "case {i}: {a} {b}");
        }
        assert_eq!(gcd_big(&BigInt::from(0), &BigInt::from(0)), BigInt::from(0));
        assert_eq!(gcd_big(&BigInt::from(0), &BigInt::from(-12)), BigInt::from(12));
        // gcd(2^a - 1, 2^b - 1) = 2^gcd(a, b) - 1
        let m = |k: usize| (BigInt::from(1) << k) - 1;
        assert_eq!(gcd_big(&m(900), &m(600)), m(300));
    }

    #[test]
    fn narrowing_keeps_equality_right() {
        // the one constructor demotes: 2^63 - 1 is an Int, 2^63 is a Big, and (2^63 + 5) - 5 is an Int again
        assert!(matches!(big(63, -1), Value::Int(i64::MAX)));
        assert!(matches!(big(63, 0), Value::Big(_)));
        let r = int_arith(IntOp::Sub, &big(63, 5), &Value::Int(5)).unwrap();
        assert!(matches!(r, Value::Big(_)));
        let r = int_arith(IntOp::Sub, &r, &Value::Int(1)).unwrap();
        assert!(matches!(r, Value::Int(i64::MAX)));
    }

    #[test]
    fn the_size_limit_is_exact() {
        let two = Value::Int(2);
        assert!(int_arith(IntOp::Pow, &two, &Value::Int(999_999)).is_ok());
        assert_eq!(int_arith(IntOp::Pow, &two, &Value::Int(1_000_000)), Err(NumErr::Overflow));
        // 0, 1 and -1 to any exponent are exact, even a huge one
        let huge = big(200, 1);
        assert_eq!(int_arith(IntOp::Pow, &Value::Int(-1), &huge).unwrap(), Value::Int(-1));
        assert_eq!(int_arith(IntOp::Pow, &Value::Int(1), &huge).unwrap(), Value::Int(1));
        assert_eq!(int_arith(IntOp::Pow, &Value::Int(0), &huge).unwrap(), Value::Int(0));
        // sums: 2^999999 + 2^999999 is 2^1000000 (1,000,001 bits)
        let a = int_arith(IntOp::Pow, &two, &Value::Int(999_999)).unwrap();
        assert_eq!(int_arith(IntOp::Add, &a, &a), Err(NumErr::Overflow));
        // products refused before the work, and by exact length when the lengths alone do not decide
        let h = int_arith(IntOp::Pow, &two, &Value::Int(500_000)).unwrap();
        assert_eq!(int_arith(IntOp::Mul, &h, &h), Err(NumErr::Overflow));
        let a = int_arith(IntOp::Sub, &h, &Value::Int(1)).unwrap();
        let b = int_arith(IntOp::Sub, &int_arith(IntOp::Mul, &h, &two).unwrap(), &Value::Int(1)).unwrap();
        assert_eq!(int_arith(IntOp::Mul, &a, &b), Err(NumErr::Overflow));
    }

    #[test]
    fn floor_division_and_modulo_follow_the_divisor_sign() {
        let (x, y) = (big(70, 3), Value::Int(-7));
        let q = int_arith(IntOp::FloorDiv, &x, &y).unwrap();
        let r = int_arith(IntOp::Mod, &x, &y).unwrap();
        // q * y + r == x, and r has the sign of y (or is zero)
        let back = int_arith(IntOp::Add, &int_arith(IntOp::Mul, &q, &y).unwrap(), &r).unwrap();
        assert_eq!(back, x);
        assert!(N::of(&r).unwrap().is_negative() || r == Value::Int(0));
        assert_eq!(int_arith(IntOp::FloorDiv, &Value::Int(i64::MIN), &Value::Int(-1)).unwrap(), big(63, 0));
    }

    #[test]
    fn conversions_to_float_round_to_nearest_even_and_never_give_infinity() {
        let f = |v: &Value| value_to_f64(v);
        assert_eq!(f(&big(53, 1)), Ok(9007199254740992.0)); // a tie goes to the even neighbour
        assert_eq!(f(&big(53, 3)), Ok(9007199254740996.0));
        assert_eq!(f(&big(1023, 0)), Ok(2f64.powi(1023)));
        assert_eq!(f(&big(1024, 0)), Err(NumErr::Overflow));
        assert_eq!(float_to_int(1e20), Some(Value::from_big(BigInt::from(10u64.pow(19)) * 10)));
        assert!(float_to_int(f64::INFINITY).is_none() && float_to_int(f64::NAN).is_none());
    }

    #[test]
    fn integer_float_comparison_is_exact() {
        use std::cmp::Ordering::*;
        let p = (1i64 << 53) + 1;
        assert_eq!(cmp_int_float(N::S(p), 9007199254740992.0), Some(Greater));
        assert_eq!(cmp_int_float(N::S(p - 1), 9007199254740992.0), Some(Equal));
        assert_eq!(cmp_int_float(N::S(-p), -9007199254740992.0), Some(Less));
        assert_eq!(cmp_int_float(N::S(3), 3.5), Some(Less));
        assert_eq!(cmp_numbers(&big(70, 0), &Value::Float(f64::INFINITY)), Some(Less));
        assert_eq!(cmp_numbers(&big(70, 0), &Value::Float(f64::NAN)), None);
    }

    #[test]
    fn true_division_beyond_the_float_range_of_its_operands() {
        // 10^400 / 10^390 = 1e10 although neither operand is a float; and the edges of the float range
        let p = |n: u32| Value::from_big(BigInt::from(10).pow(n));
        assert_eq!(true_div(&p(400), &p(390)), Ok(1e10));
        assert_eq!(true_div(&p(400), &Value::Int(1)), Err(NumErr::Overflow));
        assert_eq!(true_div(&Value::Int(1), &p(400)), Ok(0.0));
        assert_eq!(true_div(&Value::Int(1), &big(1074, 0)), Ok(5e-324));
        assert_eq!(true_div(&Value::Int(1), &big(1075, 0)), Ok(0.0)); // exactly halfway to the smallest subnormal: ties to even = 0
        assert_eq!(true_div(&Value::Int(1), &Value::Int(0)), Err(NumErr::DivZero));
    }

    #[test]
    fn true_division_is_correctly_rounded() {
        assert_eq!(td(9007199254740993, 10), 900719925474099.2);
        assert_eq!(td(1, 3), 1.0 / 3.0);
        assert_eq!(td(-7, 2), -3.5);
        assert_eq!(td(i64::MAX, i64::MAX - 1), 1.0);
        assert_eq!(td(0, -3).to_bits(), (-0.0f64).to_bits());
    }
}
