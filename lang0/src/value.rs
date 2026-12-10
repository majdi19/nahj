//! Runtime values of the interpreter (owner: interpreter lane).
//!
//! Value semantics: every container payload sits behind an `Rc` and is mutated with
//! `Rc::make_mut` (copy-on-write), so assignment / argument passing / capture are O(1)
//! and can never be observed by another holder.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use num_bigint::BigInt;

use crate::ast::{Expr, FnDef, Ident, TypeExpr};
use crate::config;
use crate::seq::{Dict, List, TextBuf};
use crate::interp::{Interp, Ctl, Var};
use crate::span::Span;

pub const RESULT_TYPE: &str = w!(type.result);
pub const OPTION_TYPE: &str = w!(type.option);
pub const ERROR_TYPE: &str = w!(type.error);

#[derive(Clone)]
pub struct Binding {
    pub value: Value,
    pub mutable: bool,
}

/// Top-level names of one file (the main program or an imported module).
pub type Globals = Rc<RefCell<crate::smap::SMap<Binding>>>;

pub fn new_globals() -> Globals {
    Rc::new(RefCell::new(crate::smap::SMap::new()))
}

/// Evaluated arguments of a call: positional ones and prepositional ones (`مع`، `إلى`...).
#[derive(Clone, Default)]
pub struct Args {
    pub pos: Vec<Value>,
    pub preps: Vec<(String, Value)>,
}

impl Args {
    pub fn prep(&self, name: &str) -> Option<&Value> {
        self.preps.iter().find(|(n, _)| n == name).map(|(_, v)| v)
    }
}

pub type BuiltinImpl = fn(&mut Interp<'_>, Args, Span) -> Result<Value, Ctl>;

pub struct BuiltinFn {
    pub name: &'static str,
    pub f: BuiltinImpl,
}

#[derive(Clone)]
pub enum Value {
    Unit,
    Bool(bool),
    Int(i64),
    /// An integer that does not fit in an `i64`. Never built directly: only `Value::from_big` makes one (it narrows).
    Big(Rc<BigInt>),
    Float(f64),
    Str(Text),
    List(Rc<List>),
    Dict(Rc<Dict>),
    /// A buffer of page 09 (`احجز`): fixed size, elements of one exact width, a value like a list (copy on write).
    Buf(Rc<Buf>),
    Struct(Rc<StructVal>),
    Enum(Rc<EnumVal>),
    Func(Rc<Closure>),
    Builtin(&'static BuiltinFn),
    Module(Rc<ModuleVal>),
    /// A user struct type used as a constructor: `طالب(...)`.
    TypeCtor(Rc<TypeInfo>),
    /// An enum type: `شكل.دائرة(٢)`.
    EnumType(Rc<EnumInfo>),
    /// A variant that carries a payload, used as a constructor.
    EnumCtor(Rc<EnumInfo>, usize),
    /// An opaque Python object (feature `python`): a shared reference, never copied.
    #[cfg(feature = "python")]
    Python(Rc<pyo3::Py<pyo3::PyAny>>),
}

/// The payload of `Value::Buf`. `w` = log2 of the element size in bytes, +4 when signed (the index of `stdlib::mem::width_name`);
/// `BUF_FREED` marks what `حرّر` leaves in the variable. All the operations are in `stdlib/mem.rs`.
#[derive(Clone, PartialEq, Eq)]
pub struct Buf {
    pub w: u8,
    pub data: Vec<u8>,
}
pub const BUF_FREED: u8 = 8;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Int(i64),
    Big(Rc<BigInt>),
    Str(Text),
    Bool(bool),
    /// A removed entry of a `seq::Dict` (the number only keeps tombstones apart). Never a key of a program.
    #[cfg(not(plain_dict))]
    Gone(u32),
}

impl Key {
    pub fn from_value(v: &Value) -> Option<Key> {
        match v {
            Value::Int(i) => Some(Key::Int(*i)),
            Value::Big(b) => Some(Key::Big(b.clone())),
            Value::Str(s) => Some(Key::Str(s.clone())),
            Value::Bool(b) => Some(Key::Bool(*b)),
            _ => None,
        }
    }
    pub fn to_value(&self) -> Value {
        match self {
            Key::Int(i) => Value::Int(*i),
            Key::Big(b) => Value::from_big((**b).clone()),
            Key::Str(s) => Value::Str(s.clone()),
            Key::Bool(b) => Value::Bool(*b),
            #[cfg(not(plain_dict))]
            Key::Gone(_) => Value::Unit,
        }
    }
}

/// The text of a `Value::Str`: shared and copied on write like every value, and it grows in place while nobody else
/// holds it. That is what makes joining in a loop (`ن = ن + "س"`) linear: see `Text::push_str` and its two callers
/// (`Interp::exec_assign`, the VM's `AddLocal` / `AddGlobal`).
#[derive(Clone)]
pub struct Text(Rc<TextBuf>);

impl Text {
    /// Appends in place when this is the only holder (amortised constant time per character); copies first otherwise.
    pub fn push_str(&mut self, s: &str) {
        Rc::make_mut(&mut self.0).push_str(s);
    }
    /// Number of grapheme clusters (`طول`), and cluster `k` of them (`عنصر`): see `seq::TextBuf`.
    pub fn count(&self) -> usize {
        self.0.count()
    }
    pub fn nth(&self, k: usize) -> &str {
        self.0.nth(k)
    }
}

impl std::ops::Deref for Text {
    type Target = str;
    fn deref(&self) -> &str {
        self.0.as_str()
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Text(Rc::new(TextBuf::new(s.to_string())))
    }
}

impl From<String> for Text {
    fn from(s: String) -> Text {
        Text(Rc::new(TextBuf::new(s)))
    }
}

impl PartialEq for Text {
    fn eq(&self, o: &Text) -> bool {
        **self == **o
    }
}

impl Eq for Text {}

impl std::hash::Hash for Text {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        (**self).hash(h)
    }
}

impl PartialOrd for Text {
    fn partial_cmp(&self, o: &Text) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl Ord for Text {
    fn cmp(&self, o: &Text) -> std::cmp::Ordering {
        (**self).cmp(&**o)
    }
}

impl std::fmt::Display for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&**self, f)
    }
}

#[derive(Clone)]
pub struct StructVal {
    pub ty: Rc<TypeInfo>,
    pub fields: Vec<Value>,
}

#[derive(Clone)]
pub struct EnumVal {
    pub info: Rc<EnumInfo>,
    pub idx: usize,
    pub payload: Vec<Value>,
}

pub struct FieldInfo {
    pub name: String,
    pub ty: Option<TypeExpr>,
    pub default: Option<Expr>,
}

pub struct MethodInfo {
    pub mutating: bool,
    pub closure: Rc<Closure>,
}

pub struct TypeInfo {
    pub name: String,
    pub fields: Vec<FieldInfo>,
    pub methods: HashMap<String, MethodInfo>,
    pub globals: Globals,
    /// A required method nobody wrote: such a type is only for `مثل`.
    pub missing: Option<String>,
}

pub struct VariantInfo {
    pub name: String,
    pub fields: Vec<FieldInfo>,
}

pub struct EnumInfo {
    pub name: String,
    pub variants: Vec<VariantInfo>,
    pub builtin: bool,
}

pub struct LambdaDef {
    pub params: Vec<Ident>,
    pub body: Expr,
    /// Names used in the body that are not parameters (candidates for capture by value).
    pub free: Vec<String>,
}

pub enum ClosureKind {
    Def(Rc<FnDef>),
    Lambda(Rc<LambdaDef>),
}

pub struct Closure {
    pub name: String,
    /// Name of the implicit receiver for methods (`الطالب`).
    pub recv: Option<String>,
    pub kind: ClosureKind,
    /// Locals of the defining scope, copied when the function was defined.
    pub captures: RefCell<Rc<Vec<Var>>>,
    pub globals: Globals,
    /// Bytecode chunk of the body when the VM made this closure (0 = none: the tree interpreter runs the AST).
    pub vm_chunk: u32,
}

pub struct ModuleVal {
    pub name: String,
    pub members: crate::smap::SMap<Value>,
}

impl ModuleVal {
    pub fn get(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.members.get(name) {
            return Some(v.clone());
        }
        let f = fold_name(name);
        self.members.iter().find(|(k, _)| fold_name(k) == f).map(|(_, v)| v.clone())
    }

    /// `NAME x ...` where NAME is a module that has a function of its own name (the pack `توافيق` with the function `توافيق`):
    /// the name is bound to the module after its members, so the call goes to that function.
    pub fn own_callable(&self) -> Option<Value> {
        self.get(&self.name).filter(|v| matches!(v, Value::Func(_) | Value::Builtin(_) | Value::TypeCtor(_) | Value::EnumCtor(..)))
    }
}

/// Folds spelling variants (hamza forms, alef maqsura, ta marbuta) so stdlib lookups are forgiving.
pub fn fold_name(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            c => c,
        })
        .collect()
}

impl Value {
    pub fn str(s: &str) -> Value {
        Value::Str(Text::from(s))
    }
    pub fn string(s: String) -> Value {
        Value::Str(Text::from(s))
    }
    /// THE constructor of big integers: narrows to `Int` whenever the value fits in an `i64`, which keeps equality and
    /// dictionary keys right. Nobody builds `Value::Big` by hand.
    pub fn from_big(b: BigInt) -> Value {
        match i64::try_from(&b) {
            Ok(i) => Value::Int(i),
            Err(_) => Value::Big(Rc::new(b)),
        }
    }
    pub fn list(v: Vec<Value>) -> Value {
        Value::List(Rc::new(v.into()))
    }

    /// The value of a condition (`إذا`, `طالما`, `و`, `أو`, `ليس`): `صح` / `خطأ`, and the whole numbers 1 and 0 that stand for
    /// them. Every other value is not a condition (X018); printing and equality are not affected.
    #[inline]
    pub fn truth(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            Value::Int(n @ (0 | 1)) => Some(*n == 1),
            _ => None,
        }
    }

    /// Arabic type name used in messages and by `نوع_القيمة`.
    pub fn type_name(&self) -> String {
        match self {
            Value::Unit => w!(type.unit).into(),
            Value::Bool(_) => w!(type.bool).into(),
            Value::Int(_) | Value::Big(_) => w!(type.int).into(),
            Value::Float(_) => w!(type.float).into(),
            Value::Str(_) => w!(type.text).into(),
            Value::List(_) => w!(type.list).into(),
            Value::Dict(_) => w!(type.dict).into(),
            Value::Buf(_) => "مخزن".into(),
            Value::Struct(s) => s.ty.name.clone(),
            Value::Enum(e) => e.info.name.clone(),
            Value::Func(_) | Value::Builtin(_) | Value::EnumCtor(..) => w!(type.func).into(),
            Value::Module(_) => "وحدة".into(),
            Value::TypeCtor(_) => "نوع".into(),
            Value::EnumType(_) => "تعداد".into(),
            #[cfg(feature = "python")]
            Value::Python(_) => "كائن_بايثون".into(),
        }
    }

    pub fn is_num(&self) -> bool {
        matches!(self, Value::Int(_) | Value::Big(_) | Value::Float(_))
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", display_quoted(self))
    }
}

impl PartialEq for Value {
    fn eq(&self, other: &Value) -> bool {
        values_eq(self, other)
    }
}

// ---------------------------------------------------------------- display

pub fn fmt_float(f: f64) -> String {
    if f.is_nan() {
        return "غير_رقم".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "∞".into() } else { "-∞".into() };
    }
    let s = if f.fract() == 0.0 { format!("{:.1}", f) } else { shortest_like_python(f) };
    config::digits(&s, config::DEFAULT_DIGITS)
}

/// The shortest round-trip digits. Rust and Python agree except when the exact value sits exactly halfway between two
/// shortest candidates (9007199254740993 / 10 = ...099.25 is `.2` in Python, `.3` in Rust): Python takes the even digit.
fn shortest_like_python(f: f64) -> String {
    let plain = format!("{}", f); // always fixed notation: `-123.456`, `0.001`
    // a tie needs a short exact decimal expansion, so a double with bits far below 2^-20 can never be one
    if (f * 1048576.0).fract() != 0.0 {
        return plain;
    }
    let Some(dot) = plain.find('.') else { return plain };
    let (head, frac) = (&plain[..dot], &plain[dot + 1..]);
    let last = match frac.as_bytes().last() {
        Some(d) if d % 2 == 1 => *d,
        _ => return plain,
    };
    // Rust rounds a tie up, so the exact value is `...(last - 1)5000...` when this is one
    let stem = &frac[..frac.len() - 1];
    let even = (last - 1) as char;
    let exact = format!("{:.*}", frac.len() + 20, f);
    let want = format!("{head}.{stem}{even}5");
    if !exact.starts_with(&want) || !exact[want.len()..].bytes().all(|c| c == b'0') {
        return plain;
    }
    let cand = format!("{head}.{stem}{even}");
    match cand.parse::<f64>() {
        Ok(v) if v == f => cand,
        _ => plain,
    }
}

pub fn fmt_int(i: i64) -> String {
    config::digits(&i.to_string(), config::DEFAULT_DIGITS)
}

/// `نص(x)` / `اطبع`: strings raw.
pub fn display(v: &Value) -> String {
    let mut s = String::new();
    fmt_value(v, false, &mut s);
    s
}

/// Inside collections: strings quoted.
pub fn display_quoted(v: &Value) -> String {
    let mut s = String::new();
    fmt_value(v, true, &mut s);
    s
}

const SEP: &str = "، ";

/// `له` for masculine names, `لها` for feminine ones (ending in ة / ى / اء).
fn has_word(name: &str) -> &'static str {
    if name.ends_with('ة') || name.ends_with('ى') || name.ends_with("اء") {
        concat!(" ", wa!(kw.has), " ")
    } else {
        concat!(" ", w!(kw.has), " ")
    }
}

fn fmt_fields(infos: &[FieldInfo], vals: &[Value], intro: &str, out: &mut String) {
    for (i, (fi, x)) in infos.iter().zip(vals.iter()).enumerate() {
        out.push_str(if i == 0 { intro } else { concat!(" ", w!(kw.and), " ") });
        out.push_str(&fi.name);
        out.push(' ');
        fmt_value(x, true, out);
    }
}

pub fn fmt_value(v: &Value, quoted: bool, out: &mut String) {
    match v {
        Value::Unit => out.push_str(w!(type.unit)),
        Value::Bool(b) => out.push_str(if *b { w!(kw.true) } else { w!(kw.false) }),
        Value::Int(i) => out.push_str(&fmt_int(*i)),
        Value::Big(b) => out.push_str(&config::digits(&crate::num::big_to_string(b), config::DEFAULT_DIGITS)),
        Value::Float(f) => out.push_str(&fmt_float(*f)),
        Value::Str(s) => {
            if quoted {
                out.push('"');
                out.push_str(s);
                out.push('"');
            } else {
                out.push_str(s);
            }
        }
        Value::List(l) => {
            out.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    out.push_str(SEP);
                }
                fmt_value(x, true, out);
            }
            out.push(']');
        }
        Value::Dict(d) => {
            out.push('{');
            for (i, (k, x)) in d.iter().enumerate() {
                if i > 0 {
                    out.push_str(SEP);
                }
                fmt_value(&k.to_value(), true, out);
                out.push_str(": ");
                fmt_value(x, true, out);
            }
            out.push('}');
        }
        Value::Buf(b) => crate::stdlib::mem::fmt_buf(b, out),
        Value::Struct(s) => {
            if s.ty.name == ERROR_TYPE {
                if let Some(m) = s.fields.first() {
                    fmt_value(m, false, out);
                    return;
                }
            }
            out.push_str(&s.ty.name);
            fmt_fields(&s.ty.fields, &s.fields, has_word(&s.ty.name), out);
        }
        Value::Enum(e) => {
            let var = &e.info.variants[e.idx];
            if e.info.builtin && e.payload.is_empty() {
                out.push_str(&var.name.replace('_', " "));
                return;
            }
            out.push_str(&var.name);
            if e.info.builtin {
                // `نجاح 5`, `فشل "..."`, `بعض 3`
                if let Some(x) = e.payload.first() {
                    out.push(' ');
                    match x {
                        Value::Struct(s) if s.ty.name == ERROR_TYPE && !s.fields.is_empty() => {
                            fmt_value(&s.fields[0], true, out)
                        }
                        _ => fmt_value(x, true, out),
                    }
                }
                return;
            }
            fmt_fields(&var.fields, &e.payload, has_word(&var.name), out);
        }
        Value::Func(c) => {
            if c.name.is_empty() {
                out.push_str("<دالة>");
            } else {
                out.push_str(&format!("<دالة {}>", c.name));
            }
        }
        Value::Builtin(b) => out.push_str(&format!("<دالة {}>", b.name)),
        Value::Module(m) => out.push_str(&format!("<وحدة {}>", m.name)),
        Value::TypeCtor(t) => out.push_str(&format!("<نوع {}>", t.name)),
        Value::EnumType(e) => out.push_str(&format!("<تعداد {}>", e.name)),
        Value::EnumCtor(e, i) => out.push_str(&format!("<دالة {}>", e.variants[*i].name)),
        #[cfg(feature = "python")]
        Value::Python(o) => out.push_str(&crate::stdlib::python::describe(o)),
    }
}

// ---------------------------------------------------------------- equality / ordering

pub fn values_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Unit, Value::Unit) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Big(x), Value::Big(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        // exact: an integer equals a float only when they are the same number (2^53 + 1 is not 2^53 as a float)
        (Value::Int(_) | Value::Big(_), Value::Float(_)) | (Value::Float(_), Value::Int(_) | Value::Big(_)) => {
            crate::num::cmp_numbers(a, b) == Some(std::cmp::Ordering::Equal)
        }
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            Rc::ptr_eq(x, y) || (x.len() == y.len() && x.iter().zip(y.iter()).all(|(p, q)| values_eq(p, q)))
        }
        (Value::Dict(x), Value::Dict(y)) => {
            Rc::ptr_eq(x, y)
                || (x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map_or(false, |w| values_eq(v, w))))
        }
        (Value::Buf(x), Value::Buf(y)) => x == y,
        (Value::Struct(x), Value::Struct(y)) => {
            x.ty.name == y.ty.name
                && x.fields.len() == y.fields.len()
                && x.fields.iter().zip(y.fields.iter()).all(|(p, q)| values_eq(p, q))
        }
        (Value::Enum(x), Value::Enum(y)) => {
            x.info.name == y.info.name
                && x.idx == y.idx
                && x.payload.len() == y.payload.len()
                && x.payload.iter().zip(y.payload.iter()).all(|(p, q)| values_eq(p, q))
        }
        (Value::Func(x), Value::Func(y)) => Rc::ptr_eq(x, y),
        (Value::Builtin(x), Value::Builtin(y)) => std::ptr::eq(*x, *y),
        (Value::Module(x), Value::Module(y)) => Rc::ptr_eq(x, y),
        (Value::TypeCtor(x), Value::TypeCtor(y)) => Rc::ptr_eq(x, y),
        (Value::EnumType(x), Value::EnumType(y)) => Rc::ptr_eq(x, y),
        (Value::EnumCtor(x, i), Value::EnumCtor(y, j)) => Rc::ptr_eq(x, y) && i == j,
        #[cfg(feature = "python")]
        (Value::Python(x), Value::Python(y)) => crate::stdlib::python::same_object(x, y),
        _ => false,
    }
}

/// Ordering for `<`, `>`, `رتّب`, `أكبر`...: numbers, strings, lists (lexicographic).
/// `None` = the two values can't be compared.
pub fn compare_values(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering;
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Int(_) | Value::Big(_) | Value::Float(_), Value::Int(_) | Value::Big(_) | Value::Float(_)) => crate::num::cmp_numbers(a, b),
        (Value::Str(x), Value::Str(y)) => Some(x.cmp(y)),
        (Value::List(x), Value::List(y)) => {
            for (p, q) in x.iter().zip(y.iter()) {
                match compare_values(p, q)? {
                    Ordering::Equal => {}
                    o => return Some(o),
                }
            }
            Some(x.len().cmp(&y.len()))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------- builtin enums / error type

pub fn type_expr(name: &str) -> TypeExpr {
    TypeExpr { name: Ident { name: name.to_string(), span: Span::default() }, args: vec![], span: Span::default() }
}

fn plain_field(name: &str) -> FieldInfo {
    FieldInfo { name: name.to_string(), ty: None, default: None }
}

pub fn make_result_info() -> Rc<EnumInfo> {
    Rc::new(EnumInfo {
        name: RESULT_TYPE.into(),
        variants: vec![
            VariantInfo { name: w!(kw.success).into(), fields: vec![plain_field("قيمة")] },
            VariantInfo { name: w!(kw.fail).into(), fields: vec![plain_field("سبب")] },
        ],
        builtin: true,
    })
}

pub fn make_option_info() -> Rc<EnumInfo> {
    Rc::new(EnumInfo {
        name: OPTION_TYPE.into(),
        variants: vec![
            VariantInfo { name: w!(variant.some).into(), fields: vec![plain_field("قيمة")] },
            VariantInfo { name: w!(variant.none).into(), fields: vec![] },
        ],
        builtin: true,
    })
}

pub fn make_error_info() -> Rc<TypeInfo> {
    Rc::new(TypeInfo { missing: None,
        name: ERROR_TYPE.into(),
        fields: vec![plain_field("الرسالة")],
        methods: HashMap::new(),
        globals: new_globals(),
    })
}

#[cfg(test)]
mod fmt_tests {
    use super::*;

    #[test]
    fn float_ties_follow_python() {
        assert_eq!(fmt_float(900719925474099.25).replace('٫', "."), "900719925474099.2");
        assert_eq!(fmt_float(0.5).replace('٫', "."), "0.5");
        assert_eq!(fmt_float(0.1).replace('٫', "."), "0.1");
        assert_eq!(fmt_float(-2.5).replace('٫', "."), "-2.5");
    }
}
