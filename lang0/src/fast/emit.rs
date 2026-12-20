//! توليد رست من المجموعة المحكمة: i64/f64/bool/String/Vec بلا تغليف، وحسابات الأعداد الصحيحة مفحوصة.
use super::infer::*;
use crate::ast::*;
use crate::lexer::normalize_ident;
use crate::parser::{INDEX_FN, PUT_HIDDEN, RANGE_DOWN_FN};
use crate::span::SourceMap;
use std::collections::HashMap;

const L0: &str = include_str!("l0.txt");

/// The runtime text with the words of the language filled in from the table (`كلمات.txt`): how a program shows `صح`, a result, an option.
fn header() -> String {
    HEADER
        .replace("@TRUE@", w!(kw.true))
        .replace("@FALSE@", w!(kw.false))
        .replace("@OK@", w!(kw.success))
        .replace("@FAIL@", w!(kw.fail))
        .replace("@SOME@", w!(variant.some))
        .replace("@HASF@", concat!(" ", wa!(kw.has), " "))
        .replace("@HAS@", concat!(" ", w!(kw.has), " "))
}

const HEADER: &str = r#"mod rt {
    use crate::l0::value::Value;
    use std::cell::RefCell;
    pub trait D { fn d(&self) -> String; fn dq(&self) -> String { self.d() } }
    impl D for i64 { fn d(&self) -> String { self.to_string() } }
    impl D for Value { fn d(&self) -> String { match self { Value::Float(f) => crate::l0::value::fmt_float(*f), _ => crate::l0::num::int_to_string(self) } } }
    impl D for f64 { fn d(&self) -> String { crate::l0::value::fmt_float(*self) } }
    impl D for bool { fn d(&self) -> String { (if *self { "@TRUE@" } else { "@FALSE@" }).to_string() } }
    impl D for String { fn d(&self) -> String { self.clone() } fn dq(&self) -> String { format!("\"{}\"", self) } }
    impl<T: D> D for Result<T, String> { fn d(&self) -> String { match self { Ok(v) => format!("@OK@ {}", v.dq()), Err(m) => format!("@FAIL@ \"{}\"", m) } } }
    impl<T: D> D for Option<T> { fn d(&self) -> String { match self { Some(v) => format!("@SOME@ {}", v.dq()), None => "لا شيء".to_string() } } }
    impl<T: D> D for Vec<T> { fn d(&self) -> String { format!("[{}]", self.iter().map(|x| x.dq()).collect::<Vec<_>>().join("، ")) } }
    pub trait DK: Clone { type H: std::hash::Hash + Eq + Clone; fn hk(&self) -> Self::H; }
    impl DK for i64 { type H = i64; fn hk(&self) -> i64 { *self } }
    impl DK for String { type H = String; fn hk(&self) -> String { self.clone() } }
    impl DK for Value { type H = crate::l0::value::Key; fn hk(&self) -> crate::l0::value::Key { crate::l0::value::Key::from_value(self).unwrap() } }
    #[derive(Clone)]
    pub struct Dict<K: DK, V> { ks: Vec<K>, vs: Vec<V>, ix: std::collections::HashMap<K::H, usize> }
    impl<K: DK, V> Dict<K, V> {
        pub fn new() -> Self { Dict { ks: Vec::new(), vs: Vec::new(), ix: std::collections::HashMap::new() } }
        pub fn get(&self, k: &K) -> Option<&V> { self.ix.get(&k.hk()).map(|&i| &self.vs[i]) }
        pub fn set(&mut self, k: K, v: V) {
            match self.ix.get(&k.hk()) { Some(&i) => { self.vs[i] = v; } None => { self.ix.insert(k.hk(), self.ks.len()); self.ks.push(k); self.vs.push(v); } }
        }
        pub fn len(&self) -> usize { self.ks.len() }
        pub fn has(&self, k: &K) -> bool { self.ix.contains_key(&k.hk()) }
        pub fn keys(&self) -> Vec<K> { self.ks.clone() }
        pub fn values(&self) -> Vec<V> where V: Clone { self.vs.clone() }
        pub fn remove(&mut self, k: &K) -> bool {
            match self.ix.get(&k.hk()).copied() {
                Some(i) => { self.ks.remove(i); self.vs.remove(i); self.ix.clear(); for (j, kk) in self.ks.iter().enumerate() { self.ix.insert(kk.hk(), j); } true }
                None => false,
            }
        }
    }
    impl<K: DK, V: PartialEq> PartialEq for Dict<K, V> {
        fn eq(&self, o: &Self) -> bool { self.ks.len() == o.ks.len() && self.ks.iter().zip(self.vs.iter()).all(|(k, v)| o.get(k) == Some(v)) }
    }
    impl<K: DK + D, V: D> D for Dict<K, V> {
        fn d(&self) -> String { format!("{{{}}}", self.ks.iter().zip(self.vs.iter()).map(|(k, v)| format!("{}: {}", k.dq(), v.dq())).collect::<Vec<_>>().join("، ")) }
    }
    pub fn has_word(name: &str) -> &'static str { if name.ends_with('ة') || name.ends_with('ى') || name.ends_with("اء") { "@HASF@" } else { "@HAS@" } }
    // المخرجات تُخزَّن مؤقتًا حتى لا يُكتب شيء قد يُعاد (عند التراجع إلى المسار الكبير). ما فُرِّغ يُتخطى عند إعادة التشغيل.
    struct Out { buf: Vec<u8>, flushed: usize, skip: usize }
    thread_local! { static OUT: RefCell<Out> = const { RefCell::new(Out { buf: Vec::new(), flushed: 0, skip: 0 }) }; }
    fn drain(o: &mut Out) { use std::io::Write; let so = std::io::stdout(); let mut l = so.lock(); let _ = l.write_all(&o.buf); let _ = l.flush(); o.flushed += o.buf.len(); o.buf.clear(); }
    pub fn say(s: String) {
        OUT.with(|o| {
            let mut o = o.borrow_mut();
            let mut b = s.as_bytes();
            let nl = [b'\n'];
            for part in [b, &nl[..]] {
                let mut p = part;
                if o.skip > 0 { let k = o.skip.min(p.len()); o.skip -= k; p = &p[k..]; }
                o.buf.extend_from_slice(p);
            }
            if o.buf.len() > (1 << 20) { drain(&mut o); }
        })
    }
    pub fn finish() { OUT.with(|o| drain(&mut o.borrow_mut())); }
    pub fn die(_msg: String) -> ! { crate::l0::bail_err() }
    pub fn rndn(f: f64, digits: i64) -> f64 {
        let p = 10f64.powi(digits.min(15) as i32);
        if f.abs() >= 4503599627370496.0 || !(f * p).is_finite() { f } else { (f * p).round() / p }
    }
    // ---- عدد مختلط (صحيح/عشري بحسب القيمة): نفس قواعد نهج ----
    use std::cmp::Ordering;
    fn dzn(l: u32) -> ! { die(format!("خطأ [X003]: لا يمكنك القسمة على صفر. (السطر {})", l)) }
    fn bign(l: u32) -> ! { die(format!("خطأ [X004]: الناتج أكبر من المسموح (السطر {})", l)) }
    fn isint(v: &Value) -> bool { matches!(v, Value::Int(_)) }
    pub fn nf(v: &Value, l: u32) -> f64 { match v { Value::Float(f) => *f, _ => match crate::l0::num::value_to_f64(v) { Ok(f) => f, Err(_) => bign(l) } } }
    /// op: 0 جمع 1 طرح 2 ضرب 3 قسمة 4 قسمة صحيحة 5 باقي 6 أس
    pub fn nop(op: u8, a: &Value, b: &Value, l: u32) -> Value {
        use crate::l0::num::{self, IntOp, NumErr};
        if isint(a) && isint(b) {
            if op == 3 { return match num::true_div(a, b) { Ok(f) => Value::Float(f), Err(NumErr::DivZero) => dzn(l), Err(_) => bign(l) }; }
            let o = match op { 0 => IntOp::Add, 1 => IntOp::Sub, 2 => IntOp::Mul, 4 => IntOp::FloorDiv, 5 => IntOp::Mod, _ => IntOp::Pow };
            return match num::int_arith(o, a, b) { Ok(v) => v, Err(NumErr::DivZero) => dzn(l), Err(_) => bign(l) };
        }
        let (x, y) = (nf(a, l), nf(b, l));
        Value::Float(match op {
            0 => x + y, 1 => x - y, 2 => x * y,
            3 => { if y == 0.0 { dzn(l) } x / y }
            4 => match fidiv(x, y) { Some(v) => v, None => dzn(l) },
            5 => match fmodf(x, y) { Some(v) => v, None => dzn(l) },
            _ => x.powf(y),
        })
    }
    pub fn nround0(v: &Value) -> Value { match v { Value::Float(f) => match crate::l0::num::float_to_int(f.round()) { Some(r) => r, None => bign(0) }, o => o.clone() } }
    pub fn ntrunc(v: &Value) -> Value { match v { Value::Float(f) => match crate::l0::num::float_to_int(f.trunc()) { Some(r) => r, None => bign(0) }, o => o.clone() } }
    pub fn nrndn(v: &Value, digits: i64) -> Value { match v { Value::Float(f) => Value::Float(rndn(*f, digits)), o => o.clone() } }
    pub fn ncmp(a: &Value, b: &Value) -> Option<Ordering> { crate::l0::num::cmp_numbers(a, b) }
    pub fn nneg(a: Value, l: u32) -> Value { match a { Value::Float(f) => Value::Float(-f), v => match crate::l0::num::neg(&v) { Ok(r) => r, Err(_) => bign(l) } } }
    pub fn nabs(a: Value, l: u32) -> Value { match a { Value::Float(f) => Value::Float(f.abs()), v => match crate::l0::num::abs(&v) { Ok(r) => r, Err(_) => bign(l) } } }
    pub fn nsum(q: &[Value], l: u32) -> Value { let mut s = Value::Int(0); for x in q { s = nop(0, &s, x, l); } s }
    pub fn navg(q: &[Value], l: u32) -> f64 { nf(&nsum(q, l), l) / (q.len() as f64) }
    pub fn nlt(a: &Value, b: &Value) -> bool { ncmp(a, b) == Some(Ordering::Less) }
    pub fn nmax(a: Value, b: Value) -> Value { if nlt(&a, &b) { b } else { a } }
    pub fn nmin(a: Value, b: Value) -> Value { if nlt(&b, &a) { b } else { a } }
    pub fn fidiv(x: f64, y: f64) -> Option<f64> { if y == 0.0 { None } else { Some((x / y).floor()) } }
    pub fn fmodf(x: f64, y: f64) -> Option<f64> {
        if y == 0.0 { return None; }
        let mut r = x % y;
        if r == 0.0 { r = 0.0f64.copysign(y); } else if (r < 0.0) != (y < 0.0) { r += y; }
        Some(r)
    }
    use crate::l0::seq::{clusters, starts};
    fn is_cut(s: &str, i: usize) -> bool { i == 0 || i == s.len() || s.is_ascii() || starts(s).binary_search(&i).is_ok() }
    fn starts_with_mark(n: &str) -> bool { n.chars().next().map_or(false, |c| !c.is_ascii() && crate::l0::seq::is_extend(c)) }
    pub fn split_whole<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
        if s.is_ascii() || !s.contains(sep) || starts_with_mark(sep) { return s.split(sep).collect(); }
        let starts: Vec<usize> = starts(s);
        let b = s.as_bytes();
        let cut = |i: usize| i == b.len() || starts.binary_search(&i).is_ok();
        let mut parts = Vec::new();
        let (mut last, mut from) = (0, 0);
        while let Some(p) = s[from..].find(sep) {
            let at = from + p;
            let end = at + sep.len();
            if cut(at) && cut(end) { parts.push(&s[last..at]); last = end; from = end; }
            else { from = at + s[at..].chars().next().map_or(1, char::len_utf8); }
        }
        parts.push(&s[last..]);
        parts
    }
    pub fn contains_whole(s: &str, n: &str) -> bool {
        if n.is_empty() { return true; }
        if s.is_ascii() || starts_with_mark(n) { return s.contains(n); }
        let st = starts(s);
        let cut = |i: usize| i == s.len() || st.binary_search(&i).is_ok();
        let mut from = 0;
        while let Some(p) = s[from..].find(n) {
            let at = from + p;
            if cut(at) && cut(at + n.len()) { return true; }
            from = at + s[at..].chars().next().map_or(1, char::len_utf8);
        }
        false
    }
    pub fn starts_whole(s: &str, n: &str) -> bool { s.starts_with(n) && is_cut(s, n.len()) }
    pub fn ends_whole(s: &str, n: &str) -> bool { s.ends_with(n) && (starts_with_mark(n) || is_cut(s, s.len() - n.len())) }
    pub fn replace_whole(s: &str, f: &str, t: &str) -> String { if f.is_empty() { s.to_string() } else { split_whole(s, f).join(t) } }
    pub fn rev_str(s: &str) -> String { clusters(s).into_iter().rev().collect::<String>() }
    pub fn split(s: &str, sep: &str) -> Vec<String> { if sep.is_empty() { chars(s) } else { split_whole(s, sep).into_iter().map(|x| x.to_string()).collect() } }
    pub fn ord(s: &str, l: u32) -> i64 { let mut it = s.chars(); match (it.next(), it.next()) { (Some(c), None) => c as i64, _ => die(format!("خطأ [X002]: هذه الدالة تتطلب رمز يونيكود واحدًا. (السطر {})", l)) } }
    pub fn chr(i: Option<i64>, l: u32) -> String { match i.and_then(|i| u32::try_from(i).ok()).and_then(char::from_u32) { Some(c) => c.to_string(), None => die(format!("خطأ [X002]: هذه الدالة تتطلب رقم حرف صالحًا. (السطر {})", l)) } }
    pub fn chars(s: &str) -> Vec<String> { clusters(s).into_iter().map(|x| x.to_string()).collect() }
}
"#;

const FAST_COMMON: &str = r#"
mod fast {
use crate::rt::{self, D};
use crate::l0::value::Value;
use crate::l0::num::{self, NumErr, N};
use std::cmp::Ordering;
pub type I = i64;
#[inline(always)] fn c(x: i64) -> I { x }
#[cold] #[inline(never)] fn depth_err() -> ! { rt::die("خطأ [X015]: تجاوزت الدالة حد الاستدعاء الذاتي (2000 مرة)، فتوقّف البرنامج.".to_string()) }
#[cold] #[inline(never)] fn dz(l: u32) -> ! { rt::die(format!("خطأ [X003]: لا يمكنك القسمة على صفر. (السطر {})", l)) }
#[cold] #[inline(never)] fn oob(l: u32) -> ! { rt::die(format!("خطأ: فهرس خارج القائمة (السطر {})", l)) }
#[cold] #[inline(never)] fn big(l: u32) -> ! { rt::die(format!("خطأ [X004]: الناتج أكبر من المسموح (السطر {})", l)) }
#[inline(always)] fn ix(len: usize, i: &I, l: u32) -> usize { let i = *i; let n = len as i64; if i >= 1 && i <= n { (i - 1) as usize } else { oob(l) } }
#[inline(always)] fn fdiv(a: f64, b: f64, l: u32) -> f64 { if b == 0.0 { dz(l) } else { a / b } }
fn fidiv(a: f64, b: f64, l: u32) -> f64 { match rt::fidiv(a, b) { Some(v) => v, None => dz(l) } }
fn fmodf(a: f64, b: f64, l: u32) -> f64 { match rt::fmodf(a, b) { Some(v) => v, None => dz(l) } }
#[inline(always)] fn tof(a: &I, _l: u32) -> f64 { *a as f64 }
#[inline(always)] fn tdiv(a: I, b: I, l: u32) -> f64 {
    if b == 0 { dz(l) }
    if a.unsigned_abs() <= (1u64 << 53) && b.unsigned_abs() <= (1u64 << 53) { a as f64 / b as f64 }
    else { match num::true_div(&Value::Int(a), &Value::Int(b)) { Ok(f) => f, Err(NumErr::DivZero) => dz(l), Err(_) => big(l) } }
}
#[inline(always)] fn cmpif(a: &I, f: f64) -> Option<Ordering> { num::cmp_int_float(N::S(*a), f) }
#[inline(always)] fn lti(a: &I, b: &I) -> bool { a < b }
#[inline(always)] fn lei(a: &I, b: &I) -> bool { a <= b }
#[inline(always)] fn eqi(a: &I, b: &I) -> bool { a == b }
#[inline(always)] fn maxi(a: I, b: I) -> I { a.max(b) }
#[inline(always)] fn mini(a: I, b: I) -> I { a.min(b) }
#[inline(always)] fn cmpi(a: &I, b: &I) -> Ordering { a.cmp(b) }
#[inline(always)] fn i64of(a: &I) -> Option<i64> { Some(*a) }
fn n2i(v: crate::l0::value::Value, l: u32) -> I { match v { crate::l0::value::Value::Int(i) => i, _ => ovf(l) } }
#[inline(always)] fn f2i(t: f64, l: u32) -> I { if t.abs() < 9.0e18 { t as i64 } else { match num::float_to_int(t) { Some(Value::Int(i)) => i, Some(_) => ovf(l), None => big(l) } } }
#[inline(always)] fn idivp(a: I, k: i64, _l: u32) -> I { a.div_euclid(k) }
#[inline(always)] fn imodp(a: I, k: i64, _l: u32) -> I { a.rem_euclid(k) }
fn numi(v: Value, l: u32) -> I { match v { Value::Int(i) => i, Value::Float(_) => rt::die(format!("خطأ [X002]: هذه الكلمة تحتاج أعدادًا صحيحة، لكن القيمة هنا من نوع عشري. (السطر {})", l)), _ => ovf(l) } }
#[inline(always)] fn rng(a: I, b: I, l: u32) -> std::ops::RangeInclusive<i64> { a..=b }
#[inline(always)] fn rngd(a: I, b: I, l: u32) -> std::iter::Rev<std::ops::RangeInclusive<i64>> { (b..=a).rev() }
"#;

const FAST_CHECKED: &str = r#"
#[inline(always)] fn lenc(n: usize) -> I { if n >= (1usize << 30) { ovf(0) } n as i64 }
#[cold] #[inline(never)] fn ovf(_l: u32) -> ! { crate::to_slow() }
#[inline(always)] fn add(a: I, b: I, l: u32) -> I { match a.checked_add(b) { Some(v) => v, None => ovf(l) } }
#[inline(always)] fn sub(a: I, b: I, l: u32) -> I { match a.checked_sub(b) { Some(v) => v, None => ovf(l) } }
#[inline(always)] fn mul(a: I, b: I, l: u32) -> I { match a.checked_mul(b) { Some(v) => v, None => ovf(l) } }
#[inline(always)] fn neg(a: I, l: u32) -> I { match a.checked_neg() { Some(v) => v, None => ovf(l) } }
#[inline(always)] fn absi(a: I, l: u32) -> I { match a.checked_abs() { Some(v) => v, None => ovf(l) } }
#[inline(always)] fn ipow(a: I, b: u32, l: u32) -> I { match a.checked_pow(b) { Some(v) => v, None => ovf(l) } }
#[inline(always)] fn sumi(q: &[I], l: u32) -> I { let mut s = 0i64; for &x in q { s = add(s, x, l); } s }
#[inline(always)] fn idiv(a: I, b: I, l: u32) -> I { if b == 0 { dz(l) } let q = match a.checked_div(b) { Some(q) => q, None => ovf(l) }; if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q } }
#[inline(always)] fn imod(a: I, b: I, l: u32) -> I { if b == 0 { dz(l) } let r = match a.checked_rem(b) { Some(r) => r, None => 0 }; if r != 0 && ((r < 0) != (b < 0)) { r + b } else { r } }
"#;

const FAST_UNCHECKED: &str = r#"
#[inline(always)] fn lenc(n: usize) -> I { n as i64 }
#[cold] #[inline(never)] fn ovf(l: u32) -> ! { big(l) }
#[inline(always)] fn add(a: I, b: I, _l: u32) -> I { a.wrapping_add(b) }
#[inline(always)] fn sub(a: I, b: I, _l: u32) -> I { a.wrapping_sub(b) }
#[inline(always)] fn mul(a: I, b: I, _l: u32) -> I { a.wrapping_mul(b) }
#[inline(always)] fn neg(a: I, _l: u32) -> I { a.wrapping_neg() }
#[inline(always)] fn absi(a: I, _l: u32) -> I { a.wrapping_abs() }
#[inline(always)] fn ipow(a: I, b: u32, _l: u32) -> I { a.wrapping_pow(b) }
#[inline(always)] fn sumi(q: &[I], _l: u32) -> I { q.iter().fold(0i64, |s, &x| s.wrapping_add(x)) }
#[inline(always)] fn idiv(a: I, b: I, l: u32) -> I { if b == 0 { dz(l) } let q = a.wrapping_div(b); if (a.wrapping_rem(b) != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q } }
#[inline(always)] fn imod(a: I, b: I, l: u32) -> I { if b == 0 { dz(l) } let r = a.wrapping_rem(b); if r != 0 && ((r < 0) != (b < 0)) { r + b } else { r } }
"#;

#[derive(Clone)]
struct Var {
    rname: String,
    ty: RTy,
    is_ref: bool,
    is_mut: bool,
}

fn vname(v: &Var) -> String {
    if v.is_mut { format!("(*{})", v.rname) } else { v.rname.clone() }
}

pub struct Em<'a, 'b> {
    cx: &'b Cx<'a>,
    sm: &'b SourceMap,
    out: String,
    ind: usize,
    scopes: Vec<HashMap<String, Var>>,
    ctr: usize,
    byref: Vec<Vec<bool>>,
    slow: bool,
    in_fn: bool,
    cur_fn: Option<usize>,
    edges: Vec<(usize, usize)>,
    ranges: HashMap<usize, (usize, usize)>,
    rec: Vec<bool>,
    safe: std::collections::HashSet<usize>,
    consume_keys: std::collections::HashSet<usize>,
    consumed: Vec<Vec<bool>>,
    take: Option<String>,
}

fn mark_sub(text: &str, caller_rec: bool, rec: &[bool]) -> String {
    let mut res = String::new();
    let mut rest = text;
    while let Some(k) = rest.find('\x01') {
        // اسم الدالة المستدعاة: "f<num>(" قبل العلامة
        let head = &rest[..k];
        let digits: String = head.trim_end_matches('(').chars().rev().take_while(|c| c.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
        let j: usize = digits.parse().unwrap_or(0);
        res.push_str(head);
        if rec[j] {
            res.push_str(if caller_rec { "__d + 1, " } else { "1, " });
        }
        rest = &rest[k + 1..];
    }
    res.push_str(rest);
    res
}

pub fn emit(cx: &Cx, prog: &Program, sm: &SourceMap, checked: bool) -> String {
    let mut consume_keys = std::collections::HashSet::new();
    let mut consumed: Vec<Vec<bool>> = cx.fns.iter().map(|f| vec![false; f.def.map(|d| d.params.len()).unwrap_or(0)]).collect();
    for (fi, f) in cx.fns.iter().enumerate() {
        let Some(d) = f.def else { continue };
        for (k, p) in d.params.iter().enumerate() {
            if (d.mutating && k == 0) || !matches!(cx.st.resolve(f.params[k]), Some(RTy::List(_))) || mutates_name(&d.body, &p.name.name) {
                continue;
            }
            // «ليكن X = p» في أعلى الدالة، ولا يُذكر p بعدها: تُنقل القائمة بدل نسخها
            for (t, st) in d.body.iter().enumerate() {
                if let StmtKind::Bind { name, value, .. } = &st.kind {
                    if matches!(&value.kind, ExprKind::Name(i) if i.name == p.name.name) && name.name != p.name.name && !super::range::mentions_block(&d.body[t + 1..], &p.name.name) {
                        consume_keys.insert(key(value));
                        consumed[fi][k] = true;
                        break;
                    }
                }
            }
        }
    }
    let byref: Vec<Vec<bool>> = cx
        .fns
        .iter()
        .enumerate()
        .map(|(fi, f)| match f.def {
            Some(d) => d.params.iter().enumerate().map(|(k, p)| !consumed[fi][k] && !(d.mutating && k == 0) && matches!(cx.st.resolve(f.params[k]), Some(RTy::List(_))) && !mutates_name(&d.body, &p.name.name)).collect(),
            None => vec![],
        })
        .collect();
    let safe = super::range::analyze(cx, prog);
    let mut em = Em { cx, sm, out: String::new(), ind: 0, scopes: vec![], ctr: 0, byref, slow: false, in_fn: false, cur_fn: None, edges: vec![], ranges: HashMap::new(), rec: vec![], safe, consume_keys, consumed, take: None };
    em.out.push_str(L0);
    em.out.push_str(&header());
    let modes: &[bool] = &[false];
    for &slow in modes {
        em.slow = slow;
        em.out.push_str(FAST_COMMON);
        em.emit_types();
        em.emit_enums();
        if !slow {
            em.out.push_str(if checked { FAST_CHECKED } else { FAST_UNCHECKED });
        }
        em.edges.clear();
        em.ranges.clear();
        let fstart = em.out.len();
        for (i, f) in cx.fns.iter().enumerate() {
            if f.is_main || f.flex.is_some() {
                continue;
            }
            let a = em.out.len();
            em.func(i, f.def.unwrap());
            em.ranges.insert(i, (a, em.out.len()));
        }
        em.in_fn = false;
        em.cur_fn = None;
        em.depth_pass(fstart);
        let rstart = em.out.len();
        em.out.push_str("pub fn run() {\n");
        em.ind = 1;
        em.scopes.push(HashMap::new());
        for s in &prog.stmts {
            if !matches!(s.kind, StmtKind::Fn(_)) {
                em.stmt(s);
            }
        }
        em.scopes.pop();
        em.out.push_str("}\n}\n");
        em.ind = 0;
        let rtext = em.out.split_off(rstart);
        em.out.push_str(&mark_sub(&rtext, false, &em.rec));
    }
    em.out.push_str(if checked { TAIL } else { TAIL_UNCHECKED });
    em.out
}

const TAIL: &str = r#"
pub fn to_slow() -> ! { crate::l0::bail() }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let h = std::thread::Builder::new().stack_size(1 << 30).spawn(|| { fast::run(); rt::finish(); }).unwrap();
    if h.join().is_err() { crate::l0::bail(); }
}
"#;

const TAIL_UNCHECKED: &str = r#"
fn main() {
    let h = std::thread::Builder::new().stack_size(1 << 30).spawn(|| { fast::run(); rt::finish(); }).unwrap();
    if h.join().is_err() { std::process::exit(101); }
}
"#;

impl<'a, 'b> Em<'a, 'b> {
    fn line(&self, sp: crate::span::Span) -> u32 {
        line_of(self.sm, sp) as u32
    }
    fn w(&mut self, s: &str) {
        for _ in 0..self.ind {
            self.out.push_str("    ");
        }
        self.out.push_str(s);
        self.out.push('\n');
    }
    fn fresh(&mut self, base: &str) -> String {
        self.ctr += 1;
        format!("{}{}", base, self.ctr)
    }
    fn ty(&self, e: &Expr) -> RTy {
        self.cx.etypes.get(&key(e)).and_then(|&t| self.cx.st.resolve(t)).unwrap_or(RTy::Unit)
    }
    fn has_var(&self, id: &Ident) -> bool {
        self.scopes.iter().any(|sc| sc.contains_key(&id.name))
    }
    fn var(&self, id: &Ident) -> Var {
        for sc in self.scopes.iter().rev() {
            if let Some(v) = sc.get(&id.name) {
                return v.clone();
            }
        }
        panic!("متغير غير مسجل في التوليد: {}", id.name)
    }

    fn emit_types(&mut self) {
        for id in 0..self.cx.recs.len() {
            let fts: Vec<Option<RTy>> = self.cx.rec_ft[id].iter().map(|&f| self.cx.st.resolve(f)).collect();
            if fts.iter().any(|t| t.is_none()) {
                continue;
            }
            let r = &self.cx.recs[id];
            let fields: Vec<String> = fts.iter().enumerate().map(|(k, t)| format!("f{}: {}", k, t.as_ref().unwrap().rust())).collect();
            self.out.push_str(&format!("#[derive(Clone, PartialEq)] struct R{} {{ {} }}\n", id, fields.join(", ")));
            let mut body = format!("let mut s = String::from({:?}); ", r.name);
            for (k, f) in r.fields.iter().enumerate() {
                if k == 0 {
                    body.push_str(&format!("s.push_str(rt::has_word({:?})); ", r.name));
                } else {
                    body.push_str("s.push_str(\" و \"); ");
                }
                body.push_str(&format!("s.push_str({:?}); s.push(' '); s.push_str(&self.f{}.dq()); ", f, k));
            }
            self.out.push_str(&format!("impl D for R{} {{ fn d(&self) -> String {{ {}s }} }}\n", id, body));
        }
    }

    fn emit_enums(&mut self) {
        for id in 0..self.cx.enums.len() {
            let info = &self.cx.enums[id];
            let mut ok = true;
            let mut vdefs = vec![];
            let mut darms = vec![];
            for (vi, (vn, fs)) in info.variants.iter().enumerate() {
                let mut fdefs = vec![];
                let mut pats = vec![];
                let mut body = format!("let mut s = String::from({:?}); ", vn);
                for (k, f) in fs.iter().enumerate() {
                    let Some(t) = self.cx.enm_fty.get(&(id, f.clone())).and_then(|&n| self.cx.st.resolve(n)) else {
                        ok = false;
                        continue;
                    };
                    fdefs.push(format!("f{}: {}", k, t.rust()));
                    pats.push(format!("f{}", k));
                    if k == 0 {
                        body.push_str(&format!("s.push_str(rt::has_word({:?})); ", vn));
                    } else {
                        body.push_str("s.push_str(\" و \"); ");
                    }
                    body.push_str(&format!("s.push_str({:?}); s.push(' '); s.push_str(&f{}.dq()); ", f, k));
                }
                vdefs.push(format!("V{} {{ {} }}", vi, fdefs.join(", ")));
                darms.push(format!("E{}::V{} {{ {} }} => {{ {}s }}", id, vi, pats.join(", "), body));
            }
            if !ok {
                continue;
            }
            self.out.push_str(&format!("#[derive(Clone, PartialEq)] enum E{} {{ {} }}\n", id, vdefs.join(", ")));
            self.out.push_str(&format!("impl D for E{} {{ fn d(&self) -> String {{ match self {{ {} }} }} }}\n", id, darms.join(", ")));
            if is_boxed(id) {
                self.out.push_str(&format!("impl D for std::rc::Rc<E{}> {{ fn d(&self) -> String {{ (**self).d() }} }}\n", id));
                for (vi, (_, fs)) in self.cx.enums[id].variants.iter().enumerate() {
                    if fs.is_empty() {
                        self.out.push_str(&format!("thread_local! {{ static NIL{}_{}: std::rc::Rc<E{}> = std::rc::Rc::new(E{}::V{} {{ }}); }}\n", id, vi, id, id, vi));
                    }
                }
            }
        }
    }

    fn match_emit(&mut self, scrut: &Expr, arms: &[MatchArm]) {
        let sx = self.expr(scrut);
        let sty = self.ty(scrut);
        self.w("{");
        self.ind += 1;
        self.w(&format!("let __m = {};", sx));
        let mut closed = false;
        for (i, arm) in arms.iter().enumerate() {
            let mut binds: Vec<(String, String, RTy)> = vec![]; // اسم المستخدم، تعبير الربط، النوع
            let cond: String;
            let mut catch_all = false;
            match &arm.pattern {
                Pattern::Wildcard(_) => {
                    catch_all = true;
                    cond = String::new();
                }
                Pattern::Int(n, _) => cond = format!("if eqi(&__m, &c({}i64)) {{", n),
                Pattern::Str(t, _) => cond = format!("if __m == {:?} {{", t),
                Pattern::Bool(b, _) => cond = format!("if __m == {} {{", b),
                Pattern::Float(f, _) => cond = format!("if __m == {:?}f64 {{", f),
                Pattern::Name(id) if id.name == w!(variant.none) => cond = "if __m.is_none() {".to_string(),
                Pattern::Ctor { path, args, .. } if matches!(path[0].name.as_str(), w!(kw.success) | w!(kw.fail) | w!(variant.some)) && !self.cx.variant_owner.contains_key(&path[0].name) => {
                    let (pat, pt) = match (path[0].name.as_str(), &sty) {
                        (w!(kw.success), RTy::Res(t)) => ("Ok(__p0)", (**t).clone()),
                        (w!(kw.fail), RTy::Res(_)) => ("Err(__p0)", RTy::Err),
                        (w!(variant.some), RTy::Opt(t)) => ("Some(__p0)", (**t).clone()),
                        _ => unreachable!(),
                    };
                    if let Pattern::Name(id) = &args[0] {
                        if id.name != "_" {
                            binds.push((id.name.clone(), "__p0.clone()".to_string(), pt));
                        }
                    }
                    cond = format!("if let {} = &__m {{", pat);
                }
                Pattern::Name(id) => {
                    if id.name == "_" {
                        catch_all = true;
                        cond = String::new();
                    } else if let Some(c) = self.cx.variant_owner.get(&id.name) {
                        cond = format!("if matches!({}, E{}::V{} {{ .. }}) {{", mref(&sty), c[0].0, c[0].1);
                    } else {
                        catch_all = true;
                        binds.push((id.name.clone(), "__m.clone()".to_string(), sty.clone()));
                        cond = String::new();
                    }
                }
                Pattern::Ctor { path, args, .. } => {
                    let (eid, vi) = self.cx.variant_owner[&path[0].name][0];
                    let fields = self.cx.enums[eid].variants[vi].1.clone();
                    let mut pat = vec![];
                    if args.len() == fields.len() {
                        for (k, (pa, f)) in args.iter().zip(&fields).enumerate() {
                            if let Pattern::Name(id) = pa {
                                if id.name != "_" {
                                    pat.push(format!("f{}: __p{}", k, k));
                                    let t = self.cx.st.resolve(self.cx.enm_fty[&(eid, f.clone())]).unwrap();
                                    binds.push((id.name.clone(), format!("__p{}.clone()", k), t));
                                }
                            }
                        }
                    } else if let Pattern::Name(id) = &args[0] {
                        if id.name != "_" {
                            binds.push((id.name.clone(), "__m.clone()".to_string(), sty.clone()));
                        }
                    }
                    pat.push("..".to_string());
                    cond = format!("if let E{}::V{} {{ {} }} = {} {{", eid, vi, pat.join(", "), mref(&sty));
                }
                _ => unreachable!(),
            }
            let head = if catch_all {
                if i == 0 { "{".to_string() } else { "} else {".to_string() }
            } else if i == 0 {
                cond
            } else {
                format!("}} else {}", cond)
            };
            self.w(&head);
            self.ind += 1;
            let mut sc = HashMap::new();
            for (nm, ex, ty) in binds {
                let rn = self.fresh("v");
                self.w(&format!("let mut {}: {} = {};", rn, ty.rust(), ex));
                sc.insert(nm, Var { rname: rn, ty, is_ref: false, is_mut: false });
            }
            self.scopes.push(sc);
            self.block_inner(&arm.body);
            self.scopes.pop();
            self.ind -= 1;
            if catch_all {
                closed = true;
                break;
            }
        }
        if !closed {
            self.w("} else { rt::die(\"خطأ [X011]: لا توجد حالة في «طابق» تطابق القيمة.\".to_string()) }");
        } else {
            self.w("}");
        }
        self.ind -= 1;
        self.w("}");
    }

    fn lval(&mut self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::Name(id) => vname(&self.var(id)),
            ExprKind::Call { callee, args } => {
                let ExprKind::Name(f) = &callee.kind else { unreachable!() };
                let obj = self.lval(&args[0].value);
                let RTy::Rec(rid) = self.ty(&args[0].value) else { unreachable!() };
                let k = self.cx.recs[rid].fields.iter().position(|x| *x == f.name).unwrap();
                format!("{}.f{}", obj, k)
            }
            _ => unreachable!(),
        }
    }

    fn func(&mut self, i: usize, d: &FnDef) {
        self.in_fn = true;
        self.cur_fn = Some(i);
        let f = &self.cx.fns[i];
        let mut sc = HashMap::new();
        let mut ps = vec![];
        for (k, p) in d.params.iter().enumerate() {
            let ty = self.cx.st.resolve(f.params[k]).unwrap();
            let rn = format!("p{}_{}", i, k);
            let byref = self.byref[i][k];
            let is_mut = d.mutating && k == 0;
            ps.push(if is_mut { format!("{}: &mut {}", rn, ty.rust()) } else if byref { format!("{}: &{}", rn, ty.rust()) } else { format!("mut {}: {}", rn, ty.rust()) });
            sc.insert(p.name.name.clone(), Var { rname: rn, ty, is_ref: byref, is_mut });
        }
        let ret = self.cx.st.resolve(f.ret).unwrap();
        let rs = if ret == RTy::Unit { String::new() } else { format!(" -> {}", ret.rust()) };
        self.w(&format!("fn f{}(\x02{}){} {{", i, ps.join(", "), rs));
        self.w("\u{3}");
        self.ind += 1;
        self.scopes.push(sc);
        self.block_inner(&d.body);
        self.scopes.pop();
        self.ind -= 1;
        self.w("}");
    }

    /// حد عمق الاستدعاء (X015: 2000 في نهج) للدوال المتكرّرة فقط، بعدّاد يُمرَّر معاملًا (أرخص من متغير عام)
    fn depth_pass(&mut self, fstart: usize) {
        let n = self.cx.fns.len();
        let mut rec = vec![false; n];
        for i in 0..n {
            if !self.ranges.contains_key(&i) {
                continue;
            }
            let mut seen = vec![false; n];
            let mut stack: Vec<usize> = self.edges.iter().filter(|e| e.0 == i).map(|e| e.1).collect();
            while let Some(x) = stack.pop() {
                if x == i {
                    rec[i] = true;
                    break;
                }
                if !seen[x] {
                    seen[x] = true;
                    stack.extend(self.edges.iter().filter(|e| e.0 == x).map(|e| e.1));
                }
            }
        }
        let tail = self.out.split_off(fstart);
        let base = fstart;
        let mut order: Vec<(usize, usize, usize)> = self.ranges.iter().map(|(&i, &(a, b))| (a - base, b - base, i)).collect();
        order.sort();
        let mut out = String::new();
        let mut pos = 0usize;
        let sub = |text: &str, caller_rec: bool, rec: &Vec<bool>| -> String { mark_sub(text, caller_rec, rec) };
        for (a, b, i) in order {
            out.push_str(&sub(&tail[pos..a], false, &rec));
            let seg = &tail[a..b];
            let mut seg2 = sub(seg, rec[i], &rec);
            if rec[i] {
                seg2 = seg2.replacen('\u{2}', "__d: u32, ", 1).replacen('\u{3}', "    if __d >= 2000 { depth_err() }", 1);
            } else {
                seg2 = seg2.replacen('\u{2}', "", 1).replacen('\u{3}', "", 1);
            }
            out.push_str(&seg2);
            pos = b;
        }
        out.push_str(&sub(&tail[pos..], false, &rec));
        self.out.push_str(&out);
        self.rec = rec;
    }

    fn block_inner(&mut self, b: &[Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }
    fn block(&mut self, b: &[Stmt]) {
        self.ind += 1;
        self.scopes.push(HashMap::new());
        self.block_inner(b);
        self.scopes.pop();
        self.ind -= 1;
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                let ty = self.ty(value);
                let v = match &value.kind {
                    ExprKind::Name(id) if self.consume_keys.contains(&key(value)) && self.has_var(id) && !self.var(id).is_ref && !self.var(id).is_mut => vname(&self.var(id)),
                    _ => self.expr(value),
                };
                let rn = self.fresh("v");
                self.w(&format!("let mut {}: {} = {};", rn, ty.rust(), v));
                self.scopes.last_mut().unwrap().insert(name.name.clone(), Var { rname: rn, ty, is_ref: false, is_mut: false });
            }
            StmtKind::Assign { target, value, .. } => {
                self.take = None;
                if let (ExprKind::Name(t), ExprKind::Call { callee, args }) = (&target.kind, &value.kind) {
                    if let ExprKind::Name(f) = &callee.kind {
                        if let Some(&fi) = self.cx.fn_idx.get(&f.name) {
                            if let Some(d) = self.cx.fns[fi].def {
                                if let Some(map) = self.cx.map_args(d, args) {
                                    let hit = args.iter().zip(&map).any(|(a, &k)| self.consumed[fi][k] && matches!(&a.value.kind, ExprKind::Name(i) if i.name == t.name));
                                    let others = args.iter().zip(&map).filter(|(a, _)| !matches!(&a.value.kind, ExprKind::Name(i) if i.name == t.name)).any(|(a, _)| super::range::mentions_expr(&a.value, &t.name));
                                    if hit && !others && self.has_var(t) && !self.var(t).is_ref && !self.var(t).is_mut {
                                        self.take = Some(t.name.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                let x = self.expr(value);
                self.take = None;
                let lv = self.lval(target);
                self.w(&format!("{} = {};", lv, x));
            }
            StmtKind::Expr(e) => {
                let x = self.expr(e);
                self.w(&format!("{};", x));
            }
            StmtKind::If { branches, else_block } => {
                for (k, (c, b)) in branches.iter().enumerate() {
                    let cs = self.expr(c);
                    self.w(&format!("{}if {} {{", if k == 0 { "" } else { "} else " }, cs));
                    self.block(b);
                }
                if let Some(b) = else_block {
                    self.w("} else {");
                    self.block(b);
                }
                self.w("}");
            }
            StmtKind::While { cond, body, .. } => {
                let c = self.expr(cond);
                self.w(&format!("while {} {{", c));
                self.block(body);
                self.w("}");
            }
            StmtKind::For { var, iter, body, .. } => {
                let rn = self.fresh("v");
                let hdr;
                let vty;
                if let ExprKind::Call { callee, args } = &iter.kind {
                    if let ExprKind::Name(n) = &callee.kind {
                        if n.name == RANGE_DOWN_FN || n.name == crate::parser::RANGE_FN {
                            let mut a = self.expr(&args[0].value);
                            let mut b = self.expr(&args[1].value);
                            let ln = self.line(iter.span);
                            if self.ty(&args[0].value) == RTy::Num {
                                a = format!("numi({}, {})", a, ln);
                            }
                            if self.ty(&args[1].value) == RTy::Num {
                                b = format!("numi({}, {})", b, ln);
                            }
                            hdr = if n.name == RANGE_DOWN_FN { format!("for {}_i in rngd({}, {}, {}) {{", rn, a, b, ln) } else { format!("for {}_i in rng({}, {}, {}) {{", rn, a, b, ln) };
                            vty = RTy::Int;
                            self.w(&hdr);
                            self.ind += 1;
                            self.w(&format!("let mut {} = c({}_i);", rn, rn));
                            self.scopes.push(HashMap::new());
                            self.scopes.last_mut().unwrap().insert(var.name.clone(), Var { rname: rn, ty: vty, is_ref: false, is_mut: false });
                            self.block_inner(body);
                            self.scopes.pop();
                            self.ind -= 1;
                            self.w("}");
                            return;
                        }
                    }
                }
                let mutated = matches!(&iter.kind, ExprKind::Name(n) if mutates_name(body, &n.name));
                let (el, l, src) = match self.ty(iter) {
                    RTy::List(el) => (el, self.refexpr(iter), if mutated { "clone().into_iter()" } else { "iter().cloned()" }),
                    RTy::Dict(k, _) => (k, self.refexpr(iter), "keys().into_iter()"),
                    _ => unreachable!(),
                };
                self.w(&format!("for mut {} in ({}).{} {{", rn, l, src));
                self.ind += 1;
                self.scopes.push(HashMap::new());
                self.scopes.last_mut().unwrap().insert(var.name.clone(), Var { rname: rn, ty: *el, is_ref: false, is_mut: false });
                self.block_inner(body);
                self.scopes.pop();
                self.ind -= 1;
                self.w("}");
            }
            StmtKind::Match { scrutinee, arms } => self.match_emit(scrutinee, arms),
            StmtKind::Break => self.w("break;"),
            StmtKind::Continue => self.w("continue;"),
            StmtKind::Return(v) => match v {
                Some(e) => {
                    let x = match &e.kind {
                        ExprKind::Name(id) if self.has_var(id) && !self.var(id).is_ref && !self.var(id).is_mut => self.var(id).rname,
                        _ => self.expr(e),
                    };
                    self.w(&format!("return {};", x));
                }
                None => self.w("return;"),
            },
            _ => {}
        }
    }

    fn is_owned_heavy(t: &RTy) -> bool {
        matches!(t, RTy::Str | RTy::List(_) | RTy::Dict(..) | RTy::Rec(_) | RTy::Enm(_) | RTy::Res(_) | RTy::Opt(_) | RTy::Err | RTy::Num)
    }

    /// قيمة بلا نسخ لأسماء القوائم والنصوص (للقراءة فقط)
    fn refexpr(&mut self, e: &Expr) -> String {
        if let ExprKind::Name(id) = &e.kind {
            if self.has_var(id) {
                return vname(&self.var(id));
            }
        }
        self.expr(e)
    }

    fn numf(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match self.ty(e) {
            RTy::Int => format!("tof(&{}, {})", s, self.line(e.span)),
            RTy::Num => format!("rt::nf(&{}, {})", s, self.line(e.span)),
            _ => s,
        }
    }

    /// تحويل قيمة نوعها `t` إلى عدد مختلط (Value)
    fn as_num(&self, s: String, t: &RTy) -> String {
        match t {
            RTy::Int if self.slow => s,
            RTy::Int => format!("crate::l0::value::Value::Int({})", s),
            RTy::Float => format!("crate::l0::value::Value::Float({})", s),
            _ => s,
        }
    }

    /// النوع الأصلي الذي ينتجه التعبير نفسه (قبل توحيد صنفه إلى عدد مختلط)
    fn native_num(&self, e: &Expr) -> Option<RTy> {
        match &e.kind {
            ExprKind::Int(_) => Some(RTy::Int),
            ExprKind::Float(_) => Some(RTy::Float),
            ExprKind::Binary { op, left, right } => {
                use BinOp::*;
                if !matches!(op, Add | Sub | Mul | Div | IntDiv | Mod | Pow) {
                    return None;
                }
                let (lt, rt) = (self.ty(left), self.ty(right));
                if lt == RTy::Num || rt == RTy::Num || lt == RTy::Str {
                    return None;
                }
                if *op == Pow && lt == RTy::Int && rt == RTy::Int && !matches!(right.kind, ExprKind::Int(n) if n >= 0) {
                    return None;
                }
                if *op != Div && lt == RTy::Int && rt == RTy::Int { Some(RTy::Int) } else { Some(RTy::Float) }
            }
            ExprKind::Call { callee, args } => {
                let ExprKind::Name(f) = &callee.kind else { return None };
                if self.cx.fn_idx.contains_key(&f.name) || self.cx.rec_idx.contains_key(&f.name) || self.cx.variant_owner.contains_key(&f.name) {
                    return None;
                }
                if args.len() == 1 && matches!(self.ty(&args[0].value), RTy::Rec(_) | RTy::Enm(_)) {
                    return None;
                }
                match self.cx.builtins.get(&f.name)? {
                    B::Round => {
                        let digits = if args.len() == 2 { const_int(&args[1].value).unwrap_or(0) } else { 0 };
                        match (self.ty(&args[0].value), digits <= 0) {
                            (RTy::Num, false) => None,
                            (RTy::Float, false) => Some(RTy::Float),
                            _ => Some(RTy::Int),
                        }
                    }
                    B::Len | B::ToInt | B::Ord => Some(RTy::Int),
                    B::Sqrt | B::ToFloat | B::Avg => Some(RTy::Float),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn expr(&mut self, e: &Expr) -> String {
        let s = self.expr0(e);
        if self.ty(e) == RTy::Num {
            if let Some(n) = self.native_num(e) {
                return self.as_num(s, &n);
            }
        }
        s
    }

    fn expr0(&mut self, e: &Expr) -> String {
        let ln = self.line(e.span);
        match &e.kind {
            ExprKind::Int(n) => format!("c({}i64)", n),
            ExprKind::Float(f) => format!("{:?}f64", f),
            ExprKind::Bool(b) => b.to_string(),
            ExprKind::Str(parts) => {
                if parts.iter().all(|p| matches!(p, StrPart::Text(_))) {
                    let mut t = String::new();
                    for p in parts {
                        if let StrPart::Text(x) = p {
                            t.push_str(x);
                        }
                    }
                    format!("String::from({:?})", t)
                } else {
                    let mut s = String::from("{ let mut __s = String::new(); ");
                    for p in parts {
                        match p {
                            StrPart::Text(x) => s.push_str(&format!("__s.push_str({:?}); ", x)),
                            StrPart::Expr(x) => {
                                let r = self.refexpr(x);
                                s.push_str(&format!("__s.push_str(&({}).d()); ", r));
                            }
                        }
                    }
                    s.push_str("__s }");
                    s
                }
            }
            ExprKind::Name(id) if !self.has_var(id) && id.name == w!(variant.none) => {
                let RTy::Opt(t) = self.ty(e) else { unreachable!() };
                format!("None::<{}>", t.rust())
            }
            ExprKind::Name(id) if !self.has_var(id) => {
                let (eid, vi) = self.cx.variant_owner[&id.name][0];
                if is_boxed(eid) { format!("NIL{}_{}.with(|__n| __n.clone())", eid, vi) } else { format!("E{}::V{} {{ }}", eid, vi) }
            }
            ExprKind::Name(id) => {
                let v = self.var(id);
                if Self::is_owned_heavy(&v.ty) || (self.slow && v.ty == RTy::Int) { format!("{}.clone()", vname(&v)) } else { vname(&v) }
            }
            ExprKind::List(items) => {
                if items.is_empty() {
                    format!("<{}>::new()", self.ty(e).rust())
                } else {
                    let xs: Vec<String> = items.iter().map(|x| self.expr(x)).collect();
                    format!("vec![{}]", xs.join(", "))
                }
            }
            ExprKind::Dict(items) => {
                let mut s = format!("{{ let mut __d = <{}>::new(); ", self.ty(e).rust());
                for (k, v) in items {
                    let (a, b) = (self.expr(k), self.expr(v));
                    s.push_str(&format!("{{ let __k = {}; let __v = {}; __d.set(__k, __v); }} ", a, b));
                }
                s.push_str("__d }");
                s
            }
            ExprKind::Unary { op, expr } => {
                let x = self.expr(expr);
                match (op, self.ty(expr)) {
                    (UnaryOp::Neg, RTy::Int) => format!("neg({}, {})", x, ln),
                    (UnaryOp::Neg, RTy::Num) => format!("rt::nneg({}, {})", x, ln),
                    (UnaryOp::Neg, _) => format!("(-{})", x),
                    (UnaryOp::Not, _) => format!("(!{})", x),
                }
            }
            ExprKind::Cond { cond, then, other } => {
                let (c, a, o) = (self.expr(cond), self.expr(then), self.expr(other));
                format!("(if {} {{ {} }} else {{ {} }})", c, a, o)
            }
            ExprKind::Try(x) => {
                let a = self.expr(x);
                let is_res = matches!(self.ty(x), RTy::Res(_));
                if !self.in_fn {
                    let die = format!("rt::die(\"خطأ [X012]: وصلت المحاولة في المستوى الأعلى إلى فشل. (السطر {})\".to_string())", ln);
                    if is_res { format!("(match {} {{ Ok(__v) => __v, Err(__e) => {} }})", a, die) } else { format!("(match {} {{ Some(__v) => __v, None => {} }})", a, die) }
                } else if is_res {
                    format!("(match {} {{ Ok(__v) => __v, Err(__e) => return Err(__e) }})", a)
                } else {
                    format!("(match {} {{ Some(__v) => __v, None => return None }})", a)
                }
            }
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right, ln, key(e)),
            ExprKind::Call { callee, args } => self.call(e, callee, args, ln),
            _ => unreachable!(),
        }
    }

    fn binary(&mut self, op: BinOp, l: &Expr, r: &Expr, ln: u32, ekey: usize) -> String {
        use BinOp::*;
        let (lt, rt) = (self.ty(l), self.ty(r));
        match op {
            And | Or => {
                let (a, b) = (self.expr(l), self.expr(r));
                format!("({} {} {})", a, if op == And { "&&" } else { "||" }, b)
            }
            Eq | NotEq | Lt | LtEq | Gt | GtEq => {
                let sym = match op {
                    Eq => "==",
                    NotEq => "!=",
                    Lt => "<",
                    LtEq => "<=",
                    Gt => ">",
                    _ => ">=",
                };
                if lt == RTy::Num || rt == RTy::Num {
                    let (a, b) = (self.expr(l), self.expr(r));
                    let (a, b) = (self.as_num(a, &lt), self.as_num(b, &rt));
                    let c = format!("rt::ncmp(&{}, &{})", a, b);
                    return match op {
                        Eq => format!("({} == Some(std::cmp::Ordering::Equal))", c),
                        NotEq => format!("({} != Some(std::cmp::Ordering::Equal))", c),
                        Lt => format!("({} == Some(std::cmp::Ordering::Less))", c),
                        Gt => format!("({} == Some(std::cmp::Ordering::Greater))", c),
                        LtEq => format!("(matches!({}, Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)))", c),
                        _ => format!("(matches!({}, Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)))", c),
                    };
                }
                if lt == RTy::Int && rt == RTy::Float {
                    let (a, b) = (self.refexpr(l), self.expr(r));
                    return format!("({})", mixed_cmp(op, &format!("cmpif(&{}, {})", a, b), false));
                } else if lt == RTy::Float && rt == RTy::Int {
                    let (a, b) = (self.expr(l), self.refexpr(r));
                    return format!("({})", mixed_cmp(op, &format!("cmpif(&{}, {})", b, a), true));
                } else if lt == RTy::Int {
                    let (a, b) = (self.refexpr(l), self.refexpr(r));
                    return match op {
                        Eq => format!("eqi(&{}, &{})", a, b),
                        NotEq => format!("(!eqi(&{}, &{}))", a, b),
                        Lt => format!("lti(&{}, &{})", a, b),
                        LtEq => format!("lei(&{}, &{})", a, b),
                        Gt => format!("lti(&{}, &{})", b, a),
                        _ => format!("lei(&{}, &{})", b, a),
                    };
                } else {
                    let (a, b) = (self.refexpr(l), self.refexpr(r));
                    format!("({} {} {})", a, sym, b)
                }
            }
            In => {
                let (a, b) = (self.expr(l), self.refexpr(r));
                match rt {
                    RTy::Str => format!("rt::contains_whole(&{}, &{})", b, a),
                    RTy::Dict(..) => format!("({}).has(&{})", b, a),
                    _ => format!("({}).contains(&{})", b, a),
                }
            }
            Add | Sub | Mul | Div | IntDiv | Mod | Pow => {
                if lt == RTy::Str {
                    let (a, b) = (self.refexpr(l), self.refexpr(r));
                    return format!("format!(\"{{}}{{}}\", {}, {})", a, b);
                }
                let nonconst_pow = op == Pow && lt == RTy::Int && rt == RTy::Int && !matches!(r.kind, ExprKind::Int(n) if n >= 0);
                if lt == RTy::Num || rt == RTy::Num || nonconst_pow {
                    let (a, b) = (self.expr(l), self.expr(r));
                    let (a, b) = (self.as_num(a, &lt), self.as_num(b, &rt));
                    let k = match op { Add => 0, Sub => 1, Mul => 2, Div => 3, IntDiv => 4, Mod => 5, _ => 6 };
                    return format!("rt::nop({}, &{}, &{}, {})", k, a, b, ln);
                }
                if op == Div {
                    if lt == RTy::Int && rt == RTy::Int {
                        let (a, b) = (self.expr(l), self.expr(r));
                        return format!("tdiv({}, {}, {})", a, b, ln);
                    }
                    let (a, b) = (self.numf(l), self.numf(r));
                    return format!("fdiv({}, {}, {})", a, b, ln);
                }
                if lt == RTy::Int && rt == RTy::Int {
                    let (a, b) = (self.expr(l), self.expr(r));
                    if !self.slow && matches!(op, Add | Sub | Mul) && self.safe.contains(&ekey) {
                        let sym = match op { Add => "+", Sub => "-", _ => "*" };
                        return format!("({} {} {})", a, sym, b);
                    }
                    return match op {
                        Add => format!("add({}, {}, {})", a, b, ln),
                        Sub => format!("sub({}, {}, {})", a, b, ln),
                        Mul => format!("mul({}, {}, {})", a, b, ln),
                        IntDiv | Mod if matches!(r.kind, ExprKind::Int(n) if n > 0) => {
                            let ExprKind::Int(k) = r.kind else { unreachable!() };
                            format!("{}({}, {}i64, {})", if op == IntDiv { "idivp" } else { "imodp" }, a, k, ln)
                        }
                        IntDiv => format!("idiv({}, {}, {})", a, b, ln),
                        Mod => format!("imod({}, {}, {})", a, b, ln),
                        _ => {
                            let n = if let ExprKind::Int(n) = r.kind { n } else { 0 };
                            format!("ipow({}, {}u32, {})", a, n.min(u32::MAX as i64), ln)
                        }
                    };
                }
                let (a, b) = (self.numf(l), self.numf(r));
                match op {
                    Add => format!("({} + {})", a, b),
                    Sub => format!("({} - {})", a, b),
                    Mul => format!("({} * {})", a, b),
                    IntDiv => format!("fidiv({}, {}, {})", a, b, ln),
                    Mod => format!("fmodf({}, {}, {})", a, b, ln),
                    _ => format!("(({}).powf({}))", a, b),
                }
            }
        }
    }

    fn sort_stmt(&self, q: &str, t: &RTy) -> String {
        match t {
            RTy::List(el) if **el == RTy::Num => format!("{}.sort_by(|a, b| rt::ncmp(a, b).unwrap_or(std::cmp::Ordering::Equal))", q),
            RTy::List(el) if **el == RTy::Int => format!("{}.sort_by(|a, b| cmpi(a, b))", q),
            RTy::List(el) if **el == RTy::Float => format!("{}.sort_by(|a, b| a.partial_cmp(b).unwrap())", q),
            _ => format!("{}.sort()", q),
        }
    }

    fn index_emit(&mut self, l: &Expr, i: &Expr, e: &Expr, ln: u32) -> String {
        match self.ty(l) {
            RTy::Dict(..) => {
                let (d, k) = (self.refexpr(l), self.expr(i));
                format!("(match ({}).get(&{}) {{ Some(__v) => __v.clone(), None => rt::die(\"خطأ [X006]: المفتاح غير موجود. (السطر {})\".to_string()) }})", d, k, ln)
            }
            RTy::Str => {
                let (s, k) = (self.refexpr(l), self.expr(i));
                format!("{{ let __s = &{}; let __k = ix(crate::l0::seq::str_len(__s), &{}, {}); crate::l0::seq::str_nth(__s, __k).to_string() }}", s, k, ln)
            }
            _ => {
                let lx = self.refexpr(l);
                let ix = self.expr(i);
                if matches!(l.kind, ExprKind::Name(_)) {
                    format!("{}[ix({}.len(), &{}, {})].clone()", lx, lx, ix, ln)
                } else {
                    format!("{{ let __t = {}; __t[ix(__t.len(), &{}, {})].clone() }}", lx, ix, ln)
                }
            }
        }
    }

    fn construct_variant(&mut self, eid: usize, vi: usize, args: &[Arg]) -> String {
        let fields = self.cx.enums[eid].variants[vi].1.clone();
        let nf = fields.len();
        let mut slot: Vec<Option<String>> = vec![None; nf];
        let mut pre = String::new();
        let mut pos = 0usize;
        for (n, a) in args.iter().enumerate() {
            let k = match &a.name {
                None => {
                    while pos < nf && slot[pos].is_some() {
                        pos += 1;
                    }
                    pos
                }
                Some(nm) => fields.iter().position(|f| *f == nm.name).unwrap(),
            };
            let x = self.expr(&a.value);
            pre.push_str(&format!("let __a{} = {}; ", n, x));
            slot[k] = Some(format!("__a{}", n));
        }
        let fs: Vec<String> = slot.into_iter().enumerate().map(|(k, v)| format!("f{}: {}", k, v.unwrap())).collect();
        format!("{{ {}{} }}", pre, wrap_rc(eid, format!("E{}::V{} {{ {} }}", eid, vi, fs.join(", "))))
    }

    fn construct(&mut self, rid: usize, args: &[Arg]) -> String {
        let nf = self.cx.recs[rid].fields.len();
        let mut slot: Vec<Option<String>> = vec![None; nf];
        let mut pre = String::new();
        let mut pos = 0usize;
        for (n, a) in args.iter().enumerate() {
            let k = match &a.name {
                None => {
                    while pos < nf && slot[pos].is_some() {
                        pos += 1;
                    }
                    pos
                }
                Some(nm) => self.cx.recs[rid].fields.iter().position(|f| *f == nm.name).unwrap(),
            };
            let x = self.expr(&a.value);
            pre.push_str(&format!("let __a{} = {}; ", n, x));
            slot[k] = Some(format!("__a{}", n));
        }
        let mut fs = vec![];
        for k in 0..nf {
            let v = match slot[k].take() {
                Some(v) => v,
                None => {
                    let d = self.cx.recs[rid].defaults[k].unwrap();
                    self.expr(d)
                }
            };
            fs.push(format!("f{}: {}", k, v));
        }
        format!("{{ {}R{} {{ {} }} }}", pre, rid, fs.join(", "))
    }

    fn call(&mut self, e: &Expr, callee: &Expr, args: &[Arg], ln: u32) -> String {
        let ExprKind::Name(f) = &callee.kind else { unreachable!() };
        if let Some(&fi) = self.cx.fn_idx.get(&f.name) {
            return self.call_user(fi, args);
        }
        if self.cx.method_idx.contains_key(&f.name) && !args.is_empty() && args[0].name.is_none() {
            if let RTy::Rec(id) = self.ty(&args[0].value) {
                if let Some(&(_, fi)) = self.cx.method_idx[&f.name].iter().find(|(r, _)| *r == id) {
                    return self.call_user(fi, args);
                }
            }
        }
        self.call_rest(e, f, args, ln)
    }

    fn call_user(&mut self, fi: usize, args: &[Arg]) -> String {
        if let Some(c) = self.cur_fn {
            self.edges.push((c, fi));
        }
        {
            let d = self.cx.fns[fi].def.unwrap();
            let map = self.cx.map_args(d, args).unwrap();
            let mut slots: Vec<String> = vec![String::new(); d.params.len()];
            for (a, &k) in args.iter().zip(&map) {
                let s = if d.mutating && k == 0 {
                    format!("&mut {}", self.lval(&a.value))
                } else if matches!(&a.value.kind, ExprKind::Name(id) if self.consumed[fi][k] && self.take.as_deref() == Some(id.name.as_str())) {
                    let ExprKind::Name(id) = &a.value.kind else { unreachable!() };
                    format!("std::mem::take(&mut {})", vname(&self.var(id)))
                } else if self.byref[fi][k] {
                    match &a.value.kind {
                        ExprKind::Name(id) => {
                            let v = self.var(id);
                            if v.is_ref { v.rname } else { format!("&{}", vname(&v)) }
                        }
                        _ => format!("&({})", self.expr(&a.value)),
                    }
                } else {
                    self.expr(&a.value)
                };
                slots[k] = s;
            }
            for k in 0..slots.len() {
                if slots[k].is_empty() {
                    slots[k] = self.expr(d.params[k].default.as_ref().unwrap());
                }
            }
            if d.mutating {
                // ننفّذ بقية الوسائط أولًا في متغيرات مؤقتة حتى لا يتعارض الاقتراض المتغيّر مع قراءتها
                let mut pre = String::new();
                for k in 1..slots.len() {
                    pre.push_str(&format!("let __a{} = {}; ", k, slots[k]));
                    slots[k] = format!("__a{}", k);
                }
                return format!("{{ {}f{}(\x01{}) }}", pre, fi, slots.join(", "));
            }
            return format!("f{}(\x01{})", fi, slots.join(", "));
        }
    }

    fn call_rest(&mut self, e: &Expr, f: &Ident, args: &[Arg], ln: u32) -> String {
        if matches!(f.name.as_str(), w!(kw.success) | w!(kw.fail) | w!(variant.some)) && !self.cx.rec_idx.contains_key(&f.name) && !self.cx.variant_owner.contains_key(&f.name) {
            let a = self.expr(&args[0].value);
            return match (f.name.as_str(), self.ty(e)) {
                (w!(kw.success), RTy::Res(t)) => format!("Ok::<{}, String>({})", t.rust(), a),
                (w!(variant.some), _) => format!("Some({})", a),
                (_, RTy::Res(t)) => {
                    let m = if matches!(self.ty(&args[0].value), RTy::Str | RTy::Err) { a } else { format!("({}).d()", a) };
                    format!("Err::<{}, String>({})", t.rust(), m)
                }
                _ => unreachable!(),
            };
        }
        if let Some(&rid) = self.cx.rec_idx.get(&f.name) {
            return self.construct(rid, args);
        }
        if let Some(c) = self.cx.variant_owner.get(&f.name).filter(|c| c.len() == 1).cloned() {
            return self.construct_variant(c[0].0, c[0].1, args);
        }
        if args.len() == 1 && args[0].name.is_none() {
            if let (RTy::Enm(eid), Some(owners)) = (self.ty(&args[0].value), self.cx.enm_field_owner.get(&f.name)) {
                if owners.contains(&eid) {
                    let o = self.refexpr(&args[0].value);
                    let mut alts = vec![];
                    for (vi, (_, fs)) in self.cx.enums[eid].variants.iter().enumerate() {
                        if let Some(k) = fs.iter().position(|x| *x == f.name) {
                            alts.push(format!("E{}::V{} {{ f{}: __x, .. }}", eid, vi, k));
                        }
                    }
                    return format!("(match {}{} {{ {} => __x.clone(), _ => rt::die(\"خطأ: الحقل غير موجود في هذه الحالة. (السطر {})\".to_string()) }})", if is_boxed(eid) { "&*" } else { "&" }, o, alts.join(" | "), ln);
                }
            }
            if let RTy::Rec(rid) = self.ty(&args[0].value) {
                if let Some(k) = self.cx.recs[rid].fields.iter().position(|x| *x == f.name) {
                    let o = self.refexpr(&args[0].value);
                    return format!("({}).f{}.clone()", o, k);
                }
            }
        }
        let canon = normalize_ident(crate::words::canon(&f.name));
        let b = self.cx.builtins.get(&f.name).or_else(|| self.cx.builtins.get(&canon)).copied().unwrap();
        let pos: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
        match b {
            B::Say => {
                let parts: Vec<String> = pos
                    .iter()
                    .map(|a| {
                        let r = self.refexpr(a);
                        format!("({}).d()", r)
                    })
                    .collect();
                if parts.len() == 1 {
                    format!("rt::say({})", parts[0])
                } else {
                    format!("rt::say([{}].join(\" \"))", parts.join(", "))
                }
            }
            B::Append => {
                let (lst, item) = if args[0].name.is_none() { (&args[1].value, &args[0].value) } else { (&args[0].value, &args[1].value) };
                let x = self.expr(item);
                let q = self.lval(lst);
                format!("{{ let __x = {}; {}.push(__x); }}", x, q)
            }
            B::Len => {
                let a = self.refexpr(pos[0]);
                if self.ty(pos[0]) == RTy::Str { format!("lenc(crate::l0::seq::str_len(&{}))", a) } else { format!("lenc(({}).len())", a) }
            }
            B::Sum => {
                let a = self.refexpr(pos[0]);
                if self.ty(e) == RTy::Num { format!("rt::nsum(&{}, {})", a, ln) } else if self.ty(e) == RTy::Int { format!("sumi(&{}, {})", a, ln) } else { format!("({}).iter().sum::<f64>()", a) }
            }
            B::Abs => {
                let a = self.expr(pos[0]);
                if self.ty(pos[0]) == RTy::Num { format!("rt::nabs({}, {})", a, ln) } else if self.ty(pos[0]) == RTy::Int { format!("absi({}, {})", a, ln) } else { format!("({}).abs()", a) }
            }
            B::Sqrt => format!("({}).sqrt()", self.numf(pos[0])),
            B::ToFloat => self.numf(pos[0]),
            B::ToText => {
                let a = self.refexpr(pos[0]);
                format!("({}).d()", a)
            }
            B::Max | B::Min => {
                let m = if b == B::Max { "max" } else { "min" };
                if pos.len() == 1 {
                    let a = self.refexpr(pos[0]);
                    let empty = format!("rt::die(\"خطأ [X008]: القائمة فارغة. (السطر {})\".to_string())", ln);
                    let better = if self.ty(pos[0]) == RTy::List(Box::new(RTy::Num)) {
                        if b == B::Max { "rt::nlt(&__b, __x)" } else { "rt::nlt(__x, &__b)" }.to_string()
                    } else if self.ty(pos[0]) == RTy::List(Box::new(RTy::Int)) {
                        if b == B::Max { "lti(&__b, __x)" } else { "lti(__x, &__b)" }.to_string()
                    } else if b == B::Max {
                        "*__x > __b".to_string()
                    } else {
                        "*__x < __b".to_string()
                    };
                    return format!("{{ let __l = &{}; if __l.is_empty() {{ {} }} let mut __b = __l[0].clone(); for __x in &__l[1..] {{ if {} {{ __b = __x.clone(); }} }} __b }}", a, empty, better);
                }
                let mut acc = self.expr(pos[0]);
                let isint = self.ty(pos[0]) == RTy::Int;
                let isnum = self.ty(pos[0]) == RTy::Num;
                for x in &pos[1..] {
                    let c = self.expr(x);
                    acc = if isnum { format!("rt::n{}({}, {})", m, acc, c) } else if isint { format!("{}i({}, {})", m, acc, c) } else { format!("({}).{}({})", acc, m, c) };
                }
                acc
            }
            B::Item => self.index_emit(&args[1].value, &args[0].value, e, ln),
            B::Map => {
                let (f, src) = (&args[0].value, &args[1].value);
                let l = self.refexpr(src);
                let RTy::List(el) = self.ty(src) else { unreachable!() };
                let call = match &f.kind {
                    ExprKind::Name(n) => {
                        let fi = self.cx.fn_idx[&n.name];
                        if let Some(c) = self.cur_fn {
                            self.edges.push((c, fi));
                        }
                        if self.byref[fi][0] { format!("f{}(\x01&__x)", fi) } else { format!("f{}(\x01__x.clone())", fi) }
                    }
                    ExprKind::Lambda { params, body } => {
                        let rn = self.fresh("v");
                        let mut sc = HashMap::new();
                        sc.insert(params[0].name.clone(), Var { rname: rn.clone(), ty: *el, is_ref: false, is_mut: false });
                        self.scopes.push(sc);
                        let c = self.expr(body);
                        self.scopes.pop();
                        format!("{{ let mut {} = __x.clone(); {} }}", rn, c)
                    }
                    _ => unreachable!(),
                };
                format!("{{ let mut __o = Vec::new(); for __x in ({}).iter() {{ __o.push({}); }} __o }}", l, call)
            }
            B::Sort | B::Reverse => {
                let q = self.lval(pos[0]);
                if b == B::Reverse {
                    return format!("{}.reverse()", q);
                }
                self.sort_stmt(&q, &self.ty(pos[0]))
            }
            B::Sorted => {
                let a = self.refexpr(pos[0]);
                let st = self.sort_stmt("__c", &self.ty(pos[0]));
                format!("{{ let mut __c = ({}).clone(); {}; __c }}", a, st)
            }
            B::Reversed => {
                let a = self.refexpr(pos[0]);
                if self.ty(pos[0]) == RTy::Str {
                    format!("rt::rev_str(&{})", a)
                } else {
                    format!("{{ let mut __c = ({}).clone(); __c.reverse(); __c }}", a)
                }
            }
            B::Split => {
                let (a, c) = (self.refexpr(&args[0].value), self.refexpr(&args[1].value));
                format!("rt::split(&{}, &{})", a, c)
            }
            B::Join => {
                let a = self.refexpr(&args[0].value);
                let sep = if args.len() == 2 { self.refexpr(&args[1].value) } else { "String::new()".to_string() };
                format!("({}).iter().map(|__x| __x.d()).collect::<Vec<String>>().join(&{})", a, sep)
            }
            B::Trim => {
                let a = self.refexpr(pos[0]);
                format!("({}).trim().to_string()", a)
            }
            B::Lines => {
                let a = self.refexpr(pos[0]);
                format!("({}).lines().map(|__x| __x.to_string()).collect::<Vec<String>>()", a)
            }
            B::Round => {
                let x = &args[0].value;
                let digits = if args.len() == 2 { const_int(&args[1].value).unwrap() } else { 0 };
                let a = self.expr(x);
                match (self.ty(x), digits <= 0) {
                    (RTy::Num, true) => format!("n2i(rt::nround0(&{}), {})", a, ln),
                    (RTy::Num, false) => format!("rt::nrndn(&{}, {})", a, digits),
                    (RTy::Int, _) => a,
                    (_, true) => format!("f2i(({}).round(), {})", a, ln),
                    _ => format!("rt::rndn({}, {})", a, digits),
                }
            }
            B::ToInt => {
                let a = self.expr(pos[0]);
                if self.ty(pos[0]) == RTy::Num { format!("n2i(rt::ntrunc(&{}), {})", a, ln) } else if self.ty(pos[0]) == RTy::Int { a } else { format!("f2i(({}).trunc(), {})", a, ln) }
            }
            B::Avg => {
                let a = self.refexpr(pos[0]);
                let empty = format!("rt::die(\"خطأ [X008]: لا يمكن حساب متوسط قائمة فارغة. (السطر {})\".to_string())", ln);
                if self.ty(pos[0]) == RTy::List(Box::new(RTy::Num)) {
                    format!("{{ let __l = &{}; if __l.is_empty() {{ {} }} rt::navg(__l, {}) }}", a, empty, ln)
                } else if self.ty(pos[0]) == RTy::List(Box::new(RTy::Int)) {
                    format!("{{ let __l = &{}; if __l.is_empty() {{ {} }} tdiv(sumi(__l, {}), lenc(__l.len()), {}) }}", a, empty, ln, ln)
                } else {
                    format!("{{ let __l = &{}; if __l.is_empty() {{ {} }} __l.iter().sum::<f64>() / (__l.len() as f64) }}", a, empty)
                }
            }
            B::First | B::Last => {
                let a = self.refexpr(pos[0]);
                let nth = if b == B::First { "0" } else { "__n - 1" };
                if self.ty(pos[0]) == RTy::Str {
                    format!("{{ let __s = &{}; let __n = crate::l0::seq::str_len(__s); if __n == 0 {{ oob({}) }} crate::l0::seq::str_nth(__s, {}).to_string() }}", a, ln, nth)
                } else {
                    let m = if b == B::First { "first" } else { "last" };
                    format!("(match ({}).{}() {{ Some(__x) => __x.clone(), None => oob({}) }})", a, m, ln)
                }
            }
            B::Contains => {
                let (c, x) = (&args[0].value, &args[1].value);
                let (ac, ax) = (self.refexpr(c), self.refexpr(x));
                match self.ty(c) {
                    RTy::Str => format!("rt::contains_whole(&{}, &{})", ac, ax),
                    RTy::Dict(..) => format!("({}).has(&{})", ac, ax),
                    _ => format!("({}).contains(&{})", ac, ax),
                }
            }
            B::Chars => {
                let a = self.refexpr(pos[0]);
                format!("rt::chars(&{})", a)
            }
            B::Starts | B::Ends => {
                let (a, c) = (self.refexpr(pos[0]), self.refexpr(pos[1]));
                format!("rt::{}(&{}, &{})", if b == B::Starts { "starts_whole" } else { "ends_whole" }, a, c)
            }
            B::Replace => {
                let from = normalize_ident(w!(kw.from));
                let to = normalize_ident(w!(kw.to));
                let s = self.refexpr(&args[0].value);
                let f = args.iter().find(|a| a.name.as_ref().is_some_and(|n| n.name == from)).map(|a| &a.value).unwrap();
                let t = args.iter().find(|a| a.name.as_ref().is_some_and(|n| n.name == to)).map(|a| &a.value).unwrap();
                let (f, t) = (self.refexpr(f), self.refexpr(t));
                format!("rt::replace_whole(&{}, &{}, &{})", s, f, t)
            }
            B::Filter => {
                let ExprKind::Lambda { params, body } = &args[1].value.kind else { unreachable!() };
                let RTy::List(el) = self.ty(&args[0].value) else { unreachable!() };
                let l = self.refexpr(&args[0].value);
                let rn = self.fresh("v");
                let mut sc = HashMap::new();
                sc.insert(params[0].name.clone(), Var { rname: rn.clone(), ty: *el, is_ref: false, is_mut: false });
                self.scopes.push(sc);
                let c = self.expr(body);
                self.scopes.pop();
                format!("{{ let mut __o = Vec::new(); for __x in ({}).iter() {{ let mut {} = __x.clone(); if {} {{ __o.push(__x.clone()); }} }} __o }}", l, rn, c)
            }
            B::Ord => {
                let a = self.refexpr(pos[0]);
                format!("c(rt::ord(&{}, {}))", a, ln)
            }
            B::Chr => {
                let a = self.expr(pos[0]);
                format!("rt::chr(i64of(&{}), {})", a, ln)
            }
            B::Succeeded => {
                let a = self.refexpr(pos[0]);
                if matches!(self.ty(pos[0]), RTy::Res(_)) { format!("({}).is_ok()", a) } else { format!("({}).is_some()", a) }
            }
            B::Fallback => {
                let (x, y) = (self.expr(pos[0]), self.expr(pos[1]));
                if matches!(self.ty(pos[0]), RTy::Res(_)) {
                    format!("{{ let __x = {}; let __y = {}; match __x {{ Ok(__v) => __v, Err(_) => __y }} }}", x, y)
                } else {
                    format!("{{ let __x = {}; let __y = {}; match __x {{ Some(__v) => __v, None => __y }} }}", x, y)
                }
            }
            B::Keys | B::Values => {
                let a = self.refexpr(pos[0]);
                format!("({}).{}()", a, if b == B::Keys { "keys" } else { "values" })
            }
            B::DictGet => {
                let (key, d) = (&args[0].value, &args[1].value);
                let (k, d) = (self.expr(key), self.refexpr(d));
                format!("(match ({}).get(&{}) {{ Some(__v) => __v.clone(), None => rt::die(\"خطأ [X006]: المفتاح غير موجود. (السطر {})\".to_string()) }})", d, k, ln)
            }
            B::Remove => {
                let (x, c) = (&args[0].value, &args[1].value);
                let xs = self.expr(x);
                let q = self.lval(c);
                if let RTy::Dict(..) = self.ty(c) {
                    format!("{{ let __k = {}; if !{}.remove(&__k) {{ rt::die(\"خطأ [X006]: المفتاح غير موجود. (السطر {})\".to_string()) }} }}", xs, q, ln)
                } else {
                    format!("{{ let __i = {}; let __k = ix({}.len(), &__i, {}); {}.remove(__k); }}", xs, q, ln, q)
                }
            }
            B::Index if matches!(self.ty(pos[0]), RTy::Dict(..)) => {
                let (d, k) = (self.refexpr(pos[0]), self.expr(pos[1]));
                format!("(match ({}).get(&{}) {{ Some(__v) => __v.clone(), None => rt::die(\"خطأ [X006]: المفتاح غير موجود. (السطر {})\".to_string()) }})", d, k, ln)
            }
            B::Put if matches!(self.ty(pos[1]), RTy::Dict(..)) => {
                let v = self.expr(pos[0]);
                let q = self.lval(pos[1]);
                let k = self.expr(pos[2]);
                format!("{{ let __v = {}; let __k = {}; {}.set(__k, __v); }}", v, k, q)
            }
            B::Index => self.index_emit(pos[0], pos[1], e, ln),
            B::Put => {
                let v = self.expr(pos[0]);
                let q = self.lval(pos[1]);
                let i = self.expr(pos[2]);
                format!("{{ let __v = {}; let __i = {}; let __k = ix({}.len(), &__i, {}); {}[__k] = __v; }}", v, i, q, ln, q)
            }
        }
    }
}

fn mixed_cmp(op: BinOp, cmp: &str, flipped: bool) -> String {
    use BinOp::*;
    // cmp = ترتيب (الصحيح مقابل العشري)؛ إن انعكست الأطراف فاتجاه المقارنة ينعكس
    let op = if flipped {
        match op {
            Lt => Gt,
            LtEq => GtEq,
            Gt => Lt,
            GtEq => LtEq,
            o => o,
        }
    } else {
        op
    };
    match op {
        Eq => format!("{} == Some(Ordering::Equal)", cmp),
        NotEq => format!("{} != Some(Ordering::Equal)", cmp),
        Lt => format!("{} == Some(Ordering::Less)", cmp),
        Gt => format!("{} == Some(Ordering::Greater)", cmp),
        LtEq => format!("matches!({}, Some(Ordering::Less | Ordering::Equal))", cmp),
        _ => format!("matches!({}, Some(Ordering::Greater | Ordering::Equal))", cmp),
    }
}

#[allow(dead_code)]
fn _unused() -> (&'static str, &'static str) {
    (INDEX_FN, PUT_HIDDEN)
}

fn mref(t: &RTy) -> &'static str {
    match t {
        RTy::Enm(e) if is_boxed(*e) => "&*__m",
        _ => "&__m",
    }
}

fn wrap_rc(eid: usize, s: String) -> String {
    if is_boxed(eid) { format!("std::rc::Rc::new({})", s) } else { s }
}
