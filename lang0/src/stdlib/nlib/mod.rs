//! Native (pure Rust) versions of the Arabic names of Python libraries: no Python, same names as
//! `pylib/*.txt`, works in the default build and in WASM. `استخدم إحصاء` finds the module here first;
//! only names this table lacks fall back to Python (feature `python`).
//!
//! Tables are keyed by the Python attribute of the pylib entry (`sqrt`, `mean`, `path.join`), so the
//! Arabic layer stays in the data files and this code never repeats an Arabic name.

use crate::interp::Interp;
use crate::value::*;

mod date;
mod math;
mod os;
mod random;
mod stats;
mod text;
mod time;

#[cfg(not(target_arch = "wasm32"))]
/// `value` as JSON text (what `json.dumps` writes), for the web server.
pub(crate) fn to_json(v: &Value) -> Result<String, String> {
    text::to_json(v)
}

#[cfg(not(target_arch = "wasm32"))]
/// `value` as indented JSON text, for files that people read.
pub(crate) fn to_json_pretty(v: &Value) -> Result<String, String> {
    text::to_json_pretty(v)
}

#[cfg(not(target_arch = "wasm32"))]
/// JSON text as a value (`none` is what `null` becomes).
pub(crate) fn from_json(none: Value, src: &str) -> Result<Value, String> {
    text::from_json(none, src)
}

/// A native function: positional arguments in, a value or an Arabic error text out.
pub type NFn = fn(&mut Interp<'_>, &[Value]) -> Result<Value, String>;

#[derive(Clone, Copy)]
pub enum Item {
    F(NFn),
    /// A constant (computed on use).
    K(fn() -> Value),
}

/// Native Python-library modules, by Python import path.
pub fn lookup(py_path: &str, attr: &str) -> Option<Item> {
    let t: &[(&str, Item)] = table(py_path)?;
    t.iter().find(|(n, _)| *n == attr).map(|(_, i)| *i)
}

pub fn has_module(py_path: &str) -> bool {
    table(py_path).is_some()
}

/// Python attributes this module implements natively (for tests and docs).
pub fn names(py_path: &str) -> Vec<&'static str> {
    table(py_path).map(|t| t.iter().map(|(n, _)| *n).collect()).unwrap_or_default()
}

fn table(py_path: &str) -> Option<&'static [(&'static str, Item)]> {
    Some(match py_path {
        "math" => math::TABLE,
        "statistics" => stats::TABLE,
        "random" => random::TABLE,
        "time" => time::TABLE,
        "datetime" => date::TABLE,
        "string" => text::STRING_TABLE,
        "json" => text::JSON_TABLE,
        "os" => os::OS_TABLE,
        "pathlib" => os::PATHLIB_TABLE,
        _ => return None,
    })
}

// ---------------------------------------------------------------- argument helpers

pub(crate) type Res = Result<Value, String>;

pub(crate) fn arity(a: &[Value], lo: usize, hi: usize) -> Result<(), String> {
    if a.len() < lo || a.len() > hi {
        return Err(if lo == hi {
            format!("عدد القيم التي أعطيتها لهذه الدالة غير صحيح: تحتاج {}، وأعطيتها {}.", fmt_int(lo as i64), fmt_int(a.len() as i64))
        } else {
            format!("عدد القيم التي أعطيتها لهذه الدالة غير صحيح: تحتاج من {} إلى {}، وأعطيتها {}.", fmt_int(lo as i64), fmt_int(hi as i64), fmt_int(a.len() as i64))
        });
    }
    Ok(())
}

pub(crate) fn num(v: &Value) -> Result<f64, String> {
    match v {
        Value::Int(i) => Ok(*i as f64),
        Value::Big(_) => crate::num::value_to_f64(v).map_err(|_| overflow()),
        Value::Float(f) => Ok(*f),
        Value::Bool(b) => Ok(*b as i64 as f64),
        o => Err(format!("هنا مكان يحتاج عددًا، لكن القيمة التي أعطيتها من نوع {}. أعطِ عددًا بدل هذه القيمة، أو حوّلها بكلمة «{}».", o.type_name(), w!(type.float))),
    }
}

pub(crate) fn int(v: &Value) -> Result<i64, String> {
    match v {
        Value::Int(i) => Ok(*i),
        // a count / position / digit: a big integer is a clear error, never a truncated value (X026: the native library rejects it)
        Value::Big(_) => Err("العدد الصحيح الذي كتبته أكبر مما يقبله هذا الموضع. اكتب عددًا أصغر.".to_string()),
        Value::Bool(b) => Ok(*b as i64),
        o => Err(format!("هنا مكان يحتاج عددًا صحيحًا، لكن القيمة التي أعطيتها من نوع {}. أعطِ عددًا صحيحًا بدون كسر، أو حوّل القيمة بكلمة «{}».", o.type_name(), w!(type.int))),
    }
}

pub(crate) fn text(v: &Value) -> Result<&str, String> {
    match v {
        Value::Str(s) => Ok(s),
        o => Err(format!("هنا مطلوب نص، لكن القيمة التي وصلت من نوع {}. مرّر نصًا بين علامتي اقتباس بدل هذه القيمة.", o.type_name())),
    }
}

pub(crate) fn list(v: &Value) -> Result<&[Value], String> {
    match v {
        Value::List(l) => Ok(l),
        o => Err(format!("هنا مطلوبة قائمة، لكن القيمة التي وصلت من نوع {}. مرّر قائمة بدل هذه القيمة.", o.type_name())),
    }
}

pub(crate) fn fl(f: f64) -> Res {
    Ok(Value::Float(f))
}

pub(crate) fn is_int_like(v: &Value) -> bool {
    matches!(v, Value::Int(_) | Value::Bool(_) | Value::Big(_))
}

/// The message that `x026_native` turns into X004 (the result is beyond the allowed size).
pub const OVERFLOW_MSG: &str = "النتيجة كبيرة جدًا، فوق الحد المسموح";

pub(crate) fn overflow() -> String {
    OVERFLOW_MSG.to_string()
}

/// Integer arithmetic on values through the one shared implementation (`num::int_arith`); too big = the overflow message.
pub(crate) fn iop(op: crate::num::IntOp, a: &Value, b: &Value) -> Res {
    crate::num::int_arith(op, a, b).map_err(|_| overflow())
}

/// An integer or a bool (as 0 / 1) as an integer value.
pub(crate) fn int_value(v: &Value) -> Res {
    match v {
        Value::Int(_) | Value::Big(_) => Ok(v.clone()),
        Value::Bool(b) => Ok(Value::Int(*b as i64)),
        o => Err(format!("هنا مكان يحتاج عددًا صحيحًا، لكن القيمة التي أعطيتها من نوع {}. أعطِ عددًا صحيحًا بدون كسر، أو حوّل القيمة بكلمة «{}».", o.type_name(), w!(type.int))),
    }
}

/// An integer argument of any size (bool counts as 0/1).
pub(crate) fn big(v: &Value) -> Result<num_bigint::BigInt, String> {
    match v {
        Value::Int(i) => Ok(num_bigint::BigInt::from(*i)),
        Value::Big(b) => Ok((**b).clone()),
        Value::Bool(b) => Ok(num_bigint::BigInt::from(*b as i64)),
        o => Err(format!("هنا مكان يحتاج عددًا صحيحًا، لكن القيمة التي أعطيتها من نوع {}. أعطِ عددًا صحيحًا بدون كسر، أو حوّل القيمة بكلمة «{}».", o.type_name(), w!(type.int))),
    }
}

pub(crate) fn float_to_int(f: f64) -> Result<Value, String> {
    if f.is_nan() {
        return Err("لا يمكن تحويل «غير رقم» إلى عدد صحيح".into());
    }
    crate::num::float_to_int(f).ok_or_else(overflow)
}

/// Builds a built-in struct value (used for dates).
pub(crate) fn make_struct(ty: &std::rc::Rc<TypeInfo>, fields: Vec<Value>) -> Value {
    Value::Struct(std::rc::Rc::new(StructVal { ty: ty.clone(), fields }))
}

pub(crate) fn struct_type(name: &str, fields: &[&str]) -> std::rc::Rc<TypeInfo> {
    std::rc::Rc::new(TypeInfo { missing: None,
        name: name.to_string(),
        fields: fields.iter().map(|f| FieldInfo { name: f.to_string(), ty: None, default: None }).collect(),
        methods: std::collections::HashMap::new(),
        globals: new_globals(),
    })
}
