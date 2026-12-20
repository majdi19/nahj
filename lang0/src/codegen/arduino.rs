//! نهج -> Arduino C++ (spike). Writes a PlatformIO project (`platformio.ini` + `src/main.cpp`).
//!
//! Subset: `ليكن`/`ثابت`/assignment of integers, decimals, booleans (and text only for `قل`),
//! arithmetic and comparison, `إذا/وإلا`, `طالما`, `كرر`, `لكل س من أ إلى ب`, `عرّف`/`أرجع`
//! with numeric parameters, `قل` (Serial), and the board words
//! `اضبط 2 على مخرج` / `شغّل 2` / `أطفئ 2` / `انتظر 500` / `اقرأ من 4` / `قياس من 34`.
//!
//! Program shape: top-level statements become `setup()`, the `كل لحظة` block becomes `loop()`,
//! top-level `ليكن` become C++ globals (so `loop()` can see them), `عرّف` become C++ functions.
//!
//! Types are inferred, never written: `int32_t` unless a decimal literal, a division `/` or a
//! decimal-returning function reaches it, then `float`. The generator runs repeatedly until the
//! variable / parameter / return types stop changing (monotone Int -> Float), and only the errors of
//! the final, stable run are reported (error codes `A001`..`A007`, Arabic, with the span).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::lexer::normalize_ident;
use crate::smap::SMap;
use crate::parser::{EVERY_MOMENT_FN, SAY_FN, WAIT_FN};
use crate::span::Span;

// ---------------------------------------------------------------------------
// Boards
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct Board {
    /// Short name used on the command line.
    pub name: &'static str,
    /// PlatformIO environment / board id.
    pub pio_board: &'static str,
    pub platform: &'static str,
    pub baud: u32,
}

pub const ESP32: Board = Board { name: "esp32", pio_board: "esp32dev", platform: "espressif32", baud: 115200 };
pub const UNO_R4: Board = Board { name: "uno_r4", pio_board: "uno_r4_minima", platform: "renesas-ra", baud: 115200 };

/// `esp32`, `esp32dev`, `uno_r4`, `uno-r4`, `uno_r4_minima`, `uno`; in Arabic letters `إسب32`, `أونو_ر4`, `أونو`.
pub fn board_by_name(s: &str) -> Option<&'static Board> {
    let s = crate::lexer::normalize_ident(s.trim()).to_lowercase().replace('-', "_").replace(['أ', 'إ'], "ا");
    match s.as_str() {
        "esp32" | "esp32dev" | "اسب32" => Some(&ESP32),
        "uno_r4" | "uno_r4_minima" | "uno" | "r4" | "minima" | "اونو" | "اونو_ر4" => Some(&UNO_R4),
        _ => None,
    }
}

pub fn platformio_ini(board: &Board) -> String {
    format!(
        "[env:{b}]\nplatform = {p}\nboard = {b}\nframework = arduino\nmonitor_speed = {baud}\nbuild_flags = -fwrapv\n",
        b = board.pio_board,
        p = board.platform,
        baud = board.baud
    )
}

/// Write `<dir>/platformio.ini` and `<dir>/src/main.cpp`.
pub fn write_project(dir: &Path, board: &Board, cpp: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir.join("src"))?;
    std::fs::write(dir.join("platformio.ini"), platformio_ini(board))?;
    let main = dir.join("src").join("main.cpp");
    std::fs::write(&main, cpp)?;
    Ok(main)
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    Int,
    /// `int64_t`: what `ط32` and `ص64` need (page 09: Int <- Long <- Float)
    Long,
    Float,
    /// a static buffer (page 09): only a name, never a value
    Buf,
    Bool,
    Str,
    Void,
}

impl Ty {
    fn c(self) -> &'static str {
        match self {
            Ty::Int => "int32_t",
            Ty::Long => "int64_t",
            Ty::Buf => "void",
            Ty::Float => "float",
            Ty::Bool => "bool",
            Ty::Str => "const char*",
            Ty::Void => "void",
        }
    }
    fn ar(self) -> &'static str {
        match self {
            Ty::Int => "عدد صحيح",
            Ty::Long => "عدد صحيح طويل",
            Ty::Buf => "مخزن",
            Ty::Float => "عدد عشري",
            Ty::Bool => concat!(w!(kw.true), "/", w!(kw.false)),
            Ty::Str => w!(type.text),
            Ty::Void => concat!(w!(kw.no), " ", w!(ctx.nothing)),
        }
    }
}

/// Least upper bound: Int < Float; everything else must match exactly.
fn join(a: Ty, b: Ty) -> Option<Ty> {
    match (a, b) {
        (x, y) if x == y => Some(x),
        (Ty::Int, Ty::Long) | (Ty::Long, Ty::Int) => Some(Ty::Long),
        (Ty::Int | Ty::Long, Ty::Float) | (Ty::Float, Ty::Int | Ty::Long) => Some(Ty::Float),
        _ => None,
    }
}

fn is_num(t: Ty) -> bool {
    matches!(t, Ty::Int | Ty::Long | Ty::Float)
}

struct PInfo {
    name: String,
    prep: Option<String>,
    ty: Ty,
    default: Option<Expr>,
}

struct Sig {
    params: Vec<PInfo>,
    ret: Ty,
    span: Span,
}

// ---------------------------------------------------------------------------
// Generator
// ---------------------------------------------------------------------------

#[derive(Default)]
struct Out {
    globals: Vec<(String, Ty, Option<String>, String)>,
    setup: Vec<String>,
    loops: Vec<Vec<String>>,
    fns: Vec<(String, Vec<String>)>,
    /// the C++ helpers in use: (index in `low::HELPERS`, the 64-bit variant)
    need: Vec<(usize, bool)>,
    /// the buffers defined in this pass
    buf_ids: Vec<usize>,
}

/// The key of a variable: its context (function name, "" = global) and its name, as one string, so the tables are `SMap`s.
fn vkey(ctx: &str, name: &str) -> String {
    format!("{ctx}\u{1}{name}")
}

struct Gen {
    /// variable types by context and name (`vkey`)
    vars: SMap<Ty>,
    consts: SMap<()>,
    fns: SMap<Sig>,
    names: HashMap<String, String>,
    used: HashSet<String>,
    changed: bool,
    errors: Vec<Diagnostic>,
    ctx: String,
    in_fn: bool,
    ret_val: Option<Ty>,
    ret_void: bool,
    scopes: Vec<HashSet<String>>,
    tmp: usize,
    /// `استخدم بتات` / `ذاكرة` / `خطر` seen
    libs: [bool; 3],
    bufs: SMap<low::BufInfo>,
    /// (caller, callee) of every call of a user function, and the functions that define a buffer
    calls: Vec<(String, String)>,
    buf_fns: Vec<(String, Span)>,
    /// the buffer names defined so far in this pass (one name of a function = one array)
    buf_seen: HashSet<String>,
    o: Out,
}

fn fold(s: &str) -> String {
    normalize_ident(s)
        .chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ئ' => 'ي',
            'ؤ' => 'و',
            c => c,
        })
        .collect()
}

/// `مخرج` and its sisters.
fn pin_mode(name: &str) -> Option<&'static str> {
    let n = fold(crate::words::canon(name));
    [(w!(lib.arduino.output), "OUTPUT"), (w!(lib.arduino.input), "INPUT"), (w!(lib.arduino.pullup), "INPUT_PULLUP")].into_iter().find(|(w, _)| fold(w) == n).map(|(_, m)| m)
}

fn translit(c: char) -> &'static str {
    match c {
        'ا' | 'أ' | 'إ' | 'آ' | 'ٱ' => "a",
        'ب' => "b",
        'ت' | 'ط' => "t",
        'ث' => "th",
        'ج' => "j",
        'ح' | 'ه' | 'ة' => "h",
        'خ' => "kh",
        'د' | 'ض' => "d",
        'ذ' => "dh",
        'ر' => "r",
        'ز' | 'ظ' => "z",
        'س' | 'ص' => "s",
        'ش' => "sh",
        'ع' | 'ء' => "a",
        'غ' => "gh",
        'ف' => "f",
        'ق' => "q",
        'ك' => "k",
        'ل' => "l",
        'م' => "m",
        'ن' => "n",
        'و' | 'ؤ' => "w",
        'ي' | 'ى' | 'ئ' => "y",
        _ => "",
    }
}

fn c_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '?' => o.push_str("\\?"),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn float_lit(f: f64) -> String {
    let mut s = format!("{f}");
    if !s.contains('.') && !s.contains('e') && !s.contains("inf") && !s.contains("NaN") {
        s.push_str(".0");
    }
    s.push('f');
    s
}

fn push(out: &mut Vec<String>, ind: usize, s: impl AsRef<str>) {
    out.push(format!("{}{}", "    ".repeat(ind), s.as_ref()));
}

impl Gen {
    fn new() -> Gen {
        Gen {
            vars: SMap::new(),
            consts: SMap::new(),
            fns: SMap::new(),
            names: HashMap::new(),
            used: HashSet::new(),
            changed: false,
            errors: vec![],
            ctx: String::new(),
            in_fn: false,
            ret_val: None,
            ret_void: false,
            scopes: vec![],
            tmp: 0,
            libs: [false; 3],
            bufs: SMap::new(),
            calls: vec![],
            buf_fns: vec![],
            buf_seen: HashSet::new(),
            o: Out::default(),
        }
    }

    fn err(&mut self, code: &'static str, span: Span, msg: impl Into<String>, help: impl Into<String>) {
        self.errors.push(Diagnostic::error(code, span, msg).with_help(help));
    }

    fn unsupported(&mut self, span: Span, what: &str, help: &str) {
        self.err("A001", span, format!("«{what}» غير مدعومة بعد في أردوينو."), help);
    }

    /// Latin C++ name for a نهج name (kept stable and unique): `عداد` -> `u_adad`.
    fn mangle(&mut self, name: &str) -> String {
        if let Some(m) = self.names.get(name) {
            return m.clone();
        }
        let mut base = String::from("u_");
        for c in name.chars() {
            if c.is_ascii_alphanumeric() || c == '_' {
                base.push(c);
            } else {
                base.push_str(translit(c));
            }
        }
        if base == "u_" {
            base.push('x');
        }
        let mut cand = base.clone();
        let mut n = 2;
        while self.used.contains(&cand) {
            cand = format!("{base}_{n}");
            n += 1;
        }
        self.used.insert(cand.clone());
        self.names.insert(name.to_string(), cand.clone());
        cand
    }

    // ----- variable table ------------------------------------------------

    fn var_key(&self, name: &str) -> Option<String> {
        let local = vkey(&self.ctx, name);
        if self.vars.contains_key(&local) {
            return Some(local);
        }
        let global = vkey("", name);
        self.vars.contains_key(&global).then_some(global)
    }

    /// Join `ty` into the variable's type (declaring it in the current context if new).
    fn set_var(&mut self, name: &str, ty: Ty) -> Ty {
        let key = self.var_key(name).unwrap_or_else(|| vkey(&self.ctx, name));
        match self.vars.get(&key).copied() {
            None => {
                self.vars.insert(key, ty);
                self.changed = true;
                ty
            }
            Some(old) => match join(old, ty) {
                Some(j) if j != old => {
                    self.vars.insert(key, j);
                    self.changed = true;
                    j
                }
                Some(j) => j,
                None => old,
            },
        }
    }

    /// A `ليكن` declares a name in the *current* context (a local may shadow a global).
    fn declare_var(&mut self, name: &str, ty: Ty) -> Ty {
        let key = vkey(&self.ctx, name);
        match self.vars.get(&key).copied() {
            None => {
                self.vars.insert(key, ty);
                self.changed = true;
                ty
            }
            Some(old) => match join(old, ty) {
                Some(j) if j != old => {
                    self.vars.insert(key, j);
                    self.changed = true;
                    j
                }
                Some(j) => j,
                None => old,
            },
        }
    }

    // ----- expressions -----------------------------------------------------

    fn val(&mut self, e: &Expr) -> (String, Ty) {
        let (c, t) = self.expr(e);
        if t == Ty::Void {
            self.err("A003", e.span, "لا تعيد هذه العملية قيمة، فلا تصلح هنا.", "استدعِها في سطر مستقل.");
            return (c, Ty::Int);
        }
        if t == Ty::Buf {
            self.err("A009", e.span, "المخزن على اللوحة مصفوفة ثابتة. لا يمكن نسخها أو تمريرها إلى دالة أو إرجاعها منها.", concat!("استعمله باسمه هكذا ", w!(fn.item), " 1 ", w!(kw.from), " م، ", w!(fn.put), " 5 ", w!(kw.in), " م ", w!(kw.at), " 1، ", w!(fn.count), " م."));
            return ("0".into(), Ty::Int);
        }
        (c, t)
    }

    fn num(&mut self, e: &Expr, what: &str) -> (String, Ty) {
        let (c, t) = self.val(e);
        if !is_num(t) {
            self.err("A003", e.span, format!("يجب أن يكون {what} عددًا، والقيمة هنا {}.", t.ar()), "استخدم رقم صحيح أو عشري.");
            return (c, Ty::Int);
        }
        (c, t)
    }

    fn int_arg(&mut self, e: &Expr, what: &str) -> String {
        let (c, t) = self.val(e);
        if t == Ty::Long && matches!(e.kind, ExprKind::Int(_)) {
            self.err("A004", e.span, format!("{what} أكبر مما تتحمله اللوحة (32 بت)."), "استخدم رقم بين -2147483648 و 2147483647.");
        } else if t != Ty::Int {
            self.err("A003", e.span, format!("يجب أن يكون {what} عددًا صحيحًا، والقيمة هنا {}.", t.ar()), "استخدم رقم صحيح بدون فاصلة عشرية.");
        }
        c
    }

    fn expr(&mut self, e: &Expr) -> (String, Ty) {
        match &e.kind {
            ExprKind::Int(n) => {
                // a literal past 32 bits is a Long (page 09: Int <- Long <- Float)
                if *n > i32::MAX as i64 || *n < i32::MIN as i64 {
                    return (format!("{n}LL"), Ty::Long);
                }
                (n.to_string(), Ty::Int)
            }
            ExprKind::BigInt(n) => {
                self.err("A004", e.span, "الرقم أكبر مما تتحمله اللوحة (64 بت).", "استخدم رقم بين -9223372036854775808 و 9223372036854775807، أو رقم عشري.");
                (n.to_string(), Ty::Int)
            }
            ExprKind::Float(f) => (float_lit(*f), Ty::Float),
            ExprKind::Bool(b) => ((if *b { "true" } else { "false" }).to_string(), Ty::Bool),
            ExprKind::Str(parts) => {
                if parts.iter().all(|p| matches!(p, StrPart::Text(_))) {
                    let s: String = parts
                        .iter()
                        .map(|p| match p {
                            StrPart::Text(t) => t.as_str(),
                            _ => "",
                        })
                        .collect();
                    (c_str(&s), Ty::Str)
                } else {
                    self.unsupported(e.span, "نص فيه {…}", concat!("النص ذو القيم بين أقواس {} يُستعمل مباشرة داخل «", w!(kw.say), "»."));
                    ("\"\"".into(), Ty::Str)
                }
            }
            ExprKind::Name(id) => self.name(id),
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::Neg => {
                    let (c, t) = self.num(expr, "المعامل مع علامة الناقص");
                    (format!("(-{c})"), t)
                }
                UnaryOp::Not => {
                    let (c, t) = self.val(expr);
                    if t != Ty::Bool {
                        self.err("A003", expr.span, concat!("«", w!(kw.not), "» تتطلب قيمة ", w!(kw.true), "/", w!(kw.false), "."), concat!("ضع شرطًا (مقارنة) بعد «", w!(kw.not), "»."));
                    }
                    (format!("(!{c})"), Ty::Bool)
                }
            },
            ExprKind::Binary { op, left, right } => self.binary(e, *op, left, right),
            ExprKind::Call { callee, args } => self.call(e, callee, args),
            ExprKind::List(_) | ExprKind::Dict(_) => {
                self.unsupported(e.span, "القوائم والقواميس", "لا تدعم اللوحة الصغيرة القوائم حاليًا. استخدم متغيرات منفصلة.");
                ("0".into(), Ty::Int)
            }
            ExprKind::Lambda { .. } => {
                self.unsupported(e.span, concat!("الدوال القصيرة (", w!(kw.gives), ")"), concat!("عرّف دالة عادية بـ«", w!(kw.define), "»."));
                ("0".into(), Ty::Int)
            }
            ExprKind::Cond { cond, then, other } => {
                let c = self.cond(cond);
                let (a, ta) = self.val(then);
                let (b, tb) = self.val(other);
                match if ta == tb { Some(ta) } else { join(ta, tb) } {
                    Some(t) => (format!("(({c}) ? {a} : {b})"), t),
                    None => {
                        self.err("A003", e.span, concat!("القيمتان قبل «", w!(kw.if), "» وبعد «", w!(kw.else), "» في هذا التعبير ليستا من نوع واحد على اللوحة."), "اجعل القيمتين عددين، أو نصين، أو صح/خطأ.");
                        ("0".into(), Ty::Int)
                    }
                }
            }
            ExprKind::Try(_) => {
                self.unsupported(e.span, w!(kw.try), concat!("الأخطاء كقيم (", w!(kw.success), "/", w!(kw.fail), ") غير متاحة على اللوحة."));
                ("0".into(), Ty::Int)
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => {
                self.unsupported(e.span, "الحقول والفهارس", "الأنواع المركبة غير مدعومة بعد.");
                ("0".into(), Ty::Int)
            }
        }
    }

    fn name(&mut self, id: &Ident) -> (String, Ty) {
        if let Some(key) = self.var_key(&id.name) {
            let t = self.vars[&key];
            return (self.mangle(&id.name), t);
        }
        // a bare name of a function without parameters is a call (`قل ف`), as on the computer
        if self.fns.get(&id.name).is_some_and(|f| f.params.is_empty()) {
            let e = Expr { kind: ExprKind::Name(id.clone()), span: id.span };
            return self.call_user(&e, id, &[]);
        }
        if let Some(mode) = pin_mode(&id.name) {
            return (mode.into(), Ty::Int);
        }
        self.err("A002", id.span, format!("لم يُعثر على المتغير «{}».", id.name), concat!("عرّفه أولًا بـ«", w!(kw.let), "» قبل استعماله."));
        ("0".into(), Ty::Int)
    }

    fn binary(&mut self, e: &Expr, op: BinOp, l: &Expr, r: &Expr) -> (String, Ty) {
        use BinOp::*;
        match op {
            Add | Sub | Mul => {
                let (a, ta) = self.num(l, "الطرف الأيمن");
                let (b, tb) = self.num(r, "الطرف الأيسر");
                let t = join(ta, tb).unwrap_or(Ty::Int);
                let sym = match op {
                    Add => "+",
                    Sub => "-",
                    _ => "*",
                };
                (format!("({a} {sym} {b})"), t)
            }
            Div => {
                let (a, _) = self.num(l, "الطرف الأيمن");
                let (b, _) = self.num(r, "الطرف الأيسر");
                (format!("((float){a} / {b})"), Ty::Float)
            }
            IntDiv => {
                let (a, ta) = self.num(l, "الطرف الأيمن");
                let (b, tb) = self.num(r, "الطرف الأيسر");
                if let Some(t) = int_join(ta, tb) {
                    (format!("nahj_floordiv{}({a}, {b})", self.help(0, t == Ty::Long)), t)
                } else {
                    (format!("floorf((float){a} / {b})"), Ty::Float)
                }
            }
            Mod => {
                let (a, ta) = self.num(l, "الطرف الأيمن");
                let (b, tb) = self.num(r, "الطرف الأيسر");
                if let Some(t) = int_join(ta, tb) {
                    (format!("nahj_mod{}({a}, {b})", self.help(1, t == Ty::Long)), t)
                } else {
                    (format!("fmodf((float){a}, (float){b})"), Ty::Float)
                }
            }
            Pow => {
                let (a, ta) = self.num(l, "الأساس");
                let (b, tb) = self.num(r, "الأس");
                if let Some(t) = int_join(ta, tb) {
                    (format!("nahj_ipow{}({a}, {b})", self.help(2, t == Ty::Long)), t)
                } else {
                    (format!("powf((float){a}, (float){b})"), Ty::Float)
                }
            }
            Eq | NotEq | Lt | LtEq | Gt | GtEq => {
                let (a, ta) = self.val(l);
                let (b, tb) = self.val(r);
                if join(ta, tb).is_none() || ta == Ty::Str {
                    self.err(
                        "A003",
                        e.span,
                        format!("لا يمكنك مقارنة {} مع {}.", ta.ar(), tb.ar()),
                        concat!("قارن أرقامًا بأرقام (أو ", w!(kw.true), "/", w!(kw.false), " بصح/خطأ بـ«", w!(kw.equals), "»)."),
                    );
                }
                if ta == Ty::Bool && !matches!(op, Eq | NotEq) {
                    self.err("A003", e.span, concat!("لا يمكنك مقارنة ", w!(kw.true), "/", w!(kw.false), " بـ«", w!(cmp.greater), "» أو «", w!(cmp.smaller), "»."), concat!("استخدم «", w!(kw.equals), "» أو «", w!(kw.no), " ", w!(kw.equals), "»."));
                }
                let sym = match op {
                    Eq => "==",
                    NotEq => "!=",
                    Lt => "<",
                    LtEq => "<=",
                    Gt => ">",
                    _ => ">=",
                };
                (format!("({a} {sym} {b})"), Ty::Bool)
            }
            And | Or => {
                let (a, ta) = self.val(l);
                let (b, tb) = self.val(r);
                for (t, x) in [(ta, l), (tb, r)] {
                    if t != Ty::Bool {
                        self.err("A003", x.span, format!("«{kw_and}/{kw_or}» تتطلب قيم {kw_true}/{kw_false}، والقيمة هنا {}.", t.ar(), kw_and = w!(kw.and), kw_or = w!(kw.or), kw_true = w!(kw.true), kw_false = w!(kw.false)), "ضع مقارنة على كل طرف.");
                    }
                }
                (format!("({a} {} {b})", if op == And { "&&" } else { "||" }), Ty::Bool)
            }
            In => {
                self.unsupported(e.span, w!(kw.within), "القوائم غير مدعومة على اللوحة.");
                ("false".into(), Ty::Bool)
            }
        }
    }

    // ----- calls --------------------------------------------------------------

    fn call(&mut self, e: &Expr, callee: &Expr, args: &[Arg]) -> (String, Ty) {
        let ExprKind::Call { .. } = &e.kind else { unreachable!() };
        let ExprKind::Name(id) = &callee.kind else {
            self.unsupported(callee.span, "استدعاء قيمة", "استدعِ الدوال بأسمائها.");
            return ("0".into(), Ty::Int);
        };
        if self.fns.contains_key(&id.name) {
            return self.call_user(e, id, args);
        }
        let f = fold(crate::words::canon(&id.name));
        if let Some(r) = self.low_call(e, id, &f, args) {
            return r;
        }
        // one positional or `من`/`على`-style prepositional argument by name
        let find = |n: &str| args.iter().find(|a| a.name.as_ref().map(|x| x.name.as_str()) == Some(n)).map(|a| &a.value);
        let first = args.iter().find(|a| a.name.is_none()).map(|a| &a.value);
        match f.as_str() {
            x if x == fold(w!(lib.arduino.set)) => {
                let (Some(p), Some(m)) = (first, find(wn!(kw.on))) else {
                    self.err("A005", e.span, concat!("«", w!(lib.arduino.set), "» تتطلب رقم المنفذ و«", w!(kw.on), "» والوضع."), concat!("مثال: ", w!(lib.arduino.set), " 2 ", w!(kw.on), " ", w!(lib.arduino.output)));
                    return ("".into(), Ty::Void);
                };
                let pc = self.int_arg(p, "رقم المنفذ");
                let mode = match &m.kind {
                    ExprKind::Name(n) => pin_mode(&n.name),
                    _ => None,
                };
                let Some(mode) = mode else {
                    self.err("A005", m.span, concat!("يجب أن يكون وضع المنفذ «", w!(lib.arduino.output), "» أو «", w!(lib.arduino.input), "» أو «", w!(lib.arduino.pullup), "»."), concat!("مثال: ", w!(lib.arduino.set), " 2 ", w!(kw.on), " ", w!(lib.arduino.output)));
                    return ("".into(), Ty::Void);
                };
                (format!("pinMode({pc}, {mode})"), Ty::Void)
            }
            x if x == fold(w!(lib.arduino.on)) || x == fold(w!(lib.arduino.off)) => {
                let Some(p) = first else {
                    self.err("A005", e.span, format!("«{}» تتطلب رقم المنفذ.", id.name), concat!("مثال: ", w!(lib.arduino.on), " 2"));
                    return ("".into(), Ty::Void);
                };
                let pc = self.int_arg(p, "رقم المنفذ");
                let level = if x == fold(w!(lib.arduino.on)) { "HIGH" } else { "LOW" };
                (format!("digitalWrite({pc}, {level})"), Ty::Void)
            }
            x if x == fold(WAIT_FN) => {
                let Some(p) = first else {
                    self.err("A005", e.span, concat!("«", w!(lib.arduino.wait), "» تتطلب المدة بالملّي ثانية."), concat!("مثال: ", w!(lib.arduino.wait), " 500"));
                    return ("".into(), Ty::Void);
                };
                let ms = self.int_arg(p, "مدة الانتظار");
                (format!("delay({ms})"), Ty::Void)
            }
            x if x == fold(w!(lib.arduino.read)) || x == fold(w!(lib.arduino.analog)) => {
                let Some(p) = find(wn!(kw.from)).or(if x == fold(w!(lib.arduino.analog)) { first } else { None }) else {
                    self.err("A005", e.span, format!("«{}» تتطلب «{kw_from}» ورقم المنفذ.", id.name, kw_from = w!(kw.from)), concat!("مثال: ", w!(lib.arduino.read), " ", w!(kw.from), " 4"));
                    return ("0".into(), Ty::Int);
                };
                let pc = self.int_arg(p, "رقم المنفذ");
                let func = if x == fold(w!(lib.arduino.read)) { "digitalRead" } else { "analogRead" };
                (format!("{func}({pc})"), Ty::Int)
            }
            x if x == fold(w!(fn.int)) || x == fold(w!(fn.float)) => {
                let Some(p) = first else {
                    self.err("A005", e.span, format!("«{}» تتطلب قيمة.", id.name), concat!("مثال: ", w!(fn.int), " 2.5"));
                    return ("0".into(), Ty::Int);
                };
                let (c, t) = self.num(p, "القيمة");
                if x == fold(w!(fn.int)) && matches!(t, Ty::Int | Ty::Long) {
                    (c, t)
                } else if x == fold(w!(fn.int)) {
                    (format!("((int32_t){c})"), Ty::Int)
                } else {
                    (format!("((float){c})"), Ty::Float)
                }
            }
            x if x == fold(SAY_FN) => {
                self.err("A003", e.span, concat!("«", w!(kw.say), "» جملة مستقلة لا تعيد قيمة."), "اكتبها في سطر مستقل.");
                ("".into(), Ty::Void)
            }
            _ => {
                self.unsupported(
                    id.span,
                    &id.name,
                    concat!("هذه الدالة ليست من مفردات أردوينو أو من دوالك. المتاح: ", w!(lib.arduino.set), "، ", w!(lib.arduino.on), "، ", w!(lib.arduino.off), "، ", w!(lib.arduino.wait), "، ", w!(lib.arduino.read), "، ", w!(lib.arduino.analog), "، ", w!(fn.int), "، ", w!(fn.float), "، ", w!(kw.say), "."),
                );
                ("0".into(), Ty::Int)
            }
        }
    }

    fn call_user(&mut self, e: &Expr, id: &Ident, args: &[Arg]) -> (String, Ty) {
        let (nparams, ret) = {
            let s = &self.fns[&id.name];
            (s.params.len(), s.ret)
        };
        let mut slots: Vec<Option<Expr>> = vec![None; nparams];
        for a in args {
            let idx = {
                let s = &self.fns[&id.name];
                match &a.name {
                    None => s.params.iter().position(|p| p.prep.is_none()),
                    Some(n) => s.params.iter().position(|p| p.prep.as_deref() == Some(n.name.as_str())),
                }
            };
            match idx {
                Some(i) if slots[i].is_none() => slots[i] = Some(a.value.clone()),
                _ => {
                    let what = a.name.as_ref().map(|n| format!("«{}»", n.name)).unwrap_or_else(|| "القيمة".into());
                    self.err("A005", a.value.span, format!("{what} لا تطابق ما تطلبه الدالة «{}».", id.name), "اكتب كل قيمة بعد حرف الجر الصحيح، وأعطِ الدالة عدد القيم الذي تحتاجه.");
                }
            }
        }
        let mut codes = vec![];
        for i in 0..nparams {
            let (pname, default) = {
                let p = &self.fns[&id.name].params[i];
                (p.name.clone(), p.default.clone())
            };
            let from_default = slots[i].is_none();
            let Some(arg) = slots[i].clone().or(default) else {
                self.err("A005", e.span, format!("تنقص قيمة «{pname}» عند استدعاء «{}».", id.name), "أعطِ كل معاملات الدالة قيمًا.");
                codes.push("0".to_string());
                continue;
            };
            let (c, t) = if from_default {
                // القيمة الافتراضية تُحسب في نطاق الدالة المستدعاة: المعاملات السابقة تُمرَّر إلى دالة مغلّفة بأسمائها
                let saved = std::mem::replace(&mut self.ctx, id.name.clone());
                let (c, t) = self.val(&arg);
                self.ctx = saved;
                if i == 0 {
                    (c, t)
                } else {
                    let mut ps: Vec<String> = vec![];
                    for k in 0..i {
                        let (pn, pt) = {
                            let p = &self.fns[&id.name].params[k];
                            (p.name.clone(), p.ty)
                        };
                        ps.push(format!("{} {}", pt.c(), self.mangle(&pn)));
                    }
                    (format!("([]({}) {{ return {c}; }})({})", ps.join(", "), codes[..i].join(", ")), t)
                }
            } else {
                self.val(&arg)
            };
            let cur = self.fns[&id.name].params[i].ty;
            match join(cur, t) {
                Some(j) => {
                    if j != cur {
                        self.fns.get_mut(&id.name).unwrap().params[i].ty = j;
                        self.changed = true;
                    }
                }
                None => self.err(
                    "A003",
                    arg.span,
                    format!("المعامل «{pname}» نوعه {}، والقيمة {}.", cur.ar(), t.ar()),
                    "استخدم النوع نفسه في كل استدعاءات الدالة.",
                ),
            }
            codes.push(c);
        }
        self.calls.push((self.ctx.clone(), id.name.clone()));
        (format!("{}({})", self.mangle(&id.name), codes.join(", ")), ret)
    }

    // ----- statements ------------------------------------------------------------

    fn block(&mut self, b: &Block, out: &mut Vec<String>, ind: usize) {
        self.scopes.push(HashSet::new());
        for s in b {
            self.stmt(s, out, ind, false);
        }
        self.scopes.pop();
    }

    fn stmt(&mut self, s: &Stmt, out: &mut Vec<String>, ind: usize, top: bool) {
        match &s.kind {
            StmtKind::Bind { mutable, name, value, .. } => self.bind(s, *mutable, name, value, out, ind, top),
            StmtKind::Assign { target, value, .. } => {
                let ExprKind::Name(id) = &target.kind else {
                    self.unsupported(target.span, "الإسناد لحقل", "الأنواع المركبة غير مدعومة حاليًا. استخدم متغيرات عادية.");
                    return;
                };
                let Some(key) = self.var_key(&id.name) else {
                    self.err("A002", id.span, format!("لم يُعثر على المتغير «{}».", id.name), concat!("عرّفه أولًا بـ«", w!(kw.let), "»."));
                    return;
                };
                if self.consts.contains_key(&key) {
                    self.err("A007", id.span, format!("«{}» ثابت لا يتغيّر.", id.name), concat!("عرّفه بـ«", w!(kw.let), "» إن أردت تغييره."));
                    return;
                }
                let (c, t) = self.val(value);
                let cur = self.vars[&key];
                if join(cur, t).is_none() {
                    self.err("A003", value.span, format!("المتغير «{}» من نوع {}، لكنك أعطيته قيمة من نوع {}.", id.name, cur.ar(), t.ar()), "أعطِ المتغير قيمة من النوع نفسه الذي بدأ به.");
                    return;
                }
                self.set_var(&id.name, t);
                push(out, ind, format!("{} = {c};", self.mangle(&id.name)));
            }
            StmtKind::Expr(e) => self.expr_stmt(e, out, ind),
            StmtKind::If { branches, else_block } => {
                for (i, (cond, body)) in branches.iter().enumerate() {
                    let c = self.cond(cond);
                    let head = if i == 0 { format!("if ({c}) {{") } else { format!("}} else if ({c}) {{") };
                    push(out, ind, head);
                    self.block(body, out, ind + 1);
                }
                if let Some(b) = else_block {
                    push(out, ind, "} else {");
                    self.block(b, out, ind + 1);
                }
                push(out, ind, "}");
            }
            StmtKind::While { cond, body, .. } => {
                let c = self.cond(cond);
                push(out, ind, format!("while ({c}) {{"));
                self.block(body, out, ind + 1);
                push(out, ind, "}");
            }
            StmtKind::For { var, iter, body, .. } => self.for_stmt(s, var, iter, body, out, ind, top),
            StmtKind::Break => push(out, ind, "break;"),
            StmtKind::Continue => push(out, ind, "continue;"),
            StmtKind::Return(v) => self.ret(s, v.as_ref(), out, ind),
            StmtKind::Fn(def) => {
                if top {
                    // handled by gen_program
                } else {
                    self.err("A006", def.span, concat!("«", w!(kw.define), "» تُكتب فقط في المستوى الأول من الملف."), "ضع تعريف الدالة خارج الحلقات والشروط.");
                }
            }
            StmtKind::Type(_) => self.unsupported(s.span, w!(kw.type), "الأنواع المركبة غير مدعومة حاليًا. استخدم متغيرات عادية."),
            StmtKind::Enum(_) => self.unsupported(s.span, concat!("تعداد (", w!(kw.type), " ... ", w!(kw.either), ")"), "استخدم أرقامًا ثابتة بدل الحالات."),
            StmtKind::Match { .. } => self.unsupported(s.span, concat!(w!(kw.match), "/", w!(kw.case)), concat!("استخدم ", w!(kw.if), " / ", w!(kw.else), " ", w!(kw.if), ".")),
            StmtKind::Use { path } => self.use_lib(s, path),
            StmtKind::Test { .. } => self.unsupported(s.span, "اختبار", "تعمل الاختبارات على الكمبيوتر فقط."),
            StmtKind::Law(_) | StmtKind::Example(_) => {}
        }
    }

    fn cond(&mut self, e: &Expr) -> String {
        let (c, t) = self.val(e);
        if t != Ty::Bool {
            self.err("A003", e.span, format!("يجب أن يكون الشرط {kw_true}/{kw_false}، والقيمة هنا {}.", t.ar(), kw_true = w!(kw.true), kw_false = w!(kw.false)), concat!("استخدم مقارنة، مثل: س ", w!(cmp.greater), " ", w!(kw.from), " 0."));
        }
        // drop one redundant outer parenthesis pair for readable output
        if c.starts_with('(') && c.ends_with(')') && balanced_outer(&c) {
            c[1..c.len() - 1].to_string()
        } else {
            c
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn bind(&mut self, s: &Stmt, mutable: bool, name: &Ident, value: &Expr, out: &mut Vec<String>, ind: usize, top: bool) {
        if self.bind_buffer(mutable, name, value, out, ind) {
            return;
        }
        let (c, t) = self.val(value);
        if self.scopes.last().map_or(false, |sc| sc.contains(&name.name)) {
            self.err("A007", name.span, format!("«{}» معرّف سابقًا في الموضع نفسه.", name.name), concat!("غيّر الاسم أو اكتب «{} = ...» بدون «", w!(kw.let), "» للتغيير.").replace("{}", &name.name));
            return;
        }
        if let Some(sc) = self.scopes.last_mut() {
            sc.insert(name.name.clone());
        }
        let vt = self.declare_var(&name.name, t);
        if !mutable {
            self.consts.insert(vkey(&self.ctx, &name.name), ());
        }
        let cname = self.mangle(&name.name);
        if top && !self.in_fn {
            // top level: a C++ global (visible to loop() and the functions)
            let literal = matches!(value.kind, ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_))
                || matches!(&value.kind, ExprKind::Str(p) if p.iter().all(|x| matches!(x, StrPart::Text(_))));
            if literal {
                self.o.globals.push((cname, vt, Some(c), name.name.clone()));
            } else {
                self.o.globals.push((cname.clone(), vt, None, name.name.clone()));
                push(out, ind, format!("{cname} = {c};"));
            }
        } else {
            let _ = s;
            push(out, ind, format!("{} {cname} = {c};", vt.c()));
        }
    }

    fn expr_stmt(&mut self, e: &Expr, out: &mut Vec<String>, ind: usize) {
        if let ExprKind::Call { callee, args } = &e.kind {
            if let ExprKind::Name(id) = &callee.kind {
                if !self.fns.contains_key(&id.name) && fold(&id.name) == fold(SAY_FN) {
                    self.say(args, out, ind);
                    return;
                }
            }
        }
        let (c, _t) = self.expr(e);
        // a bare name of a function without parameters is a call too
        let zero_call = matches!(&e.kind, ExprKind::Name(n) if self.var_key(&n.name).is_none() && self.fns.contains_key(&n.name));
        if zero_call || matches!(e.kind, ExprKind::Call { .. }) {
            push(out, ind, format!("{c};"));
        } else {
            self.err("A001", e.span, "هذا التعبير لا ينفّذ أمرًا بمفرده.", concat!("اكتب أمرًا (", w!(lib.arduino.on), "، ", w!(kw.say), "، ...) أو إسنادًا."));
        }
    }

    fn say(&mut self, args: &[Arg], out: &mut Vec<String>, ind: usize) {
        // flatten into print items; the very last plain item uses println
        enum Item {
            Text(String),
            Val(String, Ty),
        }
        let mut items: Vec<Item> = vec![];
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                items.push(Item::Text(" ".into()));
            }
            match &a.value.kind {
                ExprKind::Str(parts) => {
                    for p in parts {
                        match p {
                            StrPart::Text(t) => items.push(Item::Text(t.clone())),
                            StrPart::Expr(x) => {
                                let (c, t) = self.val(x);
                                items.push(Item::Val(c, t));
                            }
                        }
                    }
                }
                _ => {
                    let (c, t) = self.val(&a.value);
                    items.push(Item::Val(c, t));
                }
            }
        }
        // merge adjacent text
        let mut merged: Vec<Item> = vec![];
        for it in items {
            match (merged.last_mut(), it) {
                (Some(Item::Text(a)), Item::Text(b)) => a.push_str(&b),
                (_, it) => merged.push(it),
            }
        }
        let n = merged.len();
        if n == 0 {
            push(out, ind, "Serial.println();");
            return;
        }
        for (i, it) in merged.into_iter().enumerate() {
            let f = if i + 1 == n { "println" } else { "print" };
            match it {
                Item::Text(t) => push(out, ind, format!("Serial.{f}({});", c_str(&t))),
                Item::Val(c, Ty::Bool) => push(out, ind, format!("Serial.{f}({c} ? \"{kw_true}\" : \"{kw_false}\");", kw_true = w!(kw.true), kw_false = w!(kw.false))),
                Item::Val(c, _) => push(out, ind, format!("Serial.{f}({c});")),
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn for_stmt(&mut self, s: &Stmt, var: &Ident, iter: &Expr, body: &Block, out: &mut Vec<String>, ind: usize, top: bool) {
        // `كل لحظة` is handled by gen_program; here it is misplaced
        if let ExprKind::Call { callee, .. } = &iter.kind {
            if matches!(&callee.kind, ExprKind::Name(n) if n.name == EVERY_MOMENT_FN) {
                let _ = top;
                self.err("A006", s.span, concat!("«", w!(ctx.every), " ", w!(ctx.moment), "» تُكتب فقط في المستوى الأول من الملف."), "اكتبها مرة واحدة خارج الشروط والحلقات والدوال.");
                return;
            }
        }
        let range = match &iter.kind {
            ExprKind::Call { callee, args } if args.len() == 2 => match &callee.kind {
                ExprKind::Name(n) => crate::parser::range_direction(&n.name).map(|down| (&args[0].value, &args[1].value, down)),
                _ => None,
            },
            _ => None,
        };
        let Some((a, b, down)) = range else {
            self.unsupported(iter.span, concat!(w!(kw.for), " … ", w!(kw.in), " قائمة"), concat!("استخدم «", w!(kw.for), " س ", w!(kw.from), " 1 ", w!(kw.to), " 10» أو «", w!(kw.repeat), " 5 ", w!(kw.times), "»."));
            return;
        };
        let is_repeat = var.name.starts_with('%');
        let vname = if is_repeat {
            self.tmp += 1;
            format!("nahj_i{}", self.tmp)
        } else {
            self.mangle(&var.name)
        };
        let ac = self.int_arg(a, "بداية المدى");
        let bc = self.int_arg(b, "نهاية المدى");
        // `من أ إلى ب` runs while v <= b (so it is empty when a > b); `من أ نزولا إلى ب` while v >= b (empty when a < b)
        let (cmp, step) = if down { (">=", "--") } else { ("<=", "++") };
        // a body that writes to the loop variable must not steer the loop: it counts with a hidden counter, and the variable is a copy
        let hidden = !is_repeat && assigns_name(body, &var.name);
        let mut copy = None;
        // a bound that is not a literal, or a literal at the edge of int32_t, could make `++v` overflow (undefined) and the loop endless:
        // such a loop counts with a 64-bit hidden counter and the variable is a copy of it
        let lit = |e: &Expr| if let ExprKind::Int(v) = &e.kind { Some(*v) } else { None };
        let edge = |v: Option<i64>| v.is_none_or(|v| v >= i32::MAX as i64 || v <= i32::MIN as i64);
        let wide = edge(lit(a)) || edge(lit(b));
        let head = if is_repeat && !wide {
            // the count is computed once, before the first round (as in nahj)
            self.tmp += 1;
            let k = self.tmp;
            format!("for (int32_t {vname} = 1, nahj_e{k} = {bc}; {vname} <= nahj_e{k}; ++{vname}) {{")
        } else if is_repeat {
            self.tmp += 1;
            let k = self.tmp;
            format!("for (int64_t {vname} = 1, nahj_e{k} = {bc}; {vname} <= nahj_e{k}; ++{vname}) {{")
        } else if hidden || wide {
            self.tmp += 1;
            let k = self.tmp;
            let t = if wide { "int64_t" } else { "int32_t" };
            copy = Some(format!("int32_t {vname} = nahj_c{k};"));
            format!("for ({t} nahj_c{k} = {ac}, nahj_e{k} = {bc}; nahj_c{k} {cmp} nahj_e{k}; {step}nahj_c{k}) {{")
        } else if matches!((&a.kind, &b.kind), (ExprKind::Int(_), ExprKind::Int(_))) {
            format!("for (int32_t {vname} = {ac}; {vname} {cmp} {bc}; {step}{vname}) {{")
        } else {
            // the end is computed once, before the first round
            self.tmp += 1;
            let k = self.tmp;
            format!("for (int32_t {vname} = {ac}, nahj_e{k} = {bc}; {vname} {cmp} nahj_e{k}; {step}{vname}) {{")
        };
        push(out, ind, head);
        if let Some(c) = copy {
            push(out, ind + 1, c);
        }
        self.scopes.push(HashSet::new());
        if !is_repeat {
            self.scopes.last_mut().unwrap().insert(var.name.clone());
            self.declare_var(&var.name, Ty::Int);
        }
        for st in body {
            self.stmt(st, out, ind + 1, false);
        }
        self.scopes.pop();
        push(out, ind, "}");
    }

    fn ret(&mut self, s: &Stmt, v: Option<&Expr>, out: &mut Vec<String>, ind: usize) {
        match v {
            None => {
                if self.in_fn {
                    self.ret_void = true;
                }
                push(out, ind, "return;");
            }
            Some(e) => {
                if !self.in_fn {
                    self.err("A006", s.span, concat!("«", w!(kw.return), "» مع قيمة تُكتب داخل دالة فقط."), concat!("في البرنامج الرئيسي اكتب «", w!(kw.return), "» دون قيمة، أو ضع الحساب في دالة."));
                    return;
                }
                let (c, t) = self.val(e);
                match self.ret_val {
                    None => self.ret_val = Some(t),
                    Some(old) => match join(old, t) {
                        Some(j) => self.ret_val = Some(j),
                        None => self.err("A003", e.span, format!("تعيد الدالة {}، وتعيد هنا {}.", old.ar(), t.ar()), "أرجع النوع نفسه من كل موضع."),
                    },
                }
                push(out, ind, format!("return {c};"));
            }
        }
    }

    // ----- program -------------------------------------------------------------------

    fn gen_fn(&mut self, def: &FnDef) {
        self.ctx = def.name.name.clone();
        self.in_fn = true;
        self.ret_val = None;
        self.ret_void = false;
        let mut sc = HashSet::new();
        let mut params = vec![];
        for (i, p) in def.params.iter().enumerate() {
            let t = {
                let cur = self.fns[&def.name.name].params[i].ty;
                let cur = match &p.default {
                    Some(d) => {
                        let (_, dt) = self.val(d);
                        join(cur, dt).unwrap_or(cur)
                    }
                    None => cur,
                };
                cur
            };
            self.fns.get_mut(&def.name.name).unwrap().params[i].ty = t;
            self.vars.insert(vkey(&self.ctx, &p.name.name), t);
            sc.insert(p.name.name.clone());
            params.push(format!("{} {}", t.c(), self.mangle(&p.name.name)));
        }
        self.scopes.push(sc);
        let mut body = vec![];
        for st in &def.body {
            self.stmt(st, &mut body, 1, false);
        }
        self.scopes.pop();
        let ret = match (self.ret_val, self.ret_void) {
            (Some(t), false) => t,
            (Some(_), true) => {
                self.err("A003", def.span, "تعيد الدالة قيمة في موضع، ولا تعيد قيمة في موضع آخر.", "أرجع قيمة من كل المواضع، أو لا تُرجع أي قيمة.");
                Ty::Void
            }
            (None, _) => Ty::Void,
        };
        let sig = self.fns.get_mut(&def.name.name).unwrap();
        if sig.ret != ret {
            sig.ret = ret;
            self.changed = true;
        }
        let head = format!("{} {}({}) {{", ret.c(), self.mangle(&def.name.name), params.join(", "));
        let mut lines = vec![head];
        lines.extend(body);
        lines.push("}".into());
        self.o.fns.push((def.name.name.clone(), lines));
        self.ctx = String::new();
        self.in_fn = false;
    }

    fn gen_program(&mut self, prog: &Program) {
        self.o = Out::default();
        self.errors.clear();
        self.ctx = String::new();
        self.in_fn = false;
        self.tmp = 0;
        self.libs = [false; 3];
        self.calls.clear();
        self.buf_fns.clear();
        self.buf_seen.clear();
        self.scopes = vec![HashSet::new()];
        // register functions first (they may be called before their definition)
        for s in &prog.stmts {
            if let StmtKind::Fn(def) = &s.kind {
                if def.mutating {
                    self.unsupported(def.span, w!(kw.modify), "الدوال التي تعدّل معاملاتها غير مدعومة حاليًا.");
                }
                if !self.fns.contains_key(&def.name.name) {
                    let params = def
                        .params
                        .iter()
                        .map(|p| PInfo { name: p.name.name.clone(), prep: p.prep.clone(), ty: Ty::Int, default: p.default.clone() })
                        .collect();
                    self.fns.insert(def.name.name.clone(), Sig { params, ret: Ty::Void, span: def.span });
                    self.changed = true;
                } else if self.fns[&def.name.name].span != def.span {
                    self.err("A007", def.name.span, format!("الدالة «{}» معرّفة مرتين.", def.name.name), "غيّر اسم إحداهما.");
                }
            }
        }
        let mut setup = vec![];
        let mut seen_top: HashSet<String> = HashSet::new();
        for s in &prog.stmts {
            match &s.kind {
                StmtKind::Fn(def) => self.gen_fn(def),
                StmtKind::For { iter, body, .. } if is_every_moment(iter) => {
                    let mut lines = vec![];
                    self.scopes.push(HashSet::new());
                    for st in body {
                        self.stmt(st, &mut lines, 1, false);
                    }
                    self.scopes.pop();
                    self.o.loops.push(lines);
                }
                StmtKind::Bind { name, .. } => {
                    if !seen_top.insert(name.name.clone()) {
                        self.err("A007", name.span, format!("«{}» معرّف سابقًا في الموضع نفسه.", name.name), "غيّر الاسم.");
                        continue;
                    }
                    self.stmt(s, &mut setup, 1, true);
                }
                _ => self.stmt(s, &mut setup, 1, true),
            }
        }
        self.o.setup = setup;
    }
}

fn is_every_moment(iter: &Expr) -> bool {
    matches!(&iter.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Name(n) if n.name == EVERY_MOMENT_FN))
}

/// `(a) + (b)` starts and ends with a paren but they are not a pair; true only for `( ... )` wrapping all.
fn balanced_outer(s: &str) -> bool {
    let mut depth = 0i32;
    let n = s.chars().count();
    for (i, ch) in s.chars().enumerate() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 && i + 1 != n {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Translate a parsed program to Arduino C++ (`main.cpp` text) for `board`.
pub fn transpile(prog: &Program, board: &Board) -> Result<String, Vec<Diagnostic>> {
    let mut g = Gen::new();
    for _ in 0..12 {
        g.changed = false;
        g.gen_program(prog);
        if !g.changed {
            break;
        }
    }
    if g.changed {
        // did not converge (should not happen: types only grow); fall through with what we have
        g.errors.push(Diagnostic::error("A004", Span::default(), "لم تستطع نهج معرفة نوع بعض المتغيرات في برنامجك، فلا يمكن تحويله إلى أردوينو.").with_help("اجعل كل متغير يحمل نوعًا واحدًا فقط، كأن يكون عددًا دائمًا أو نصًا دائمًا."));
    }
    g.check_buffer_recursion();
    if !g.errors.is_empty() {
        return Err(g.errors);
    }
    Ok(render(&mut g, board))
}

fn render(g: &mut Gen, board: &Board) -> String {
    let mut s = String::new();
    s.push_str("// مولَّد من نهج (lang0 أردوينو): لا تعدّل هذا الملف يدويًا.\n");
    s.push_str("// ملاحظة: الأعداد الصحيحة هنا محدودة بـ٣٢ بت (int32_t) وتلتف دون تنبيه. نهج على الكمبيوتر يستعمل أعدادًا بلا حد ثابت وخطأ X004.
");
    s.push_str("#include <Arduino.h>\n#include <math.h>\n\n");
    let helpers = low::render_helpers(&mut g.o.need) + &g.render_bufs();
    if !helpers.is_empty() {
        s.push_str(&helpers);
        s.push('\n');
    }
    let globals = std::mem::take(&mut g.o.globals);
    for (cname, ty, init, orig) in &globals {
        // type may have been widened after the line was produced: always take the final one
        let key = vkey("", orig);
        let t = g.vars.get(&key).copied().unwrap_or(*ty);
        match init {
            Some(v) => s.push_str(&format!("{} {cname} = {v}; // {orig}\n", t.c())),
            None => s.push_str(&format!("{} {cname}; // {orig}\n", t.c())),
        }
    }
    if !globals.is_empty() {
        s.push('\n');
    }
    // prototypes, in definition order
    let mut protos = vec![];
    for (name, lines) in &g.o.fns {
        let head = lines[0].trim_end_matches(" {");
        protos.push(format!("{head}; // {name}"));
    }
    for p in &protos {
        s.push_str(p);
        s.push('\n');
    }
    if !protos.is_empty() {
        s.push('\n');
    }
    for (name, lines) in &g.o.fns {
        s.push_str(&format!("// {name}\n"));
        for l in lines {
            s.push_str(l);
            s.push('\n');
        }
        s.push('\n');
    }
    s.push_str("void setup() {\n");
    s.push_str(&format!("    Serial.begin({});\n", board.baud));
    for l in &g.o.setup {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("}\n\n");
    if s.contains("int64_t") || g.o.loops.iter().flatten().any(|l| l.contains("int64_t")) {
        // only programs that use the long integer get the third line (the first two say the same about 32 bits)
        let at = s.find("#include").unwrap_or(0);
        s.insert_str(at, "// تعيد «ط32» و«ص64» والعدّادات عددًا صحيحًا طويلًا من 64 بت (int64_t) يلتف دون تنبيه.\n");
    }
    if g.o.loops.is_empty() {
        s.push_str("void loop() {}\n");
    } else {
        s.push_str("void loop() {\n");
        let many = g.o.loops.len() > 1;
        for body in &g.o.loops {
            if many {
                s.push_str("    {\n");
            }
            for l in body {
                if many {
                    s.push_str("    ");
                }
                s.push_str(l);
                s.push('\n');
            }
            if many {
                s.push_str("    }\n");
            }
        }
        s.push_str("}\n");
    }
    s
}

/// Parse `src` and translate it (convenience for the CLI and tests).
pub fn transpile_source(src: &str, file: crate::span::FileId, board: &Board) -> Result<String, Vec<Diagnostic>> {
    let prog = crate::parser::parse(src, file)?;
    transpile(&prog, board)
}

mod low;
#[cfg(test)]
mod tests;

/// Both sides integers: the wider of the two (`None`: a decimal is involved).
fn int_join(a: Ty, b: Ty) -> Option<Ty> {
    match (a, b) {
        (Ty::Int, Ty::Int) => Some(Ty::Int),
        (Ty::Int | Ty::Long, Ty::Int | Ty::Long) => Some(Ty::Long),
        _ => None,
    }
}

/// Does a block assign (anywhere inside it) to the name?
fn assigns_name(body: &[Stmt], name: &str) -> bool {
    body.iter().any(|s| match &s.kind {
        StmtKind::Assign { target, .. } => matches!(&target.kind, ExprKind::Name(n) if n.name == name),
        StmtKind::If { branches, else_block } => {
            branches.iter().any(|(_, b)| assigns_name(b, name)) || else_block.as_ref().map_or(false, |b| assigns_name(b, name))
        }
        StmtKind::While { body, .. } | StmtKind::For { body, .. } => assigns_name(body, name),
        _ => false,
    })
}
