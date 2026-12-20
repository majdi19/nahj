//! Native `random` (عشوائي). One seedable xorshift generator shared with the built-in
//! `عشوائي من .. إلى ..`: after `بذرة 42` the sequence is repeatable, but it is NOT Python's
//! Mersenne Twister sequence (same seed, different numbers). `خلط` returns a new shuffled list
//! (نهج lists are values, nothing is shuffled in place).

use super::*;

pub static TABLE: &[(&str, Item)] = &[
    ("random", Item::F(random)),
    ("randint", Item::F(randint)),
    ("randrange", Item::F(randrange)),
    ("choice", Item::F(choice)),
    ("choices", Item::F(choices)),
    ("shuffle", Item::F(shuffle)),
    ("sample", Item::F(sample)),
    ("uniform", Item::F(uniform)),
    ("gauss", Item::F(gauss)),
    ("normalvariate", Item::F(gauss)),
    ("seed", Item::F(seed)),
    ("getrandbits", Item::F(getrandbits)),
    ("triangular", Item::F(triangular)),
    ("expovariate", Item::F(expovariate)),
    ("binomialvariate", Item::F(binomialvariate)),
];

fn unit(it: &mut Interp<'_>) -> f64 {
    (it.next_random() >> 11) as f64 / (1u64 << 53) as f64
}

/// Uniform integer in 0..n without modulo bias.
fn below(it: &mut Interp<'_>, n: u64) -> u64 {
    if n <= 1 {
        return 0;
    }
    let zone = u64::MAX - (u64::MAX % n + 1) % n;
    loop {
        let r = it.next_random();
        if r <= zone {
            return r % n;
        }
    }
}

fn random(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 0)?;
    fl(unit(it))
}

fn seed(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 1)?;
    let s = match a.first() {
        None | Some(Value::Unit) => 0,
        Some(Value::Int(i)) => *i as u64,
        Some(Value::Big(b)) => b.to_u64_digits().1.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, d| (h ^ d).wrapping_mul(0x100_0000_01b3)),
        Some(Value::Float(f)) => f.to_bits(),
        Some(Value::Str(t)) => t.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)),
        Some(o) => return Err(format!("هنا مطلوب عدد أو نص، لكن القيمة التي وصلت من نوع {}", o.type_name())),
    };
    it.rng = if a.is_empty() || matches!(a[0], Value::Unit) {
        0
    } else {
        match s ^ 0x9E37_79B9_7F4A_7C15 {
            0 => 0x2545_F491_4F6C_DD1D,
            x => x,
        }
    };
    Ok(it.make_none())
}

fn randint(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let (lo, hi) = (int(&a[0])?, int(&a[1])?);
    if lo > hi {
        return Err("يجب أن يكون العدد الأول أصغر من الثاني أو مساويًا له".into());
    }
    let span = (hi as i128 - lo as i128 + 1) as u128;
    let r = if span > u64::MAX as u128 { it.next_random() } else { below(it, span as u64) };
    Ok(Value::Int((lo as i128 + r as i128) as i64))
}

fn randrange(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 3)?;
    let (start, stop, step) = match a.len() {
        1 => (0, int(&a[0])?, 1),
        2 => (int(&a[0])?, int(&a[1])?, 1),
        _ => (int(&a[0])?, int(&a[1])?, int(&a[2])?),
    };
    if step == 0 {
        return Err("لا يجوز أن تكون الخطوة صفرًا".into());
    }
    let n = if step > 0 { (stop as i128 - start as i128 + step as i128 - 1) / step as i128 } else { (start as i128 - stop as i128 - step as i128 - 1) / -(step as i128) };
    if n <= 0 {
        return Err("لا توجد أعداد داخل المدى المعطى، فهو فارغ".into());
    }
    let k = below(it, n as u64) as i128;
    Ok(Value::Int((start as i128 + k * step as i128) as i64))
}

fn items(v: &Value) -> Result<Vec<Value>, String> {
    match v {
        Value::List(l) => Ok(l.to_vec()),
        Value::Str(s) => Ok(unicode_segmentation::UnicodeSegmentation::graphemes(&**s, true).map(Value::str).collect()),
        o => Err(format!("هنا مطلوبة قائمة أو نص، لكن القيمة التي وصلت من نوع {}", o.type_name())),
    }
}

fn choice(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    // بلا نسخ القائمة كلها: نختار الموضع ثم نستنسخ العنصر المختار وحده (السحب العشوائي نفسه كما كان)
    match &a[0] {
        Value::List(l) => {
            if l.is_empty() {
                return Err("لا يمكن الاختيار من قائمة فارغة".into());
            }
            Ok(l[below(it, l.len() as u64) as usize].clone())
        }
        Value::Str(s) => {
            use unicode_segmentation::UnicodeSegmentation;
            let n = s.graphemes(true).count();
            if n == 0 {
                return Err("لا يمكن الاختيار من قائمة فارغة".into());
            }
            let i = below(it, n as u64) as usize;
            Ok(Value::str(s.graphemes(true).nth(i).unwrap_or("")))
        }
        o => Err(format!("هنا مطلوبة قائمة أو نص، لكن القيمة التي وصلت من نوع {}", o.type_name())),
    }
}

/// The most picks one call of `اختيارات` makes.
const MAX_CHOICES: usize = 10_000_000;

/// `اختيارات القائمة` (one pick, as a list), `اختيارات القائمة مع الأوزان`, and, as a Nahj extension,
/// a third argument `k` (number of picks).
fn choices(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 3)?;
    let l = items(&a[0])?;
    if l.is_empty() {
        return Err("لا يمكن الاختيار من قائمة فارغة".into());
    }
    let w: Option<Vec<f64>> = match a.get(1) {
        None | Some(Value::Unit) => None,
        Some(v) => Some(list(v)?.iter().map(num).collect::<Result<_, _>>()?),
    };
    let k = match a.get(2) {
        Some(v) => int(v)?.max(0) as usize,
        None => 1,
    };
    let cum: Option<Vec<f64>> = w.map(|w| w.iter().scan(0.0, |s, x| { *s += x; Some(*s) }).collect());
    if let Some(c) = &cum {
        if c.len() != l.len() {
            return Err("يجب أن يساوي عدد الأوزان عدد العناصر".into());
        }
        if !(c[c.len() - 1] > 0.0) {
            return Err("يجب أن يكون مجموع الأوزان أكبر من صفر".into());
        }
    }
    // k comes from the user: a ceiling before any reservation (a huge k must be an error, not an allocation failure)
    if k > MAX_CHOICES {
        return Err(format!("عدد الاختيارات المطلوب كبير جدًا؛ الحد الأعلى {MAX_CHOICES}"));
    }
    let mut out = Vec::with_capacity(k);
    for _ in 0..k {
        let i = match &cum {
            None => below(it, l.len() as u64) as usize,
            Some(c) => {
                let t = unit(it) * c[c.len() - 1];
                c.iter().position(|x| *x > t).unwrap_or(l.len() - 1)
            }
        };
        out.push(l[i].clone());
    }
    Ok(Value::list(out))
}

fn shuffle(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let mut l = items(&a[0])?;
    for i in (1..l.len()).rev() {
        let j = below(it, i as u64 + 1) as usize;
        l.swap(i, j);
    }
    Ok(Value::list(l))
}

fn sample(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let mut l = items(&a[0])?;
    let k = int(&a[1])?;
    if k < 0 || k as usize > l.len() {
        return Err("عدد العناصر المطلوب اختيارها سالب أو أكبر من عدد عناصر القائمة".into());
    }
    for i in 0..k as usize {
        let j = i + below(it, (l.len() - i) as u64) as usize;
        l.swap(i, j);
    }
    l.truncate(k as usize);
    Ok(Value::list(l))
}

fn uniform(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 2, 2)?;
    let (lo, hi) = (num(&a[0])?, num(&a[1])?);
    fl(lo + (hi - lo) * unit(it))
}

fn gauss(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 2)?;
    let mu = a.first().map(num).transpose()?.unwrap_or(0.0);
    let sigma = a.get(1).map(num).transpose()?.unwrap_or(1.0);
    let u1 = 1.0 - unit(it);
    let u2 = unit(it);
    let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
    fl(mu + z * sigma)
}

fn getrandbits(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    let k = int(&a[0])?;
    if !(0..=62).contains(&k) {
        return Err("يجب أن يكون عدد البتات من ٠ إلى ٦٢".into());
    }
    Ok(Value::Int((it.next_random() >> (64 - k.max(1))) as i64 * (k > 0) as i64))
}

fn triangular(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 3)?;
    let low = a.first().map(num).transpose()?.unwrap_or(0.0);
    let high = a.get(1).map(num).transpose()?.unwrap_or(1.0);
    let u = unit(it);
    let c = match a.get(2) {
        None | Some(Value::Unit) => 0.5,
        Some(m) => {
            if high == low {
                0.5
            } else {
                (num(m)? - low) / (high - low)
            }
        }
    };
    let (mut u, mut low, mut high, mut c) = (u, low, high, c);
    if u > c {
        u = 1.0 - u;
        c = 1.0 - c;
        std::mem::swap(&mut low, &mut high);
    }
    fl(low + (high - low) * (u * c).sqrt())
}

fn expovariate(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 1)?;
    let l = a.first().map(num).transpose()?.unwrap_or(1.0);
    if l == 0.0 {
        return Err("لا يجوز أن يكون العدد المعطى صفرًا".into());
    }
    fl(-(1.0 - unit(it)).ln() / l)
}

fn binomialvariate(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 2)?;
    let n = a.first().map(int).transpose()?.unwrap_or(1);
    let p = a.get(1).map(num).transpose()?.unwrap_or(0.5);
    if n < 0 || n > 1_000_000 {
        return Err("العدد المطلوب خارج المجال المسموح، ويجب أن يكون بين 0 و 1000000".into());
    }
    if !(0.0..=1.0).contains(&p) {
        return Err("الاحتمال المعطى خارج المجال، ويجب أن يكون بين 0 و 1".into());
    }
    let mut k = 0;
    for _ in 0..n {
        if unit(it) < p {
            k += 1;
        }
    }
    Ok(Value::Int(k))
}
