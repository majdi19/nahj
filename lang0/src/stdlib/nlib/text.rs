//! Native `string` (حروف) and `json` (جيسون).
//!
//! JSON differences from Python, on purpose: `حول` keeps Arabic letters as they are (Python would write
//! `\uXXXX`), accepts a second number = indent, and also serialises a نهج struct as an object.
//! `اقرأ` gives `لا_شيء` for `null` (like the Python bridge), dicts keep key order.
//! Not native: `احفظ`/`حمل` (file objects), `ترميز`, the encoder/decoder classes.

use crate::seq::Dict;

use super::*;

fn printable() -> Value {
    Value::str("0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~ \t\n\r\x0b\x0c")
}

pub static STRING_TABLE: &[(&str, Item)] = &[
    ("ascii_letters", Item::K(|| Value::str("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"))),
    ("ascii_lowercase", Item::K(|| Value::str("abcdefghijklmnopqrstuvwxyz"))),
    ("ascii_uppercase", Item::K(|| Value::str("ABCDEFGHIJKLMNOPQRSTUVWXYZ"))),
    ("digits", Item::K(|| Value::str("0123456789"))),
    ("octdigits", Item::K(|| Value::str("01234567"))),
    ("hexdigits", Item::K(|| Value::str("0123456789abcdefABCDEF"))),
    ("punctuation", Item::K(|| Value::str("!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"))),
    ("printable", Item::K(printable)),
    ("whitespace", Item::K(|| Value::str(" \t\n\r\x0b\x0c"))),
    ("capwords", Item::F(capwords)),
];

pub static JSON_TABLE: &[(&str, Item)] = &[("dumps", Item::F(dumps)), ("loads", Item::F(loads))];

fn capwords(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let sep = a.get(1).map(text).transpose()?;
    let words: Vec<String> = match sep {
        Some(s) if !s.is_empty() => text(&a[0])?.split(s).map(cap).collect(),
        _ => text(&a[0])?.split_whitespace().map(cap).collect(),
    };
    Ok(Value::string(words.join(sep.filter(|s| !s.is_empty()).unwrap_or(" "))))
}

fn cap(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        // ASCII case only: full Unicode case tables cost ~15 KB of WASM and Arabic has no case
        Some(f) => std::iter::once(f.to_ascii_uppercase()).chain(c.map(|x| x.to_ascii_lowercase())).collect(),
        None => String::new(),
    }
}

// ---------------------------------------------------------------- dumps

fn dumps(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    let indent = match a.get(1) {
        None | Some(Value::Unit) => None,
        Some(v) => Some(int(v)?.clamp(0, 16) as usize),
    };
    let mut out = String::new();
    write_json(&a[0], indent, 0, &mut out)?;
    Ok(Value::string(out))
}

fn json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Python's `repr(float)` shape (`1.0`, `1e+16`, `1.5e-07`).
fn json_float(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let s = format!("{f:?}");
    match s.split_once('e') {
        Some((m, e)) => {
            let (sign, digits) = match e.strip_prefix('-') {
                Some(d) => ('-', d),
                None => ('+', e),
            };
            format!("{m}e{sign}{digits:0>2}")
        }
        None => s,
    }
}

fn nl(indent: Option<usize>, depth: usize, out: &mut String) {
    if let Some(n) = indent {
        out.push('\n');
        out.extend(std::iter::repeat(' ').take(n * depth));
    }
}

fn write_json(v: &Value, indent: Option<usize>, depth: usize, out: &mut String) -> Result<(), String> {
    // حد العمق كحد المحلل `loads`، كي لا يطفح المكدس مع قيمة متداخلة بعمق كبير
    if depth > 200 {
        return Err("القيمة متداخلة بعمق كبير جدًا (الحد 200 مستوى) فلا يمكن تحويلها إلى JSON".into());
    }
    let sep = if indent.is_some() { "," } else { ", " };
    match v {
        Value::Unit => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Big(b) => out.push_str(&crate::num::big_to_string(b)),
        Value::Float(f) => out.push_str(&json_float(*f)),
        Value::Str(s) => json_str(s, out),
        Value::List(l) => {
            if l.is_empty() {
                out.push_str("[]");
                return Ok(());
            }
            out.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    out.push_str(sep);
                }
                nl(indent, depth + 1, out);
                write_json(x, indent, depth + 1, out)?;
            }
            nl(indent, depth, out);
            out.push(']');
        }
        Value::Dict(d) => {
            if d.len() == 0 {
                out.push_str("{}");
                return Ok(());
            }
            out.push('{');
            for (i, (k, x)) in d.iter().enumerate() {
                if i > 0 {
                    out.push_str(sep);
                }
                nl(indent, depth + 1, out);
                let key = match k {
                    Key::Str(s) => s.to_string(),
                    Key::Int(i) => i.to_string(),
                    Key::Big(b) => crate::num::big_to_string(b),
                    Key::Bool(b) => (if *b { "true" } else { "false" }).to_string(),
                    #[cfg(not(plain_dict))]
                    Key::Gone(_) => String::new(),
                };
                json_str(&key, out);
                out.push_str(": ");
                write_json(x, indent, depth + 1, out)?;
            }
            nl(indent, depth, out);
            out.push('}');
        }
        Value::Struct(s) => {
            let d: Dict =
                s.ty.fields.iter().zip(&s.fields).map(|(f, x)| (Key::Str(f.name.as_str().into()), x.clone())).collect();
            write_json(&Value::Dict(std::rc::Rc::new(d)), indent, depth, out)?;
        }
        Value::Enum(e) if e.info.builtin && e.info.name == OPTION_TYPE => match e.payload.first() {
            Some(x) => write_json(x, indent, depth, out)?,
            None => out.push_str("null"),
        },
        o => return Err(format!("لا يمكن تحويل قيمة من نوع {} إلى JSON", o.type_name())),
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn to_json(v: &Value) -> Result<String, String> {
    let mut out = String::new();
    write_json(v, None, 0, &mut out)?;
    Ok(out)
}

/// The same with two-space indentation (what a file for people to read holds).
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn to_json_pretty(v: &Value) -> Result<String, String> {
    let mut out = String::new();
    write_json(v, Some(2), 0, &mut out)?;
    Ok(out)
}

// ---------------------------------------------------------------- loads

struct P<'a> {
    s: &'a [u8],
    i: usize,
    src: &'a str,
    none: Value,
}

impl P<'_> {
    fn err<T>(&self, what: &str) -> Result<T, String> {
        let before = &self.src[..self.i.min(self.src.len())];
        let line = before.matches('\n').count() + 1;
        let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
        Err(format!("نص جيسون غير صالح: {what} (سطر {line}، عمود {col})"))
    }

    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn lit(&mut self, word: &str, v: Value) -> Res {
        if self.src[self.i..].starts_with(word) {
            self.i += word.len();
            Ok(v)
        } else {
            self.err("النص الذي كتبته لا يمثل قيمة صحيحة يمكن قراءتها. اكتب القيمة بصيغة صحيحة: عددًا، أو نصًا بين علامتي اقتباس، أو true أو false أو null.")
        }
    }

    fn value(&mut self, depth: usize) -> Res {
        if depth > 200 {
            return self.err("القوائم أو القواميس داخل بعضها أكثر مما يسمح به النص. قلّل عدد المستويات أو بسّط البيانات.");
        }
        self.ws();
        let Some(&c) = self.s.get(self.i) else { return self.err("انتهى نص JSON قبل أن تكتمل القيمة المقروءة. أكمل النص بإغلاق كل علامة تنصيص وقوس فتحتها.") };
        match c {
            b'{' => {
                self.i += 1;
                let mut d = Dict::default();
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Value::Dict(std::rc::Rc::new(d)));
                }
                loop {
                    self.ws();
                    if self.s.get(self.i) != Some(&b'"') {
                        return self.err("يجب أن يكون المفتاح نصًا بين علامتي تنصيص");
                    }
                    let k = self.string()?;
                    self.ws();
                    if self.s.get(self.i) != Some(&b':') {
                        return self.err("ناقصة «:» بعد المفتاح");
                    }
                    self.i += 1;
                    let v = self.value(depth + 1)?;
                    d.insert(Key::Str(k.as_str().into()), v);
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Value::Dict(std::rc::Rc::new(d)));
                        }
                        _ => return self.err("النص ليس بصيغة JSON صحيحة: وجدنا رمزًا لا يناسب هنا، والمطلوب «,» أو «}». ضع الفاصلة اللاتينية «,» بين العناصر، أو أغلق الكائن بـ«}»."),
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Value::list(l));
                }
                loop {
                    l.push(self.value(depth + 1)?);
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Value::list(l));
                        }
                        _ => return self.err("النص ليس بصيغة JSON صحيحة: وجدنا رمزًا لا يناسب هنا، والمطلوب «,» أو «]». استعمل الفاصلة اللاتينية «,» لا العربية «،»، أو أغلق القائمة بـ«]»."),
                    }
                }
            }
            b'"' => Ok(Value::string(self.string()?)),
            b't' => self.lit("true", Value::Bool(true)),
            b'f' => self.lit("false", Value::Bool(false)),
            b'n' => {
                let n = self.none.clone();
                self.lit("null", n)
            }
            b'N' => self.lit("NaN", Value::Float(f64::NAN)),
            b'I' => self.lit("Infinity", Value::Float(f64::INFINITY)),
            b'-' if self.src[self.i..].starts_with("-Infinity") => self.lit("-Infinity", Value::Float(f64::NEG_INFINITY)),
            b'-' | b'0'..=b'9' => self.number(),
            _ => self.err("النص الذي كتبته لا يمثل قيمة صحيحة يمكن قراءتها. اكتب القيمة بصيغة صحيحة: عددًا، أو نصًا بين علامتي اقتباس، أو true أو false أو null."),
        }
    }

    fn number(&mut self) -> Res {
        let st = self.i;
        if self.s[self.i] == b'-' {
            self.i += 1;
        }
        let digits = |p: &mut Self| {
            let b = p.i;
            while p.s.get(p.i).map_or(false, |c| c.is_ascii_digit()) {
                p.i += 1;
            }
            p.i - b
        };
        if self.s.get(self.i) == Some(&b'0') {
            self.i += 1;
        } else if digits(self) == 0 {
            return self.err("هذا الرقم ليس مكتوبًا بصيغة JSON سليمة. اكتب الرقم بأرقام 0-9 فقط، مثل 12 أو 3.5، دون حروف أو فراغات.");
        }
        let mut float = false;
        if self.s.get(self.i) == Some(&b'.') && self.s.get(self.i + 1).map_or(false, |c| c.is_ascii_digit()) {
            self.i += 1;
            digits(self);
            float = true;
        }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) {
            let save = self.i;
            self.i += 1;
            if matches!(self.s.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if digits(self) == 0 {
                self.i = save;
            } else {
                float = true;
            }
        }
        let t = &self.src[st..self.i];
        if !float {
            if let Some(v) = crate::num::parse_int(t) {
                return Ok(v);
            }
        }
        match t.parse::<f64>() {
            Ok(f) => Ok(Value::Float(f)),
            Err(_) => self.err("هذا الرقم ليس مكتوبًا بصيغة JSON سليمة. اكتب الرقم بأرقام 0-9 فقط، مثل 12 أو 3.5، دون حروف أو فراغات."),
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let h = self.src.get(self.i..self.i + 4).and_then(|h| u32::from_str_radix(h, 16).ok());
        match h {
            Some(v) => {
                self.i += 4;
                Ok(v)
            }
            None => self.err("رمز \\u غير صحيح"),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.src[self.i..].chars().next() else { return self.err("لم يُغلق النص بعلامة تنصيص") };
            self.i += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => {
                    let Some(e) = self.src[self.i..].chars().next() else { return self.err("انتهى النص المقروء قبل أن يكتمل. تأكد أن النص كامل وغير مقطوع.") };
                    self.i += e.len_utf8();
                    match e {
                        '"' | '\\' | '/' => out.push(e),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'b' => out.push('\u{8}'),
                        'f' => out.push('\u{c}'),
                        'u' => {
                            let mut u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) && self.src[self.i..].starts_with("\\u") {
                                let save = self.i;
                                self.i += 2;
                                let lo = self.hex4()?;
                                if (0xDC00..0xE000).contains(&lo) {
                                    u = 0x10000 + ((u - 0xD800) << 10) + (lo - 0xDC00);
                                } else {
                                    self.i = save;
                                }
                            }
                            out.push(char::from_u32(u).unwrap_or('\u{FFFD}'));
                        }
                        _ => return self.err("كتبتَ بعد علامة \\ حرفًا لا يُعدّ هروبًا صحيحًا في JSON. اكتب \\n للسطر الجديد، أو \\t للجدولة، أو \\\\ للعلامة \\ نفسها."),
                    }
                }
                c if (c as u32) < 0x20 => return self.err("في النص سطر جديد أو حرف غير مرئي لا يجوز كتابته مباشرة. احذف الحرف، أو اكتب \\n إن أردت سطرًا جديدًا."),
                c => out.push(c),
            }
        }
    }
}

fn loads(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 1)?;
    from_json(it.make_none(), text(&a[0])?)
}

/// JSON text as a value (`none` is what `null` becomes).
pub(super) fn from_json(none: Value, src: &str) -> Res {
    let mut p = P { s: src.as_bytes(), i: 0, src, none };
    let v = p.value(0)?;
    p.ws();
    if p.i != p.s.len() {
        return p.err("بقي نص زائد بعد نهاية القيمة. احذف النص الزائد بعد القيمة.");
    }
    Ok(v)
}
