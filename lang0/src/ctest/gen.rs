//! Values: their size, the enumeration of the small ones, random ones, smaller ones, and how they are written in Nahj.

use super::infer::Ty;
use crate::value::Value;

/// A generated value (plain data: it crosses to the watchdog thread).
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum V {
    Int(i64),
    /// A decimal, in quarters.
    Quarters(i64),
    Bool(bool),
    Text(String),
    List(Vec<V>),
}

impl V {
    /// Twice the size of قرارات/اختبار-العقود-مواصفة.md (so it is a whole number).
    pub fn size(&self) -> u128 {
        match self {
            V::Int(n) => n.unsigned_abs() as u128 * 2 + (*n < 0) as u128,
            V::Quarters(n) => (n.unsigned_abs() as u128).div_ceil(2) + (*n < 0) as u128,
            V::Bool(b) => *b as u128 * 2,
            V::Text(t) => t.chars().count() as u128 * 2,
            V::List(l) => l.iter().map(|x| 2 + x.size()).sum(),
        }
    }

    /// The magnitude of the biggest number inside.
    pub fn biggest(&self) -> u64 {
        match self {
            V::Int(n) => n.unsigned_abs(),
            V::Quarters(n) => n.unsigned_abs() / 4,
            V::List(l) => l.iter().map(V::biggest).max().unwrap_or(0),
            _ => 0,
        }
    }

    pub fn to_value(&self) -> Value {
        match self {
            V::Int(n) => Value::Int(*n),
            V::Quarters(n) => Value::Float(*n as f64 / 4.0),
            V::Bool(b) => Value::Bool(*b),
            V::Text(t) => Value::str(t),
            V::List(l) => Value::list(l.iter().map(V::to_value).collect()),
        }
    }

    /// As an argument of a call.
    pub fn source(&self) -> String {
        match self {
            V::Int(n) if *n < 0 => format!("({n})"),
            V::Int(n) => n.to_string(),
            V::Quarters(n) => {
                let x = *n as f64 / 4.0;
                if *n < 0 { format!("({x:?})") } else { format!("{x:?}") }
            }
            V::Bool(true) => w!(kw.true).to_string(),
            V::Bool(false) => w!(kw.false).to_string(),
            V::Text(t) => {
                let mut s = String::from("\"");
                for c in t.chars() {
                    match c {
                        '"' | '\\' | '{' | '}' => {
                            s.push('\\');
                            s.push(c);
                        }
                        '\n' => s.push_str("\\س"),
                        '\t' => s.push_str("\\ج"),
                        c => s.push(c),
                    }
                }
                s.push('"');
                s
            }
            V::List(l) if l.is_empty() => concat!("(", w!(kw.list), " ", w!(ctx.empty), ")").to_string(),
            V::List(l) => {
                let items: Vec<String> = l.iter().map(V::source).collect();
                format!("({} {})", w!(kw.list), items.join("، "))
            }
        }
    }
}

pub fn size(vs: &[V]) -> u128 {
    vs.iter().map(V::size).sum()
}

// ------------------------------------------------------------------------------------------------ the small ones

/// All the values of `ty` of exactly this size, a few letters only. May stop at `cap` values.
pub fn of_size(ty: &Ty, n: usize, letters: &[char], cap: usize) -> Vec<V> {
    let mut out = Vec::new();
    match ty {
        Ty::Int => out.push(V::Int(if n % 2 == 0 { n as i64 / 2 } else { -(n as i64) / 2 })),
        Ty::Float => {
            if n % 2 == 0 {
                out.push(V::Quarters(n as i64 * 2));
            } else {
                out.push(V::Quarters(n as i64 * 2 - 1));
                out.push(V::Quarters(-(n as i64 - 1) * 2));
            }
        }
        Ty::Bool => match n {
            0 => out.push(V::Bool(false)),
            2 => out.push(V::Bool(true)),
            _ => {}
        },
        Ty::Text => {
            if n % 2 == 0 {
                let mut all = vec![String::new()];
                for _ in 0..n / 2 {
                    all = all.iter().flat_map(|t| letters.iter().map(move |c| format!("{t}{c}"))).take(cap).collect();
                }
                out.extend(all.into_iter().map(V::Text));
            }
        }
        Ty::List(e) => lists(e, n, letters, cap, &mut Vec::new(), &mut out),
    }
    if matches!(ty, Ty::Int) && n == 1 {
        out.clear(); // there is no -0
    }
    out.truncate(cap);
    out
}

fn lists(e: &Ty, n: usize, letters: &[char], cap: usize, now: &mut Vec<V>, out: &mut Vec<V>) {
    if n == 0 {
        out.push(V::List(now.clone()));
        return;
    }
    for k in 0..n.saturating_sub(1) {
        for v in of_size(e, k, letters, cap) {
            if out.len() >= cap {
                return;
            }
            now.push(v);
            lists(e, n - 2 - k, letters, cap, now, out);
            now.pop();
        }
    }
}

/// All the argument lists of exactly this size.
pub fn tuples(tys: &[Ty], n: usize, letters: &[char], cap: usize) -> Vec<Vec<V>> {
    let Some((first, rest)) = tys.split_first() else {
        return if n == 0 { vec![vec![]] } else { vec![] };
    };
    let mut out = Vec::new();
    for k in 0..=n {
        if rest.is_empty() && k != n {
            continue;
        }
        let tails = tuples(rest, n - k, letters, cap);
        if tails.is_empty() {
            continue;
        }
        for v in of_size(first, k, letters, cap) {
            for t in &tails {
                if out.len() >= cap {
                    return out;
                }
                out.push([vec![v.clone()], t.clone()].concat());
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ random ones

/// splitmix64: the same numbers on every machine.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// What the program itself mentions: the likeliest places for a mistake.
#[derive(Default)]
pub struct Pool {
    pub ints: Vec<i64>,
    pub texts: Vec<String>,
    pub letters: Vec<char>,
    /// The words at the head of a call.
    pub heads: Vec<String>,
}

pub struct Maker<'a> {
    pub rng: &'a mut Rng,
    pub pool: &'a Pool,
    /// Biggest magnitude, and longest list or text, of this stage.
    pub cap: i64,
    pub len: usize,
}

impl Maker<'_> {
    fn int(&mut self) -> i64 {
        let cap = self.cap;
        let n = match self.rng.below(10) {
            0..=3 if !self.pool.ints.is_empty() => {
                let c = *self.rng.pick(&self.pool.ints);
                let other = *self.rng.pick(&self.pool.ints);
                match self.rng.below(10) {
                    0 => c.saturating_add(1),
                    1 => c.saturating_sub(1),
                    2 => c.saturating_neg(),
                    // a multiple, of every size up to this stage's (years, hundreds, remainders)
                    3 | 4 if c != 0 && c.unsigned_abs() <= cap as u64 => {
                        let most = (cap / c.abs()) as usize;
                        c.saturating_mul(if self.rng.chance(50) { self.rng.below(most.min(12) + 1) } else { self.rng.below(most + 1) } as i64)
                    }
                    5 => c.saturating_add(other),
                    6 => c.saturating_mul(other),
                    // the first multiples of one constant that pass another
                    7 if c > 0 && other > 0 => (other / c + 1 + self.rng.below(6) as i64).saturating_mul(c),
                    _ => c,
                }
            }
            0..=4 => self.rng.below(4) as i64 - 1,
            5 => -(self.rng.below(cap as usize + 1) as i64),
            _ => self.rng.below(cap as usize + 1) as i64,
        };
        if n.unsigned_abs() > cap as u64 { self.rng.below(cap as usize + 1) as i64 } else { n }
    }

    fn text(&mut self) -> String {
        if !self.pool.texts.is_empty() && self.rng.chance(25) {
            let mut t = self.rng.pick(&self.pool.texts).clone();
            for _ in 0..self.rng.below(3) {
                let u = if self.rng.chance(50) { self.rng.pick(&self.pool.texts).clone() } else { self.letter().to_string() };
                t = if self.rng.chance(50) { t + &u } else { u + &t };
            }
            return t.chars().take(self.len.max(4) * 2).collect();
        }
        let n = self.rng.below(self.len + 1);
        let half: String = (0..n).map(|_| self.letter()).collect();
        match self.rng.below(5) {
            0 => half.chars().chain(half.chars().rev()).take(self.len).collect(),
            1 => (0..n).map(|_| char::from(b'0' + self.rng.below(10) as u8)).collect(),
            _ => half,
        }
    }

    fn letter(&mut self) -> char {
        if !self.pool.letters.is_empty() && self.rng.chance(50) {
            return *self.rng.pick(&self.pool.letters);
        }
        *self.rng.pick(&['ا', 'ب', 'ب', 'ت', 'م', 'ا', ' ', 'a', 'B', '1', '.', 'ة', 'أ'])
    }

    fn list(&mut self, e: &Ty) -> Vec<V> {
        let n = self.rng.below(self.len + 1);
        let mut l: Vec<V> = (0..n).map(|_| self.value(e)).collect();
        match self.rng.below(8) {
            0 | 1 => l.sort_by_key(order),
            2 => {
                l.sort_by_key(order);
                l.reverse();
            }
            3 => {
                l.sort_by_key(order);
                l.dedup();
            }
            4 if n > 1 => {
                // repeated values
                for _ in 0..n {
                    let (a, b) = (self.rng.below(n), self.rng.below(n));
                    l[a] = l[b].clone();
                }
            }
            _ => {}
        }
        l
    }

    pub fn value(&mut self, ty: &Ty) -> V {
        match ty {
            Ty::Int => V::Int(self.int()),
            Ty::Float => V::Quarters(if self.rng.chance(40) { self.int().saturating_mul(4) } else { self.int() }),
            Ty::Bool => V::Bool(self.rng.chance(50)),
            Ty::Text => V::Text(self.text()),
            Ty::List(e) => V::List(self.list(e)),
        }
    }

    /// One whole argument list: some arguments are made from the others (equal, as long, inside, the sum ...), because
    /// preconditions usually tie them together.
    pub fn args(&mut self, tys: &[Ty]) -> Vec<V> {
        let mut out: Vec<V> = tys.iter().map(|t| self.value(t)).collect();
        if tys.len() > 1 && self.rng.chance(50) {
            let k = self.rng.below(tys.len());
            self.tie(tys, &mut out, k);
        }
        out
    }

    fn tie(&mut self, tys: &[Ty], out: &mut [V], k: usize) {
        let others: Vec<V> = out.iter().enumerate().filter(|(i, _)| *i != k).map(|(_, v)| v.clone()).collect();
        let o = self.rng.pick(&others).clone();
        let same: Vec<usize> = (0..tys.len()).filter(|&i| i != k && tys[i] == tys[k]).collect();
        let ints: Vec<i64> = others.iter().filter_map(|v| if let V::Int(n) = v { Some(*n) } else { None }).collect();
        match (&tys[k], &o) {
            (Ty::Int, V::List(l)) => {
                out[k] = match self.rng.below(3) {
                    0 if !l.is_empty() => match self.rng.pick(l) {
                        V::Int(n) => V::Int(*n),
                        _ => V::Int(l.len() as i64),
                    },
                    1 => V::Int(l.len() as i64),
                    _ => V::Int(self.rng.below(l.len() + 1) as i64),
                }
            }
            (Ty::Int, V::Text(t)) => out[k] = V::Int(self.rng.below(t.chars().count() + 1) as i64),
            (Ty::Int, V::Int(n)) => {
                let c = if self.pool.ints.is_empty() { 1 } else { *self.rng.pick(&self.pool.ints) };
                let sum = ints.iter().fold(0i64, |a, b| a.saturating_add(*b));
                out[k] = V::Int(match self.rng.below(9) {
                    0 => *n,
                    1 => n.saturating_add(1),
                    2 => n.saturating_sub(1),
                    3 => c.saturating_sub(*n),
                    4 => n.saturating_add(c),
                    5 => n.saturating_mul(c),
                    6 => c.saturating_sub(sum),
                    7 => sum,
                    _ => n.saturating_mul(self.rng.below(5) as i64),
                });
            }
            (Ty::Text, V::Text(t)) => {
                let cs: Vec<char> = t.chars().collect();
                out[k] = V::Text(match self.rng.below(4) {
                    0 => t.clone(),
                    1 => cs.iter().rev().collect(),
                    2 => {
                        let a = self.rng.below(cs.len() + 1);
                        let b = a + self.rng.below(cs.len() - a + 1);
                        cs[a..b].iter().collect()
                    }
                    _ => format!("{t}{}", self.letter()),
                });
            }
            (Ty::List(e), V::List(l)) if !same.is_empty() => {
                let mut l = l.clone();
                match self.rng.below(4) {
                    0 => {}
                    1 => l.reverse(),
                    2 => l = (0..l.len()).map(|_| self.value(e)).collect(),
                    _ => l.push(self.value(e)),
                }
                if l.iter().all(|v| fits(v, e)) {
                    out[k] = V::List(l);
                }
            }
            (Ty::List(e), o) if fits(o, e) => {
                if let V::List(l) = &mut out[k] {
                    let at = self.rng.below(l.len() + 1);
                    l.insert(at, o.clone());
                }
            }
            _ => {}
        }
    }

    /// A neighbour of an argument list.
    pub fn near(&mut self, tys: &[Ty], of: &[V]) -> Vec<V> {
        let mut out = of.to_vec();
        for _ in 0..1 + self.rng.below(2) {
            let k = self.rng.below(tys.len());
            if tys.len() > 1 && self.rng.chance(25) {
                self.tie(tys, &mut out, k);
                continue;
            }
            out[k] = self.change(&tys[k], &out[k].clone());
        }
        out
    }

    fn change(&mut self, ty: &Ty, v: &V) -> V {
        match (ty, v) {
            (Ty::Int, V::Int(n)) if self.rng.chance(70) => {
                let d = 1 + self.rng.below(3) as i64;
                V::Int(match self.rng.below(4) {
                    0 => n.saturating_sub(d),
                    1 => n.saturating_mul(2),
                    _ => n.saturating_add(d),
                })
            }
            (Ty::Text, V::Text(t)) if self.rng.chance(80) => {
                let mut cs: Vec<char> = t.chars().collect();
                let at = self.rng.below(cs.len() + 1);
                match self.rng.below(3) {
                    0 if at < cs.len() => {
                        cs.remove(at);
                    }
                    1 if at < cs.len() => cs[at] = self.letter(),
                    _ => {
                        let c = if cs.is_empty() || self.rng.chance(60) { self.letter() } else { *self.rng.pick(&cs) };
                        cs.insert(at, c);
                    }
                }
                V::Text(cs.into_iter().collect())
            }
            (Ty::List(e), V::List(l)) if self.rng.chance(80) => {
                let mut l = l.clone();
                let at = self.rng.below(l.len() + 1);
                match self.rng.below(4) {
                    0 if at < l.len() => {
                        l.remove(at);
                    }
                    1 if at < l.len() => l[at] = self.change(e, &l[at].clone()),
                    _ => {
                        let x = if l.is_empty() || self.rng.chance(50) { self.value(e) } else { self.rng.pick(&l).clone() };
                        l.insert(at, x);
                    }
                }
                if self.rng.chance(30) {
                    l.sort_by_key(order);
                }
                V::List(l)
            }
            _ => self.value(ty),
        }
    }
}

fn fits(v: &V, ty: &Ty) -> bool {
    match (v, ty) {
        (V::Int(_), Ty::Int) | (V::Quarters(_), Ty::Float) | (V::Bool(_), Ty::Bool) | (V::Text(_), Ty::Text) => true,
        (V::List(l), Ty::List(e)) => l.iter().all(|x| fits(x, e)),
        _ => false,
    }
}

fn order(v: &V) -> (i64, String, usize) {
    match v {
        V::Int(n) | V::Quarters(n) => (*n, String::new(), 0),
        V::Bool(b) => (*b as i64, String::new(), 0),
        V::Text(t) => (0, t.clone(), 0),
        V::List(l) => (0, String::new(), l.len()),
    }
}

// ------------------------------------------------------------------------------------------------ smaller ones

/// Values one step smaller than `v` (the boldest first).
pub fn smaller(v: &V) -> Vec<V> {
    let mut out = Vec::new();
    match v {
        V::Int(n) => {
            for c in [0, 1, -1, n / 2, n - n / 4, n - n / 16, n.saturating_neg(), n - n.signum(), n.saturating_sub(n.signum() * 2)] {
                out.push(V::Int(c));
            }
        }
        V::Quarters(n) => {
            for c in [0, 4, n / 2, n / 4 * 4, n.saturating_neg(), n - n.signum() * 4, n - n.signum()] {
                out.push(V::Quarters(c));
            }
        }
        V::Bool(_) => out.push(V::Bool(false)),
        V::Text(t) => {
            let cs: Vec<char> = t.chars().collect();
            let n = cs.len();
            let mut step = n;
            while step > 0 {
                for a in (0..n).step_by(step) {
                    let b = (a + step).min(n);
                    out.push(V::Text(cs[..a].iter().chain(&cs[b..]).collect()));
                }
                step /= 2;
            }
        }
        V::List(l) => {
            let n = l.len();
            let mut step = n;
            while step > 0 {
                for a in (0..n).step_by(step) {
                    let b = (a + step).min(n);
                    out.push(V::List(l[..a].iter().chain(&l[b..]).cloned().collect()));
                }
                step /= 2;
            }
            for (i, x) in l.iter().enumerate() {
                for y in smaller(x) {
                    let mut m = l.clone();
                    m[i] = y;
                    out.push(V::List(m));
                }
            }
        }
    }
    let s = v.size();
    out.retain(|x| x.size() < s);
    out.dedup();
    out
}

/// Smaller argument lists: one argument at a time, then two together (both numbers one closer to zero, the same place
/// taken out of two lists), then the same value everywhere at once.
pub fn smaller_args(vs: &[V]) -> Vec<Vec<V>> {
    let mut out = Vec::new();
    for (i, v) in vs.iter().enumerate() {
        for s in smaller(v) {
            let mut m = vs.to_vec();
            m[i] = s;
            out.push(m);
        }
    }
    for i in 0..vs.len() {
        for j in 0..vs.len() {
            if i == j {
                continue;
            }
            let mut two = |a: V, b: V| {
                let mut m = vs.to_vec();
                m[i] = a;
                m[j] = b;
                out.push(m);
            };
            match (&vs[i], &vs[j]) {
                (V::Int(a), V::Int(b)) => {
                    for d in [*a, a / 2, a.signum()] {
                        two(V::Int(a - d), V::Int(b.saturating_sub(d)));
                        two(V::Int(a - d), V::Int(b.saturating_add(d)));
                    }
                }
                (V::List(a), V::List(b)) if i < j => {
                    for k in 0..a.len().min(b.len()) {
                        let cut = |l: &[V]| V::List(l[..k].iter().chain(&l[k + 1..]).cloned().collect());
                        two(cut(a), cut(b));
                    }
                }
                (V::Text(a), V::Text(b)) if i < j => {
                    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
                    for k in 0..a.len().min(b.len()) {
                        let cut = |l: &[char]| V::Text(l[..k].iter().chain(&l[k + 1..]).collect());
                        two(cut(&a), cut(&b));
                    }
                }
                (V::List(a), V::Int(n)) => {
                    for k in 0..a.len() {
                        two(V::List(a[..k].iter().chain(&a[k + 1..]).cloned().collect()), V::Int(n - n.signum()));
                    }
                }
                (V::Text(a), V::Int(n)) => {
                    let a: Vec<char> = a.chars().collect();
                    for k in 0..a.len() {
                        two(V::Text(a[..k].iter().chain(&a[k + 1..]).collect()), V::Int(n - n.signum()));
                    }
                }
                _ => {}
            }
        }
    }
    // two elements of one list together (equal ones, pairs whose difference matters)
    for (i, v) in vs.iter().enumerate() {
        if let V::List(l) = v {
            for a in 0..l.len().min(12) {
                for b in a + 1..l.len().min(12) {
                    if let (V::Int(x), V::Int(y)) = (&l[a], &l[b]) {
                        for d in [*x, x / 2, x.signum()] {
                            let mut m = l.clone();
                            m[a] = V::Int(x - d);
                            m[b] = V::Int(y.saturating_sub(d));
                            let mut w = vs.to_vec();
                            w[i] = V::List(m);
                            out.push(w);
                        }
                    }
                }
            }
        }
    }
    let s = size(vs);
    out.retain(|x| size(x) < s);
    out
}
