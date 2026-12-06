//! Module `رياضيات`.

use super::{bad_arg, sig};
use crate::diag::Diagnostic;
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub static MATH_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(fn.sqrt), f: m_sqrt },
    BuiltinFn { name: w!(lib.math.sin), f: m_sin },
    BuiltinFn { name: w!(lib.math.cos), f: m_cos },
    BuiltinFn { name: w!(lib.math.tan), f: m_tan },
    BuiltinFn { name: w!(lib.math.ln), f: m_ln },
    BuiltinFn { name: w!(lib.math.log10), f: m_log10 },
    BuiltinFn { name: w!(lib.math.floor), f: m_floor },
    BuiltinFn { name: w!(lib.math.ceil), f: m_ceil },
    BuiltinFn { name: w!(lib.math.random), f: m_random },
];

fn num(it: &Interp<'_>, fname: &str, a: &Args, span: Span) -> R<f64> {
    sig(fname, a, (1, 1), &[], span)?;
    match &a.pos[0] {
        v @ (Value::Int(_) | Value::Big(_)) => crate::num::value_to_f64(v).map_err(|e| it.num_err(e, span).into()),
        Value::Float(f) => Ok(*f),
        other => Err(bad_arg(fname, span, other, "رقم")),
    }
}

fn m_sqrt(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    if matches!(args.pos.first(), Some(Value::Big(b)) if b.sign() == num_bigint::Sign::Minus) {
        return Err(Diagnostic::error("X002", span, "لا جذر تربيعي لعدد سالب.")
            .with_help(concat!("«", w!(fn.sqrt), "» تقبل صفرًا أو عددًا موجبًا. افحص العدد أولًا هكذا ", w!(kw.if), " س >= ٠: ..."))
            .into());
    }
    let x = num(it, w!(fn.sqrt), &args, span)?;
    if x < 0.0 {
        return Err(Diagnostic::error("X002", span, "لا جذر تربيعي لعدد سالب.")
            .with_help(concat!("«", w!(fn.sqrt), "» تقبل صفرًا أو عددًا موجبًا. افحص العدد أولًا هكذا ", w!(kw.if), " س >= ٠: ..."))
            .into());
    }
    Ok(Value::Float(x.sqrt()))
}

fn m_sin(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    Ok(Value::Float(num(it, w!(lib.math.sin), &args, span)?.sin()))
}

fn m_cos(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    Ok(Value::Float(num(it, w!(lib.math.cos), &args, span)?.cos()))
}

fn m_tan(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    Ok(Value::Float(num(it, w!(lib.math.tan), &args, span)?.tan()))
}

fn log_arg(it: &Interp<'_>, fname: &str, args: &Args, span: Span) -> R<f64> {
    if negative_int(args) {
        return Err(Diagnostic::error("X002", span, "يتطلب اللوغاريتم عددًا أكبر من صفر.")
            .with_help(concat!("افحص العدد أولًا هكذا ", w!(kw.if), " س > ٠: ..."))
            .into());
    }
    let x = num(it, fname, args, span)?;
    if x <= 0.0 {
        return Err(Diagnostic::error("X002", span, "يتطلب اللوغاريتم عددًا أكبر من صفر.")
            .with_help(concat!("افحص العدد أولًا هكذا ", w!(kw.if), " س > ٠: ..."))
            .into());
    }
    Ok(x)
}

fn m_ln(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    Ok(Value::Float(log_arg(it, w!(lib.math.ln), &args, span)?.ln()))
}

fn m_log10(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    Ok(Value::Float(log_arg(it, w!(lib.math.log10), &args, span)?.log10()))
}

fn to_int(it: &Interp<'_>, f: f64, span: Span) -> R<Value> {
    crate::num::float_to_int(f).ok_or_else(|| it.x004(span).into())
}

/// An integer is its own floor / ceiling, exactly (never through a float).
fn int_itself(args: &Args) -> Option<Value> {
    match args.pos.first() {
        Some(v @ (Value::Int(_) | Value::Big(_))) if args.pos.len() == 1 => Some(v.clone()),
        _ => None,
    }
}

/// Domain check that must come before any float conversion: a negative integer has no square root / logarithm, even a huge one.
fn negative_int(args: &Args) -> bool {
    matches!(args.pos.first(), Some(Value::Int(i)) if *i <= 0) || matches!(args.pos.first(), Some(Value::Big(b)) if b.sign() == num_bigint::Sign::Minus)
}

fn m_floor(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    if let Some(v) = int_itself(&args) {
        return Ok(v);
    }
    let x = num(it, w!(lib.math.floor), &args, span)?;
    to_int(it, x.floor(), span)
}

fn m_ceil(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    if let Some(v) = int_itself(&args) {
        return Ok(v);
    }
    let x = num(it, w!(lib.math.ceil), &args, span)?;
    to_int(it, x.ceil(), span)
}

fn m_random(it: &mut Interp<'_>, args: Args, span: Span) -> R<Value> {
    sig(w!(lib.math.random), &args, (0, 0), &[(wn!(kw.from), true), (wn!(kw.to), true)], span)?;
    let (lo, hi) = (args.prep(wn!(kw.from)).cloned().unwrap_or(Value::Unit), args.prep(wn!(kw.to)).cloned().unwrap_or(Value::Unit));
    let (Value::Int(a), Value::Int(b)) = (&lo, &hi) else {
        let bad = if matches!(lo, Value::Int(_)) { &hi } else { &lo };
        return Err(bad_arg(w!(lib.math.random), span, bad, "رقمين صحيحين"));
    };
    if a > b {
        return Err(Diagnostic::error("X008", span, concat!("بـ«", w!(lib.math.random), "» يجب أن يكون العدد الأول أصغر من الثاني أو مساويًا له."))
            .with_help(concat!("اكتب: ", w!(lib.math.random), " ", w!(kw.from), " 1 ", w!(kw.to), " 6"))
            .into());
    }
    let range = (*b as i128 - *a as i128 + 1) as u128;
    let r = it.next_random() as u128 % range;
    Ok(Value::Int((*a as i128 + r as i128) as i64))
}
