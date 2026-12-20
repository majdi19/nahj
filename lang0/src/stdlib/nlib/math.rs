//! Native `math` (رياضيات).

use super::*;

pub static TABLE: &[(&str, Item)] = &[
    ("sqrt", Item::F(sqrt)),
    ("cbrt", Item::F(cbrt)),
    ("pow", Item::F(pow)),
    ("exp", Item::F(exp)),
    ("exp2", Item::F(exp2)),
    ("log", Item::F(log)),
    ("log2", Item::F(log2)),
    ("log10", Item::F(log10)),
    ("sin", Item::F(sin)),
    ("cos", Item::F(cos)),
    ("tan", Item::F(tan)),
    ("asin", Item::F(asin)),
    ("acos", Item::F(acos)),
    ("atan", Item::F(atan)),
    ("atan2", Item::F(atan2)),
    ("sinh", Item::F(sinh)),
    ("cosh", Item::F(cosh)),
    ("tanh", Item::F(tanh)),
    ("hypot", Item::F(hypot)),
    ("degrees", Item::F(degrees)),
    ("radians", Item::F(radians)),
    ("floor", Item::F(floor)),
    ("ceil", Item::F(ceil)),
    ("trunc", Item::F(trunc)),
    ("fabs", Item::F(fabs)),
    ("copysign", Item::F(copysign)),
    ("fmod", Item::F(fmod)),
    ("modf", Item::F(modf)),
    ("factorial", Item::F(factorial)),
    ("gcd", Item::F(gcd)),
    ("lcm", Item::F(lcm)),
    ("isqrt", Item::F(isqrt)),
    ("comb", Item::F(comb)),
    ("perm", Item::F(perm)),
    ("fsum", Item::F(fsum)),
    ("prod", Item::F(prod)),
    ("sumprod", Item::F(sumprod)),
    ("dist", Item::F(dist)),
    ("isclose", Item::F(isclose)),
    ("isfinite", Item::F(isfinite)),
    ("isinf", Item::F(isinf)),
    ("isnan", Item::F(isnan)),
    ("gamma", Item::F(gamma)),
    ("pi", Item::K(|| Value::Float(std::f64::consts::PI))),
    ("e", Item::K(|| Value::Float(std::f64::consts::E))),
    ("tau", Item::K(|| Value::Float(std::f64::consts::TAU))),
    ("inf", Item::K(|| Value::Float(f64::INFINITY))),
    ("nan", Item::K(|| Value::Float(f64::NAN))),
];

const DOMAIN: &str = "القيمة التي أعطيتها لهذه الدالة الرياضية خارج المجال الذي تقبله. راجع القيمة التي مررتها.";
const RANGE: &str = "النتيجة كبيرة جدًا فلا يمكن كتابتها كعدد عشري. استخدم أعدادًا أصغر في هذه العملية.";

/// CPython's rule: NaN from a non-NaN input is a domain error; inf from finite inputs a range error.
fn fin(inputs: &[f64], r: f64) -> Res {
    if r.is_nan() && !inputs.iter().any(|x| x.is_nan()) {
        return Err(DOMAIN.into());
    }
    if r.is_infinite() && inputs.iter().all(|x| x.is_finite()) {
        return Err(RANGE.into());
    }
    fl(r)
}

fn one(a: &[Value]) -> Result<f64, String> {
    arity(a, 1, 1)?;
    num(&a[0])
}

macro_rules! f1 {
    ($name:ident, $e:expr) => {
        fn $name(_: &mut Interp<'_>, a: &[Value]) -> Res {
            let x = one(a)?;
            let f: fn(f64) -> f64 = $e;
            fin(&[x], f(x))
        }
    };
}

f1!(cbrt, |x| x.cbrt());
f1!(exp, |x| x.exp());
f1!(exp2, |x| x.exp2());
f1!(sin, |x| x.sin());
f1!(cos, |x| x.cos());
f1!(tan, |x| x.tan());
f1!(asin, |x| x.asin());
f1!(acos, |x| x.acos());
f1!(atan, |x| x.atan());
f1!(sinh, |x| x.sinh());
f1!(cosh, |x| x.cosh());
f1!(tanh, |x| x.tanh());
f1!(degrees, |x| x * (180.0 / std::f64::consts::PI));
f1!(radians, |x| x * (std::f64::consts::PI / 180.0));
f1!(fabs, |x| x.abs());

fn sqrt(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let x = one(a)?;
    if x < 0.0 {
        return Err("لا جذر تربيعي لعدد سالب".into());
    }
    fl(x.sqrt())
}

/// The sign check comes first: a negative integer is a domain error even when it is also too big for a float.
fn non_positive(x: &Value) -> bool {
    match x {
        Value::Int(i) => *i <= 0,
        Value::Big(b) => b.sign() == num_bigint::Sign::Minus,
        _ => false,
    }
}

/// `scale` turns the natural log into the wanted base for integers beyond the float range (1, 1/ln 2, 1/ln 10).
fn logbase(x: &Value, f: fn(f64) -> f64, scale: f64) -> Result<f64, String> {
    if non_positive(x) {
        return Err("يتطلب اللوغاريتم عددًا أكبر من صفر".into());
    }
    if let Value::Big(_) = x {
        if crate::num::value_to_f64(x).is_err() {
            return Ok(crate::num::ln_int(x) * scale);
        }
    }
    let v = num(x)?;
    if v <= 0.0 {
        return Err("يتطلب اللوغاريتم عددًا أكبر من صفر".into());
    }
    Ok(f(v))
}

fn log(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let x = logbase(&a[0], f64::ln, 1.0)?;
    if a.len() == 2 {
        let b = logbase(&a[1], f64::ln, 1.0)?;
        if b == 0.0 {
            return Err("لا يجوز أن يكون أساس اللوغاريتم ١".into());
        }
        return fin(&[x, b], x / b);
    }
    fl(x)
}

fn log2(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    fl(logbase(&a[0], f64::log2, 1.0 / std::f64::consts::LN_2)?)
}

fn log10(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    fl(logbase(&a[0], f64::log10, 1.0 / std::f64::consts::LN_10)?)
}

fn two(a: &[Value]) -> Result<(f64, f64), String> {
    arity(a, 2, 2)?;
    Ok((num(&a[0])?, num(&a[1])?))
}

fn pow(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y) = two(a)?;
    fin(&[x, y], x.powf(y))
}

fn atan2(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (y, x) = two(a)?;
    fl(y.atan2(x))
}

fn copysign(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y) = two(a)?;
    fl(x.copysign(y))
}

fn fmod(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y) = two(a)?;
    if y == 0.0 || (x.is_infinite() && !y.is_nan()) {
        return Err(DOMAIN.into());
    }
    fl(x % y)
}

fn modf(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let x = one(a)?;
    if x.is_infinite() {
        return Ok(Value::list(vec![Value::Float(0.0f64.copysign(x)), Value::Float(x)]));
    }
    let ip = x.trunc();
    Ok(Value::list(vec![Value::Float((x - ip).copysign(x)), Value::Float(ip)]))
}

fn hypot(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let xs = a.iter().map(num).collect::<Result<Vec<_>, _>>()?;
    fl(norm(&xs))
}

/// Euclidean norm without intermediate overflow.
fn norm(xs: &[f64]) -> f64 {
    if xs.iter().any(|x| x.is_infinite()) {
        return f64::INFINITY;
    }
    if xs.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    if xs.len() == 2 {
        return xs[0].hypot(xs[1]);
    }
    let m = xs.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if m == 0.0 {
        return 0.0;
    }
    m * xs.iter().map(|x| (x / m) * (x / m)).sum::<f64>().sqrt()
}

fn dist(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let (p, q) = (list(&a[0])?, list(&a[1])?);
    if p.len() != q.len() {
        return Err("النقطتان ليس لهما العدد نفسه من الإحداثيات (الأرقام)، فلا يمكن الحساب بهما. اجعل في النقطتين العدد نفسه من الأرقام.".into());
    }
    let d = p.iter().zip(q).map(|(x, y)| Ok(num(x)? - num(y)?)).collect::<Result<Vec<f64>, String>>()?;
    fl(norm(&d))
}

fn floor(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    match &a[0] {
        Value::Int(_) | Value::Big(_) => Ok(a[0].clone()),
        v => float_to_int(num(v)?.floor()),
    }
}

fn ceil(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    match &a[0] {
        Value::Int(_) | Value::Big(_) => Ok(a[0].clone()),
        v => float_to_int(num(v)?.ceil()),
    }
}

fn trunc(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    match &a[0] {
        Value::Int(_) | Value::Big(_) => Ok(a[0].clone()),
        v => float_to_int(num(v)?.trunc()),
    }
}

use num_bigint::{BigInt, Sign};

fn nonneg(v: &Value, what: &str) -> Result<BigInt, String> {
    let i = big(v)?;
    if i.sign() == Sign::Minus {
        return Err(format!("يجب أن يكون {what} صفرًا أو أكثر"));
    }
    Ok(i)
}

fn fin_big(b: BigInt) -> Res {
    crate::num::finish(b).map_err(|_| overflow())
}

fn factorial(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let n = nonneg(&a[0], "العدد")?;
    // n! has more than n * log2(n / e) bits: refuse before any work when that is certainly over the limit
    let n = i64::try_from(&n).map_err(|_| overflow())?;
    if n > 20 && (n as f64) * ((n as f64) / std::f64::consts::E).log2() > crate::num::MAX_BITS as f64 * 1.01 {
        return Err(overflow());
    }
    // the small factors are gathered into one machine word before each big multiplication
    let (mut r, mut chunk) = (BigInt::from(1), 1u64);
    for k in 2..=n as u64 {
        match chunk.checked_mul(k) {
            Some(c) => chunk = c,
            None => {
                r *= chunk;
                chunk = k;
            }
        }
    }
    r *= chunk;
    fin_big(r)
}


fn gcd(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let mut g = BigInt::from(0);
    for v in a {
        g = crate::num::gcd_big(&g, &big(v)?);
    }
    fin_big(g)
}

fn lcm(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let mut l = BigInt::from(1);
    for v in a {
        let x = big(v)?;
        if x.sign() == Sign::NoSign {
            return Ok(Value::Int(0));
        }
        // lcm = |l| / gcd * |x| (the division first keeps the numbers small)
        l = BigInt::from(&(l.magnitude() / crate::num::gcd_big(&l, &x).magnitude()) * x.magnitude());
        if l.bits() > crate::num::MAX_BITS {
            return Err(overflow());
        }
    }
    fin_big(l)
}

/// floor(sqrt(n)) by Newton's iteration from a guess above the root (the library's own `sqrt` costs several KB of wasm).
fn isqrt(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let n = nonneg(&a[0], "العدد")?;
    if n.sign() == Sign::NoSign {
        return Ok(Value::Int(0));
    }
    let mut x = BigInt::from(1) << (n.bits() as usize + 1) / 2;
    loop {
        let y = (&x + &n / &x) >> 1usize;
        if y >= x {
            return fin_big(x);
        }
        x = y;
    }
}

/// n (n-1) ... (n-k+1), divided step by step by 1, 2, ... k when `binomial` (every partial result is itself a binomial,
/// so each division is exact). k beyond 2,000,000 can only overflow the size limit.
fn falling(n: &BigInt, k: &BigInt, binomial: bool) -> Res {
    let k = i64::try_from(k).map_err(|_| overflow())?;
    if k > 2_000_000 {
        return Err(overflow());
    }
    let mut r = BigInt::from(1);
    for i in 0..k {
        r = &r * &(n - BigInt::from(i));
        if binomial {
            r = &r / BigInt::from(i + 1);
        }
        if r.bits() > crate::num::MAX_BITS {
            return Err(overflow());
        }
    }
    fin_big(r)
}

fn comb(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let (n, k) = (nonneg(&a[0], "n")?, nonneg(&a[1], "k")?);
    if k > n {
        return Ok(Value::Int(0));
    }
    let other = &n - &k;
    falling(&n, if k < other { &k } else { &other }, true)
}

fn perm(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let n = nonneg(&a[0], "n")?;
    let k = if a.len() == 2 && !matches!(a[1], Value::Unit) { nonneg(&a[1], "k")? } else { n.clone() };
    if k > n {
        return Ok(Value::Int(0));
    }
    falling(&n, &k, false)
}


/// Exact (Shewchuk) sum, like `math.fsum`.
pub(crate) fn fsum_f64(xs: &[f64]) -> Result<f64, String> {
    let mut partials: Vec<f64> = Vec::new();
    let (mut special, mut has_special, mut nan_input) = (0.0f64, false, false);
    for &x0 in xs {
        let mut x = x0;
        if !x.is_finite() {
            nan_input |= x.is_nan();
            special += x;
            has_special = true;
            continue;
        }
        let mut i = 0;
        for j in 0..partials.len() {
            let mut y = partials[j];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            if lo != 0.0 {
                partials[i] = lo;
                i += 1;
            }
            x = hi;
        }
        partials.truncate(i);
        partials.push(x);
    }
    if has_special {
        // NaN من مدخل NaN يبقى NaN؛ خطأ المجال لمجموع inf و-inf فقط
        if special.is_nan() && !nan_input {
            return Err(DOMAIN.into());
        }
        return Ok(special);
    }
    let mut hi = 0.0;
    let mut n = partials.len();
    if n > 0 {
        n -= 1;
        hi = partials[n];
        let mut lo = 0.0;
        while n > 0 {
            let x = hi;
            n -= 1;
            let y = partials[n];
            hi = x + y;
            let yr = hi - x;
            lo = y - yr;
            if lo != 0.0 {
                break;
            }
        }
        if n > 0 && ((lo < 0.0 && partials[n - 1] < 0.0) || (lo > 0.0 && partials[n - 1] > 0.0)) {
            let y = lo * 2.0;
            let x = hi + y;
            if y == x - hi {
                hi = x;
            }
        }
    }
    Ok(hi)
}

pub(crate) fn fsum_values(v: &[Value]) -> Result<f64, String> {
    fsum_f64(&v.iter().map(num).collect::<Result<Vec<_>, _>>()?)
}

fn fsum(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    fl(fsum_values(list(&a[0])?)?)
}

fn prod(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let items = list(&a[0])?;
    let start = a.get(1).cloned().unwrap_or(Value::Int(1));
    if is_int_like(&start) && items.iter().all(is_int_like) {
        let mut r = Value::from_big(big(&start)?);
        for x in items {
            r = crate::num::int_arith(crate::num::IntOp::Mul, &r, &Value::from_big(big(x)?)).map_err(|_| overflow())?;
        }
        return Ok(r);
    }
    let mut r = num(&start)?;
    for x in items {
        r *= num(x)?;
    }
    fl(r)
}

fn sumprod(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let (p, q) = (list(&a[0])?, list(&a[1])?);
    if p.len() != q.len() {
        return Err("يجب أن تضم القائمتان العدد نفسه من العناصر".into());
    }
    if p.iter().chain(q).all(is_int_like) {
        let mut r = Value::Int(0);
        for (x, y) in p.iter().zip(q) {
            let t = crate::num::int_arith(crate::num::IntOp::Mul, &Value::from_big(big(x)?), &Value::from_big(big(y)?)).map_err(|_| overflow())?;
            r = crate::num::int_arith(crate::num::IntOp::Add, &r, &t).map_err(|_| overflow())?;
        }
        return Ok(r);
    }
    // products with their rounding error, summed exactly
    let mut terms: Vec<f64> = Vec::new();
    for (x, y) in p.iter().zip(q) {
        let (x, y) = (num(x)?, num(y)?);
        let (h, l) = two_prod(x, y);
        terms.push(h);
        if h.is_finite() {
            terms.push(l);
        }
    }
    fl(fsum_f64(&terms)?)
}

/// x * y as (rounded product, exact rounding error) by Dekker's splitting (no `fma`: that is a big
/// software routine on WASM).
pub(crate) fn two_prod(x: f64, y: f64) -> (f64, f64) {
    let split = |a: f64| {
        let c = 134_217_729.0 * a;
        let hi = c - (c - a);
        (hi, a - hi)
    };
    let h = x * y;
    if !h.is_finite() || h == 0.0 {
        return (h, 0.0);
    }
    let ((xh, xl), (yh, yl)) = (split(x), split(y));
    (h, ((xh * yh - h) + xh * yl + xl * yh) + xl * yl)
}

fn isclose(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y) = two(a)?;
    if x == y {
        return Ok(Value::Bool(true));
    }
    if x.is_infinite() || y.is_infinite() {
        return Ok(Value::Bool(false));
    }
    let diff = (y - x).abs();
    Ok(Value::Bool(diff <= (1e-9 * y).abs() || diff <= (1e-9 * x).abs()))
}

fn isfinite(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::Bool(one(a)?.is_finite()))
}

fn isinf(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::Bool(one(a)?.is_infinite()))
}

fn isnan(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::Bool(one(a)?.is_nan()))
}

/// Lanczos approximation (g = 7, n = 9); exact table for small integers like CPython.
fn gamma(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let x = one(a)?;
    if x.is_nan() || x == f64::INFINITY {
        return fl(x);
    }
    if x == f64::NEG_INFINITY || (x == x.floor() && x <= 0.0) {
        return Err(DOMAIN.into());
    }
    if x == x.floor() && x <= 23.0 {
        let mut f = 1.0f64;
        for k in 2..(x as i64) {
            f *= k as f64;
        }
        return fl(f);
    }
    if x > 171.7 {
        return Err(RANGE.into());
    }
    fl(gamma_f(x))
}

fn gamma_f(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma_f(1.0 - x))
    } else {
        let x = x - 1.0;
        let mut s = C[0];
        for (i, c) in C.iter().enumerate().skip(1) {
            s += c / (x + i as f64);
        }
        let t = x + G + 0.5;
        // القوة على مرحلتين كي لا تفيض قبل الضرب بالعامل الصغير
        let p = t.powf((x + 0.5) / 2.0);
        (2.0 * std::f64::consts::PI).sqrt() * p * (-t).exp() * p * s
    }
}
