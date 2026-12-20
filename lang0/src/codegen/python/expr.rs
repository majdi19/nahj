//! Expressions: Nahj AST -> Python source with operator precedence.

use super::infer::{kw_start, map_args, map_fields, Member};
use super::*;

pub(super) const P_LAMBDA: u8 = 0;
pub(super) const P_TERN: u8 = 1;
pub(super) const P_OR: u8 = 2;
pub(super) const P_AND: u8 = 3;
pub(super) const P_NOT: u8 = 4;
pub(super) const P_CMP: u8 = 5;
pub(super) const P_ADD: u8 = 9;
pub(super) const P_MUL: u8 = 10;
pub(super) const P_UNARY: u8 = 11;
pub(super) const P_POW: u8 = 12;
pub(super) const P_POST: u8 = 13;
pub(super) const P_ATOM: u8 = 14;

pub(super) type PE = (String, u8);

fn dummy() -> PE {
    ("None".to_string(), P_ATOM)
}

fn prep<'a>(args: &'a [Arg], n: &str) -> Option<&'a Expr> {
    args.iter().find(|a| a.name.as_ref().map_or(false, |x| x.name == n)).map(|a| &a.value)
}

/// A number written in the code (`5`, `-3`): it cannot be beyond i64 unless it is a big literal, which the lexer already refused.
fn is_written_int(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Unary { op: UnaryOp::Neg, expr } => matches!(expr.kind, ExprKind::Int(_)),
        _ => false,
    }
}

fn pos0(args: &[Arg]) -> Option<&Expr> {
    args.iter().find(|a| a.name.is_none()).map(|a| &a.value)
}

impl Gen {
    pub(super) fn quote(&self) -> char {
        if self.fstr == 0 {
            '"'
        } else {
            '\''
        }
    }

    pub(super) fn exp(&mut self, e: &Expr, min: u8) -> String {
        let (s, p) = self.ex(e);
        if p < min {
            format!("({s})")
        } else {
            s
        }
    }

    pub(super) fn ex(&mut self, e: &Expr) -> PE {
        match &e.kind {
            ExprKind::Int(n) => (n.to_string(), P_ATOM),
            ExprKind::BigInt(n) => {
                self.need("bigprint");
                (n.to_string(), P_ATOM)
            }
            ExprKind::Float(f) => (format!("{:?}", f), P_ATOM),
            ExprKind::Bool(b) => ((if *b { "True" } else { "False" }).to_string(), P_ATOM),
            ExprKind::Str(parts) => self.str_expr(parts),
            ExprKind::Name(id) => self.name_expr(id),
            ExprKind::List(items) => {
                let v: Vec<String> = items.iter().map(|i| self.stored(i, None)).collect();
                (format!("[{}]", v.join(", ")), P_ATOM)
            }
            ExprKind::Dict(pairs) => {
                let v: Vec<String> = pairs
                    .iter()
                    .map(|(k, x)| {
                        let k = self.exp(k, P_TERN);
                        let x = self.stored(x, None);
                        format!("{k}: {x}")
                    })
                    .collect();
                (format!("{{{}}}", v.join(", ")), P_ATOM)
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::Neg => (format!("-{}", self.exp(expr, P_UNARY)), P_UNARY),
                UnaryOp::Not => (format!("not {}", self.bool_operand(expr, P_NOT, true)), P_NOT),
            },
            ExprKind::Binary { op, left, right } => self.binary(*op, left, right),
            ExprKind::Call { callee, args } => self.gen_call(e, callee, args),
            ExprKind::Try(inner) => self.gen_try(inner, e.span),
            ExprKind::Cond { cond, then, other } => {
                let c = self.exp(cond, P_OR);
                // a branch may not hoist statements: they would run whichever branch is chosen
                self.nohoist += 1;
                let x = self.exp(then, P_OR);
                let y = self.exp(other, P_TERN);
                self.nohoist -= 1;
                (format!("({x} if {c} else {y})"), P_POST)
            }
            ExprKind::Lambda { params, body } => {
                let caps = self.captures(params, body);
                self.push_scope();
                self.cur().used.extend(caps.iter().map(|c| c.0.clone()));
                let mut ps: Vec<String> = params
                    .iter()
                    .map(|p| {
                        let (py, _) = self.declare(&p.name, true);
                        py
                    })
                    .collect();
                ps.extend(caps.iter().map(|(c, v)| format!("{c}={v}")));
                self.nohoist += 1;
                let b = self.exp(body, P_TERN);
                self.nohoist -= 1;
                self.pop_scope();
                (format!("lambda {}: {}", ps.join(", "), b).replace("lambda : ", "lambda: "), P_LAMBDA)
            }
            // `دالة اسم`: only a function with parameters (a variable that holds one without would not call itself in Python)
            ExprKind::Field { object, name } if name.name == crate::parser::FN_VALUE && matches!(object.kind, ExprKind::Name(_)) => {
                let (py, p) = self.ex(object);
                if py.ends_with("()") {
                    self.err("T007", e.span, "لا يمكن تحويل دالة بلا وسائط إلى بايثون إذا استعملتها كقيمة.", "استدعِ الدالة أولًا وضع نتيجتها في متغير ثم استعمل المتغير.");
                    return dummy();
                }
                (py, p)
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } => {
                self.err("T007", e.span, "في برنامجك صيغة لا يستطيع التحويل إلى بايثون ترجمتها.", concat!("بسّط هذا الجزء: احفظ الحقل أو العنصر في متغير بـ«", w!(kw.let), "» ثم استعمل المتغير."));
                dummy()
            }
        }
    }

    /// Python names of the re-assigned (or changed in place) variables a lambda uses, with the value each is bound to as a
    /// default argument, so the lambda sees the value it had when it was created (Nahj captures by value).
    pub(super) fn captures(&mut self, params: &[Ident], body: &Expr) -> Vec<(String, String)> {
        let mut names = vec![];
        crate::interp::collect_names(body, &mut names);
        let mut out: Vec<(String, String)> = vec![];
        for n in names {
            if params.iter().any(|p| p.name == n) {
                continue;
            }
            if let (Res::Var(v), _) = self.resolve(&n) {
                let value = self.captured_value(&n, &v.py, body.span);
                if (value != v.py || self.reassigned.contains(&canon(&n))) && !out.iter().any(|c| c.0 == v.py) {
                    out.push((v.py, value));
                }
            }
        }
        out
    }

    /// The value of a captured variable: a copy when something changes it in place.
    pub(super) fn captured_value(&mut self, n: &str, py: &str, span: Span) -> String {
        let changed = self.mutated.contains(&canon(n)) || self.main_mutated.contains(&canon(n));
        let name = Expr { kind: ExprKind::Name(Ident { name: n.to_string(), span }), span };
        if !changed || self.ty(&name).is_scalar() {
            return py.to_string();
        }
        self.import("copy");
        format!("copy.deepcopy({py})")
    }

    /// An operand of `and` / `or` / `not`: Nahj refuses non-booleans, Python would not.
    /// `raw_unknown`: an operand of unknown type may stay as it is (`not` gives a boolean for 1 and 0 by itself; `and` / `or`
    /// would give back the number, where Nahj gives `صح` / `خطأ`).
    pub(super) fn bool_operand(&mut self, e: &Expr, min: u8, raw_unknown: bool) -> String {
        match self.ty(e) {
            Ty::Bool => self.exp(e, min),
            Ty::Unknown if raw_unknown && !self.opts.strict => self.exp(e, min),
            _ => {
                self.need("cond");
                format!("_nahj_cond({})", self.exp(e, P_TERN))
            }
        }
    }

    fn binary(&mut self, op: BinOp, l: &Expr, r: &Expr) -> PE {
        use BinOp::*;
        match op {
            And | Or => {
                let (word, p) = if op == And { ("and", P_AND) } else { ("or", P_OR) };
                let a = self.bool_operand(l, p, false);
                self.nohoist += 1;
                let b = self.bool_operand(r, p + 1, false);
                self.nohoist -= 1;
                (format!("{a} {word} {b}"), p)
            }
            Eq | NotEq | Lt | LtEq | Gt | GtEq | In => {
                let w = match op {
                    Eq => "==",
                    NotEq => "!=",
                    Lt => "<",
                    LtEq => "<=",
                    Gt => ">",
                    GtEq => ">=",
                    _ => "in",
                };
                let a = self.exp(l, P_CMP + 1);
                let b = self.exp(r, P_CMP + 1);
                if op == In && self.maybe_text(r) {
                    // inside a text only whole letters match
                    self.need("in");
                    return (format!("_nahj_in({a}, {b})"), P_POST);
                }
                (format!("{a} {w} {b}"), P_CMP)
            }
            Add | Sub => {
                if self.int_product(l, r) {
                    self.need("plus");
                }
                let doubling = op == Add && self.doubles(l, r);
                let a = self.exp(l, P_ADD);
                let b = self.exp(r, P_ADD + 1);
                if doubling {
                    // a small number can cross the limit only by doubling itself: that one sum is checked
                    self.need("bigplain");
                    return (format!("_nahj_big({a} + {b})"), P_POST);
                }
                (format!("{a} {} {b}", if op == Add { "+" } else { "-" }), P_ADD)
            }
            IntDiv | Mod if matches!(self.ty(l), Ty::Float | Ty::Num) || matches!(self.ty(r), Ty::Float | Ty::Num) => {
                // Nahj floors `x / y` for decimals; Python's `%` / `//` are exact: keep the same results
                self.need("fmod");
                self.import("math");
                let (a, b) = (self.exp(l, P_TERN), self.exp(r, P_TERN));
                (format!("{}({a}, {b})", if op == Mod { "_nahj_mod" } else { "_nahj_floordiv" }), P_POST)
            }
            // contest mode keeps the plain operators (speed matters and the program is trusted); it only lifts the print limit
            Mul if self.int_product(l, r) && !self.opts.contest => {
                // integers have no fixed width: the helper stops a result over the size limit (X004) like Nahj does
                self.need("bigmul");
                (format!("_nahj_mul({}, {})", self.exp(l, P_TERN), self.exp(r, P_TERN)), P_POST)
            }
            Mul | Div | IntDiv | Mod => {
                if op == Mul && self.opts.contest && self.int_product(l, r) {
                    self.need("bigprint");
                }
                let a = self.exp(l, P_MUL);
                let b = self.exp(r, P_MUL + 1);
                let w = match op {
                    Mul => "*",
                    Div => "/",
                    IntDiv => "//",
                    _ => "%",
                };
                (format!("{a} {w} {b}"), P_MUL)
            }
            Pow if matches!(self.ty(l), Ty::Float | Ty::Num) || matches!(self.ty(r), Ty::Float | Ty::Num) => {
                // decimals: a negative base with a fractional exponent is NaN in Nahj, a complex number in Python
                self.need("pow");
                (format!("_nahj_pow({}, {})", self.exp(l, P_TERN), self.exp(r, P_TERN)), P_POST)
            }
            Pow if !matches!(self.ty(l), Ty::Str | Ty::List(_)) && !self.opts.contest => {
                self.need("bigpow");
                (format!("_nahj_ipow({}, {})", self.exp(l, P_TERN), self.exp(r, P_TERN)), P_POST)
            }
            Pow => {
                if self.opts.contest {
                    self.need("bigprint");
                }
                let a = self.exp(l, P_POST);
                let b = self.exp(r, P_UNARY);
                (format!("{a} ** {b}"), P_POW)
            }
        }
    }

    /// An integer bound that must fit in an i64 (a loop bound, a repeat count, the bounds of `عشوائي`): a written number is
    /// taken as it is, anything else goes through `_nahj_i64`, which stops a big integer with X004 like Nahj does.
    pub(super) fn i64_bound(&mut self, e: &Expr) -> String {
        let s = self.exp(e, P_TERN);
        if is_written_int(e) || self.opts.contest {
            return s;
        }
        self.need("i64");
        format!("_nahj_i64({s})")
    }

    /// `NAME a مع b من رياضيات`: a member of a Python library written with its module (the explicit form). Names the library
    /// has map to `module.name(...)`; a library the converter does not know is refused instead of producing a call to nothing.
    fn module_call(&mut self, h: &Ident, args: &[Arg], span: Span) -> Option<PE> {
        let from = prep(args, wn!(kw.from))?;
        let ExprKind::Name(m) = &from.kind else { return None };
        if !matches!(self.resolve(&m.name).0, Res::None) {
            return None;
        }
        let reg = crate::pylib::registry();
        let module = reg.module(&m.name)?;
        let entry = module.member(&h.name)?;
        let py = match module.py_path.as_str() {
            "math" => "math",
            "statistics" => "statistics",
            "random" => "random",
            "time" => "time",
            "datetime" => "datetime",
            "string" => "string",
            "json" => "json",
            _ => {
                self.err("T006", span, format!("«{}» من مكتبة «{}» لا تُحوّل إلى بايثون في هذه النسخة.", h.name, m.name), "");
                return Some(dummy());
            }
        };
        self.import(py);
        let rest: Vec<String> = args
            .iter()
            .filter(|a| !a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from)))
            .map(|a| self.exp(&a.value, P_TERN))
            .collect();
        if !entry.kind.callable() {
            return Some((format!("{py}.{}", entry.py), P_POST));
        }
        // the functions whose result can be astronomically big are refused before they are computed, like Nahj does
        if py == "math" && matches!(entry.py.as_str(), "factorial" | "comb" | "perm") {
            self.need("bigprint");
            self.need("bigmath");
            let name = match entry.py.as_str() {
                "factorial" => "fact",
                other => other,
            };
            return Some((format!("_nahj_{name}({})", rest.join(", ")), P_POST));
        }
        Some((format!("{py}.{}({})", entry.py, rest.join(", ")), P_POST))
    }

    /// `range(a, b + 1)` (ascending, empty when a > b) or `range(a, b - 1, -1)` (descending, empty when a < b): Python's own
    /// `range` has exactly the semantics of the Nahj loops, and evaluates `a` then `b` once.
    pub(super) fn range_call(&mut self, a: &Expr, b: &Expr, down: bool) -> String {
        let x = self.i64_bound(a);
        let (end, step) = if down { (-1i64, ", -1") } else { (1i64, "") };
        let y = match &b.kind {
            ExprKind::Int(n) if n.checked_add(end).is_some() => (n + end).to_string(),
            _ => {
                let y = if is_written_int(b) || self.opts.contest {
                    self.exp(b, P_ADD)
                } else {
                    self.need("i64");
                    format!("_nahj_i64({})", self.exp(b, P_TERN))
                };
                format!("{y} {} 1", if down { "-" } else { "+" })
            }
        };
        if !down && matches!(a.kind, ExprKind::Int(0)) {
            return format!("range({y})");
        }
        format!("range({x}, {y}{step})")
    }

    /// `a * b` that may be a product of two integers (not a float, a repeated text or a repeated list).
    /// `x + x` on what may be an integer (contest mode keeps the plain operators).
    pub(super) fn doubles(&self, l: &Expr, r: &Expr) -> bool {
        matches!((&l.kind, &r.kind), (ExprKind::Name(a), ExprKind::Name(b)) if a.name == b.name) && !self.opts.contest && self.int_product(l, r)
    }

    pub(super) fn int_product(&self, l: &Expr, r: &Expr) -> bool {
        let skip = |t: Ty| matches!(t, Ty::Float | Ty::Str | Ty::List(_));
        !skip(self.ty(l)) && !skip(self.ty(r))
    }

    fn name_expr(&mut self, id: &Ident) -> PE {
        let (r, _) = self.resolve(&id.name);
        match r {
            Res::Var(v) => {
                if self.frames.len() > 1 && v.depth == 0 {
                    self.reads_globals = true;
                }
                (v.py, P_ATOM)
            }
            Res::Fn(k) => {
                let f = &self.fns[&k];
                if f.def.params.is_empty() {
                    (format!("{}()", f.py), P_POST)
                } else {
                    (f.py.clone(), P_ATOM)
                }
            }
            Res::Type(k) => (self.types[&k].py.clone(), P_ATOM),
            Res::Variant(v) => {
                if v.fields.is_empty() {
                    (format!("{}()", v.py), P_POST)
                } else {
                    (v.py, P_ATOM)
                }
            }
            Res::Builtin(c @ ("pi" | "e")) => {
                self.import("math");
                (format!("math.{c}"), P_POST)
            }
            Res::Builtin("nothing") => {
                self.need("option");
                ("NOTHING".to_string(), P_ATOM)
            }
            Res::Builtin(b) => match b {
                "len" => {
                    self.need("len");
                    ("_nahj_len".to_string(), P_ATOM)
                }
                "abs" => ("abs".to_string(), P_ATOM),
                "text" => ("str".to_string(), P_ATOM),
                "sorted" => ("sorted".to_string(), P_ATOM),
                "max" => ("max".to_string(), P_ATOM),
                "min" => ("min".to_string(), P_ATOM),
                _ => {
                    self.err("T001", id.span, format!("الدالة «{}» لا يمكن تحويلها إلى بايثون إلا إذا أعطيتها قيمتها.", id.name), "اكتب الدالة مع القيمة التي تحتاجها.");
                    dummy()
                }
            },
            Res::None => {
                // a constant of the imported `رياضيات` library (`إي`, `طاو`, `لانهاية`, `نان`, ...)
                if self.use_math {
                    if let Some(e) = crate::pylib::registry().module(w!(mod.math)).and_then(|m| m.member(&id.name)) {
                        if !e.kind.callable() {
                            self.import("math");
                            return (format!("math.{}", e.py), P_POST);
                        }
                    }
                }
                (translit(&id.name), P_ATOM)
            }
        }
    }

    // ------------------------------------------------------------ strings

    fn str_expr(&mut self, parts: &[StrPart]) -> PE {
        if parts.is_empty() {
            return (py_str("", self.quote()), P_ATOM);
        }
        if parts.len() == 1 {
            if let StrPart::Text(t) = &parts[0] {
                return (py_str(t, self.quote()), P_ATOM);
            }
        }
        let mut texts: Vec<String> = vec![];
        let mut exprs: Vec<String> = vec![];
        let mut as_format = self.fstr > 0;
        self.fstr += 1;
        let mut cur = String::new();
        for p in parts {
            match p {
                StrPart::Text(t) => cur.push_str(t),
                StrPart::Expr(x) => {
                    texts.push(std::mem::take(&mut cur));
                    let s = self.fmt_text(x);
                    if s.contains('\\') || s.contains('"') {
                        as_format = true;
                    }
                    exprs.push(s);
                }
            }
        }
        self.fstr -= 1;
        texts.push(cur);
        let esc = |t: &str| -> String {
            let q = py_str(t, '"');
            q[1..q.len() - 1].replace('{', "{{").replace('}', "}}")
        };
        let mut body = String::new();
        if as_format {
            for (i, t) in texts.iter().enumerate() {
                body.push_str(&esc(t));
                if i < exprs.len() {
                    body.push_str("{}");
                }
            }
            (format!("\"{}\".format({})", body, exprs.join(", ")), P_POST)
        } else {
            for (i, t) in texts.iter().enumerate() {
                body.push_str(&esc(t));
                if i < exprs.len() {
                    let x = &exprs[i];
                    if x.starts_with('{') || x.contains(":=") || x.contains("lambda") {
                        body.push_str(&format!("{{({x})}}"));
                    } else {
                        body.push_str(&format!("{{{x}}}"));
                    }
                }
            }
            (format!("f\"{body}\""), P_ATOM)
        }
    }

    /// Python expression giving the display text of `e` (strings raw).
    pub(super) fn fmt_text(&mut self, e: &Expr) -> String {
        let ty = self.ty(e);
        match ty {
            Ty::Str | Ty::Int | Ty::Prim => self.exp(e, P_TERN),
            Ty::Float | Ty::Num if !self.opts.strict => self.exp(e, P_TERN),
            Ty::Bool => {
                let c = self.exp(e, P_OR);
                let q = self.quote();
                format!("{q}{kw_true}{q} if {c} else {q}{kw_false}{q}", kw_true = w!(kw.true), kw_false = w!(kw.false))
            }
            _ => {
                self.need("show");
                format!("_nahj_show({})", self.exp(e, P_TERN))
            }
        }
    }

    /// An item of `قل`: ready to be an argument of `print`.
    pub(super) fn show_item(&mut self, e: &Expr) -> String {
        let ty = self.ty(e);
        match ty {
            Ty::Str | Ty::Int | Ty::Prim => self.exp(e, P_TERN),
            Ty::Float | Ty::Num if !self.opts.strict => self.exp(e, P_TERN),
            Ty::Bool => {
                let c = self.exp(e, P_OR);
                format!("\"{kw_true}\" if {c} else \"{kw_false}\"", kw_true = w!(kw.true), kw_false = w!(kw.false))
            }
            _ => {
                self.need("show");
                format!("_nahj_show({})", self.exp(e, P_TERN))
            }
        }
    }

    // ------------------------------------------------------------ value semantics

    /// An expression stored somewhere (variable, list item, field ...): deep-copied when it is an alias of a
    /// container that the program mutates in place.
    pub(super) fn stored(&mut self, e: &Expr, dest: Option<&str>) -> String {
        let s = self.exp(e, P_TERN);
        if !self.any_mutation || !self.is_alias(e) {
            return s;
        }
        let t = self.ty(e);
        if t.is_scalar() {
            return s;
        }
        let root_ar = place_root(e).unwrap_or_default();
        let root = canon(&root_ar);
        // a parameter, the receiver or an outer variable: the caller may mutate it later
        if self.is_external_root(&root_ar) {
            self.import("copy");
            return format!("copy.deepcopy({s})");
        }
        if self.mutated.is_empty() {
            return s;
        }
        // a variable of this very block that nothing uses afterwards cannot be observed through the alias
        if let (ExprKind::Name(id), Some(later)) = (&e.kind, &self.later) {
            let inner = self.frames.last().map_or(false, |f| f.scopes.len() > 1 || f.is_fn);
            let local = self.frames.last().and_then(|f| f.scopes.last()).map_or(false, |sc| sc.contains_key(&id.name));
            if inner && local && !later.contains(&root) {
                return s;
            }
        }
        let dest_mut = dest.map_or(true, |d| self.mutated.contains(&canon(d)));
        if self.mutated.contains(&root) || dest_mut {
            self.import("copy");
            return format!("copy.deepcopy({s})");
        }
        s
    }

    fn is_external_root(&self, name: &str) -> bool {
        match self.resolve(name).0 {
            Res::Var(v) => v.depth < self.depth() || self.frames.last().map_or(false, |f| f.params.contains(&v.py)),
            _ => false,
        }
    }

    /// `أرجع e`: returning an alias of something the caller owns would let the caller mutate it.
    pub(super) fn returned(&mut self, e: &Expr) -> String {
        let s = self.exp(e, P_TERN);
        if !self.any_mutation || !self.is_alias(e) || self.ty(e).is_scalar() {
            return s;
        }
        let root = place_root(e).unwrap_or_default();
        if self.is_external_root(&root) {
            self.import("copy");
            return format!("copy.deepcopy({s})");
        }
        s
    }

    // ------------------------------------------------------------ حاول

    fn gen_try(&mut self, inner: &Expr, span: Span) -> PE {
        if self.nohoist > 0 {
            self.err(
                "T002",
                span,
                concat!("«", w!(kw.try), "» داخل تعبير يتعذّر تحويله إلى بايثون."),
                concat!("احفظ النتيجة في متغير في سطر مستقل هكذا ", w!(kw.let), " ن = ... ثم ", w!(kw.try), " ن"),
            );
            return dummy();
        }
        let (s, _) = self.ex(inner);
        let tmp = if matches!(inner.kind, ExprKind::Name(_)) && !s.contains('(') {
            s
        } else {
            let t = self.fresh_tmp();
            self.emit(format!("{t} = {s}"));
            t
        };
        self.emit(format!("if not {tmp}.ok:"));
        self.ind += 1;
        let in_fn = self.frames.last().map_or(false, |f| f.is_fn);
        if in_fn {
            match self.inout.clone() {
                Some((p, true)) => self.emit(format!("return {tmp}, {p}")),
                Some((p, false)) => self.emit(format!("return {p}")),
                None => self.emit(format!("return {tmp}")),
            }
        } else {
            self.need("show");
            self.emit(format!("raise SystemExit(_nahj_show({tmp}))"));
        }
        self.ind -= 1;
        (format!("{tmp}.value"), P_POST)
    }

    // ------------------------------------------------------------ calls

    pub(super) fn gen_call(&mut self, e: &Expr, callee: &Expr, args: &[Arg]) -> PE {
        let span = e.span;
        let ExprKind::Name(h) = &callee.kind else {
            let f = self.exp(callee, P_POST);
            let a: Vec<String> = args.iter().map(|a| self.exp(&a.value, P_TERN)).collect();
            return (format!("{f}({})", a.join(", ")), P_POST);
        };
        let hn = h.name.clone();
        if let Some(down) = crate::parser::range_direction(&hn) {
            if args.len() == 2 {
                return (format!("list({})", self.range_call(&args[0].value, &args[1].value, down)), P_POST);
            }
            return dummy();
        }
        if hn == FILTER_FN {
            return self.gen_filter(args);
        }
        if hn == FALLBACK_FN {
            return self.gen_fallback(args);
        }
        if hn == crate::parser::FACTORIAL_FN {
            // `ن!`: the same helper as `مضروب` of `رياضيات` (refuses the astronomical ones before computing them)
            if let [a] = args {
                self.need("bigprint");
                self.need("bigmath");
                return (format!("_nahj_fact({})", self.exp(&a.value, P_TERN)), P_POST);
            }
            return dummy();
        }
        if let Some(p0) = pos0(args) {
            match self.member_applies(&hn, p0) {
                Err(()) => {
                    self.err(
                        "T004",
                        h.span,
                        format!("قد تكون «{hn}» حقلًا أو دالة. تعذّر تحديد نوع القيمة عند التحويل إلى بايثون."),
                        "غيّر اسم الحقل أو اسم الدالة.",
                    );
                    return dummy();
                }
                Ok(Some(m)) => return self.gen_member(m, args, span),
                Ok(None) => {}
            }
        }
        if let Some(r) = self.module_call(h, args, span) {
            return r;
        }
        let (r, _) = self.resolve(&hn);
        match r {
            Res::Var(v) => {
                if self.frames.len() > 1 && v.depth == 0 {
                    self.reads_globals = true;
                }
                let a: Vec<String> = args.iter().map(|a| self.exp(&a.value, P_TERN)).collect();
                (format!("{}({})", v.py, a.join(", ")), P_POST)
            }
            Res::Fn(k) => self.call_user(&k, args, span),
            Res::Type(k) => {
                let fields: Vec<String> = self.types[&k].def.fields.iter().map(|f| f.name.name.clone()).collect();
                let py = self.types[&k].py.clone();
                self.gen_ctor(&py, &fields, args)
            }
            Res::Variant(v) => self.gen_ctor(&v.py.clone(), &v.fields.clone(), args),
            Res::Builtin(b) => self.gen_builtin(b, h, args, e),
            Res::None => {
                let a: Vec<String> = args.iter().map(|a| self.exp(&a.value, P_TERN)).collect();
                (format!("{}({})", translit(&hn), a.join(", ")), P_POST)
            }
        }
    }

    fn arg_list(&mut self, slots: &[Option<usize>], names: &[String], args: &[Arg], copy: bool, kw_from: Option<usize>) -> String {
        let mut out: Vec<String> = vec![];
        let mut gap = false;
        let last = slots.iter().rposition(|s| s.is_some());
        for (i, s) in slots.iter().enumerate() {
            match s {
                Some(ai) => {
                    let v = if copy { self.stored(&args[*ai].value, None) } else { self.exp(&args[*ai].value, P_TERN) };
                    out.push(if gap || kw_from.map_or(false, |k| i >= k) { format!("{}={v}", names[i]) } else { v });
                }
                None => {
                    if last.map_or(false, |l| l > i) {
                        gap = true;
                    }
                }
            }
        }
        // arguments that matched nothing: keep them as keywords so Python fails like Nahj does
        for (ai, a) in args.iter().enumerate() {
            if !slots.contains(&Some(ai)) {
                let v = self.exp(&a.value, P_TERN);
                let n = a.name.as_ref().map_or("extra".to_string(), |n| translit(&n.name));
                out.push(format!("{n}={v}"));
            }
        }
        out.join(", ")
    }

    fn call_user(&mut self, k: &str, args: &[Arg], span: Span) -> PE {
        let f = self.fns[k].clone();
        if f.def.mutating && f.def.params.first().map_or(false, |p| p.prep.is_none()) {
            self.err(
                "T003",
                span,
                format!("الدالة «{}» تغيّر قيمة متغير، فلا يمكن وضعها داخل تعبير أطول.", f.def.name.name),
                "اكتب استدعاءها في سطر وحدها، ثم استعمل المتغير في السطر التالي.",
            );
            return dummy();
        }
        let slots = map_args(&f.def, args);
        let a = self.arg_list(&slots, &f.param_py, args, false, kw_start(&f.def.params));
        (format!("{}({a})", f.py), P_POST)
    }

    fn gen_ctor(&mut self, py: &str, fields: &[String], args: &[Arg]) -> PE {
        let slots = map_fields(fields, args);
        let names: Vec<String> = fields.iter().map(|f| self.names.attr(f)).collect();
        let a = self.arg_list(&slots, &names, args, true, None);
        (format!("{py}({a})"), P_POST)
    }

    fn gen_member(&mut self, m: Member, args: &[Arg], span: Span) -> PE {
        let pi = args.iter().position(|a| a.name.is_none()).unwrap();
        let obj = self.exp(&args[pi].value, P_POST);
        match m {
            Member::Field(n) => {
                let a = self.names.attr(&n);
                (format!("{obj}.{a}"), P_POST)
            }
            Member::Method(n) => {
                let tname = self.method_names[&n][0].0.clone();
                let mg = self.types[&tname].methods[&n].clone();
                let rest: Vec<Arg> = args.iter().enumerate().filter(|(i, _)| *i != pi).map(|(_, a)| a.clone()).collect();
                let slots = map_args(&mg.def, &rest);
                let pn: Vec<String> = mg.def.params.iter().map(|p| translit(&p.name.name)).collect();
                let a = self.arg_list(&slots, &pn, &rest, false, kw_start(&mg.def.params));
                let _ = span;
                (format!("{obj}.{}({a})", mg.py), P_POST)
            }
        }
    }

    fn gen_filter(&mut self, args: &[Arg]) -> PE {
        if args.len() != 2 {
            return dummy();
        }
        let l = self.exp(&args[0].value, P_OR);
        let ExprKind::Lambda { params, body } = &args[1].value.kind else { return dummy() };
        self.push_scope();
        let v = self.fresh_local("x");
        self.declare_as(&params[0].name, &v, true);
        self.nohoist += 1;
        let cond = self.exp(body, P_OR);
        self.nohoist -= 1;
        self.pop_scope();
        self.release_local(&v);
        (format!("[{v} for {v} in {l} if {cond}]"), P_ATOM)
    }

    fn gen_fallback(&mut self, args: &[Arg]) -> PE {
        if args.len() != 2 {
            return dummy();
        }
        let xs = self.exp(&args[0].value, P_POST);
        let y = self.exp(&args[1].value, P_TERN);
        let simple = matches!(args[0].value.kind, ExprKind::Name(_)) && !xs.contains('(');
        if simple {
            (format!("{xs}.value if {xs}.ok else {y}"), P_TERN)
        } else {
            let t = self.fresh_tmp();
            (format!("{t}.value if ({t} := {xs}).ok else {y}"), P_TERN)
        }
    }

    /// Python index into `src` for the position `n` (counted from 1: 0 and negative positions are errors). Plain arithmetic only
    /// when the position cannot be zero or negative (`low_expr`); otherwise the helper decides when the program runs.
    pub(super) fn index_of(&mut self, src: &str, n: &Expr) -> String {
        let safe = match &n.kind {
            ExprKind::Int(k) => *k >= 1,
            _ => self.low_expr(n).map_or(false, |l| l >= 1),
        };
        if !safe {
            let s = self.exp(n, P_TERN);
            if s == format!("len({src})") || s == format!("_nahj_len({src})") {
                return format!("{s} - 1"); // an empty one has no place -1 either
            }
            self.need("pos");
            return format!("_nahj_pos({s})");
        }
        match &n.kind {
            ExprKind::Int(k) if *k > 0 => (k - 1).to_string(),
            ExprKind::Binary { op: BinOp::Add, left, right } if matches!(right.kind, ExprKind::Int(c) if c >= 1) => {
                let ExprKind::Int(c) = right.kind else { unreachable!() };
                let l = self.exp(left, P_ADD);
                if c == 1 {
                    l
                } else {
                    format!("{l} + {}", c - 1)
                }
            }
            ExprKind::Binary { op: BinOp::Sub, left, right } if matches!(right.kind, ExprKind::Int(c) if c >= 1) => {
                let ExprKind::Int(c) = right.kind else { unreachable!() };
                let l = self.exp(left, P_ADD);
                format!("{l} - {}", c + 1)
            }
            _ => {
                let s = self.exp(n, P_ADD);
                format!("{s} - 1")
            }
        }
    }

    pub(super) fn item_expr(&mut self, src: &str, n: &Expr) -> String {
        let i = self.index_of(src, n);
        format!("{src}[{i}]")
    }

    /// Not known to be a list or a dictionary: it may be a text, and a text is counted and searched by whole letters.
    pub(super) fn maybe_text(&mut self, e: &Expr) -> bool {
        !matches!(self.ty(e), Ty::List(_) | Ty::Dict)
    }

    /// `e` as something whose items are the program's items: a text becomes the list of its letters.
    pub(super) fn letters(&mut self, e: &Expr, min: u8) -> String {
        match self.ty(e) {
            Ty::List(_) | Ty::Dict => self.exp(e, min),
            Ty::Str => {
                self.need("graphemes");
                format!("_nahj_gr({})", self.exp(e, P_TERN))
            }
            _ => {
                self.need("seq");
                format!("_nahj_seq({})", self.exp(e, P_TERN))
            }
        }
    }

    fn missing(&mut self, h: &Ident, what: &str) -> PE {
        self.err("T007", h.span, format!("تنقص «{}» كلمة «{what}»، فيتعذّر تحويلها.", h.name), "");
        dummy()
    }

    fn gen_builtin(&mut self, b: &'static str, h: &Ident, args: &[Arg], e: &Expr) -> PE {
        let a0 = pos0(args);
        match b {
            "say" => {
                let items: Vec<String> = args.iter().map(|a| self.show_item(&a.value)).collect();
                (format!("print({})", items.join(", ")), P_POST)
            }
            "ask" => {
                if self.opts.contest {
                    self.need("askfast");
                    self.import("sys");
                    if let Some(p) = a0 {
                        let _ = p;
                    }
                    return ("_nahj_ask()".to_string(), P_POST);
                }
                self.need("ask");
                let p = a0.map(|p| self.exp(p, P_TERN)).unwrap_or_default();
                (format!("_nahj_ask({p})"), P_POST)
            }
            "asknum" => {
                self.need("asknum");
                if self.opts.contest {
                    self.need("askfast");
                    self.import("sys");
                } else {
                    self.need("ask");
                }
                let p = if self.opts.contest { String::new() } else { a0.map(|p| self.exp(p, P_TERN)).unwrap_or_default() };
                (format!("_nahj_ask_num({p})"), P_POST)
            }
            "len" => {
                let Some(x) = a0 else { return self.missing(h, "قيمة") };
                let f = if self.maybe_text(x) {
                    self.need("len");
                    "_nahj_len"
                } else {
                    "len"
                };
                (format!("{f}({})", self.exp(x, P_TERN)), P_POST)
            }
            "int" => {
                let Some(x) = a0 else { return self.missing(h, "قيمة") };
                match self.ty(x) {
                    Ty::Int => self.ex(x),
                    Ty::Float | Ty::Num | Ty::Bool => (format!("int({})", self.exp(x, P_TERN)), P_POST),
                    _ => {
                        self.need("toint");
                        (format!("_nahj_int({})", self.exp(x, P_TERN)), P_POST)
                    }
                }
            }
            "float" => {
                let Some(x) = a0 else { return self.missing(h, "قيمة") };
                match self.ty(x) {
                    Ty::Float => self.ex(x),
                    Ty::Int | Ty::Num => (format!("float({})", self.exp(x, P_TERN)), P_POST),
                    _ => {
                        self.need("tofloat");
                        (format!("_nahj_float_of({})", self.exp(x, P_TERN)), P_POST)
                    }
                }
            }
            "text" => {
                let Some(x) = a0 else { return self.missing(h, "قيمة") };
                match self.ty(x) {
                    Ty::Str => self.ex(x),
                    Ty::Int | Ty::Float | Ty::Num => (format!("str({})", self.exp(x, P_TERN)), P_POST),
                    _ => (self.fmt_text_expr(x), P_TERN),
                }
            }
            "sum" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                self.need("plus");
                if self.ty(x).elem() == Ty::Int {
                    (format!("sum({})", self.exp(x, P_TERN)), P_POST)
                } else {
                    self.need("sum");
                    (format!("_nahj_sum({})", self.exp(x, P_TERN)), P_POST)
                }
            }
            "avg" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                let int = self.ty(x).elem() == Ty::Int;
                if !int {
                    self.need("sum");
                }
                self.need("plus");
                let f = if int { "sum" } else { "_nahj_sum" };
                let xs = self.exp(x, P_TERN);
                if matches!(x.kind, ExprKind::Name(_)) {
                    (format!("{f}({xs}) / len({xs})"), P_MUL)
                } else {
                    let t = self.fresh_tmp();
                    (format!("{f}({t} := {xs}) / len({t})"), P_MUL)
                }
            }
            "max" | "min" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                // one number is its own largest and smallest (Python's max/min need a list)
                if matches!(self.ty(x), Ty::Int | Ty::Float | Ty::Num) && args.len() == 1 {
                    return self.ex(x);
                }
                (format!("{b}({})", self.exp(x, P_TERN)), P_POST)
            }
            "abs" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                (format!("abs({})", self.exp(x, P_TERN)), P_POST)
            }
            "round" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                if self.ty(x) == Ty::Int {
                    return self.ex(x);
                }
                self.need("round");
                self.import("math");
                let xs = self.exp(x, P_TERN);
                match prep(args, wn!(kw.to)) {
                    Some(n) => (format!("_nahj_round({xs}, {})", self.exp(n, P_TERN)), P_POST),
                    None => (format!("_nahj_round({xs})"), P_POST),
                }
            }
            "first" | "last" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                let xs = self.letters(x, P_POST);
                (format!("{xs}[{}]", if b == "first" { "0" } else { "-1" }), P_POST)
            }
            "item" => {
                let (Some(n), Some(src)) = (a0, prep(args, wn!(kw.from))) else { return self.missing(h, w!(kw.from)) };
                let s = self.letters(src, P_POST);
                (self.item_expr(&s, n), P_POST)
            }
            "index" => {
                let [c, k] = args else { return dummy() };
                let (c, k) = (&c.value, &k.value);
                match self.ty(c) {
                    Ty::Dict => (format!("{}[{}]", self.exp(c, P_POST), self.exp(k, P_TERN)), P_POST),
                    Ty::List(_) | Ty::Str => {
                        let s = self.letters(c, P_POST);
                        (self.item_expr(&s, k), P_POST)
                    }
                    _ => {
                        self.need("at");
                        (format!("_nahj_at({}, {})", self.exp(c, P_TERN), self.exp(k, P_TERN)), P_POST)
                    }
                }
            }
            "sorted" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                (format!("sorted({})", self.exp(x, P_TERN)), P_POST)
            }
            "reversed" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                match self.ty(x) {
                    Ty::List(_) => (format!("{}[::-1]", self.exp(x, P_POST)), P_POST),
                    _ => {
                        self.need("reversed");
                        (format!("_nahj_reversed({})", self.exp(x, P_TERN)), P_POST)
                    }
                }
            }
            "contains" => {
                let (Some(x), Some(y)) = (a0, prep(args, wn!(kw.on))) else { return self.missing(h, w!(kw.on)) };
                let a = self.exp(y, P_CMP + 1);
                let c = self.exp(x, P_CMP + 1);
                if self.maybe_text(x) {
                    self.need("in");
                    return (format!("_nahj_in({a}, {c})"), P_POST);
                }
                (format!("{a} in {c}"), P_CMP)
            }
            "map" => {
                let (Some(f), Some(l)) = (a0, prep(args, wn!(kw.on))) else { return self.missing(h, w!(kw.on)) };
                let ls = self.exp(l, P_OR);
                if let ExprKind::Lambda { params, body } = &f.kind {
                    if params.len() == 1 {
                        self.push_scope();
                        let (v, _) = self.declare(&params[0].name, true);
                        self.nohoist += 1;
                        let bs = self.exp(body, P_TERN);
                        self.nohoist -= 1;
                        self.pop_scope();
                        self.release_local(&v);
                        return (format!("[{bs} for {v} in {ls}]"), P_ATOM);
                    }
                }
                let fs = self.exp(f, P_TERN);
                (format!("list(map({fs}, {ls}))"), P_POST)
            }
            "join" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.list)) };
                let sep = match prep(args, wn!(kw.with)) {
                    Some(s) => self.exp(s, P_POST),
                    None => "\"\"".to_string(),
                };
                let ty = self.ty(x);
                if ty.elem() == Ty::Str {
                    (format!("{sep}.join({})", self.exp(x, P_TERN)), P_POST)
                } else {
                    self.need("show");
                    (format!("{sep}.join(map(_nahj_show, {}))", self.exp(x, P_TERN)), P_POST)
                }
            }
            "remove" => {
                let (Some(n), Some(l)) = (a0, prep(args, wn!(kw.from))) else { return self.missing(h, w!(kw.from)) };
                match self.ty(l) {
                    Ty::Dict => (format!("{}.pop({})", self.exp(l, P_POST), self.exp(n, P_TERN)), P_POST),
                    Ty::List(_) => {
                        let ls = self.exp(l, P_POST);
                        let i = self.index_of(&ls, n);
                        (format!("{ls}.pop({i})"), P_POST)
                    }
                    _ => {
                        self.need("remove");
                        (format!("_nahj_remove({}, {})", self.exp(l, P_TERN), self.exp(n, P_TERN)), P_POST)
                    }
                }
            }
            "value" => {
                let (Some(k), Some(d)) = (a0, prep(args, wn!(kw.from))) else { return self.missing(h, w!(kw.from)) };
                (format!("{}[{}]", self.exp(d, P_POST), self.exp(k, P_TERN)), P_POST)
            }
            "keys" => {
                let Some(d) = a0 else { return self.missing(h, w!(type.dict)) };
                (format!("list({})", self.exp(d, P_TERN)), P_POST)
            }
            "values" => {
                let Some(d) = a0 else { return self.missing(h, w!(type.dict)) };
                (format!("list({}.values())", self.exp(d, P_POST)), P_POST)
            }
            "split" => {
                let (Some(s), Some(sep)) = (a0, prep(args, wn!(kw.at))) else { return self.missing(h, w!(kw.at)) };
                self.need("split");
                (format!("_nahj_split({}, {})", self.exp(s, P_TERN), self.exp(sep, P_TERN)), P_POST)
            }
            "lines" => {
                let Some(s) = a0 else { return self.missing(h, w!(type.text)) };
                (format!("{}.splitlines()", self.exp(s, P_POST)), P_POST)
            }
            "trim" => {
                let Some(s) = a0 else { return self.missing(h, w!(type.text)) };
                (format!("{}.strip()", self.exp(s, P_POST)), P_POST)
            }
            "replace" => {
                let (Some(s), Some(a), Some(c)) = (a0, prep(args, wn!(kw.from)), prep(args, wn!(kw.to))) else { return self.missing(h, "من وإلى") };
                self.need("replace");
                (format!("_nahj_replace({}, {}, {})", self.exp(s, P_TERN), self.exp(a, P_TERN), self.exp(c, P_TERN)), P_POST)
            }
            "chars" => {
                let Some(s) = a0 else { return self.missing(h, w!(type.text)) };
                self.need("graphemes");
                (format!("_nahj_gr({})", self.exp(s, P_TERN)), P_POST)
            }
            "ord" | "chr" => {
                let Some(x) = a0 else { return self.missing(h, if b == "ord" { w!(type.text) } else { w!(type.int) }) };
                self.need(if b == "ord" { "ord" } else { "chr" });
                (format!("_nahj_{b}({})", self.exp(x, P_TERN)), P_POST)
            }
            "upper" | "lower" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.text)) };
                self.need(b);
                (format!("_nahj_{b}({})", self.exp(x, P_TERN)), P_POST)
            }
            "slice" => {
                let (Some(s), Some(from), Some(to)) = (a0, prep(args, wn!(kw.from)), prep(args, wn!(kw.to))) else { return self.missing(h, "من وإلى") };
                self.need("slice");
                (format!("_nahj_slice({}, {}, {})", self.exp(s, P_TERN), self.exp(from, P_TERN), self.exp(to, P_TERN)), P_POST)
            }
            "starts" | "ends" => {
                let (Some(s), Some(x)) = (a0, prep(args, wn!(kw.with))) else { return self.missing(h, w!(kw.with)) };
                self.need(b);
                (format!("_nahj_{b}({}, {})", self.exp(s, P_TERN), self.exp(x, P_TERN)), P_POST)
            }
            "succeeded" => {
                let Some(x) = a0 else { return self.missing(h, w!(type.result)) };
                (format!("{}.ok", self.exp(x, P_POST)), P_POST)
            }
            "ok" | "fail" | "some" => {
                let Some(x) = a0 else { return self.missing(h, "قيمة") };
                let cls = match b {
                    "ok" => {
                        self.need("result");
                        "Ok"
                    }
                    "fail" => {
                        self.need("result");
                        "Err"
                    }
                    _ => {
                        self.need("option");
                        "Some"
                    }
                };
                (format!("{cls}({})", self.stored(x, None)), P_POST)
            }
            "read" => {
                let Some(p) = a0 else { return self.missing(h, "مسار") };
                self.need("files");
                (format!("_nahj_read({})", self.exp(p, P_TERN)), P_POST)
            }
            "write" | "append_file" => {
                let (Some(t), Some(p)) = (a0, prep(args, wn!(kw.in))) else { return self.missing(h, w!(kw.in)) };
                self.need("files");
                let mode = if b == "write" { String::new() } else { ", \"a\"".to_string() };
                (format!("_nahj_write({}, {}{mode})", self.exp(t, P_TERN), self.exp(p, P_TERN)), P_POST)
            }
            "exists" => {
                let Some(p) = a0 else { return self.missing(h, "مسار") };
                match self.ty(p) {
                    Ty::Res | Ty::Opt => (format!("{}.ok", self.exp(p, P_POST)), P_POST),
                    _ => {
                        self.import("os");
                        (format!("os.path.exists({})", self.exp(p, P_TERN)), P_POST)
                    }
                }
            }
            "sin" | "cos" | "tan" | "ln" | "log10" | "floor" | "ceil" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                self.import("math");
                let f = if b == "ln" { "log" } else { b };
                (format!("math.{f}({})", self.exp(x, P_TERN)), P_POST)
            }
            "factorial" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                self.import("math");
                self.need("bigprint");
                self.need("bigmath");
                (format!("_nahj_fact({})", self.exp(x, P_TERN)), P_POST)
            }
            // page 09: the operations Python has with the same meaning on unbounded integers; the rest of the library is refused
            "&" | "|" | "^" => {
                let (Some(x), Some(y)) = (a0, prep(args, wn!(kw.with))) else { return self.missing(h, w!(kw.with)) };
                (format!("({} {b} {})", self.exp(x, P_POST), self.exp(y, P_POST)), P_ATOM)
            }
            "~" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                (format!("(~{})", self.exp(x, P_POST)), P_ATOM)
            }
            "bit_length" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                (format!("({}).bit_length()", self.exp(x, P_TERN)), P_POST)
            }
            "bits" => {
                self.err("T006", h.span, format!("«{}» من مكتبة {mod_bits} لا تُحوّل إلى بايثون في هذه النسخة.", h.name, mod_bits = w!(mod.bits)), concat!("ما يمكن تحويله من ", w!(mod.bits), ": ", w!(lib.bits.and), "، ", w!(lib.bits.or), "، ", w!(lib.bits.xor), "، ", w!(lib.bits.not), "، ", w!(lib.bits.length), "."));
                dummy()
            }
            "sqrt" => {
                let Some(x) = a0 else { return self.missing(h, "رقم") };
                self.import("math");
                (format!("math.sqrt({})", self.exp(x, P_TERN)), P_POST)
            }
            "random" => {
                let (Some(a), Some(c)) = (prep(args, wn!(kw.from)), prep(args, wn!(kw.to))) else { return self.missing(h, "من وإلى") };
                self.import("random");
                let (x, y) = (self.i64_bound(a), self.i64_bound(c));
                (format!("random.randint({x}, {y})"), P_POST)
            }
            "append" | "sort" | "reverse" | "put" => {
                self.err(
                    "T003",
                    e.span,
                    format!("الدالة «{}» تغيّر قيمة متغير، فلا يمكن وضعها داخل تعبير أطول.", h.name),
                    "اكتب استدعاءها في سطر وحدها، ثم استعمل المتغير في السطر التالي.",
                );
                dummy()
            }
            "typeof" | "readlines" => {
                self.err("T001", h.span, format!("«{}» غير مدعومة حاليًا عند التحويل إلى بايثون.", h.name), "");
                dummy()
            }
            "arduino" => {
                self.err("T006", h.span, format!("«{}» من كلمات أردوينو ولا مقابل لها في بايثون.", h.name), "استعمل أمر «أردوينو» بدل التحويل إلى بايثون.");
                dummy()
            }
            _ => {
                self.err("T006", h.span, format!("«{}» من جسر بايثون ولا تُحوّل (الشفرة مكتوبة ببايثون أصلًا).", h.name), "");
                dummy()
            }
        }
    }

    fn fmt_text_expr(&mut self, x: &Expr) -> String {
        match self.ty(x) {
            Ty::Bool => {
                let c = self.exp(x, P_OR);
                format!("\"{kw_true}\" if {c} else \"{kw_false}\"", kw_true = w!(kw.true), kw_false = w!(kw.false))
            }
            _ => {
                self.need("show");
                format!("_nahj_show({})", self.exp(x, P_TERN))
            }
        }
    }
}

impl Gen {
    /// Does `e` evaluate to an existing object (variable, field, element) rather than a fresh value?
    pub(super) fn is_alias(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Name(id) => matches!(self.resolve(&id.name).0, Res::Var(_)),
            ExprKind::Call { callee, args } => {
                if let ExprKind::Name(h) = &callee.kind {
                    let f = fold(&h.name);
                    if matches!(f.as_str(), wpf!(fn.item) | wpf!(fn.first) | wpf!(fn.last) | wpf!(fn.value)) {
                        return true;
                    }
                    // field read `علامة الطالب`
                    return args.len() == 1
                        && args[0].name.is_none()
                        && matches!(self.member_kind(&h.name), Some(Member::Field(_)))
                        && self.is_alias(&args[0].value);
                }
                false
            }
            _ => false,
        }
    }
}
