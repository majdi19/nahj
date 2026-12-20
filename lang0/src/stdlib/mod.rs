//! Standard library v0.1 for the "نحو" syntax (see SYNTAX.md "Builtins").
//! Every builtin gets evaluated `Args`: positional values plus prepositional ones
//! (`مع`، `إلى`، `من`، `على`، `في`، `عند`، `عن`). Positions are 1-BASED.
//! Names are registered normalized, with a hamza/ta-marbuta-folded fallback.

pub mod arduino;
pub mod db;
pub mod files;
pub mod hash;
#[cfg(feature = "lawha")]
pub mod lawha;
pub mod math;
pub mod mem;
pub mod net;
pub mod nlib;
#[cfg(feature = "python")]
pub mod python;
#[cfg(not(target_arch = "wasm32"))]
pub mod server;
#[cfg(not(feature = "python"))]
pub mod pystub;
pub mod terminal;

use std::collections::HashMap;
use std::rc::Rc;

use crate::seq::{Dict, List};
use unicode_segmentation::UnicodeSegmentation;

use crate::diag::Diagnostic;
use crate::interp::{norm_index, Ctl, Interp, R};
use crate::config::Kw;
use crate::lexer::normalize_ident;
use crate::parser::bit;
use crate::span::Span;
use crate::value::*;

/// Name -> T with exact normalized lookup first, then a folded fallback.
pub struct NameMap<T> {
    exact: HashMap<String, T>,
    folded: HashMap<String, T>,
}

impl<T: Clone> NameMap<T> {
    pub fn new() -> Self {
        NameMap { exact: HashMap::new(), folded: HashMap::new() }
    }
    pub fn insert(&mut self, name: &str, t: T) {
        let n = normalize_ident(name);
        self.folded.insert(fold_name(&n), t.clone());
        self.exact.insert(n, t);
    }
    pub fn get(&self, name: &str) -> Option<T> {
        if let Some(t) = self.exact.get(name) {
            return Some(t.clone());
        }
        self.folded.get(&fold_name(name)).cloned()
    }
    pub fn names(&self) -> Vec<String> {
        self.exact.keys().filter(|k| !k.starts_with('%')).cloned().collect()
    }
}

impl<T: Clone> Default for NameMap<T> {
    fn default() -> Self {
        Self::new()
    }
}

macro_rules! b {
    ($n:expr, $f:ident) => {
        BuiltinFn { name: $n, f: $f }
    };
}

pub static GLOBAL_FNS: &[BuiltinFn] = &[
    b!(w!(fn.say), b_say),
    b!(w!(fn.print), b_say),
    b!(w!(fn.ask), b_ask),
    b!(w!(fn.ask_number), b_ask_number),
    b!(w!(fn.len), b_len),
    b!(w!(fn.count), b_len),
    b!(w!(fn.int), b_int),
    b!(w!(fn.float), b_float),
    b!(w!(fn.text), b_text),
    b!(w!(fn.sum), b_sum),
    b!(w!(fn.avg), b_avg),
    b!(w!(fn.max), b_max),
    b!(w!(fn.min), b_min),
    b!(w!(fn.abs), b_abs),
    b!(w!(fn.round), b_round),
    b!(w!(fn.first), b_first),
    b!(w!(fn.last), b_last),
    b!(w!(fn.item), b_item),
    b!(w!(fn.sorted), b_sorted),
    b!(w!(fn.reversed), b_reversed),
    b!(w!(fn.contains), b_contains),
    b!(w!(fn.map), b_map),
    b!(w!(fn.join), b_join),
    b!(w!(fn.append), b_needs_place),
    b!(w!(fn.remove), b_needs_place),
    b!(w!(fn.sort), b_needs_place),
    b!(w!(fn.reverse), b_needs_place),
    b!(w!(fn.put), b_needs_place),
    b!(w!(fn.value), b_value),
    b!(w!(fn.keys), b_keys),
    b!(w!(fn.values), b_values),
    b!(w!(fn.split), b_split),
    b!(w!(fn.lines), b_lines),
    b!(w!(fn.trim), b_trim),
    b!(w!(fn.replace), b_replace),
    b!(w!(fn.chars), b_chars),
    b!(w!(fn.starts), b_starts),
    b!(w!(fn.ends), b_ends),
    b!(w!(fn.succeeded), b_succeeded),
    b!(w!(fn.type_of), b_type_of),
    b!(w!(fn.ord), b_ord),
    b!(w!(fn.chr), b_chr),
    b!(w!(fn.upper), b_upper),
    b!(w!(fn.lower), b_lower),
    b!(w!(fn.slice), b_slice),
    b!("%مدى_شامل", b_range_incl),
    b!("%مدى_نازل", b_range_down),
    b!("%صفي", b_filter),
    b!("%عند_الفشل", b_fallback),
    b!("%مضروب", b_factorial),
    b!("%فهرس", b_index),
];

/// The names of `GLOBAL_FNS` (without the hidden `%` ones) plus `جذر`, for the parser (`مطلق -3`), from the word table. A separate
/// list on purpose: reading `GLOBAL_FNS` from the parser would link every built-in into builds that only parse (the web tools module).
pub use crate::words::GLOBAL_NAMES;

const FROM: u64 = bit(Kw::From);
const TO: u64 = bit(Kw::To);
const WITH: u64 = bit(Kw::With);
const ON: u64 = bit(Kw::On);
const AT: u64 = bit(Kw::At);
const IN: u64 = bit(Kw::In);

/// The prepositions of every built-in that takes one (the slots of the binding rule, `parser/binding.rs`). A test
/// holds it to what the built-ins accept (`sig`, and the place of a mutating one) and to `جدول_الجاهزة` of نهج بنهج.
pub static PREP_SLOTS: &[(&str, u64)] = &[
    (w!(fn.item), FROM),
    (w!(fn.slice), FROM | TO),
    (w!(fn.value), FROM),
    (w!(fn.round), TO),
    (w!(fn.contains), ON),
    (w!(fn.map), ON),
    (w!(fn.join), WITH),
    (w!(fn.starts), WITH),
    (w!(fn.ends), WITH),
    (w!(fn.split), AT),
    (w!(fn.replace), FROM | TO),
    (w!(fn.append), TO),
    (w!(fn.remove), FROM),
    (w!(fn.put), IN | AT),
    (w!(lib.math.random), FROM | TO),
    (w!(lib.files.write), IN),
    (w!(lib.files.append), IN),
    (w!(lib.files.write_bytes), IN),
    (w!(lib.arduino.set), ON),
    // `اقرأ من 4` reads a pin; without `من` it is the one of the files
    (w!(lib.arduino.read), FROM),
    (w!(lib.arduino.analog), FROM),
    (w!(lib.python.attr), FROM),
    (w!(lib.python.call), FROM | WITH),
];

/// The slots of the built-in `name` (any accepted spelling) as `parser::bit` masks; 0 when it takes no preposition or is
/// not one.
pub fn prep_slots(name: &str) -> u64 {
    let name = word_key(crate::words::canon(name));
    PREP_SLOTS.iter().find(|(w, _)| word_key(w) == name).map_or(0, |(_, p)| *p)
}

/// Is `name` (folded) a built-in of the global names?
pub fn is_global(name: &str) -> bool {
    let name = word_key(crate::words::canon(name));
    GLOBAL_NAMES.iter().any(|w| word_key(w) == name)
}

// a name as the lexer gives it has no marks; the tables' words do
fn word_key(w: &str) -> String {
    crate::value::fold_name(&normalize_ident(w))
}

pub fn register_globals() -> NameMap<&'static BuiltinFn> {
    let mut m = NameMap::new();
    for b in GLOBAL_FNS {
        m.insert(b.name, b);
    }
    // `x[k] = v`: «ضع» under its hidden name (its own name stays what messages show)
    if let Some(put) = GLOBAL_FNS.iter().find(|b| b.name == w!(fn.put)) {
        m.insert(crate::parser::PUT_HIDDEN, put);
    }
    for b in files::FILES_FNS {
        m.insert(b.name, b);
    }
    for b in arduino::ARDUINO_FNS {
        m.insert(b.name, b);
    }
    #[cfg(feature = "python")]
    for b in python::PYTHON_FNS {
        m.insert(b.name, b);
    }
    #[cfg(not(feature = "python"))]
    for b in pystub::PYTHON_STUBS {
        m.insert(b.name, b);
    }
    for b in math::MATH_FNS {
        if b.name == w!(fn.sqrt) || b.name == w!(lib.math.random) {
            m.insert(b.name, b);
        }
    }
    for (old, word, _) in crate::words::BUILTIN_ALIASES {
        if let Some(b) = m.get(&normalize_ident(word)).filter(|_| m.get(old).is_none()) {
            m.insert(old, b);
        }
    }
    m
}

fn module(name: &str, fns: &'static [BuiltinFn], consts: Vec<(&str, Value)>) -> Value {
    let mut members: crate::smap::SMap<Value> = crate::smap::SMap::new();
    for b in fns {
        members.insert(normalize_ident(b.name), Value::Builtin(b));
    }
    for (n, v) in consts {
        members.insert(normalize_ident(n), v);
    }
    add_aliases(&mut members);
    Value::Module(Rc::new(ModuleVal { name: name.to_string(), members }))
}

pub fn native_modules() -> crate::smap::SMap<Value> {
    let mut m = crate::smap::SMap::new();
    m.insert(normalize_ident(w!(mod.files)), module(w!(mod.files), files::FILES_FNS, vec![]));
    m.insert(normalize_ident(w!(mod.db)), module(w!(mod.db), db::DB_FNS, vec![]));
    #[cfg(not(target_arch = "wasm32"))]
    m.insert(normalize_ident(w!(mod.server)), module(w!(mod.server), server::SERVER_FNS, vec![]));
    m.insert(
        normalize_ident(w!(mod.math)),
        module(
            w!(mod.math),
            math::MATH_FNS,
            vec![(w!(lib.math.pi), Value::Float(std::f64::consts::PI)), (w!(lib.math.e), Value::Float(std::f64::consts::E))],
        ),
    );
    m.insert(normalize_ident(w!(mod.net)), module(w!(mod.net), net::NET_FNS, vec![]));
    m.insert(normalize_ident(hash::MODULE), module(hash::MODULE, hash::HASH_FNS, vec![]));
    #[cfg(feature = "lawha")]
    m.insert(
        normalize_ident(lawha::MODULE),
        module(lawha::MODULE, lawha::FNS, lawha::COLOURS.iter().map(|(n, c)| (*n, Value::string(c.to_string()))).collect()),
    );
    m.insert(normalize_ident(w!(mod.bits)), module(w!(mod.bits), mem::BITS_FNS, vec![]));
    m.insert(normalize_ident(w!(mod.memory)), module(w!(mod.memory), mem::MEM_FNS, vec![]));
    m.insert(normalize_ident(arduino::DANGER), module(arduino::DANGER, arduino::DANGER_FNS, vec![]));
    m.insert(normalize_ident(terminal::MODULE), module(terminal::MODULE, terminal::TERM_FNS, vec![]));
    add_aliases(&mut m);
    m
}

/// The other accepted spellings (`كلمات.txt`) of the names already in `m`.
fn add_aliases(m: &mut crate::smap::SMap<Value>) {
    for (old, word, _) in crate::words::BUILTIN_ALIASES {
        if let Some(v) = m.get(&normalize_ident(word)).filter(|_| m.get(old).is_none()).cloned() {
            m.insert(old.to_string(), v);
        }
    }
}

/// Mutating builtins: which argument is the place that is written back
/// ("" = the first positional argument, otherwise the preposition's argument).
pub fn mutating_place(name: &str) -> Option<&'static str> {
    match name {
        w!(fn.append) => Some(wn!(kw.to)),
        w!(fn.remove) => Some(wn!(kw.from)),
        w!(fn.sort) | w!(fn.reverse) | mem::FREE => Some(""),
        w!(fn.put) | crate::parser::PUT_HIDDEN => Some(wn!(kw.in)),
        _ => None,
    }
}

// ---------------------------------------------------------------- helpers

pub fn bad_arg(fname: &str, span: Span, v: &Value, expected: &str) -> Ctl {
    Diagnostic::error("X002", span, format!("«{fname}» تتطلب {expected}، والقيمة هنا من نوع {}.", v.type_name()))
        .with_help(format!("غيّر القيمة التي مرّرتها إلى «{fname}» لتكون {expected}."))
        .into()
}

/// Checks the shape of a call: number of positional args and the prepositions (name, required).
pub fn sig(fname: &str, a: &Args, pos: (usize, usize), preps: &[(&str, bool)], span: Span) -> R<()> {
    let n = a.pos.len();
    if n < pos.0 || n > pos.1 {
        let want = if pos.0 == pos.1 {
            format!("{} قيمة", fmt_int(pos.0 as i64))
        } else {
            format!("من {} إلى {} قيم", fmt_int(pos.0 as i64), fmt_int(pos.1 as i64))
        };
        return Err(Diagnostic::error("X008", span, format!("«{fname}» تحتاج {want}، لكنك أعطيتها {}.", fmt_int(n as i64)))
            .with_help(usage_hint(fname, pos, preps))
            .into());
    }
    for (i, (p, _)) in a.preps.iter().enumerate() {
        // unknown, or written twice (the second one would be lost; only `نادِ` takes several `مع`)
        let twice = fname != w!(lib.python.call) && a.preps[..i].iter().any(|(q, _)| q == p);
        if twice || !preps.iter().any(|(q, _)| q == p) {
            let what = if twice { " مرتين" } else { "" };
            return Err(Diagnostic::error("X008", span, format!("«{fname}» لا تقبل «{p}»{what}.")).with_help(usage_hint(fname, pos, preps)).into());
        }
    }
    for (p, req) in preps {
        if *req && a.prep(p).is_none() {
            return Err(Diagnostic::error("X008", span, format!("«{fname}» تتطلب «{p}» أيضًا.")).with_help(usage_hint(fname, pos, preps)).into());
        }
    }
    Ok(())
}

fn usage_hint(fname: &str, pos: (usize, usize), preps: &[(&str, bool)]) -> String {
    if fname == w!(fn.slice) {
        return concat!("الصيغة: ", w!(fn.slice), " ", w!(kw.from), " س ", w!(kw.from), " أ ", w!(kw.to), " ب").to_string();
    }
    let mut s = String::from("الصيغة: ");
    s.push_str(fname);
    if pos.1 > 0 {
        s.push_str(" قيمة");
    }
    for (p, req) in preps {
        if *req {
            s.push_str(&format!(" {p} قيمة"));
        } else {
            s.push_str(&format!(" [{p} قيمة]"));
        }
    }
    s
}

pub fn latin_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            '٫' => '.',
            '−' => '-',
            c => c,
        })
        .collect()
}

/// Text -> integer (`Int`, or `Big` beyond `i64`; up to the integer size limit).
pub fn parse_int_text(s: &str) -> Option<Value> {
    let t = latin_digits(s.trim());
    crate::num::parse_int(&t)
}

pub fn parse_float_text(s: &str) -> Option<f64> {
    let t = latin_digits(s.trim());
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '+' | '-')) || !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse::<f64>().ok().filter(|f| f.is_finite())
}

pub fn parse_number_text(s: &str) -> Option<Value> {
    if let Some(v) = parse_int_text(s) {
        return Some(v);
    }
    parse_float_text(s).map(Value::Float)
}

pub fn value_len(v: &Value) -> usize {
    match v {
        Value::Str(s) => s.count(),
        Value::List(l) => l.len(),
        Value::Dict(d) => d.len(),
        _ => 0,
    }
}

fn str_of<'x>(fname: &str, v: &'x Value, span: Span) -> R<&'x Text> {
    match v {
        Value::Str(s) => Ok(s),
        other => Err(bad_arg(fname, span, other, w!(type.text))),
    }
}

fn list_of<'x>(fname: &str, v: &'x Value, span: Span) -> R<&'x Rc<List>> {
    match v {
        Value::List(l) => Ok(l),
        other => Err(bad_arg(fname, span, other, w!(type.list))),
    }
}

fn int_of(fname: &str, v: &Value, span: Span) -> R<i64> {
    match v {
        Value::Int(i) => Ok(*i),
        // a position / count / digit count: a big integer is a clear error, never a truncated value
        Value::Big(_) if matches!(fname, w!(fn.item) | w!(fn.remove) | w!(fn.put)) => Err(crate::interp::big_position_diag(span, v).into()),
        Value::Big(_) => Err(crate::interp::small_int_diag(span, &format!("وسيط «{fname}»"), v).into()),
        other => Err(bad_arg(fname, span, other, "رقم صحيح")),
    }
}

// ---------------------------------------------------------------- output / input

fn b_say(it: &mut Interp<'_>, a: Args, _span: Span) -> R<Value> {
    let mut s = String::new();
    for (i, x) in a.pos.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        fmt_value(x, false, &mut s);
    }
    s.push('\n');
    let _ = it.io.out.write_all(s.as_bytes());
    Ok(Value::Unit)
}

/// Echo of the user's answers (for `اسأل`), so the output reads like a conversation (the editor turns it on).
/// 0 = off (default: the answer is not printed), 1 = print the answer + newline after the prompt,
/// 2 = same, with the answer wrapped in [`ECHO_OPEN`]/[`ECHO_CLOSE`] so a UI can colour it.
static ECHO_INPUT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub const ECHO_OPEN: char = '\u{E000}';
pub const ECHO_CLOSE: char = '\u{E001}';

/// Why the Python bridge is unavailable in a build without the `python` feature (selects the wording of X023):
/// 0 = browser / playground (the default), 1 = desktop `lang0.exe` and the optional component `lang0-python.exe` is not next to it,
/// 2 = the component is there but Python itself could not be loaded (not installed, or not on PATH).
static BRIDGE_HINT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn set_bridge_hint(h: u8) {
    BRIDGE_HINT.store(h, std::sync::atomic::Ordering::Relaxed);
}

pub fn bridge_hint() -> u8 {
    BRIDGE_HINT.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_echo_input(mode: u8) {
    ECHO_INPUT.store(mode, std::sync::atomic::Ordering::Relaxed);
}

/// Live protocol marker (`lang0 --live`): written to stdout right after the prompt of every `اسأل`, after the output was
/// flushed and before reading stdin. The editor reads it to know the program now waits for a human, and to pause its timer.
pub const ASK_MARK: char = '\u{E002}';
static ASK_MARKER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_ask_marker(on: bool) {
    ASK_MARKER.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn read_line(it: &mut Interp<'_>, prompt: Option<&Value>, span: Span) -> R<String> {
    if let Some(p) = prompt {
        let p = display(p);
        let _ = it.io.out.write_all(p.as_bytes());
    }
    if ASK_MARKER.load(std::sync::atomic::Ordering::Relaxed) {
        let mut b = [0u8; 4];
        let _ = it.io.out.write_all(ASK_MARK.encode_utf8(&mut b).as_bytes());
    }
    let _ = it.io.out.flush();
    let mut line = String::new();
    match it.io.input.read_line(&mut line) {
        Ok(0) | Err(_) => Err(it.x016(span).into()),
        Ok(_) => {
            while line.ends_with('\n') || line.ends_with('\r') {
                line.pop();
            }
            match ECHO_INPUT.load(std::sync::atomic::Ordering::Relaxed) {
                0 => {}
                1 => {
                    let _ = it.io.out.write_all(format!("{line}\n").as_bytes());
                }
                _ => {
                    let _ = it.io.out.write_all(format!("{ECHO_OPEN}{line}{ECHO_CLOSE}\n").as_bytes());
                }
            }
            Ok(line)
        }
    }
}

fn b_ask(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.ask), &a, (0, 1), &[], span)?;
    let line = read_line(it, a.pos.first(), span)?;
    match parse_number_text(&line).filter(|_| !extra_leading_zero(&line)) {
        Some(n) => Ok(n),
        None => {
            it.remember_answer(&line);
            Ok(Value::string(line))
        }
    }
}

/// `007`, `-007`, `00.5`, `0791234567` (decision 03): the integer part starts with a superfluous zero, so the answer of
/// `اسأل` stays text. `0`, `0.5` and `3.10` are numbers.
pub(crate) fn extra_leading_zero(s: &str) -> bool {
    let t = latin_digits(s.trim());
    let d = t.strip_prefix(['+', '-']).unwrap_or(&t).as_bytes();
    d.len() > 1 && d[0] == b'0' && d[1].is_ascii_digit()
}

fn b_ask_number(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.ask_number), &a, (0, 1), &[], span)?;
    loop {
        let line = read_line(it, a.pos.first(), span)?;
        if let Some(v) = parse_number_text(&line) {
            return Ok(v);
        }
        let _ = it.io.out.write_all("أدخل عددًا\n".as_bytes());
    }
}

// ---------------------------------------------------------------- numbers and conversions

fn b_len(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.count), &a, (1, 1), &[], span)?;
    if let Some(b) = mem::live(&a.pos[0], span)? {
        return Ok(Value::Int(b.len() as i64));
    }
    match &a.pos[0] {
        v @ (Value::Str(_) | Value::List(_) | Value::Dict(_)) => Ok(Value::Int(value_len(v) as i64)),
        other => Err(bad_arg(w!(fn.count), span, other, "نص أو قائمة أو قاموس")),
    }
}

fn b_int(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.int), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        v @ (Value::Int(_) | Value::Big(_)) => Ok(v.clone()),
        Value::Bool(b) => Ok(Value::Int(*b as i64)),
        Value::Float(f) => crate::num::float_to_int(*f).ok_or_else(|| Ctl::from(it.x004(span))),
        Value::Str(s) => Ok(match parse_int_text(s) {
            Some(v) => it.wrap_success(v),
            None => it.make_failure(&format!("«{s}» ليس عددًا صحيحًا")),
        }),
        other => Err(bad_arg(w!(fn.int), span, other, "رقم أو نص")),
    }
}

fn b_float(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.float), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        v @ (Value::Int(_) | Value::Big(_)) => crate::num::value_to_f64(v).map(Value::Float).map_err(|e| it.num_err(e, span)),
        Value::Float(f) => Ok(Value::Float(*f)),
        Value::Str(s) => Ok(match parse_float_text(s) {
            Some(f) => it.wrap_success(Value::Float(f)),
            None => it.make_failure(&format!("«{s}» ليس عددًا")),
        }),
        other => Err(bad_arg(w!(fn.float), span, other, "رقم أو نص")),
    }
}

fn b_text(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.text), &a, (1, 1), &[], span)?;
    Ok(Value::string(display(&a.pos[0])))
}

fn b_sum(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.sum), &a, (1, 1), &[], span)?;
    let l = list_of(w!(fn.sum), &a.pos[0], span)?;
    sum_of(it, l, span, w!(fn.sum))
}

fn sum_list(it: &Interp<'_>, l: &[Value], span: Span, fname: &str) -> R<Value> {
    let mut isum = Value::Int(0);
    let mut fsum: f64 = 0.0;
    let mut is_float = false;
    sum_more(it, l, span, fname, &mut isum, &mut fsum, &mut is_float)?;
    Ok(if is_float { Value::Float(fsum) } else { isum })
}

/// Goes on folding a sum over `l`.
fn sum_more(it: &Interp<'_>, l: &[Value], span: Span, fname: &str, isum: &mut Value, fsum: &mut f64, is_float: &mut bool) -> R<()> {
    for x in l.iter() {
        match x {
            Value::Int(_) | Value::Big(_) => {
                if *is_float {
                    *fsum += crate::num::value_to_f64(x).map_err(|e| it.num_err(e, span))?;
                } else {
                    *isum = crate::num::int_arith(crate::num::IntOp::Add, isum, x).map_err(|e| it.num_err(e, span))?;
                }
            }
            Value::Float(f) => {
                if !*is_float {
                    *is_float = true;
                    *fsum = crate::num::value_to_f64(isum).map_err(|e| it.num_err(e, span))?;
                }
                *fsum += f;
            }
            other => return Err(bad_arg(fname, span, other, "قائمة من أعداد")),
        }
    }
    Ok(())
}

/// The sum of a list, going on from what it remembers when the live piece is on.
fn sum_of(it: &Interp<'_>, l: &crate::seq::List, span: Span, fname: &str) -> R<Value> {
    #[cfg(live)]
    if crate::live::wanted(l) {
        let (seen, mut s) = l.live().sum(l.len());
        sum_more(it, &l[seen..], span, fname, &mut s.int, &mut s.float, &mut s.is_float)?;
        let r = if s.is_float { Value::Float(s.float) } else { s.int.clone() };
        l.live().set_sum(l.len(), s);
        return Ok(r);
    }
    sum_list(it, l, span, fname)
}

fn b_avg(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.avg), &a, (1, 1), &[], span)?;
    let l = list_of(w!(fn.avg), &a.pos[0], span)?;
    if l.is_empty() {
        return Err(Diagnostic::error("X008", span, "لا يمكن حساب متوسط قائمة فارغة.")
            .with_help("تحقّق من وجود عناصر قبل حساب المتوسط.")
            .into());
    }
    let s = sum_of(it, l, span, w!(fn.avg))?;
    let n = l.len() as f64;
    Ok(Value::Float(match s {
        Value::Int(_) | Value::Big(_) => crate::num::true_div(&s, &Value::Int(l.len() as i64)).map_err(|e| it.num_err(e, span))?,
        Value::Float(f) => f / n,
        _ => 0.0,
    }))
}

fn extreme(fname: &str, a: Args, span: Span, want_max: bool) -> R<Value> {
    sig(fname, &a, (1, 64), &[], span)?;
    #[cfg(live)]
    if let ([Value::List(l)], 1) = (&a.pos[..], a.pos.len()) {
        if crate::live::wanted(l) {
            let (seen, mut best) = l.live().extreme(l.len(), want_max).unwrap_or_else(|| (1, l[0].clone()));
            for x in &l[seen..] {
                better(fname, span, want_max, &mut best, x)?;
            }
            l.live().set_extreme(l.len(), want_max, best.clone());
            return Ok(best);
        }
    }
    let items: Vec<Value> = match (&a.pos[..], a.pos.len()) {
        ([Value::List(l)], 1) => l.to_vec(),
        _ => a.pos.clone(),
    };
    if items.is_empty() {
        return Err(Diagnostic::error("X008", span, format!("«{fname}» تتطلب قيمًا للمقارنة، والقائمة فارغة."))
            .with_help("تحقّق من وجود عناصر في القائمة.")
            .into());
    }
    let mut best = items[0].clone();
    for x in &items[1..] {
        better(fname, span, want_max, &mut best, x)?;
    }
    Ok(best)
}

/// One step of the largest / smallest.
fn better(fname: &str, span: Span, want_max: bool, best: &mut Value, x: &Value) -> R<()> {
    let Some(o) = compare_values(x, best) else { return Err(bad_arg(fname, span, x, "قيم من النوع نفسه (أعداد أو نصوص)")) };
    if (want_max && o == std::cmp::Ordering::Greater) || (!want_max && o == std::cmp::Ordering::Less) {
        *best = x.clone();
    }
    Ok(())
}

fn b_max(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    extreme(w!(fn.max), a, span, true)
}

fn b_min(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    extreme(w!(fn.min), a, span, false)
}

fn b_abs(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.abs), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        v @ (Value::Int(_) | Value::Big(_)) => crate::num::abs(v).map_err(|e| it.num_err(e, span)),
        Value::Float(f) => Ok(Value::Float(f.abs())),
        other => Err(bad_arg(w!(fn.abs), span, other, "رقم")),
    }
}

fn b_round(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.round), &a, (1, 1), &[(wn!(kw.to), false)], span)?;
    let digits = match a.prep(wn!(kw.to)) {
        None => 0,
        Some(v) => int_of(w!(fn.round), v, span)?,
    };
    match &a.pos[0] {
        // an integer rounds to itself, exactly (no trip through a float)
        v @ (Value::Int(_) | Value::Big(_)) => Ok(v.clone()),
        Value::Float(f) => {
            if digits <= 0 {
                crate::num::float_to_int(f.round()).ok_or_else(|| Ctl::from(it.x004(span)))
            } else {
                let p = 10f64.powi(digits.min(15) as i32);
                // العدد الأكبر من 2^52 صحيح أصلًا، والضرب قد يفيض: يُعاد كما هو
                if f.abs() >= 4503599627370496.0 || !(f * p).is_finite() {
                    return Ok(Value::Float(*f));
                }
                Ok(Value::Float((f * p).round() / p))
            }
        }
        other => Err(bad_arg(w!(fn.round), span, other, "رقم")),
    }
}

fn b_type_of(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.type_of), &a, (1, 1), &[], span)?;
    Ok(Value::string(a.pos[0].type_name()))
}

// ---------------------------------------------------------------- collections (1-based)

fn b_first(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.first), &a, (1, 1), &[], span)?;
    edge(w!(fn.first), it, &a.pos[0], span, true)
}

fn b_last(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.last), &a, (1, 1), &[], span)?;
    edge(w!(fn.last), it, &a.pos[0], span, false)
}

fn edge(fname: &str, it: &Interp<'_>, v: &Value, span: Span, first: bool) -> R<Value> {
    match v {
        Value::List(l) => match if first { l.first() } else { l.last() } {
            Some(x) => Ok(x.clone()),
            None => Err(it.x005(span, 1, 0, "القائمة").into()),
        },
        Value::Str(s) => {
            let n = s.count();
            if n == 0 {
                return Err(it.x005(span, 1, 0, "النص").into());
            }
            Ok(Value::str(s.nth(if first { 0 } else { n - 1 })))
        }
        other => Err(bad_arg(fname, span, other, "قائمة أو نص")),
    }
}

fn b_item(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.item), &a, (1, 1), &[(wn!(kw.from), true)], span)?;
    let src = a.prep(wn!(kw.from)).cloned().unwrap_or(Value::Unit);
    let buf = mem::live(&src, span)?;
    let n = int_of(w!(fn.item), &a.pos[0], span)?;
    if let Some(b) = buf {
        return mem::buf_item(it, b, n, span);
    }
    match &src {
        Value::List(l) => match norm_index(n, l.len()) {
            Some(k) => Ok(l[k].clone()),
            None => Err(it.x005(span, n, l.len(), "القائمة").into()),
        },
        Value::Str(s) => {
            let len = s.count();
            match norm_index(n, len) {
                Some(k) => Ok(Value::str(s.nth(k))),
                None => Err(it.x005(span, n, len, "النص").into()),
            }
        }
        other => Err(bad_arg(w!(fn.item), span, other, "قائمة أو نص")),
    }
}

/// `كبّر ن` / `صغّر ن`: the Latin letters of a text in upper / lower case. Only a-z and A-Z change: Arabic and every other
/// letter stay as they are, so the result is the same on every backend.
fn b_upper(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    ascii_case(true, a, span)
}

fn b_lower(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    ascii_case(false, a, span)
}

fn ascii_case(upper: bool, a: Args, span: Span) -> R<Value> {
    let f = if upper { w!(fn.upper) } else { w!(fn.lower) };
    sig(f, &a, (1, 1), &[], span)?;
    let s = str_of(f, &a.pos[0], span)?;
    Ok(Value::string(if upper { s.to_ascii_uppercase() } else { s.to_ascii_lowercase() }))
}

/// `جزء من س من أ إلى ب`: the items `أ` to `ب` of a list or a text (counted from 1, both ends included, a text by letters like
/// `عنصر`). `ب` one before `أ` is the empty part; a position outside the sequence, or an end before the start, is X005.
fn b_slice(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.slice), &a, (1, 1), &[(wn!(kw.from), true), (wn!(kw.to), true)], span)?;
    let from = a.prep(wn!(kw.from)).cloned().unwrap_or(Value::Unit);
    let to = a.prep(wn!(kw.to)).cloned().unwrap_or(Value::Unit);
    let (lo, hi) = (int_of(w!(fn.slice), &from, span)?, int_of(w!(fn.slice), &to, span)?);
    let range = |len: usize| (lo >= 1 && hi >= lo - 1 && hi <= len as i64).then(|| (lo as usize - 1, hi as usize));
    match &a.pos[0] {
        Value::List(l) => match range(l.len()) {
            Some((k, e)) => Ok(Value::list(l[k..e].to_vec())),
            None => Err(it.x005_slice(span, lo, hi, l.len(), "القائمة").into()),
        },
        Value::Str(s) => {
            let marks: Vec<usize> = s.grapheme_indices(true).map(|(i, _)| i).chain(std::iter::once(s.len())).collect();
            match range(marks.len() - 1) {
                Some((k, e)) => Ok(Value::str(&s[marks[k]..marks[e]])),
                None => Err(it.x005_slice(span, lo, hi, marks.len() - 1, "النص").into()),
            }
        }
        other => Err(bad_arg(w!(fn.slice), span, other, "قائمة أو نص")),
    }
}

/// `x[k]`: the element of a list or a text (counted from 1, negative from the end) or the value of a dictionary key.
fn b_index(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    it.index_value(&a.pos[0], &a.pos[1], span, span)
}

fn sorted_copy(l: &[Value], span: Span) -> R<Vec<Value>> {
    let mut v = l.to_vec();
    if let Some(first) = v.first().cloned() {
        for x in v.iter() {
            if compare_values(&first, x).is_none() || compare_values(x, x).is_none() {
                return Err(Diagnostic::error(
                    "X002",
                    span,
                    format!("لا يمكن ترتيب قيم من نوعين مختلفين ({} و{}).", first.type_name(), x.type_name()),
                )
                .with_help("يُرتّب قائمة كلها أعداد أو كلها نصوص.")
                .into());
            }
        }
    }
    sort_values(&mut v);
    Ok(v)
}

fn b_sorted(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.sorted), &a, (1, 1), &[], span)?;
    let l = list_of(w!(fn.sorted), &a.pos[0], span)?;
    Ok(Value::list(sorted_copy(l, span)?))
}

fn b_reversed(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.reversed), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        Value::List(l) => {
            let mut v = l.to_vec();
            v.reverse();
            Ok(Value::list(v))
        }
        Value::Str(s) => Ok(Value::string(s.graphemes(true).rev().collect::<String>())),
        other => Err(bad_arg(w!(fn.reversed), span, other, "قائمة أو نص")),
    }
}

fn b_contains(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    if a.prep(wn!(kw.on)).is_none() {
        return Err(Diagnostic::error("X008", span, concat!("«", w!(fn.contains), "» تتطلب «", w!(kw.on), "» أيضًا."))
            .with_help(concat!("اكتب القائمة (أو القاموس أو النص) أولًا، ثم بعد «", w!(kw.on), "» اكتب ما تبحث عنه كما في ", w!(fn.contains), " ق ", w!(kw.on), " 5."))
            .into());
    }
    sig(w!(fn.contains), &a, (1, 1), &[(wn!(kw.on), true)], span)?;
    let item = a.prep(wn!(kw.on)).cloned().unwrap_or(Value::Unit);
    match &a.pos[0] {
        Value::List(l) => Ok(Value::Bool(l.iter().any(|x| values_eq(x, &item)))),
        Value::Str(s) => Ok(Value::Bool(contains_whole(s, str_of(w!(fn.contains), &item, span)?))),
        Value::Dict(d) => Ok(Value::Bool(Key::from_value(&item).map_or(false, |k| d.contains_key(&k)))),
        other => Err(bad_arg(w!(fn.contains), span, other, "قائمة أو نص أو قاموس")),
    }
}

fn b_map(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.map), &a, (1, 1), &[(wn!(kw.on), true)], span)?;
    let f = a.pos[0].clone();
    let src = a.prep(wn!(kw.on)).cloned().unwrap_or(Value::Unit);
    let l = list_of(w!(fn.map), &src, span)?;
    let mut out = Vec::with_capacity(l.len());
    for x in l.iter() {
        out.push(it.call_fn_values(&f, vec![x.clone()], span)?);
    }
    Ok(Value::list(out))
}

/// `ن!`: `مضروب` of `رياضيات` without the import and whatever the program calls its own names: the same function, the same errors.
fn b_factorial(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.math.factorial), &a, (1, 1), &[], span)?;
    match nlib::lookup("math", "factorial") {
        Some(nlib::Item::F(f)) => f(it, &[a.pos[0].clone()]).map_err(|m| it.x026_native(span, w!(lib.math.factorial), w!(mod.math), &m).into()),
        _ => Err(Diagnostic::error("X010", span, "المضروب غير متاح.").into()),
    }
}

fn b_filter(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig("%صفي", &a, (2, 2), &[], span)?;
    let l = list_of(w!(kw.who), &a.pos[0], span)?;
    let f = a.pos[1].clone();
    #[cfg(live)]
    if crate::live::wanted(l) {
        if let Some(r) = live_filter(it, l, &f, span)? {
            return Ok(r);
        }
    }
    let mut out = Vec::new();
    for x in l.iter() {
        let keep = it.call_fn_values(&f, vec![x.clone()], span)?;
        match keep.truth() {
            Some(true) => out.push(x.clone()),
            Some(false) => {}
            None => return Err(it.x018(span, &keep).into()),
        }
    }
    Ok(Value::list(out))
}

/// `ق التي <comparison> <written value>`: the earlier result and the new elements. `None`: not a case it handles.
#[cfg(live)]
fn live_filter(it: &mut Interp<'_>, l: &crate::seq::List, f: &Value, span: Span) -> R<Option<Value>> {
    let Some(key) = crate::live::filter_key(f) else { return Ok(None) };
    // the full filter would call the predicate, and a call too deep stops there: so it stops here even with nothing new to ask
    match f {
        Value::Func(c) if c.vm_chunk != 0 && it.vm.is_some() => crate::vm::vm::check_call(it, span)?,
        _ => it.check_stack(span)?,
    }
    let (seen, mut out) = l.live().filter(l.len(), &key).unwrap_or_default();
    for x in &l[seen..] {
        if !crate::live::plain(x) {
            return Ok(None);
        }
        let keep = it.call_fn_values(f, vec![x.clone()], span)?;
        match keep.truth() {
            // the caller may still hold the earlier result: then this writes to a copy of it
            Some(true) => std::rc::Rc::make_mut(&mut out).push(x.clone()),
            Some(false) => {}
            None => return Err(it.x018(span, &keep).into()),
        }
    }
    l.live().set_filter(key, l.len(), out.clone());
    Ok(Some(Value::List(out)))
}

fn b_join(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.join), &a, (1, 1), &[(wn!(kw.with), false)], span)?;
    let l = list_of(w!(fn.join), &a.pos[0], span)?;
    let sep = match a.prep(wn!(kw.with)) {
        Some(v) => str_of(w!(fn.join), v, span)?.to_string(),
        None => String::new(),
    };
    let parts: Vec<String> = l.iter().map(display).collect();
    Ok(Value::string(parts.join(&sep)))
}

fn b_value(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.value), &a, (1, 1), &[(wn!(kw.from), true)], span)?;
    let d = a.prep(wn!(kw.from)).cloned().unwrap_or(Value::Unit);
    let Value::Dict(d) = &d else { return Err(bad_arg(w!(fn.value), span, &d, w!(type.dict))) };
    match Key::from_value(&a.pos[0]) {
        Some(k) => match d.get(&k) {
            Some(v) => Ok(v.clone()),
            None => Err(it.x006(span, &a.pos[0]).into()),
        },
        None => Err(it.x002_key(span, &a.pos[0]).into()),
    }
}

fn b_keys(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.keys), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        Value::Dict(d) => Ok(Value::list(d.keys().map(|k| k.to_value()).collect())),
        other => Err(bad_arg(w!(fn.keys), span, other, w!(type.dict))),
    }
}

fn b_values(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.values), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        Value::Dict(d) => Ok(Value::list(d.values().cloned().collect())),
        other => Err(bad_arg(w!(fn.values), span, other, w!(type.dict))),
    }
}

// ---------------------------------------------------------------- strings

fn b_split(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.split), &a, (1, 1), &[(wn!(kw.at), true)], span)?;
    let s = str_of(w!(fn.split), &a.pos[0], span)?;
    let sepv = a.prep(wn!(kw.at)).cloned().unwrap_or(Value::Unit);
    let sep = str_of(w!(fn.split), &sepv, span)?;
    let parts: Vec<Value> = if sep.is_empty() {
        s.graphemes(true).map(Value::str).collect()
    } else {
        split_whole(s, sep).into_iter().map(Value::str).collect()
    };
    Ok(Value::list(parts))
}

// The whole-letter rule of the text functions (split, replace, contains/`ضمن`, starts, ends): a match must start and end
// where a letter (grapheme cluster, what `عدد` and `حروف` count) starts or ends, so `ب` is not found inside `بَ`.
// One exception, for split, replace, contains and ends (not starts): a search text that itself starts with a combining mark (haraka,
// shadda...) matches anywhere. CR|LF stays a boundary although the pair is one cluster (Windows files).

/// Is byte `i` of `s` a place where a match may start or end?
fn is_cut(s: &str, i: usize) -> bool {
    let b = s.as_bytes();
    i == 0 || i == b.len() || s.is_ascii() || (b[i - 1] == b'\r' && b[i] == b'\n') || s.grapheme_indices(true).any(|(j, _)| j == i)
}

/// A text whose first scalar joins the letter before it (a combining mark).
fn starts_with_mark(n: &str) -> bool {
    n.chars().next().map_or(false, |c| !c.is_ascii() && format!("a{c}").graphemes(true).count() == 1)
}

/// The parts of `s` between the matches of a non-empty `sep`.
pub(crate) fn split_whole<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    if s.is_ascii() || !s.contains(sep) || starts_with_mark(sep) {
        return s.split(sep).collect();
    }
    let starts: Vec<usize> = s.grapheme_indices(true).map(|(i, _)| i).collect();
    let b = s.as_bytes();
    let cut = |i: usize| i == b.len() || starts.binary_search(&i).is_ok() || (i > 0 && b[i - 1] == b'\r' && b[i] == b'\n');
    let mut parts = Vec::new();
    let (mut last, mut from) = (0, 0);
    while let Some(p) = s[from..].find(sep) {
        let at = from + p;
        let end = at + sep.len();
        if cut(at) && cut(end) {
            parts.push(&s[last..at]);
            last = end;
            from = end;
        } else {
            from = at + s[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    parts.push(&s[last..]);
    parts
}

/// `يحتوي` and `ضمن` on texts.
pub(crate) fn contains_whole(s: &str, n: &str) -> bool {
    if n.is_empty() {
        return true;
    }
    if s.is_ascii() || starts_with_mark(n) {
        return s.contains(n);
    }
    // أول تطابق تقع حدّاه على حدّي حرفين يكفي: نفحص الحدّين محليًا بلا تقطيع النص كله
    use unicode_segmentation::GraphemeCursor;
    let b = s.as_bytes();
    let cut = |i: usize| {
        i == b.len()
            || (i > 0 && b[i - 1] == b'\r' && b[i] == b'\n')
            || GraphemeCursor::new(i, s.len(), true).is_boundary(s, 0).unwrap_or(false)
    };
    let mut from = 0;
    while let Some(p) = s[from..].find(n) {
        let at = from + p;
        if cut(at) && cut(at + n.len()) {
            return true;
        }
        from = at + s[at..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

fn starts_whole(s: &str, n: &str) -> bool {
    s.starts_with(n) && is_cut(s, n.len())
}

fn ends_whole(s: &str, n: &str) -> bool {
    s.ends_with(n) && (starts_with_mark(n) || is_cut(s, s.len() - n.len()))
}

#[cfg(test)]
mod split_tests {
    use super::{contains_whole, ends_whole, split_whole, starts_whole};

    #[test]
    fn only_whole_letters() {
        // ب + fatha is one letter: splitting at a bare ب must not cut it
        assert_eq!(split_whole("بَتب", "ب"), ["بَت", ""]);
        assert_eq!(split_whole("بَتبَ", "بَ"), ["", "ت", ""]);
        // a search text that starts with a mark matches anywhere
        assert_eq!(split_whole("بَتَ", "\u{64E}"), ["ب", "ت", ""]);
        // shadda + fatha: neither the letter with the shadda alone nor the marks split it
        assert_eq!(split_whole("مدَّة", "د"), ["مدَّة"]);
        assert_eq!(split_whole("مدَّة", "د\u{64E}"), ["مدَّة"]);
        assert_eq!(split_whole("مدَّة", "دَّ"), ["م", "ة"]);
        // a rejected match does not hide a later one that overlaps it
        assert_eq!(split_whole("اَاا", "اا"), ["اَ", ""]);
        // plain text and Latin as before
        assert_eq!(split_whole("تفاح،موز،", "،"), ["تفاح", "موز", ""]);
        assert_eq!(split_whole("a,b,,c", ","), ["a", "b", "", "c"]);
        assert_eq!(split_whole("e\u{301}e", "e"), ["e\u{301}", ""]);
    }

    #[test]
    fn contains_starts_ends_and_replace() {
        assert!(!contains_whole("بَت", "ب"));
        assert!(contains_whole("بَت", "بَ"));
        assert!(contains_whole("بَت", "\u{64E}"));
        assert!(contains_whole("مدَّة", "\u{651}"));
        assert!(contains_whole("abc", "") && contains_whole("بَ", "") && !contains_whole("", "ب"));
        assert!(!starts_whole("بَت", "ب") && starts_whole("بَت", "بَ") && starts_whole("بت", "ب") && starts_whole("بَ", ""));
        assert!(!ends_whole("تبَ", "ب") && ends_whole("تبَ", "بَ") && ends_whole("تبَ", ""));
        // "does it end with a fatha": the last mark of the last letter; not so for starts
        assert!(ends_whole("تبَ", "\u{64E}") && !ends_whole("تَب", "\u{64E}"));
        assert!(ends_whole("مدَّ", "\u{64E}\u{651}") || ends_whole("مدَّ", "\u{651}\u{64E}"));
        assert!(!starts_whole("بَت", "\u{64E}"));
        // replace = split + join: removing harakat keeps working, a bare letter does not touch a vowelled one
        assert_eq!(split_whole("العِلْم", "\u{650}").join(""), "العلْم");
        assert_eq!(split_whole("ةَ ة", "ة").join("ه"), "ةَ ه");
        assert_eq!(split_whole("ـ ـَ", "ـ").join(""), " ـَ");
    }

    #[test]
    fn windows_line_ends_still_split() {
        assert_eq!(split_whole("a\r\nb", "\n"), ["a\r", "b"]);
        assert_eq!(split_whole("أ\r\nب", "\n"), ["أ\r", "ب"]);
        assert_eq!(split_whole("أ\r\nب", "\r"), ["أ", "\nب"]);
        assert_eq!(split_whole("أ\r\nب", "\r\n"), ["أ", "ب"]);
    }
}

fn b_lines(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.lines), &a, (1, 1), &[], span)?;
    let s = str_of(w!(fn.lines), &a.pos[0], span)?;
    Ok(Value::list(s.lines().map(Value::str).collect()))
}

fn b_trim(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.trim), &a, (1, 1), &[], span)?;
    Ok(Value::str(str_of(w!(fn.trim), &a.pos[0], span)?.trim()))
}

fn b_replace(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.replace), &a, (1, 1), &[(wn!(kw.from), true), (wn!(kw.to), true)], span)?;
    let s = str_of(w!(fn.replace), &a.pos[0], span)?;
    let (f, t) = (a.prep(wn!(kw.from)).cloned().unwrap_or(Value::Unit), a.prep(wn!(kw.to)).cloned().unwrap_or(Value::Unit));
    let (f, t) = (str_of(w!(fn.replace), &f, span)?, str_of(w!(fn.replace), &t, span)?);
    if f.is_empty() {
        return Ok(Value::Str(s.clone()));
    }
    Ok(Value::string(split_whole(s, f).join(&**t)))
}

fn b_chars(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.chars), &a, (1, 1), &[], span)?;
    let s = str_of(w!(fn.chars), &a.pos[0], span)?;
    Ok(Value::list(s.graphemes(true).map(Value::str).collect()))
}

fn b_ord(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    code_point(true, a, span)
}

fn b_chr(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    code_point(false, a, span)
}

/// `رقم_الحرف` (text of ONE Unicode scalar -> its number) and `حرف_الرقم` (the inverse): by scalar, unlike `حروف` (graphemes).
fn code_point(ord: bool, a: Args, span: Span) -> R<Value> {
    let f = if ord { w!(fn.ord) } else { w!(fn.chr) };
    sig(f, &a, (1, 1), &[], span)?;
    let v = &a.pos[0];
    let r = match v {
        Value::Str(s) if ord => {
            let mut cs = s.chars();
            match (cs.next(), cs.next()) {
                (Some(c), None) => Some(Value::Int(c as i64)),
                _ => None,
            }
        }
        Value::Int(i) if !ord => u32::try_from(*i).ok().and_then(char::from_u32).map(|c| Value::string(c.to_string())),
        Value::Big(_) if !ord => None,
        _ => return Err(bad_arg(f, span, v, if ord { "حرف واحد" } else { w!(type.int) })),
    };
    r.ok_or_else(|| {
        let want = if ord { "رمز يونيكود واحد (الحرف المشكّل أكثر من رمز)" } else { "رقم حرف صالح (من 0 إلى 1114111، عدا 55296 إلى 57343)" };
        let m = format!("«{f}» تتطلب {want}، والقيمة هنا {}.", crate::interp::short(v));
        Diagnostic::error("X002", span, crate::config::digits(&m, crate::config::DEFAULT_DIGITS)).into()
    })
}

fn b_starts(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.starts), &a, (1, 1), &[(wn!(kw.with), true)], span)?;
    let s = str_of(w!(fn.starts), &a.pos[0], span)?;
    let x = a.prep(wn!(kw.with)).cloned().unwrap_or(Value::Unit);
    Ok(Value::Bool(starts_whole(s, str_of(w!(fn.starts), &x, span)?)))
}

fn b_ends(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.ends), &a, (1, 1), &[(wn!(kw.with), true)], span)?;
    let s = str_of(w!(fn.ends), &a.pos[0], span)?;
    let x = a.prep(wn!(kw.with)).cloned().unwrap_or(Value::Unit);
    Ok(Value::Bool(ends_whole(s, str_of(w!(fn.ends), &x, span)?)))
}

// ---------------------------------------------------------------- results

fn b_succeeded(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(fn.succeeded), &a, (1, 1), &[], span)?;
    match &a.pos[0] {
        Value::Enum(e) if e.info.builtin => Ok(Value::Bool(e.idx == 0)),
        other => Err(bad_arg(w!(fn.succeeded), span, other, "نتيجة أو خيار")),
    }
}

fn b_fallback(_it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig("عند الفشل", &a, (2, 2), &[], span)?;
    match &a.pos[0] {
        Value::Enum(e) if e.info.builtin => {
            if e.idx == 0 {
                Ok(e.payload[0].clone())
            } else {
                Ok(a.pos[1].clone())
            }
        }
        other => Err(bad_arg("عند الفشل", span, other, "نتيجة أو خيار")),
    }
}

/// Sorts comparable values (numbers of both kinds, text, lists); the one instantiation of the sort for values.
pub fn sort_values(v: &mut [Value]) {
    v.sort_by(|a, b| match (a, b) {
        // native only (the wasm size budget): two integers are compared here, without the call into the general comparison
        #[cfg(not(target_arch = "wasm32"))]
        (Value::Int(x), Value::Int(y)) => x.cmp(y),
        _ => compare_values(a, b).unwrap_or(std::cmp::Ordering::Equal),
    });
}

fn b_range_incl(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    range_list(it, a, span, false)
}

fn b_range_down(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    range_list(it, a, span, true)
}

/// The list of `من أ إلى ب` (a, a+1, ..., b; empty when a > b) or `من أ نزولا إلى ب` (a, a-1, ..., b; empty when a < b).
fn range_list(_it: &mut Interp<'_>, a: Args, span: Span, down: bool) -> R<Value> {
    sig("مدى", &a, (2, 2), &[], span)?;
    let (s, e) = (int_of("مدى", &a.pos[0], span)?, int_of("مدى", &a.pos[1], span)?);
    if (!down && s > e) || (down && s < e) {
        return Ok(Value::list(Vec::new()));
    }
    let count = (s as i128 - e as i128).unsigned_abs() + 1;
    if count > 50_000_000 {
        return Err(Diagnostic::error("X008", span, "المدى الذي كتبته أكبر مما يسمح به البرنامج.").with_help("اكتب بداية ونهاية أقرب إلى بعضهما ليصغر المدى.").into());
    }
    mem::reserve(count as usize * std::mem::size_of::<Value>(), span)?;
    let mut v = Vec::with_capacity(count as usize);
    let step: i64 = if down { -1 } else { 1 };
    let mut i = s;
    loop {
        v.push(Value::Int(i));
        if i == e {
            break;
        }
        i += step;
    }
    Ok(Value::list(v))
}

fn b_needs_place(_it: &mut Interp<'_>, _a: Args, span: Span) -> R<Value> {
    Err(Diagnostic::error("X014", span, "تعدّل هذه العملية متغيرًا، لذا مرّر اسم متغير.")
        .with_help(concat!("مثلًا: ", w!(fn.append), " 5 ", w!(kw.to), " القائمة (يجب أن تكون القائمة متغيرًا)."))
        .into())
}

// ---------------------------------------------------------------- mutating builtins

/// Applies a mutating builtin to the place's current value (copy-on-write via `Rc::make_mut`).
pub fn apply_mutating(it: &mut Interp<'_>, name: &str, leaf: &mut Value, a: Args, span: Span) -> R<Value> {
    match name {
        w!(fn.append) => {
            sig(w!(fn.append), &a, (1, 1), &[], span)?;
            match leaf {
                Value::List(rc) => {
                    mem::cow(rc, rc.len() * std::mem::size_of::<Value>(), span)?;
                    Rc::make_mut(rc).push(a.pos[0].clone());
                    Ok(Value::Unit)
                }
                other => Err(bad_arg(w!(fn.append), span, &other.clone(), w!(type.list))),
            }
        }
        w!(fn.remove) => {
            sig(w!(fn.remove), &a, (1, 1), &[], span)?;
            match leaf {
                Value::List(rc) => {
                    let n = int_of(w!(fn.remove), &a.pos[0], span)?;
                    let len = rc.len();
                    match norm_index(n, len) {
                        Some(k) => {
                            mem::cow(rc, len * std::mem::size_of::<Value>(), span)?;
                            Ok(Rc::make_mut(rc).remove(k))
                        }
                        None => Err(it.x005(span, n, len, "القائمة").into()),
                    }
                }
                Value::Dict(rc) => {
                    let Some(k) = Key::from_value(&a.pos[0]) else { return Err(it.x002_key(span, &a.pos[0]).into()) };
                    mem::cow(rc, rc.len() * (std::mem::size_of::<(Key, Value)>() + 16), span)?;
                    match Rc::make_mut(rc).shift_remove(&k) {
                        Some(v) => Ok(v),
                        None => Err(it.x006(span, &a.pos[0]).into()),
                    }
                }
                other => Err(bad_arg(w!(fn.remove), span, &other.clone(), "قائمة أو قاموس")),
            }
        }
        w!(fn.sort) => {
            sig(w!(fn.sort), &a, (0, 0), &[], span)?;
            match leaf {
                Value::List(rc) => {
                    let sorted = sorted_copy(rc, span)?;
                    *rc = Rc::new(sorted.into());
                    Ok(Value::Unit)
                }
                other => Err(bad_arg(w!(fn.sort), span, &other.clone(), w!(type.list))),
            }
        }
        w!(fn.reverse) => {
            sig(w!(fn.reverse), &a, (0, 0), &[], span)?;
            match leaf {
                Value::List(rc) => {
                    mem::cow(rc, rc.len() * std::mem::size_of::<Value>(), span)?;
                    Rc::make_mut(rc).reverse();
                    Ok(Value::Unit)
                }
                other => Err(bad_arg(w!(fn.reverse), span, &other.clone(), w!(type.list))),
            }
        }
        w!(fn.put) => {
            // `ضع 5 في ع` on a plain variable is `ع = 5` (decided before this point); here the place is a field or the like: the writer wants to change its value, not to fill a container
            if a.pos.len() == 1 && a.preps.is_empty() && !matches!(leaf, Value::List(_) | Value::Dict(_) | Value::Buf(_)) {
                return Err(it.x008_put_plain(span).into());
            }
            sig(w!(fn.put), &a, (1, 1), &[(wn!(kw.at), true)], span)?;
            let at = a.prep(wn!(kw.at)).cloned().unwrap_or(Value::Unit);
            match leaf {
                Value::Dict(rc) => {
                    let Some(k) = Key::from_value(&at) else { return Err(it.x002_key(span, &at).into()) };
                    mem::cow(rc, rc.len() * (std::mem::size_of::<(Key, Value)>() + 16), span)?;
                    let d: &mut Dict = Rc::make_mut(rc);
                    d.insert(k, a.pos[0].clone());
                    Ok(Value::Unit)
                }
                Value::List(rc) => {
                    let n = int_of(w!(fn.put), &at, span)?;
                    let len = rc.len();
                    match norm_index(n, len) {
                        Some(k) => {
                            mem::cow(rc, len * std::mem::size_of::<Value>(), span)?;
                            Rc::make_mut(rc)[k] = a.pos[0].clone();
                            Ok(Value::Unit)
                        }
                        None => Err(it.x005(span, n, len, "القائمة").into()),
                    }
                }
                Value::Buf(rc) => {
                    if rc.freed() {
                        return Err(mem::x028(span).into());
                    }
                    let n = int_of(w!(fn.put), &at, span)?;
                    mem::buf_put(it, rc, n, &a.pos[0], span)?;
                    Ok(Value::Unit)
                }
                other => Err(bad_arg(w!(fn.put), span, &other.clone(), "قاموس أو قائمة")),
            }
        }
        mem::FREE => {
            sig(name, &a, (0, 0), &[], span)?;
            mem::buf_free(leaf, span)
        }
        _ => Err(Diagnostic::error("X010", span, format!("لا أعرف العملية «{name}».")).into()),
    }
}

#[cfg(test)]
mod global_names {
    #[test]
    fn match_the_registry() {
        let mut want: Vec<&str> = super::GLOBAL_FNS.iter().map(|b| b.name).filter(|n| !n.starts_with('%')).collect();
        want.push(w!(fn.sqrt));
        // the other accepted spellings of the table are registered too, but have no function of their own
        let aliases: Vec<&str> = crate::words::BUILTIN_ALIASES.iter().map(|(a, _, _)| *a).collect();
        let names: Vec<&str> = super::GLOBAL_NAMES.iter().copied().filter(|n| !aliases.contains(&crate::lexer::normalize_ident(n).as_str())).collect();
        assert_eq!(names, want);
        let m = super::register_globals();
        assert!(super::GLOBAL_NAMES.iter().all(|n| m.get(&crate::lexer::normalize_ident(n)).is_some()));
    }
}

#[cfg(test)]
mod prep_slots_table {
    use super::*;
    use crate::span::FileId;
    use std::collections::BTreeSet;

    const PREPS: [&str; 7] = [wn!(kw.from), wn!(kw.to), wn!(kw.with), wn!(kw.on), wn!(kw.at), wn!(kw.in), wn!(kw.about)];

    /// The words of a built-in's slots.
    fn slots(name: &str) -> BTreeSet<&'static str> {
        let mask = prep_slots(name);
        let all = [Kw::From, Kw::To, Kw::With, Kw::On, Kw::At, Kw::In, Kw::About];
        all.into_iter().filter(|k| mask & bit(*k) != 0).map(crate::config::kw_spelling).collect()
    }

    /// Does `b` take the preposition `p`? Asked of the built-in itself: it says «لا تقبل» when it does not (`sig`).
    fn accepts(b: &BuiltinFn, p: &str) -> bool {
        if mutating_place(b.name) == Some(p) {
            return true;
        }
        let sm: &'static mut crate::span::SourceMap = Box::leak(Default::default());
        let input: &'static mut std::io::Empty = Box::leak(Box::new(std::io::empty()));
        let out: &'static mut Vec<u8> = Box::leak(Default::default());
        let io: &'static mut crate::Io<'static> = Box::leak(Box::new(crate::Io { input: Box::leak(Box::new(std::io::BufReader::new(input))), out }));
        let mut it = Interp::new(sm, io, FileId(0), 1 << 20);
        let span = Span::new(FileId(0), 0, 0);
        // `p` first, then the ones of the table (some are required); the answer is about `p`
        let mut preps = vec![(p.to_string(), Value::Int(1))];
        preps.extend(slots(b.name).into_iter().filter(|q| *q != p && mutating_place(b.name) != Some(*q)).map(|q| (q.to_string(), Value::Int(1))));
        // as many positional values as it wants, so that the answer is about the preposition
        for n in 0..4 {
            let a = Args { pos: vec![Value::Int(1); n], preps: preps.clone() };
            let r = match mutating_place(b.name) {
                // the place is taken apart before `sig` runs (`call_builtin_mutating`)
                Some(_) => apply_mutating(&mut it, b.name, &mut Value::list(vec![]), a, span),
                None => (b.f)(&mut it, a, span),
            };
            match r {
                Err(Ctl::Err(d)) if d.code == "X008" && d.message.contains("تحتاج") => continue,
                Err(Ctl::Err(d)) => return !(d.code == "X008" && d.message.contains(&format!("لا تقبل «{p}»"))),
                _ => return true,
            }
        }
        panic!("{}: no count of values passes", b.name)
    }

    #[test]
    fn matches_the_built_ins() {
        let mut seen = 0;
        let m = register_globals();
        let mut names: Vec<&BuiltinFn> = GLOBAL_FNS.iter().chain(files::FILES_FNS).chain(arduino::ARDUINO_FNS).collect();
        for n in [w!(fn.sqrt), w!(lib.math.random)] {
            names.push(m.get(&normalize_ident(n)).unwrap());
        }
        for b in names {
            let name = b.name;
            let table = slots(name);
            // hidden names are not heads a program writes; an Arduino mode word or a refusing stub takes nothing and says nothing
            // `قل` is a keyword before it is a built-in: no program calls it as a head
            if name.starts_with('%') || name == w!(fn.say) || !GLOBAL_NAMES.contains(&name) && table.is_empty() && !files::FILES_FNS.iter().any(|f| f.name == name) {
                continue;
            }
            // the one `اقرأ` of both libraries: with `من` it reads a pin, otherwise a file
            let b = m.get(&normalize_ident(name)).unwrap();
            let got: BTreeSet<&str> = PREPS.iter().copied().filter(|p| accepts(b, p)).collect();
            assert_eq!(got, table, "{name}");
            seen += 1;
        }
        assert!(seen > 50, "only {seen} built-ins were asked");
        assert!(PREP_SLOTS.iter().all(|(w, _)| m.get(&normalize_ident(w)).is_some()), "a name of the table is not a built-in");
    }

    /// `جدول_الجاهزة` of نهج بنهج: `ج = سجّل ج مع "name" مع N مع required [مع "optional"]`.
    #[test]
    fn matches_the_table_of_the_nahj_compiler() {
        let src = include_str!("../../../نهج-بنهج/مفسر.nahj");
        let lists = [("بلا", ""), ("ج_من", "from"), ("ج_على", "on"), ("ج_عند", "at"), ("ج_مع", "with"), ("ج_من_إلى", "from to"), ("ج_إلى", "to"), ("ج_في_عند", "in at")];
        let word = |e: &str| match e {
            "from" => wn!(kw.from),
            "to" => wn!(kw.to),
            "with" => wn!(kw.with),
            "on" => wn!(kw.on),
            "at" => wn!(kw.at),
            "in" => wn!(kw.in),
            other => panic!("{other}"),
        };
        let mut seen = 0;
        for line in src.lines() {
            let Some(rest) = line.trim().strip_prefix("ج = سجّل ج مع \"") else { continue };
            let (name, rest) = rest.split_once('"').unwrap();
            let parts: Vec<&str> = rest.split(" مع ").map(str::trim).filter(|p| !p.is_empty()).collect();
            let required = lists.iter().find(|(l, _)| *l == parts[1]).unwrap_or_else(|| panic!("{line}")).1;
            let mut want: BTreeSet<&str> = required.split_whitespace().map(word).collect();
            if let Some(optional) = parts.get(2) {
                want.insert(word(optional.trim_matches('"')));
            }
            let got = slots(&normalize_ident(name));
            assert_eq!(got, want, "{name}");
            seen += 1;
        }
        assert!(seen >= 35, "only {seen} lines of the table were read");
    }
}
