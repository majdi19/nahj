//! `استخدم لوحة` where a drawing surface reads the commands (cargo feature `lawha`: the editor's game surface and the
//! published page). Same names and call shapes as the pack `حزم/لوحة` (which every other engine uses and which prints
//! `@` lines), but no text is built or parsed per shape: each call appends a record of numbers, and the page takes
//! the whole frame at once (`draw_len` / `draw_ptr` / `draw_strings`).
//!
//! Record: `[op, line, a, b, c, d, e, colour, text]`; `line` = newlines the program had printed before the call, so the
//! page keeps the order when a program mixes these calls with its own `@` lines; `colour` and `text` index the strings.
//! The pen (colour, line width) is reset by `clear`, which runs before every run and every session line (a frame).

use std::cell::RefCell;

use super::bad_arg;
use crate::diag::Diagnostic;
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub const MODULE: &str = "لوحة";

/// One more than the page accepts, so that it can tell the program drew too much; nothing is kept past it.
const MAX_RECORDS: usize = 20001;
pub const RECORD: usize = 9;

const CLEAR: u8 = 0;
const RECT: u8 = 1;
const CIRCLE: u8 = 2;
const LINE: u8 = 3;
const TEXT: u8 = 4;

const WHITE: &str = "#ffffff";
const WIDTH: f64 = 2.0;

struct Canvas {
    nums: Vec<f64>,
    strings: Vec<String>,
    lines: u32,
    pen: String,
    width: f64,
}

thread_local! {
    static CANVAS: RefCell<Canvas> = RefCell::new(Canvas {
        nums: Vec::new(), strings: Vec::new(), lines: 0, pen: WHITE.to_string(), width: WIDTH,
    });
}

impl Canvas {
    fn intern(&mut self, s: &str) -> f64 {
        // only the first strings are shared (the colours of a frame): a hash map costs the publish wasm several KB
        if let Some(i) = self.strings.iter().take(64).position(|x| x == s) {
            return i as f64;
        }
        self.strings.push(s.to_string());
        (self.strings.len() - 1) as f64
    }

    fn push(&mut self, op: u8, n: [f64; 5], colour: Option<&str>, text: Option<&str>) {
        if self.nums.len() >= MAX_RECORDS * RECORD {
            return;
        }
        let pen = std::mem::take(&mut self.pen);
        let c = self.intern(colour.unwrap_or(&pen));
        self.pen = pen;
        let t = text.map_or(-1.0, |t| self.intern(t));
        let line = f64::from(self.lines);
        self.nums.extend_from_slice(&[f64::from(op), line, n[0], n[1], n[2], n[3], n[4], c, t]);
    }
}

/// A new frame: nothing drawn, the pen back to its start.
pub fn clear() {
    CANVAS.with(|c| {
        let mut c = c.borrow_mut();
        c.nums.clear();
        c.strings.clear();
        c.lines = 0;
        c.pen = WHITE.to_string();
        c.width = WIDTH;
    });
}

/// The program printed these bytes (counted to keep `@` lines and calls in order).
pub fn printed(bytes: &[u8]) {
    let n = bytes.iter().filter(|b| **b == b'\n').count() as u32;
    if n > 0 {
        CANVAS.with(|c| c.borrow_mut().lines += n);
    }
}

/// The frame so far: (records, strings).
pub fn take() -> (Vec<f64>, Vec<String>) {
    CANVAS.with(|c| {
        let c = c.borrow();
        (c.nums.clone(), c.strings.clone())
    })
}

#[cfg(target_arch = "wasm32")]
mod exports {
    use super::CANVAS;

    /// The number of `f64` in the frame's records.
    #[no_mangle]
    pub extern "C" fn draw_len() -> u32 {
        CANVAS.with(|c| c.borrow().nums.len() as u32)
    }

    /// Where they are in the wasm memory (valid until the next run or session line).
    #[no_mangle]
    pub extern "C" fn draw_ptr() -> *const f64 {
        CANVAS.with(|c| c.borrow().nums.as_ptr())
    }

    /// The colours and texts the records point to: a packed JSON array of strings.
    #[no_mangle]
    pub extern "C" fn draw_strings() -> *mut u8 {
        let mut j = String::from("[");
        CANVAS.with(|c| {
            for (i, s) in c.borrow().strings.iter().enumerate() {
                if i > 0 {
                    j.push(',');
                }
                crate::json::json_str(s, &mut j);
            }
        });
        j.push(']');
        crate::wasm::pack(&j)
    }
}

// ---------------------------------------------------------------- arguments

fn usage(name: &str, positional: bool, preps: &[&str], span: Span) -> crate::interp::Ctl {
    let mut shape = name.to_string();
    if positional {
        shape.push_str(" قيمة");
    }
    for p in preps {
        shape.push_str(&format!(" {p} قيمة"));
    }
    Diagnostic::error("X008", span, format!("«{name}» استُدعيت بصيغة خاطئة.")).with_help(format!("الصيغة: {shape}")).into()
}

/// The values in the order of the signature: the first one (when `positional`), then each preposition; a preposition
/// written twice takes its values in the order they were written.
fn args<'a>(name: &str, a: &'a Args, positional: bool, preps: &[&str], span: Span) -> R<Vec<&'a Value>> {
    let first = usize::from(positional);
    if a.pos.len() != first || a.preps.len() != preps.len() {
        return Err(usage(name, positional, preps, span));
    }
    let mut out: Vec<&Value> = a.pos.iter().collect();
    for (i, p) in preps.iter().enumerate() {
        let nth = preps[..i].iter().filter(|q| *q == p).count();
        match a.preps.iter().filter(|(n, _)| n == p).nth(nth) {
            Some((_, v)) => out.push(v),
            None => return Err(usage(name, positional, preps, span)),
        }
    }
    Ok(out)
}

fn number(name: &str, v: &Value, span: Span) -> R<f64> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Float(f) if f.is_finite() => Ok(*f),
        other => Err(bad_arg(name, span, other, "رقم")),
    }
}

fn refuse(message: String, span: Span) -> crate::interp::Ctl {
    Diagnostic::error("X002", span, message).into()
}

fn is_colour(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.bytes().skip(1).all(|b| b.is_ascii_hexdigit())
}

fn colour<'a>(name: &str, v: &'a Value, span: Span) -> R<&'a str> {
    match v {
        Value::Str(s) if is_colour(s) => Ok(s),
        other => Err(refuse(format!("«{name}»: اللون «{}» يجب أن يكون مثل #ff8800", display(other)), span)),
    }
}

// ---------------------------------------------------------------- the functions

const CLEAR_NAME: &str = "امسح_اللوحة";
const PEN_NAME: &str = "قلم";
const WIDTH_NAME: &str = "سماكة";
const CIRCLE_NAME: &str = "دائرة";
const LINE_NAME: &str = "خط";
const RECT_NAME: &str = "مستطيل";
const TEXT_NAME: &str = "كلام";
const COLOUR_NAME: &str = "لون";
const MIX_NAME: &str = "مزيج";

fn f_clear(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(CLEAR_NAME, &a, true, &[], span)?;
    let col = colour(CLEAR_NAME, v[0], span)?;
    CANVAS.with(|c| c.borrow_mut().push(CLEAR, [0.0; 5], Some(col), None));
    Ok(Value::Unit)
}

fn f_pen(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(PEN_NAME, &a, true, &[], span)?;
    let col = colour(PEN_NAME, v[0], span)?.to_string();
    CANVAS.with(|c| c.borrow_mut().pen = col);
    Ok(Value::Unit)
}

fn f_width(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(WIDTH_NAME, &a, true, &[], span)?;
    let w = number(WIDTH_NAME, v[0], span)?;
    if w < 0.0 {
        return Err(refuse(format!("«{WIDTH_NAME}» يجب أن تكون صفرًا أو أكثر."), span));
    }
    CANVAS.with(|c| c.borrow_mut().width = w);
    Ok(Value::Unit)
}

fn f_circle(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(CIRCLE_NAME, &a, true, &[wn!(kw.with), wn!(kw.on)], span)?;
    let n = |i: usize| number(CIRCLE_NAME, v[i], span);
    let (x, y, r) = (n(0)?, n(1)?, n(2)?);
    if r < 0.0 {
        return Err(refuse(format!("«{CIRCLE_NAME}»: نصف القطر يجب أن يكون صفرًا أو أكثر."), span));
    }
    CANVAS.with(|c| c.borrow_mut().push(CIRCLE, [x, y, r, 0.0, 0.0], None, None));
    Ok(Value::Unit)
}

fn f_line(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(LINE_NAME, &a, false, &[wn!(kw.from), wn!(kw.with), wn!(kw.to), wn!(kw.with)], span)?;
    let n = |i: usize| number(LINE_NAME, v[i], span);
    let (x1, y1, x2, y2) = (n(0)?, n(1)?, n(2)?, n(3)?);
    CANVAS.with(|c| {
        let mut c = c.borrow_mut();
        let w = c.width;
        c.push(LINE, [x1, y1, x2, y2, w], None, None);
    });
    Ok(Value::Unit)
}

fn f_rect(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(RECT_NAME, &a, true, &[wn!(kw.with), wn!(kw.on), wn!(kw.in)], span)?;
    let n = |i: usize| number(RECT_NAME, v[i], span);
    let (x, y, w, h) = (n(0)?, n(1)?, n(2)?, n(3)?);
    CANVAS.with(|c| c.borrow_mut().push(RECT, [x, y, w, h, 0.0], None, None));
    Ok(Value::Unit)
}

fn f_text(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(TEXT_NAME, &a, true, &[wn!(kw.with), wn!(kw.with), wn!(kw.on)], span)?;
    let n = |i: usize| number(TEXT_NAME, v[i], span);
    let (x, y, size) = (n(1)?, n(2)?, n(3)?);
    if size <= 0.0 {
        return Err(refuse(format!("«{TEXT_NAME}»: حجم الخط يجب أن يكون أكبر من صفر."), span));
    }
    let text = display(v[0]);
    CANVAS.with(|c| c.borrow_mut().push(TEXT, [x, y, size, 0.0, 0.0], None, Some(&text)));
    Ok(Value::Unit)
}

fn f_colour(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(COLOUR_NAME, &a, true, &[], span)?;
    colour(COLOUR_NAME, v[0], span)?;
    Ok(v[0].clone())
}

fn f_mix(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let v = args(MIX_NAME, &a, true, &[wn!(kw.with), wn!(kw.on)], span)?;
    let mut out = String::from("#");
    for x in v {
        let q = number(MIX_NAME, x, span)?.round();
        if !(0.0..=255.0).contains(&q) {
            return Err(refuse(format!("قيم «{MIX_NAME}» من 0 إلى 255."), span));
        }
        out.push_str(&format!("{:02x}", q as u8));
    }
    Ok(Value::string(out))
}

pub static FNS: &[BuiltinFn] = &[
    BuiltinFn { name: CLEAR_NAME, f: f_clear },
    BuiltinFn { name: PEN_NAME, f: f_pen },
    BuiltinFn { name: WIDTH_NAME, f: f_width },
    BuiltinFn { name: CIRCLE_NAME, f: f_circle },
    BuiltinFn { name: LINE_NAME, f: f_line },
    BuiltinFn { name: RECT_NAME, f: f_rect },
    BuiltinFn { name: TEXT_NAME, f: f_text },
    BuiltinFn { name: COLOUR_NAME, f: f_colour },
    BuiltinFn { name: MIX_NAME, f: f_mix },
];

/// The same values as the constants of the pack.
pub const COLOURS: [(&str, &str); 14] = [
    ("أحمر", "#e63946"),
    ("أخضر", "#2a9d4f"),
    ("أزرق", "#1d6fe0"),
    ("أصفر", "#ffe14d"),
    ("ذهبي", "#ffd166"),
    ("برتقالي", "#ff9e00"),
    ("بنفسجي", "#8e44ec"),
    ("وردي", "#ff6fae"),
    ("سماوي", "#4cc9f0"),
    ("بني", "#8b5a2b"),
    ("أبيض", "#ffffff"),
    ("أسود", "#000000"),
    ("رمادي", "#8a8f98"),
    ("كحلي", "#151b3d"),
];
