//! Simulated Arduino vocabulary for the normal interpreter (spike).
//!
//! The same programs that `codegen::arduino` turns into firmware also run on the PC:
//! every board call prints what the board would do (`المنفذ 2 شغّال`) and the
//! `كل لحظة` block runs a fixed number of rounds (default 3, `LANG0_LOOP_N` or `--لحظات N`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{bad_arg, int_of, sig};
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

/// Rounds of `كل لحظة` in the simulator (0 = not set, use the env var / default).
static LOOP_ROUNDS: AtomicUsize = AtomicUsize::new(0);
pub const DEFAULT_LOOP_ROUNDS: usize = 3;

pub fn set_loop_rounds(n: usize) {
    LOOP_ROUNDS.store(n, Ordering::Relaxed);
}

pub fn loop_rounds() -> usize {
    let n = LOOP_ROUNDS.load(Ordering::Relaxed);
    if n > 0 {
        return n;
    }
    std::env::var("LANG0_LOOP_N").ok().and_then(|s| s.trim().parse().ok()).filter(|n| *n > 0).unwrap_or(DEFAULT_LOOP_ROUNDS)
}

thread_local! {
    /// Last level written to each pin (for `اقرأ من`).
    static PINS: RefCell<HashMap<i64, i64>> = RefCell::new(HashMap::new());
}

pub static ARDUINO_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.arduino.set), f: a_set_mode },
    BuiltinFn { name: w!(lib.arduino.on), f: a_on },
    BuiltinFn { name: w!(lib.arduino.off), f: a_off },
    BuiltinFn { name: w!(lib.arduino.wait), f: a_wait },
    BuiltinFn { name: w!(lib.arduino.read), f: a_read },
    BuiltinFn { name: w!(lib.arduino.analog), f: a_analog },
    BuiltinFn { name: w!(lib.arduino.output), f: a_mode_word },
    BuiltinFn { name: w!(lib.arduino.input), f: a_mode_word },
    BuiltinFn { name: w!(lib.arduino.pullup), f: a_mode_word },
    BuiltinFn { name: "%كل_لحظة", f: a_every_moment },
    BuiltinFn { name: w!(lib.arduino.counter), f: a_counter },
    BuiltinFn { name: w!(lib.danger.read), f: a_needs_danger },
    BuiltinFn { name: w!(lib.danger.write), f: a_needs_danger },
];

// ---------------------------------------------------------------- page 09: the counters and the registers of `استخدم خطر`

pub const COUNTER: &str = w!(lib.arduino.counter);
/// `عدّاد "مللي"`, `عدّاد "مايكرو"` (= the first x 1000)
pub const COUNTER_UNITS: [&str; 2] = [w!(ctx.milli), w!(ctx.micro)];
pub const REG_READ: &str = w!(lib.danger.read);
pub const REG_WRITE: &str = w!(lib.danger.write);
pub const DANGER: &str = w!(mod.danger);

/// The members of `استخدم خطر`: the same two names as the global ones, which only say that the line is missing.
pub static DANGER_FNS: &[BuiltinFn] = &[BuiltinFn { name: REG_READ, f: a_reg_read }, BuiltinFn { name: REG_WRITE, f: a_reg_write }];

/// `--محاكاة`: a fake register space that prints every access (off: a register access on the computer is an error).
static SIMULATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_simulate(on: bool) {
    SIMULATE.store(on, Ordering::Relaxed);
}

thread_local! {
    /// The simulated clock: the sum of every `انتظر`, in milliseconds.
    static CLOCK: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
    static REGS: RefCell<HashMap<i64, Value>> = RefCell::new(HashMap::new());
}

/// A value `استخدم خطر` binds: never exported from the module that imported it.
pub fn is_danger(v: &Value) -> bool {
    match v {
        Value::Builtin(b) => DANGER_FNS.iter().any(|d| std::ptr::eq(d, *b)),
        Value::Module(m) => m.name == DANGER,
        _ => false,
    }
}

fn a_counter(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(COUNTER, &a, (1, 1), &[], span)?;
    let unit = match &a.pos[0] {
        Value::Str(s) => COUNTER_UNITS.iter().position(|u| crate::lexer::normalize_ident(u) == crate::lexer::normalize_ident(s)),
        _ => None,
    };
    match unit {
        Some(u) => Ok(Value::Int(CLOCK.with(|c| c.get()).saturating_mul([1, 1000][u]))),
        None => Err(bad_arg(COUNTER, span, &a.pos[0], concat!("اسم العدّاد: \"", w!(ctx.milli), "\" أو \"", w!(ctx.micro), "\""))),
    }
}

fn a_needs_danger(_it: &mut Interp<'_>, _a: Args, span: Span) -> R<Value> {
    Err(crate::diag::Diagnostic::error("X025", span, concat!("القراءة والكتابة بالعناوين من مكتبة «", w!(mod.danger), "»، ولم تستوردها في هذا الملف."))
        .with_help(concat!("اكتب في أول الملف ", w!(kw.use), " ", w!(mod.danger), " (يلزم هذا السطر في كل ملف يستعمل العناوين، ولو كتبته وحدة مستوردة)."))
        .into())
}

/// `اقرأ_عنوان ع مع "ط32"`, after `استخدم خطر`.
fn a_reg_read(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    a_reg(it, a, span, false)
}

/// `اكتب_عنوان ق في ع مع "ط32"`, after `استخدم خطر`.
fn a_reg_write(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    a_reg(it, a, span, true)
}

fn a_reg(it: &mut Interp<'_>, a: Args, span: Span, write: bool) -> R<Value> {
    let name = if write { REG_WRITE } else { REG_READ };
    if write {
        sig(name, &a, (1, 1), &[(wn!(kw.in), true), (wn!(kw.with), true)], span)?;
    } else {
        sig(name, &a, (1, 1), &[(wn!(kw.with), true)], span)?;
    }
    let w = super::mem::width_of(name, a.prep(wn!(kw.with)), span)?;
    let addr = match if write { a.prep(wn!(kw.in)) } else { a.pos.first() } {
        Some(Value::Int(i)) if *i >= 0 => *i,
        Some(o) => return Err(bad_arg(name, span, o, "عنوان (عدد صحيح غير سالب)")),
        None => unreachable!(),
    };
    if !SIMULATE.load(Ordering::Relaxed) {
        return Err(crate::diag::Diagnostic::error("X030", span, format!("مكتبة «{DANGER}» غير متاحة على الكمبيوتر. تستعمل «{name}» عتاد المتحكّم، ولا توجد مسجّلات هنا."))
            .with_help("حوّل البرنامج للوحة بأمر «أردوينو»، أو جرّبه بمسجّلات وهمية مع --محاكاة")
            .into());
    }
    let wn = super::mem::width_name(w);
    if write {
        let v = &a.pos[0];
        if !super::mem::fits(v, w) {
            return Err(if crate::num::is_int(v) { super::mem::x027(span, v, w).into() } else { bad_arg(name, span, v, "رقم صحيح") });
        }
        REGS.with(|r| r.borrow_mut().insert(addr, v.clone()));
        say(it, format!("مسجّل 0x{addr:X} ← {} ({wn})", display(v)));
        return Ok(Value::Unit);
    }
    let v = REGS.with(|r| r.borrow().get(&addr).cloned()).unwrap_or(Value::Int(0));
    let v = super::mem::from_low(super::mem::low64(&v), w);
    say(it, format!("مسجّل 0x{addr:X} → {} ({wn})", display(&v)));
    Ok(v)
}

fn say(it: &mut Interp<'_>, s: String) {
    let _ = it.io.out.write_all(s.as_bytes());
    let _ = it.io.out.write_all(b"\n");
}

fn pin(fname: &str, a: &Args, span: Span) -> R<i64> {
    int_of(fname, &a.pos[0], span)
}

/// `مخرج` / `مدخل` / `مدخل_مرفوع` are only words; they evaluate to themselves.
fn a_mode_word(_it: &mut Interp<'_>, _a: Args, _span: Span) -> R<Value> {
    Ok(Value::Unit)
}

fn a_set_mode(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.arduino.set), &a, (1, 1), &[(wn!(kw.on), true)], span)?;
    let p = pin(w!(lib.arduino.set), &a, span)?;
    let mode = match a.prep(wn!(kw.on)) {
        Some(Value::Builtin(b)) if b.name == w!(lib.arduino.output) => "مخرج", // program output: not the word of the table
        Some(Value::Builtin(b)) if b.name == w!(lib.arduino.input) => "مدخل", // program output: not the word of the table
        Some(Value::Builtin(b)) if b.name == w!(lib.arduino.pullup) => "مدخل بمقاومة رفع",
        Some(other) => return Err(bad_arg(w!(lib.arduino.set), span, other, concat!(w!(lib.arduino.output), " أو ", w!(lib.arduino.input), " أو ", w!(lib.arduino.pullup)))),
        None => unreachable!(),
    };
    say(it, format!("المنفذ {} ← {mode}", fmt_int(p)));
    Ok(Value::Unit)
}

fn write_pin(it: &mut Interp<'_>, p: i64, level: i64) {
    PINS.with(|m| m.borrow_mut().insert(p, level));
    say(it, format!("المنفذ {} {}", fmt_int(p), if level == 1 { "شغّال" } else { "مطفأ" }));
}

fn a_on(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.arduino.on), &a, (1, 1), &[], span)?;
    let p = pin(w!(lib.arduino.on), &a, span)?;
    write_pin(it, p, 1);
    Ok(Value::Unit)
}

fn a_off(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.arduino.off), &a, (1, 1), &[], span)?;
    let p = pin(w!(lib.arduino.off), &a, span)?;
    write_pin(it, p, 0);
    Ok(Value::Unit)
}

fn a_wait(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.arduino.wait), &a, (1, 1), &[], span)?;
    let ms = int_of(w!(lib.arduino.wait), &a.pos[0], span)?;
    CLOCK.with(|c| c.set(c.get().saturating_add(ms.max(0))));
    say(it, format!("انتظار {} مللي ثانية", fmt_int(ms)));
    Ok(Value::Unit)
}

/// `اقرأ من 4` reads a pin; the files builtin `اقرأ "ملف.txt"` keeps working (no `من`).
fn a_read(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    if a.prep(wn!(kw.from)).is_none() {
        return super::files::f_read(it, a, span);
    }
    sig(w!(lib.arduino.read), &a, (0, 1), &[(wn!(kw.from), false)], span)?;
    let p = match (a.pos.first(), a.prep(wn!(kw.from))) {
        (Some(v), _) | (None, Some(v)) => int_of(w!(lib.arduino.read), v, span)?,
        (None, None) => unreachable!(),
    };
    Ok(Value::Int(PINS.with(|m| m.borrow().get(&p).copied().unwrap_or(0))))
}

fn a_analog(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.arduino.analog), &a, (0, 1), &[(wn!(kw.from), false)], span)?;
    let p = match (a.pos.first(), a.prep(wn!(kw.from))) {
        (Some(v), _) | (None, Some(v)) => int_of(w!(lib.arduino.analog), v, span)?,
        (None, None) => return Err(sig(w!(lib.arduino.analog), &a, (1, 1), &[(wn!(kw.from), true)], span).unwrap_err()),
    };
    // the simulator has no real sensor: a fixed, repeatable reading
    // الأعداد غير محدودة: ما فاض عن 64 بتًا يصير عددًا كبيرًا ولا يلتف
    Ok(match p.checked_mul(100) {
        Some(v) => Value::Int(v),
        None => Value::from_big(num_bigint::BigInt::from(p) * 100),
    })
}

fn a_every_moment(_it: &mut Interp<'_>, _a: Args, _span: Span) -> R<Value> {
    Ok(Value::list((1..=loop_rounds() as i64).map(Value::Int).collect()))
}
