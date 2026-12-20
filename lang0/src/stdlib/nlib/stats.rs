//! Native `statistics` (إحصاء). `kde` and `NormalDist` stay Python-only.

use super::math::{fsum_f64, fsum_values};
use super::*;
use crate::num::IntOp;

pub static TABLE: &[(&str, Item)] = &[
    ("mean", Item::F(mean)),
    ("median", Item::F(median)),
    ("mode", Item::F(mode)),
    ("multimode", Item::F(multimode)),
    ("stdev", Item::F(stdev)),
    ("variance", Item::F(variance)),
    ("geometric_mean", Item::F(geometric_mean)),
    ("harmonic_mean", Item::F(harmonic_mean)),
    ("quantiles", Item::F(quantiles)),
    ("covariance", Item::F(covariance)),
    ("correlation", Item::F(correlation)),
    ("linear_regression", Item::F(linear_regression)),
];

fn data(v: &Value, min: usize, what: &str) -> Result<Vec<Value>, String> {
    let l = list(v)?;
    if l.len() < min {
        return Err(if min == 1 {
            format!("«{what}» تتطلب قيمة واحدة على الأقل، والقائمة فارغة")
        } else {
            format!("«{what}» تتطلب قيمتين على الأقل")
        });
    }
    for x in l {
        if !is_int_like(x) {
            num(x)?;
        }
    }
    Ok(l.to_vec())
}

/// Floats of the data; an integer beyond the float range is an error (X004), never NaN or infinity.
fn floats(d: &[Value]) -> Result<Vec<f64>, String> {
    d.iter().map(num).collect()
}

fn all_int(d: &[Value]) -> bool {
    d.iter().all(is_int_like)
}

fn ints(d: &[Value]) -> Result<Vec<Value>, String> {
    d.iter().map(int_value).collect()
}

fn add_all(xs: &[Value]) -> Res {
    xs.iter().try_fold(Value::Int(0), |a, b| iop(IntOp::Add, &a, b))
}

fn square(x: &Value) -> Res {
    iop(IntOp::Mul, x, x)
}

/// An exact fraction as Python would return it: an int when it divides, otherwise a float.
fn ratio(n: Value, d: Value) -> Res {
    if iop(IntOp::Mod, &n, &d)? == Value::Int(0) {
        return iop(IntOp::FloorDiv, &n, &d);
    }
    crate::num::true_div(&n, &d).map(Value::Float).map_err(|_| overflow())
}

fn mean(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let d = data(&a[0], 1, "متوسط")?;
    if all_int(&d) {
        return ratio(add_all(&ints(&d)?)?, Value::Int(d.len() as i64));
    }
    fl(fsum_values(&d)? / d.len() as f64)
}

fn sorted(d: &mut [Value]) {
    crate::stdlib::sort_values(d);
}

fn median(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let mut d = data(&a[0], 1, "وسيط")?;
    sorted(&mut d);
    let n = d.len();
    if n % 2 == 1 {
        return Ok(d[n / 2].clone());
    }
    if all_int(&d) {
        let s = iop(IntOp::Add, &int_value(&d[n / 2 - 1])?, &int_value(&d[n / 2])?)?;
        return crate::num::true_div(&s, &Value::Int(2)).map(Value::Float).map_err(|_| overflow());
    }
    fl((num(&d[n / 2 - 1])? + num(&d[n / 2])?) / 2.0)
}

fn counts(v: &Value) -> Result<Vec<(Value, usize)>, String> {
    let l = list(v)?;
    use std::collections::HashMap;
    // العدّ بالتجزئة (أعداد ونصوص ومنطقي وعشري) مع حفظ ترتيب أول ظهور؛ البحث الخطي لما سوى ذلك فقط
    let mut c: Vec<(Value, usize)> = Vec::new();
    let mut keyed: HashMap<crate::value::Key, usize> = HashMap::new();
    let mut floats: HashMap<u64, usize> = HashMap::new();
    let bits = |f: f64| if f == 0.0 { 0.0f64.to_bits() } else { f.to_bits() };
    for x in l {
        let found: Option<usize> = match x {
            Value::Int(i) => {
                let f = *i as f64;
                keyed.get(&crate::value::Key::Int(*i)).copied().or_else(|| {
                    if f as i128 == *i as i128 { floats.get(&bits(f)).copied() } else { None }
                })
            }
            Value::Str(_) | Value::Bool(_) => keyed.get(&crate::value::Key::from_value(x).unwrap()).copied(),
            Value::Float(f) if f.is_nan() => None,
            Value::Float(f) => {
                let direct = floats.get(&bits(*f)).copied();
                direct.or_else(|| {
                    if f.fract() == 0.0 && f.abs() < 9.0e18 {
                        keyed.get(&crate::value::Key::Int(*f as i64)).copied()
                    } else if f.fract() == 0.0 && f.is_finite() {
                        c.iter().position(|(y, _)| values_eq(x, y))
                    } else {
                        None
                    }
                })
            }
            _ => c.iter().position(|(y, _)| values_eq(x, y)),
        };
        match found {
            Some(i) => c[i].1 += 1,
            None => {
                match x {
                    Value::Int(_) | Value::Str(_) | Value::Bool(_) => {
                        keyed.insert(crate::value::Key::from_value(x).unwrap(), c.len());
                    }
                    Value::Float(f) if !f.is_nan() => {
                        floats.insert(bits(*f), c.len());
                    }
                    _ => {}
                }
                c.push((x.clone(), 1));
            }
        }
    }
    Ok(c)
}

fn mode(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let c = counts(&a[0])?;
    let mut best: Option<&(Value, usize)> = None;
    for e in &c {
        if best.map_or(true, |b| e.1 > b.1) {
            best = Some(e);
        }
    }
    best.map(|b| b.0.clone()).ok_or_else(|| "يتطلب المنوال قيمة واحدة على الأقل".into())
}

fn multimode(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let c = counts(&a[0])?;
    let m = c.iter().map(|e| e.1).max().unwrap_or(0);
    Ok(Value::list(c.into_iter().filter(|e| e.1 == m).map(|e| e.0).collect()))
}

/// Sample variance: exact (int when it divides) for integers, two-pass for floats.
fn var_value(d: &[Value], mu: Option<&Value>) -> Res {
    if all_int(d) && mu.map_or(true, is_int_like) {
        let xs = ints(d)?;
        let n = Value::Int(d.len() as i64);
        let n1 = iop(IntOp::Sub, &n, &Value::Int(1))?;
        return match mu {
            // n * sum(x^2) - sum(x)^2 over n * (n - 1)
            None => {
                let s2 = add_all(&xs.iter().map(square).collect::<Result<Vec<_>, _>>()?)?;
                let s = add_all(&xs)?;
                let top = iop(IntOp::Sub, &iop(IntOp::Mul, &n, &s2)?, &square(&s)?)?;
                ratio(top, iop(IntOp::Mul, &n, &n1)?)
            }
            // sum((x - m)^2) over n - 1
            Some(m) => {
                let m = int_value(m)?;
                let sq = xs.iter().map(|x| square(&iop(IntOp::Sub, x, &m)?)).collect::<Result<Vec<_>, _>>()?;
                ratio(add_all(&sq)?, n1)
            }
        };
    }
    let xs = floats(d)?;
    let m = match mu {
        Some(m) => num(m)?,
        None => fsum_f64(&xs)? / xs.len() as f64,
    };
    let sq: Vec<f64> = xs.iter().map(|x| (x - m) * (x - m)).collect();
    let corr = fsum_f64(&xs.iter().map(|x| x - m).collect::<Vec<_>>())?;
    let ss = fsum_f64(&sq)? - corr * corr / xs.len() as f64;
    Ok(Value::Float(ss / (xs.len() - 1) as f64))
}

fn variance(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let d = data(&a[0], 2, "تباين")?;
    var_value(&d, a.get(1))
}

fn stdev(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let d = data(&a[0], 2, "انحراف")?;
    fl(num(&var_value(&d, a.get(1))?)?.sqrt())
}

fn geometric_mean(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let d = data(&a[0], 1, "هندسي")?;
    let mut logs = Vec::new();
    let mut zero = false;
    // the sign checks come first: a negative integer is a domain error even when it is beyond the float range
    for v in &d {
        if matches!(v, Value::Int(i) if *i < 0) || matches!(v, Value::Big(b) if b.sign() == num_bigint::Sign::Minus) {
            return Err("المتوسط الهندسي لا يقبل أعدادًا سالبة".into());
        }
    }
    for v in &d {
        let x = num(v)?;
        if x > 0.0 || x.is_nan() {
            logs.push(x.ln());
        } else if x == 0.0 {
            zero = true;
        } else {
            return Err("المتوسط الهندسي لا يقبل أعدادًا سالبة".into());
        }
    }
    let total = fsum_f64(&logs)?;
    if total.is_nan() {
        return fl(f64::NAN);
    }
    if zero {
        return fl(if total == f64::INFINITY { f64::NAN } else { 0.0 });
    }
    fl((total / d.len() as f64).exp())
}

fn harmonic_mean(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let d = data(&a[0], 1, "توافقي")?;
    if d.iter().any(|v| matches!(v, Value::Int(i) if *i < 0) || matches!(v, Value::Float(f) if *f < 0.0) || matches!(v, Value::Big(b) if b.sign() == num_bigint::Sign::Minus)) {
        return Err("المتوسط التوافقي لا يقبل أعدادًا سالبة".into());
    }
    if d.len() == 1 {
        return Ok(d[0].clone());
    }
    // an integer beyond the float range cannot be inverted: like Python, a domain error (not a silent zero)
    if d.iter().any(|v| matches!(v, Value::Big(_)) && crate::num::value_to_f64(v).is_err()) {
        return Err("المتوسط التوافقي لا يقبل أعدادًا كبيرة جدًا لا يتسع لها العدد العشري".into());
    }
    let xs = floats(&d)?;
    if xs.iter().any(|x| *x == 0.0) {
        return Ok(Value::Int(0));
    }
    let inv: Vec<f64> = xs.iter().map(|x| 1.0 / x).collect();
    fl(d.len() as f64 / fsum_f64(&inv)?)
}

/// `quantiles(data)`: quartiles, method «exclusive». A second positional number is the number of
/// groups `n` (Nahj extension: in Python `n` is keyword-only).
fn quantiles(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let n = match a.get(1) {
        Some(v) => int(v)?,
        None => 4,
    };
    if n < 1 {
        return Err("يجب أن يكون عدد المجموعات ١ أو أكثر".into());
    }
    // سقف معقول: عدد المجموعات يأتي من المستخدم، والقائمة الناتجة تُبنى كاملة في الذاكرة
    if n > 1_000_000 {
        return Err("عدد المجموعات كبير جدًا (الحد الأقصى مليون)".into());
    }
    let mut d = data(&a[0], 0, "تقسيم")?;
    sorted(&mut d);
    let ld = d.len() as i64;
    if ld < 2 {
        if ld == 1 {
            return Ok(Value::list(vec![d[0].clone(); (n - 1) as usize]));
        }
        return Err("«تقسيم» تتطلب قيمة واحدة على الأقل".into());
    }
    let m = ld + 1;
    let mut out = Vec::new();
    for i in 1..n {
        let mut j = i * m / n;
        j = j.clamp(1, ld - 1);
        let delta = i * m - j * n;
        let (x, y) = (num(&d[(j - 1) as usize])?, num(&d[j as usize])?);
        out.push(Value::Float((x * (n - delta) as f64 + y * delta as f64) / n as f64));
    }
    Ok(Value::list(out))
}

fn pair(a: &[Value], what: &str) -> Result<(Vec<f64>, Vec<f64>, f64, f64), String> {
    arity(a, 2, 2)?;
    let (x, y) = (data(&a[0], 2, what)?, data(&a[1], 2, what)?);
    if x.len() != y.len() {
        return Err("يجب أن تضم القائمتان العدد نفسه من العناصر".into());
    }
    let (xs, ys) = (floats(&x)?, floats(&y)?);
    let n = xs.len() as f64;
    let (xb, yb) = (fsum_f64(&xs)? / n, fsum_f64(&ys)? / n);
    Ok((xs, ys, xb, yb))
}

fn sp(p: &[f64], q: &[f64]) -> Result<f64, String> {
    let mut t = Vec::new();
    for (x, y) in p.iter().zip(q) {
        let (h, l) = super::math::two_prod(*x, *y);
        t.push(h);
        t.push(l);
    }
    fsum_f64(&t)
}

fn dev(v: &[f64], m: f64) -> Vec<f64> {
    v.iter().map(|x| x - m).collect()
}

fn covariance(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y, xb, yb) = pair(a, "تغاير")?;
    fl(sp(&dev(&x, xb), &dev(&y, yb))? / (x.len() - 1) as f64)
}

fn correlation(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y, xb, yb) = pair(a, "ارتباط")?;
    let (dx, dy) = (dev(&x, xb), dev(&y, yb));
    let (sxy, sxx, syy) = (sp(&dx, &dy)?, sp(&dx, &dx)?, sp(&dy, &dy)?);
    if sxx == 0.0 || syy == 0.0 {
        return Err("لا يمكن حساب الارتباط لأن كل قيم إحدى القائمتين متساوية".into());
    }
    fl(sxy / (sxx * syy).sqrt())
}

fn linear_regression(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let (x, y, xb, yb) = pair(a, "انحدار")?;
    let (dx, dy) = (dev(&x, xb), dev(&y, yb));
    let sxx = sp(&dx, &dx)?;
    if sxx == 0.0 {
        return Err("لا يمكن حساب الانحدار لأن قيم القائمة الأولى (x) كلها متساوية".into());
    }
    let slope = sp(&dx, &dy)? / sxx;
    Ok(Value::list(vec![Value::Float(slope), Value::Float(yb - slope * xb)]))
}
