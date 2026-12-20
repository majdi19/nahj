//! Verification-condition generation: forward symbolic execution over the integer/boolean subset.
//!
//! The state of a path is: the current SSA name of every visible variable, and the list of
//! facts (SMT terms) assumed on that path. A proof obligation (`Vc`) is `facts => goal`; it is
//! sent to Z3 as `facts and (not goal)` and must be `unsat`.
//!
//! * `if`: both branches run; when both complete the variables are merged with `ite`.
//! * loops: check the invariants on entry, havoc the variables the body assigns, assume the
//!   invariants, run the body once (checking they hold again, plus the optional `ينقص` measure),
//!   and continue with `not cond` + the invariants.
//! * calls: modular. The callee's `يشترط` are obligations, its `يضمن` are assumptions.
//! * `لكل س من أ إلى ب` and `لكل س من أ نزولا إلى ب`: desugared to a loop over a counter. An empty range is a
//!   normal case (no precondition on the bounds): at the head of the loop `أ <= س <= max(أ، ب + 1)` (descending:
//!   `min(أ، ب - 1) <= س <= أ`), and inside the body only `أ <= س <= ب` (descending `ب <= س <= أ`). The invariants are
//!   checked at `س = أ` even when the range is empty, and on exit `س = max(أ، ب + 1)` (descending `min(أ، ب - 1)`).
//!
//! Integers are unbounded mathematical integers (no i64 overflow model), except inside a law that names a width (`قانون ف على ط32`):
//! there every number is a bit-vector of that width and `+ - × // %` wrap like `لف ق إلى "ط32"` does (`Bv`). Such a law can use
//! straight-line code only: no loops, no calls, no lists.

use crate::smap::SMap;
use std::collections::{HashMap, HashSet};

use crate::ast::*;
use super::names::{Globals, Res};
use crate::span::{SourceMap, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Int,
    Bool,
    /// A list of integers whose elements the function reads (`عنصر N من X`): an SMT sequence.
    List,
    /// A collection the function only measures (`عدد X` / `طول X`): a text, a list or a dictionary. Also an SMT sequence,
    /// but only its length means anything (a text's length is its number of grapheme clusters, not of SMT characters).
    Coll,
}

impl Sort {
    fn smt(self) -> &'static str {
        match self {
            Sort::Int => "Int",
            Sort::Bool => "Bool",
            Sort::List | Sort::Coll => "(Seq Int)",
        }
    }
    fn is_seq(self) -> bool {
        matches!(self, Sort::List | Sort::Coll)
    }
    /// May a value of sort `self` be passed where `param` is expected? A list may go where only the length is used.
    fn fits(self, param: Sort) -> bool {
        self == param || (self == Sort::List && param == Sort::Coll)
    }
}

/// `عدد X` / `طول X` with one plain argument: that argument.
fn len_arg<'e>(callee: &Expr, args: &'e [Arg]) -> Option<(&'static str, &'e Expr)> {
    let ExprKind::Name(id) = &callee.kind else { return None };
    let name = [w!(fn.count), w!(fn.len)].into_iter().find(|w| id.name == *w)?;
    match args {
        [a] if a.name.is_none() => Some((name, &a.value)),
        _ => None,
    }
}

/// `عنصر N من X`: (N, X).
fn item_args<'e>(callee: &Expr, args: &'e [Arg]) -> Option<(&'e Expr, &'e Expr)> {
    let ExprKind::Name(id) = &callee.kind else { return None };
    if id.name == crate::parser::INDEX_FN {
        return match args {
            [x, n] => Some((&n.value, &x.value)),
            _ => None,
        };
    }
    if id.name != w!(fn.item) {
        return None;
    }
    let n = args.iter().filter(|a| a.name.is_none()).collect::<Vec<_>>();
    let from = args.iter().filter(|a| a.name.as_ref().map_or(false, |p| p.name == wn!(kw.from))).collect::<Vec<_>>();
    match (n.as_slice(), from.as_slice()) {
        ([n], [x]) if args.len() == 2 => Some((&n.value, &x.value)),
        _ => None,
    }
}

/// A text written plainly (no `{...}` inside): its length the way the running program counts it (grapheme clusters).
fn literal_text_len(e: &Expr) -> Option<i64> {
    let ExprKind::Str(parts) = &e.kind else { return None };
    let mut s = String::new();
    for p in parts {
        match p {
            StrPart::Text(t) => s.push_str(t),
            StrPart::Expr(_) => return None,
        }
    }
    Some(crate::seq::str_len(&s) as i64)
}

/// The fixed width of the numbers of a law (`على ط32` / `على ص8` ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bv {
    pub bits: u32,
    pub signed: bool,
}

impl Bv {
    fn range(self) -> (i128, i128) {
        if self.signed {
            (-(1i128 << (self.bits - 1)), (1i128 << (self.bits - 1)) - 1)
        } else {
            (0, (1i128 << self.bits) - 1)
        }
    }
    /// A printed bit-vector value (`#xff`, `#b101`, `(_ bv5 8)`) as the number it means in this width.
    pub fn decode(self, v: &str) -> Option<String> {
        let raw: i128 = if let Some(h) = v.strip_prefix("#x") {
            i128::from_str_radix(h, 16).ok()?
        } else if let Some(b) = v.strip_prefix("#b") {
            i128::from_str_radix(b, 2).ok()?
        } else {
            v.strip_prefix("(_ bv")?.split_whitespace().next()?.parse().ok()?
        };
        let n = if self.signed && raw >= (1i128 << (self.bits - 1)) { raw - (1i128 << self.bits) } else { raw };
        Some(n.to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VcKind {
    /// `يضمن` at a return point.
    Post,
    /// `يشترط` of a called function, at the call.
    CallPre,
    /// `ثابت الحلقة` when entering the loop.
    InvEntry,
    /// `ثابت الحلقة` after one iteration.
    InvKeep,
    /// `ينقص` is >= 0 at the start of an iteration.
    MeasureNonNeg,
    /// `ينقص` strictly decreases over an iteration.
    MeasureDrop,
    /// divisor of `//` or `%` is not zero.
    DivZero,
    /// the position of `عنصر N من X` is inside the list (X005 otherwise).
    Index,
}

/// One proof obligation.
#[derive(Clone, Debug)]
pub struct Vc {
    pub func: String,
    pub kind: VcKind,
    /// The clause (or expression) being proven.
    pub clause: Span,
    /// Where to point the user (the call site for `CallPre`, else the clause).
    pub at: Span,
    /// Source text of `clause`.
    pub text: String,
    /// Callee name for `CallPre`.
    pub callee: Option<String>,
    /// How many of `Generated::decls` this VC needs.
    pub decls: usize,
    pub facts: Vec<String>,
    pub goal: String,
    /// (Arabic name, SMT constant) pairs to print in a counterexample.
    pub view: Vec<(String, String)>,
    /// The numbers are bit-vectors of this width (a law with `على ط32`): the values of a counterexample are decoded from it.
    pub bv: Option<Bv>,
    /// A law's claim that compares two things: (source text, SMT constant) of the left and the right side.
    pub sides: Option<[(String, String); 2]>,
}

impl Vc {
    /// The SMT-LIB2 script for this VC: `unsat` means proven.
    pub fn smt(&self, decls: &[String]) -> String {
        let mut s = String::new();
        s.push_str("(set-option :produce-models true)\n");
        for d in &decls[..self.decls.min(decls.len())] {
            s.push_str(d);
            s.push('\n');
        }
        for f in &self.facts {
            s.push_str(&format!("(assert {f})\n"));
        }
        s.push_str(&format!("(assert (not {}))\n", self.goal));
        s.push_str("(check-sat)\n");
        let wanted: Vec<&str> = self.view.iter().chain(self.sides.iter().flatten()).map(|(_, n)| n.as_str()).collect();
        if !wanted.is_empty() {
            let names = wanted;
            s.push_str(&format!("(get-value ({}))\n", names.join(" ")));
        }
        s
    }
}

/// The obligations of one function, or why it could not be encoded.
#[derive(Clone, Debug)]
pub struct FnVcs {
    pub name: String,
    /// The normalized lookup name (what other functions' `deps` say).
    pub key: String,
    /// Functions whose `يضمن` this one assumed at a call: its verdict is only as good as theirs.
    pub deps: Vec<String>,
    pub span: Span,
    /// Source text of each `يضمن`.
    pub ensures: Vec<String>,
    /// For a function with preconditions: «they can never all hold» as an obligation (proved = the proof is empty).
    pub pre: Option<Vc>,
    pub vcs: Vec<Vc>,
    pub unsupported: Option<(Span, String)>,
    /// This is a law (`قانون`), not a function with clauses.
    pub law: Option<LawInfo>,
}

/// What the report says about a law.
#[derive(Clone, Debug)]
pub struct LawInfo {
    pub width: Option<Bv>,
    /// The width as written (`ط32`).
    pub width_text: String,
}

#[derive(Clone, Debug)]
pub struct Generated {
    pub decls: Vec<String>,
    pub funcs: Vec<FnVcs>,
}

struct Unsup(Span, String);
type G<T> = Result<T, Unsup>;

fn unsup<T>(sp: Span, msg: impl Into<String>) -> G<T> {
    Err(Unsup(sp, msg.into()))
}

#[derive(Clone)]
struct T {
    s: String,
    sort: Sort,
}

#[derive(Clone)]
struct Var {
    name: String,
    smt: String,
    sort: Sort,
}

#[derive(Clone)]
struct State {
    vars: Vec<Var>,
    facts: Vec<String>,
    /// `النتيجة` (SMT constant), only inside a postcondition.
    result: Option<(String, Sort)>,
}

impl State {
    /// A variable by its EXACT declared name (loop counters). Names written in code go through `Gen::resolve`.
    fn find_idx(&self, name: &str) -> Option<usize> {
        self.vars.iter().rposition(|v| v.name == name)
    }
}

#[derive(Clone)]
struct Sig {
    params: Vec<Sort>,
    ret: Sort,
}

enum LoopKind<'e> {
    While(&'e Expr),
    /// counter variable (index into `vars` is looked up by name), bounds as SMT constants.
    Range { var: String, from: String, to: String, down: bool },
    /// `لكل س في ق` over a list of integers: a hidden position counter (0-based, named `counter` in `vars`) over a
    /// snapshot of the list (SMT constant `list`); `var` is the element, bound inside the body only.
    Each { var: String, counter: String, list: String },
}

/// `لكل س من أ إلى ب` / `من أ نزولا إلى ب`: (going down?, start, end). `None`: a loop over a list, text or dictionary.
fn range_of(iter: &Expr) -> Option<(bool, &Expr, &Expr)> {
    let ExprKind::Call { callee, args } = &iter.kind else { return None };
    match (&callee.kind, args.as_slice()) {
        (ExprKind::Name(id), [a, b]) => crate::parser::range_direction(&id.name).map(|d| (d, &a.value, &b.value)),
        _ => None,
    }
}

/// A list of integers written in the code: an SMT sequence term.
fn seq_term(items: &[String]) -> String {
    match items {
        [] => "(as seq.empty (Seq Int))".into(),
        [x] => format!("(seq.unit {x})"),
        _ => format!("(seq.++ {})", items.iter().map(|x| format!("(seq.unit {x})")).collect::<Vec<_>>().join(" ")),
    }
}

fn eq(a: &str, b: &str) -> String {
    format!("(= {a} {b})")
}

fn and_all(v: &[String]) -> String {
    match v.len() {
        0 => "true".into(),
        1 => v[0].clone(),
        _ => format!("(and {})", v.join(" ")),
    }
}

fn int_lit(n: i64) -> String {
    if n < 0 {
        format!("(- {})", -(n as i128))
    } else {
        n.to_string()
    }
}

// ---------------------------------------------------------------------------
// small AST walkers
// ---------------------------------------------------------------------------

fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => walk_expr(expr, f),
        ExprKind::Binary { left, right, .. } => {
            walk_expr(left, f);
            walk_expr(right, f);
        }
        ExprKind::Call { callee, args } => {
            walk_expr(callee, f);
            for a in args {
                walk_expr(&a.value, f);
            }
        }
        ExprKind::List(xs) => xs.iter().for_each(|x| walk_expr(x, f)),
        ExprKind::Dict(kv) => kv.iter().for_each(|(k, v)| {
            walk_expr(k, f);
            walk_expr(v, f)
        }),
        ExprKind::Field { object, .. } => walk_expr(object, f),
        ExprKind::Index { object, index } => {
            walk_expr(object, f);
            walk_expr(index, f);
        }
        ExprKind::Lambda { body, .. } => walk_expr(body, f),
        ExprKind::Cond { cond, then, other } => {
            walk_expr(cond, f);
            walk_expr(then, f);
            walk_expr(other, f);
        }
        _ => {}
    }
}

fn walk_stmts(stmts: &[Stmt], fs: &mut dyn FnMut(&Stmt), fe: &mut dyn FnMut(&Expr)) {
    for s in stmts {
        fs(s);
        match &s.kind {
            StmtKind::Bind { value, .. } => walk_expr(value, fe),
            StmtKind::Assign { target, value, .. } => {
                walk_expr(target, fe);
                walk_expr(value, fe);
            }
            StmtKind::Expr(e) => walk_expr(e, fe),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    walk_expr(c, fe);
                    walk_stmts(b, fs, fe);
                }
                if let Some(b) = else_block {
                    walk_stmts(b, fs, fe);
                }
            }
            StmtKind::While { cond, body, spec } => {
                walk_expr(cond, fe);
                spec.invariants.iter().for_each(|e| walk_expr(e, fe));
                walk_stmts(body, fs, fe);
            }
            StmtKind::For { iter, body, spec, .. } => {
                walk_expr(iter, fe);
                spec.invariants.iter().for_each(|e| walk_expr(e, fe));
                walk_stmts(body, fs, fe);
            }
            StmtKind::Return(Some(e)) => walk_expr(e, fe),
            StmtKind::Match { scrutinee, arms } => {
                walk_expr(scrutinee, fe);
                for a in arms {
                    walk_stmts(&a.body, fs, fe);
                }
            }
            _ => {}
        }
    }
}

fn has_loop_spec(stmts: &[Stmt]) -> bool {
    let mut found = false;
    walk_stmts(
        stmts,
        &mut |s| match &s.kind {
            StmtKind::While { spec, .. } | StmtKind::For { spec, .. } => {
                found |= !spec.invariants.is_empty() || spec.decreases.is_some()
            }
            _ => {}
        },
        &mut |_| {},
    );
    found
}

/// Does the function carry any verification clause?
pub fn has_spec(def: &FnDef) -> bool {
    !def.requires.is_empty() || !def.ensures.is_empty() || has_loop_spec(&def.body)
}

/// Does a call to `def` write back to the caller? Like the interpreter: an `عدّل` function whose FIRST parameter has no
/// preposition gets that parameter's final value written to the place passed for it.
fn writes_back(def: &FnDef) -> bool {
    def.mutating && def.params.first().map_or(false, |p| p.prep.is_none())
}

/// The argument a call passes for the in-out parameter: the first one without a preposition.
fn inout_arg(args: &[Arg]) -> Option<&Expr> {
    args.iter().find(|a| a.name.is_none()).map(|a| &a.value)
}

/// If `e` is a call to a user `عدّل` function that writes back, the name of the variable it writes to (`None` when the
/// place is not a plain name: then it is a field or an element, which the prover does not model).
fn write_back_target<'e, 'p>(e: &'e Expr, glob: &Globals<'p>, locals: &[&str]) -> Option<(Option<&'e Ident>, &'p FnDef)> {
    let ExprKind::Call { callee, args } = &e.kind else { return None };
    let ExprKind::Name(id) = &callee.kind else { return None };
    let Res::User(def) = glob.resolve(locals, &id.name) else { return None };
    if !writes_back(def) {
        return None;
    }
    let place = inout_arg(args).and_then(|a| if let ExprKind::Name(p) = &a.kind { Some(p) } else { None });
    Some((place, def))
}

/// Names assigned anywhere in `stmts`: `س = ...`, and the variable a call to an `عدّل` function writes back to.
fn assigned_names(stmts: &[Stmt], glob: &Globals) -> Vec<(String, Span)> {
    let out = std::cell::RefCell::new(vec![]);
    walk_stmts(
        stmts,
        &mut |s| {
            if let StmtKind::Assign { target, .. } = &s.kind {
                if let ExprKind::Name(id) = &target.kind {
                    out.borrow_mut().push((id.name.clone(), s.span));
                }
            }
        },
        &mut |e| {
            if let Some((Some(p), _)) = write_back_target(e, glob, &[]) {
                out.borrow_mut().push((p.name.clone(), e.span));
            }
        },
    );
    out.into_inner()
}

/// The names a block declares itself (`ليكن`, `ثابت`, the variable of a nested `لكل`), at any depth.
fn declared_names(stmts: &[Stmt]) -> HashSet<String> {
    let out = std::cell::RefCell::new(HashSet::new());
    walk_stmts(
        stmts,
        &mut |s| match &s.kind {
            StmtKind::Bind { name, .. } => {
                out.borrow_mut().insert(name.name.clone());
            }
            StmtKind::For { var, .. } => {
                out.borrow_mut().insert(var.name.clone());
            }
            _ => {}
        },
        &mut |_| {},
    );
    out.into_inner()
}

/// Cheap syntactic sort of an expression (used only to infer parameter and result sorts).
fn syn_sort(e: &Expr, env: &HashMap<String, Sort>, sigs: &SMap<Sig>) -> Sort {
    match &e.kind {
        ExprKind::Bool(_) => Sort::Bool,
        ExprKind::List(_) => Sort::List,
        ExprKind::Unary { op: UnaryOp::Not, .. } => Sort::Bool,
        ExprKind::Binary { op, .. } => match op {
            BinOp::And | BinOp::Or | BinOp::Eq | BinOp::NotEq | BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq | BinOp::In => Sort::Bool,
            _ => Sort::Int,
        },
        ExprKind::Name(id) => env.get(&id.name).copied().unwrap_or(Sort::Int),
        ExprKind::Call { callee, .. } => match &callee.kind {
            ExprKind::Name(id) => sigs.get(&id.name).map(|s| s.ret).unwrap_or(Sort::Int),
            _ => Sort::Int,
        },
        _ => Sort::Int,
    }
}

fn infer_sig(def: &FnDef, sigs: &SMap<Sig>) -> Sig {
    let mut bools: HashSet<String> = HashSet::new();
    let mut mark = |e: &Expr| {
        if let ExprKind::Name(id) = &e.kind {
            bools.insert(id.name.clone());
        }
    };
    let visit = |e: &Expr, mark: &mut dyn FnMut(&Expr)| match &e.kind {
        ExprKind::Unary { op: UnaryOp::Not, expr } => mark(expr),
        ExprKind::Binary { op: BinOp::And | BinOp::Or, left, right } => {
            mark(left);
            mark(right);
        }
        ExprKind::Binary { op: BinOp::Eq | BinOp::NotEq, left, right } => {
            if matches!(left.kind, ExprKind::Bool(_)) {
                mark(right);
            }
            if matches!(right.kind, ExprKind::Bool(_)) {
                mark(left);
            }
        }
        _ => {}
    };
    let mut cond_names: Vec<String> = vec![];
    let mut push_cond = |c: &Expr| {
        if let ExprKind::Name(id) = &c.kind {
            cond_names.push(id.name.clone());
        }
    };
    for e in def.requires.iter().chain(def.ensures.iter()) {
        walk_expr(e, &mut |x| visit(x, &mut mark));
    }
    walk_stmts(
        &def.body,
        &mut |s| match &s.kind {
            StmtKind::If { branches, .. } => branches.iter().for_each(|(c, _)| push_cond(c)),
            StmtKind::While { cond, .. } => push_cond(cond),
            _ => {}
        },
        &mut |x| visit(x, &mut mark),
    );
    bools.extend(cond_names);
    // a name read with `عنصر N من X` is a list; one only measured with `عدد X` / `طول X` is a collection
    let (mut lists, mut colls): (HashSet<String>, HashSet<String>) = Default::default();
    let mut seq_use = |e: &Expr| {
        // a name compared with a written list (`ق يساوي قائمة 1 و 2`) is a list too
        if let ExprKind::Binary { op: BinOp::Eq | BinOp::NotEq, left, right } = &e.kind {
            for (a, b) in [(left, right), (right, left)] {
                if let (ExprKind::Name(id), ExprKind::List(_)) = (&a.kind, &b.kind) {
                    lists.insert(id.name.clone());
                }
            }
        }
        let ExprKind::Call { callee, args } = &e.kind else { return };
        if let Some((_, ExprKind::Name(id))) = len_arg(callee, args).map(|(w, a)| (w, &a.kind)) {
            colls.insert(id.name.clone());
        }
        if let Some((_, x)) = item_args(callee, args) {
            if let ExprKind::Name(id) = &x.kind {
                lists.insert(id.name.clone());
            }
        }
    };
    for e in def.requires.iter().chain(def.ensures.iter()) {
        walk_expr(e, &mut seq_use);
    }
    // a name `لكل` walks over (not a range) is a list of integers
    let iterated: std::cell::RefCell<Vec<String>> = Default::default();
    walk_stmts(
        &def.body,
        &mut |s| {
            if let StmtKind::For { iter, .. } = &s.kind {
                if let (None, ExprKind::Name(id)) = (range_of(iter), &iter.kind) {
                    iterated.borrow_mut().push(id.name.clone());
                }
            }
        },
        &mut seq_use,
    );
    lists.extend(iterated.into_inner());
    let params: Vec<Sort> = def
        .params
        .iter()
        .map(|p| {
            let n = &p.name.name;
            if bools.contains(n) {
                Sort::Bool
            } else if lists.contains(n) {
                Sort::List
            } else if colls.contains(n) {
                Sort::Coll
            } else {
                Sort::Int
            }
        })
        .collect();
    // result sort: from the first `أرجع expr`
    let mut env: HashMap<String, Sort> = HashMap::new();
    for (p, s) in def.params.iter().zip(&params) {
        env.insert(p.name.name.clone(), *s);
    }
    let mut ret = Sort::Int;
    let mut seen = false;
    walk_stmts(
        &def.body,
        &mut |s| match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                env.insert(name.name.clone(), syn_sort(value, &env, sigs));
            }
            StmtKind::Return(Some(e)) if !seen => {
                ret = syn_sort(e, &env, sigs);
                seen = true;
            }
            _ => {}
        },
        &mut |_| {},
    );
    Sig { params, ret }
}

/// Does the block certainly end in `أرجع`?
fn block_returns(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::If { branches, else_block } => else_block.as_ref().map_or(false, |b| block_returns(b)) && branches.iter().all(|(_, b)| block_returns(b)),
        _ => false,
    })
}

/// The sort an expression CERTAINLY has (`None`: it might be a decimal, a text, a list, a function...).
fn prov_sort(e: &Expr, env: &HashMap<String, Sort>, glob: &Globals, ok: &SMap<bool>, sigs: &SMap<Sig>) -> Option<Sort> {
    let sub = |x: &Expr| prov_sort(x, env, glob, ok, sigs);
    match &e.kind {
        ExprKind::Int(_) => Some(Sort::Int),
        ExprKind::Bool(_) => Some(Sort::Bool),
        ExprKind::List(xs) => xs.iter().all(|x| sub(x) == Some(Sort::Int)).then_some(Sort::List),
        ExprKind::Name(id) => {
            let locals: Vec<&str> = env.keys().map(|k| k.as_str()).collect();
            match glob.resolve(&locals, &id.name) {
                Res::Local(i) => env.get(locals[i]).copied(),
                Res::Const(_) => Some(Sort::Int),
                _ => None,
            }
        }
        ExprKind::Unary { op: UnaryOp::Neg, expr } => (sub(expr)? == Sort::Int).then_some(Sort::Int),
        ExprKind::Unary { op: UnaryOp::Not, expr } => (sub(expr)? == Sort::Bool).then_some(Sort::Bool),
        ExprKind::Binary { op, left, right } => {
            let (a, b) = (sub(left)?, sub(right)?);
            use BinOp::*;
            match op {
                And | Or => (a == Sort::Bool && b == Sort::Bool).then_some(Sort::Bool),
                Eq | NotEq => (a == b && a != Sort::Coll).then_some(Sort::Bool),
                Lt | LtEq | Gt | GtEq => (a == Sort::Int && b == Sort::Int).then_some(Sort::Bool),
                Add | Sub | Mul | IntDiv | Mod => (a == Sort::Int && b == Sort::Int).then_some(Sort::Int),
                // a negative exponent gives a decimal: only a written non-negative exponent is certainly an integer
                Pow => (a == Sort::Int && matches!(right.kind, ExprKind::Int(k) if k >= 0)).then_some(Sort::Int),
                Div | In => None,
            }
        }
        ExprKind::Call { callee, args } => {
            let ExprKind::Name(id) = &callee.kind else { return None };
            let locals: Vec<&str> = env.keys().map(|k| k.as_str()).collect();
            match glob.resolve(&locals, &id.name) {
                Res::Builtin(w!(fn.abs)) if args.len() == 1 && args[0].name.is_none() => (sub(&args[0].value)? == Sort::Int).then_some(Sort::Int),
                Res::Builtin(w!(fn.count) | w!(fn.len)) => {
                    let (_, x) = len_arg(callee, args)?;
                    (literal_text_len(x).is_some() || sub(x)?.is_seq()).then_some(Sort::Int)
                }
                Res::Builtin(w!(fn.item) | crate::parser::INDEX_FN) => {
                    let (n, x) = item_args(callee, args)?;
                    (sub(n)? == Sort::Int && sub(x)? == Sort::List).then_some(Sort::Int)
                }
                Res::User(def) => ok.get(&def.name.name).copied().unwrap_or(false).then(|| sigs[&def.name.name].ret),
                _ => None,
            }
        }
        _ => None,
    }
}

/// For each function: is every value it returns certainly an integer or a truth value (so a caller may model the result as
/// one)? Computed as a greatest fixpoint, so recursion and mutual recursion do not make it fail by themselves.
/// For an `عدّل` function that writes back: is the final value of its in-out parameter certainly of the parameter's sort
/// (so a caller may model the written-back value as one)? `false` for every other function.
fn ret_modelable(fns: &SMap<&FnDef>, sigs: &SMap<Sig>, glob: &Globals) -> (SMap<bool>, SMap<bool>) {
    let mut ok: SMap<bool> = fns.keys().map(|k| (k.clone(), true)).collect();
    let mut inout: SMap<bool> = fns.iter().map(|(k, d)| (k.clone(), writes_back(d))).collect();
    loop {
        let mut changed = false;
        for (name, def) in fns.iter() {
            if !ok[name] && !inout[name] {
                continue;
            }
            let env: std::cell::RefCell<HashMap<String, Sort>> = Default::default();
            for (p, s) in def.params.iter().zip(&sigs[name].params) {
                env.borrow_mut().insert(p.name.name.clone(), *s);
            }
            let mut good = block_returns(&def.body);
            let bad: std::cell::RefCell<HashSet<String>> = Default::default();
            let mut rets: Vec<Expr> = vec![];
            // a name the body binds again (`ليكن`, a loop variable) shadows the in-out parameter: not modelled
            let mut rebound: HashSet<String> = HashSet::new();
            walk_stmts(
                &def.body,
                &mut |s| {
                    let mut env = env.borrow_mut();
                    let mut bad = bad.borrow_mut();
                    match &s.kind {
                        StmtKind::Bind { name, value, .. } => {
                            rebound.insert(name.name.clone());
                            match prov_sort(value, &env, glob, &ok, sigs) {
                                Some(so) if !bad.contains(&name.name) => {
                                    env.insert(name.name.clone(), so);
                                }
                                _ => {
                                    env.remove(&name.name);
                                    bad.insert(name.name.clone());
                                }
                            }
                        }
                        StmtKind::Assign { target, value, .. } => {
                            if let ExprKind::Name(id) = &target.kind {
                                if prov_sort(value, &env, glob, &ok, sigs) != env.get(&id.name).copied() {
                                    env.remove(&id.name);
                                    bad.insert(id.name.clone());
                                }
                            }
                        }
                        StmtKind::For { var, iter, .. } => {
                            rebound.insert(var.name.clone());
                            // a range counts integers; a list's elements are integers only when the list certainly is one
                            if range_of(iter).is_some() || prov_sort(iter, &env, glob, &ok, sigs) == Some(Sort::List) {
                                env.insert(var.name.clone(), Sort::Int);
                            } else {
                                env.remove(&var.name);
                                bad.insert(var.name.clone());
                            }
                        }
                        StmtKind::Return(None) => good = false,
                        StmtKind::Return(Some(e)) => rets.push(e.clone()),
                        _ => {}
                    }
                },
                &mut |e| {
                    // a call to an `عدّل` function writes a value back to the variable passed first
                    let mut env = env.borrow_mut();
                    let locals: Vec<String> = env.keys().cloned().collect();
                    let locals: Vec<&str> = locals.iter().map(|s| s.as_str()).collect();
                    if let Some((Some(p), callee)) = write_back_target(e, glob, &locals) {
                        let certain = inout.get(&callee.name.name).copied().unwrap_or(false);
                        let sort = sigs.get(&callee.name.name).and_then(|s| s.params.first().copied());
                        if !certain || sort.is_none() || env.get(&p.name).copied() != sort {
                            env.remove(&p.name);
                            bad.borrow_mut().insert(p.name.clone());
                        }
                    }
                },
            );
            let env = env.into_inner();
            let bad = bad.into_inner();
            good = good && rets.iter().all(|e| prov_sort(e, &env, glob, &ok, sigs).map_or(false, |s| !s.is_seq()));
            if ok[name] && !good {
                ok.insert(name.clone(), false);
                changed = true;
            }
            if inout[name] {
                let p = &def.params[0].name.name;
                let fine = !bad.contains(p) && !rebound.contains(p) && env.get(p).copied() == sigs[name].params.first().copied();
                if !fine {
                    inout.insert(name.clone(), false);
                    changed = true;
                }
            }
        }
        if !changed {
            return (ok, inout);
        }
    }
}

// ---------------------------------------------------------------------------
// the generator
// ---------------------------------------------------------------------------

struct Gen<'a> {
    sm: &'a SourceMap,
    glob: Globals<'a>,
    /// Functions whose result the prover can be sure is an integer or a truth value (see `ret_modelable`).
    ret_ok: SMap<bool>,
    /// `عدّل` functions whose written-back value the prover can be sure has the in-out parameter's sort (see `ret_modelable`).
    inout_ok: SMap<bool>,
    deps: Vec<String>,
    sigs: SMap<Sig>,
    decls: Vec<String>,
    n: usize,
    vcs: Vec<Vc>,
    pre: Option<Vc>,
    cur: String,
    entry: Vec<Var>,
    ensures: Vec<Expr>,
    in_spec: bool,
    /// Inside a law with a width: numbers are bit-vectors.
    bv: Option<Bv>,
    /// Inside a law (with or without a width): a claim that compares two things also reports what each side came to.
    law_mode: bool,
}

/// Generate the proof obligations of every function that carries a verification clause.
pub fn generate(prog: &Program, sm: &SourceMap) -> Generated {
    let mut fns: SMap<&FnDef> = SMap::new();
    for s in &prog.stmts {
        if let StmtKind::Fn(d) = &s.kind {
            fns.insert(d.name.name.clone(), d);
        }
    }
    // two rounds so results can depend on the sorts of other functions
    let mut sigs: SMap<Sig> = SMap::new();
    for _ in 0..2 {
        let next: SMap<Sig> = fns.iter().map(|(n, d)| (n.clone(), infer_sig(d, &sigs))).collect();
        sigs = next;
    }
    let glob = Globals::scan(prog);
    let (ret_ok, inout_ok) = ret_modelable(&fns, &sigs, &glob);
    let mut g = Gen {
        sm,
        glob,
        ret_ok,
        inout_ok,
        deps: Vec::new(),
        sigs,
        decls: vec![],
        n: 0,
        vcs: vec![],
        pre: None,
        cur: String::new(),
        entry: vec![],
        ensures: vec![],
        in_spec: false,
        bv: None,
        law_mode: false,
    };
    let mut funcs = vec![];
    for s in &prog.stmts {
        let StmtKind::Fn(def) = &s.kind else { continue };
        if !has_spec(def) {
            continue;
        }
        g.vcs.clear();
        g.deps.clear();
        g.cur = def.name.name.clone();
        g.ensures = def.ensures.clone();
        let r = g.run_fn(def);
        let vcs = std::mem::take(&mut g.vcs);
        // the report names a function the way the user wrote it (harakat and all), not its normalized lookup name
        let written = g.text(def.name.span);
        funcs.push(FnVcs {
            name: if written.is_empty() { def.name.name.clone() } else { written },
            key: def.name.name.clone(),
            deps: g.deps.clone(),
            span: def.span,
            ensures: def.ensures.iter().map(|e| g.text(e.span)).collect(),
            pre: if r.is_ok() { g.pre.take() } else { None },
            vcs: if r.is_ok() { vcs } else { vec![] },
            unsupported: r.err().map(|Unsup(sp, m)| (sp, m)),
            law: None,
        });
    }
    // the laws: a function's own clauses plus the law's, proved in the law's numbers
    for s in &prog.stmts {
        let StmtKind::Law(law) = &s.kind else { continue };
        let width = law.width.map(|w| Bv { bits: w.bits, signed: w.signed });
        let info = LawInfo { width, width_text: law.width.map(|w| g.text(w.span)).unwrap_or_default() };
        let written = g.text(law.func.span);
        let name = if written.is_empty() { law.func.name.clone() } else { written };
        let key = format!("%قانون{}", funcs.len());
        let ensures: Vec<String> = law.ensures.iter().map(|e| g.text(e.span)).collect();
        let Some(def) = fns.get(&law.func.name).copied() else {
            let why = format!("الدالة «{name}» غير معرّفة في الملف.");
            funcs.push(FnVcs { name, key, deps: vec![], span: law.span, ensures, pre: None, vcs: vec![], unsupported: Some((law.func.span, why)), law: Some(info) });
            continue;
        };
        let mut synth = def.clone();
        synth.requires.extend(law.requires.iter().cloned());
        synth.ensures = law.ensures.clone();
        g.vcs.clear();
        g.deps.clear();
        g.pre = None;
        g.cur = def.name.name.clone();
        g.ensures = synth.ensures.clone();
        (g.bv, g.law_mode) = (width, true);
        let r = g.run_fn(&synth);
        (g.bv, g.law_mode) = (None, false);
        let vcs = std::mem::take(&mut g.vcs);
        funcs.push(FnVcs {
            name,
            key,
            deps: g.deps.clone(),
            span: law.span,
            ensures,
            pre: if r.is_ok() { g.pre.take() } else { None },
            vcs: if r.is_ok() { vcs } else { vec![] },
            unsupported: r.err().map(|Unsup(sp, m)| (sp, m)),
            law: Some(info),
        });
    }
    Generated { decls: g.decls, funcs }
}

impl<'a> Gen<'a> {
    /// THE name lookup of the prover (see `names.rs`): a local it models, a user function, `مطلق`/`قل`, or nothing it can trust.
    fn resolve(&self, st: &State, name: &str) -> Res<'a> {
        let locals: Vec<&str> = st.vars.iter().map(|v| v.name.as_str()).collect();
        self.glob.resolve(&locals, name)
    }

    /// The index of the variable a written name means, or why the prover cannot say.
    fn local(&self, st: &State, name: &str, sp: Span) -> G<usize> {
        match self.resolve(st, name) {
            Res::Local(i) => Ok(i),
            Res::Missing => unsup(sp, format!("المتغير «{name}» غير معرّف داخل الدالة (المتغيرات العامة غير مدعومة).")),
            _ => unsup(sp, format!("الاسم «{name}» قد لا يكون متغيرًا محليًا، فلا يستطيع التحقق الاعتماد عليه. استخدم اسمًا جديدًا لمتغير معرّف داخل الدالة.")),
        }
    }

    fn text(&self, sp: Span) -> String {
        let t = &self.sm.get(sp.file).text;
        let s = t.get(sp.start as usize..sp.end as usize).unwrap_or("");
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// An integer constant of the code: a mathematical integer, or a bit-vector literal when the law has a width.
    fn lit(&self, n: i64, sp: Span) -> G<String> {
        let Some(w) = self.bv else { return Ok(int_lit(n)) };
        let (lo, hi) = w.range();
        if (n as i128) < lo || (n as i128) > hi {
            let name = format!("{}{}", crate::config::WIDTH_LETTERS[w.signed as usize], w.bits);
            return unsup(sp, format!("العدد {n} خارج مدى {name} ({lo} إلى {hi})."));
        }
        Ok(format!("(_ bv{} {})", (n as i128).rem_euclid(1i128 << w.bits), w.bits))
    }

    /// `//` or `%` on bit-vectors, floor semantics like the interpreter's (a zero divisor is an obligation of its own).
    fn bv_divmod(&self, w: Bv, div: bool, a: &str, b: &str) -> String {
        if !w.signed {
            return format!("({} {a} {b})", if div { "bvudiv" } else { "bvurem" });
        }
        let zero = format!("(_ bv0 {})", w.bits);
        let one = format!("(_ bv1 {})", w.bits);
        let (q, r) = (format!("(bvsdiv {a} {b})"), format!("(bvsrem {a} {b})"));
        let adjust = format!("(and (not (= {r} {zero})) (not (= (bvslt {r} {zero}) (bvslt {b} {zero}))))");
        if div {
            format!("(ite {adjust} (bvsub {q} {one}) {q})")
        } else {
            format!("(ite {adjust} (bvadd {r} {b}) {r})")
        }
    }

    fn fresh(&mut self, sort: Sort, label: &str) -> String {
        let n = format!("v{}", self.n);
        self.n += 1;
        let label: String = label.chars().filter(|c| !c.is_control()).collect();
        let ty = match (sort, self.bv) {
            (Sort::Int, Some(b)) => format!("(_ BitVec {})", b.bits),
            _ => sort.smt().to_string(),
        };
        self.decls.push(format!("(declare-const {n} {ty}) ; {label}"));
        n
    }

    /// A fresh constant defined as `t`.
    fn define(&mut self, st: &mut State, t: &T, label: &str) -> String {
        let v = self.fresh(t.sort, label);
        st.facts.push(eq(&v, &t.s));
        v
    }

    fn view(&self, st: &State) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = vec![];
        let mut seen: HashSet<String> = HashSet::new();
        for p in &self.entry {
            match p.sort {
                Sort::Coll => out.push((format!("{} {}", w!(fn.count), p.name), format!("(seq.len {})", p.smt))),
                _ => out.push((p.name.clone(), p.smt.clone())),
            }
            seen.insert(p.smt.clone());
        }
        for v in &st.vars {
            if v.name.starts_with('%') || seen.contains(&v.smt) || v.sort == Sort::Coll {
                continue;
            }
            let label = if self.entry.iter().any(|p| p.name == v.name) { format!("{} (الآن)", v.name) } else { v.name.clone() };
            seen.insert(v.smt.clone());
            out.push((label, v.smt.clone()));
        }
        out.truncate(10);
        // inside a promise: the value that breaks it
        if let Some((r, _)) = &st.result {
            out.push((w!(ctx.result).to_string(), r.clone()));
        }
        out
    }

    fn emit(&mut self, st: &State, view_from: &State, kind: VcKind, clause: Span, at: Span, callee: Option<String>, goal: String) {
        let view = self.view(view_from);
        self.vcs.push(Vc {
            func: self.cur.clone(),
            kind,
            clause,
            at,
            text: self.text(clause),
            callee,
            decls: self.decls.len(),
            facts: st.facts.clone(),
            goal,
            view,
            bv: self.bv,
            sides: None,
        });
    }

    // ----- functions -------------------------------------------------------

    fn run_fn(&mut self, def: &FnDef) -> G<()> {
        let sig = self.sigs[&def.name.name].clone();
        let mut st = State { vars: vec![], facts: vec![], result: None };
        for (p, sort) in def.params.iter().zip(sig.params.iter()) {
            let smt = self.fresh(*sort, &p.name.name);
            st.vars.push(Var { name: p.name.name.clone(), smt, sort: *sort });
        }
        self.entry = st.vars.clone();
        for r in &def.requires {
            let g = self.tr_spec(r, &mut st)?;
            st.facts.push(g);
        }
        if !def.requires.is_empty() {
            self.pre = Some(Vc {
                func: self.cur.clone(),
                kind: VcKind::Post,
                clause: def.span,
                at: def.span,
                text: String::new(),
                callee: None,
                decls: self.decls.len(),
                facts: st.facts.clone(),
                goal: "false".to_string(),
                view: vec![],
                bv: self.bv,
                sides: None,
            });
        }
        if let Some(end) = self.exec_block(st, &def.body)? {
            self.finish_return(&end, None)?;
        }
        Ok(())
    }

    /// A return point: check every `يضمن`, with the parameters meaning their entry values.
    fn finish_return(&mut self, st: &State, value: Option<T>) -> G<()> {
        let mut s2 = State { vars: self.entry.clone(), facts: st.facts.clone(), result: None };
        if let Some(t) = value {
            let r = self.fresh(t.sort, w!(ctx.result));
            s2.facts.push(eq(&r, &t.s));
            s2.result = Some((r, t.sort));
        }
        let ensures = self.ensures.clone();
        for e in &ensures {
            // a law's claim that compares two things reports what each side came to
            let sides = if self.law_mode { self.law_sides(e, &mut s2) } else { None };
            let g = self.tr_spec(e, &mut s2)?;
            self.emit(&s2.clone(), &s2, VcKind::Post, e.span, e.span, None, g);
            if let (Some(sides), Some(vc)) = (sides, self.vcs.last_mut()) {
                if sides.iter().any(|(t, _)| t.contains(w!(ctx.result))) {
                    vc.view.retain(|(l, _)| l != w!(ctx.result));
                }
                vc.sides = Some(sides);
            }
        }
        Ok(())
    }

    /// `يضمن س < ص` in a law: both sides as constants, so a counterexample can say what each one came to.
    fn law_sides(&mut self, e: &Expr, st: &mut State) -> Option<[(String, String); 2]> {
        let ExprKind::Binary { op: BinOp::Eq | BinOp::NotEq | BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq, left, right } = &e.kind else {
            return None;
        };
        // translated only to be named: what they oblige is the claim's own translation's business
        let mark = self.vcs.len();
        let old = std::mem::replace(&mut self.in_spec, true);
        let (a, b) = (self.tr(left, st), self.tr(right, st));
        self.in_spec = old;
        self.vcs.truncate(mark);
        let (Ok(a), Ok(b)) = (a, b) else { return None };
        if a.sort.is_seq() || b.sort.is_seq() {
            return None;
        }
        let (ca, cb) = (self.define(st, &a, "طرف من القانون"), self.define(st, &b, "طرف من القانون"));
        Some([(self.text(left.span), ca), (self.text(right.span), cb)])
    }

    // ----- statements ------------------------------------------------------

    fn exec_block(&mut self, mut st: State, body: &[Stmt]) -> G<Option<State>> {
        let keep = st.vars.len();
        for s in body {
            match self.exec_stmt(st, s)? {
                Some(n) => st = n,
                None => return Ok(None),
            }
        }
        st.vars.truncate(keep);
        Ok(Some(st))
    }

    fn exec_stmt(&mut self, mut st: State, s: &Stmt) -> G<Option<State>> {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                let t = self.tr(value, &mut st)?;
                let smt = self.define(&mut st, &t, &name.name);
                st.vars.push(Var { name: name.name.clone(), smt, sort: t.sort });
                Ok(Some(st))
            }
            StmtKind::Assign { target, value, .. } => {
                let ExprKind::Name(id) = &target.kind else {
                    return unsup(target.span, "لا يدعم التحقق تغيير قيمة حقل أو عنصر في قائمة. احسب القيمة في متغير عادي بدل تغيير الحقل أو العنصر.");
                };
                let i = self.local(&st, &id.name, target.span)?;
                let t = self.tr(value, &mut st)?;
                if t.sort != st.vars[i].sort {
                    return unsup(value.span, "لا يمكن إعطاء المتغير قيمة من نوع مختلف عن نوعه، فهو رقم أو قيمة منطقية. اكتب قيمة من نفس نوع المتغير.");
                }
                let smt = self.define(&mut st, &t, &id.name);
                st.vars[i].smt = smt;
                Ok(Some(st))
            }
            StmtKind::Expr(e) => {
                if let ExprKind::Call { callee, args } = &e.kind {
                    if let ExprKind::Name(id) = &callee.kind {
                        match self.resolve(&st, &id.name) {
                            Res::Builtin(w!(fn.say)) | Res::Builtin(w!(fn.print)) => {
                                // `قل` evaluates its arguments: their divisions and the preconditions of the calls inside them
                                // are obligations like anywhere else. An argument the prover cannot read makes the function
                                // «تعذّر التحقق», never a silent pass.
                                for a in args {
                                    self.say_arg(&mut st, &a.value)?;
                                }
                                return Ok(Some(st));
                            }
                            Res::User(def) => {
                                self.call(&mut st, def, args, e.span, false)?;
                                return Ok(Some(st));
                            }
                            _ => {}
                        }
                    }
                }
                unsup(e.span, concat!("هذا السطر لا يستطيع المُتحقق فهمه، فهو يقبل ", w!(kw.say), " واستدعاء الدوال المعرّفة فقط. احذف هذا السطر من الدالة أو انقله خارجها."))
            }
            StmtKind::If { branches, else_block } => self.exec_if(st, branches, else_block.as_deref()),
            StmtKind::While { .. } | StmtKind::For { .. } if self.bv.is_some() => {
                unsup(s.span, &format!("لا يدعم القانون ذو العرض الثابت الحلقات (بدون {} و{}).", w!(kw.while), w!(kw.for)))
            }
            StmtKind::While { cond, body, spec } => self.exec_loop(st, LoopKind::While(cond), body, spec),
            StmtKind::For { var, iter, body, spec } => {
                let Some((down, start, end)) = range_of(iter) else {
                    // over a list: the list is evaluated once (the running program walks that snapshot)
                    let l = self.tr(iter, &mut st)?;
                    if l.sort != Sort::List {
                        return unsup(
                            iter.span,
                            concat!("«", w!(kw.for), "» في المُتحقق تمر على قائمة أعداد صحيحة أو مدى فقط (", w!(kw.for), " س ", w!(kw.from), " أ ", w!(kw.to), " ب)."),
                        );
                    }
                    let list = self.define(&mut st, &l, "القائمة التي تمر عليها الحلقة");
                    let k = self.fresh(Sort::Int, "موقع الحلقة");
                    st.facts.push(eq(&k, "0"));
                    let counter = format!("%موقع {}", self.n);
                    let keep = st.vars.len();
                    st.vars.push(Var { name: counter.clone(), smt: k, sort: Sort::Int });
                    let r = self.exec_loop(st, LoopKind::Each { var: var.name.clone(), counter, list }, body, spec)?;
                    return Ok(r.map(|mut s| {
                        s.vars.truncate(keep);
                        s
                    }));
                };
                // the start is evaluated before the end, once each
                let a = self.tr(start, &mut st)?;
                let b = self.tr(end, &mut st)?;
                if a.sort != Sort::Int || b.sort != Sort::Int {
                    return unsup(iter.span, "يجب أن تكون حدود المدى أعدادًا.");
                }
                let from = self.define(&mut st, &a, "بداية المدى");
                let to = self.define(&mut st, &b, "نهاية المدى");
                let counter = self.fresh(Sort::Int, &var.name);
                st.facts.push(eq(&counter, &from));
                let keep = st.vars.len();
                st.vars.push(Var { name: var.name.clone(), smt: counter, sort: Sort::Int });
                let r = self.exec_loop(st, LoopKind::Range { var: var.name.clone(), from, to, down }, body, spec)?;
                Ok(r.map(|mut s| {
                    s.vars.truncate(keep);
                    s
                }))
            }
            StmtKind::Return(e) => {
                let t = match e {
                    Some(e) => Some(self.tr(e, &mut st)?),
                    None => None,
                };
                self.finish_return(&st, t)?;
                Ok(None)
            }
            StmtKind::Break | StmtKind::Continue => unsup(s.span, concat!("«", w!(kw.break), "» و«", w!(kw.continue), "» غير مدعومتين بالمُتحقق.")),
            StmtKind::Fn(_) => unsup(s.span, "لا يمكن التحقق من دالة معرّفة داخل دالة أخرى. انقل الدالة الداخلية إلى خارج الدالة الأخرى ثم اطلب التحقق."),
            _ => unsup(s.span, "هذه العبارة غير مدعومة في المُتحقق."),
        }
    }

    /// One argument of `قل`: text (its `{...}` parts are code), or a number / truth value.
    fn say_arg(&mut self, st: &mut State, e: &Expr) -> G<()> {
        if let ExprKind::Str(parts) = &e.kind {
            for p in parts {
                if let StrPart::Expr(x) = p {
                    self.tr(x, st)?;
                }
            }
            return Ok(());
        }
        self.tr(e, st)?;
        Ok(())
    }

    fn exec_if(&mut self, mut st: State, branches: &[(Expr, Block)], else_block: Option<&[Stmt]>) -> G<Option<State>> {
        let Some(((cond, body), rest)) = branches.split_first() else {
            return self.exec_block(st, else_block.unwrap_or(&[]));
        };
        let c = self.tr_bool(cond, &mut st)?;
        let base = st.facts.len();
        let mut st_t = st.clone();
        st_t.facts.push(c.clone());
        let mut st_e = st;
        st_e.facts.push(format!("(not {c})"));
        let r_t = self.exec_block(st_t, body)?;
        let r_e = self.exec_if(st_e, rest, else_block)?;
        Ok(match (r_t, r_e) {
            (None, None) => None,
            (Some(s), None) | (None, Some(s)) => Some(s),
            (Some(t), Some(e)) => {
                let mut m = t.clone();
                let mut facts: Vec<String> = t.facts[..base].to_vec();
                for i in 0..m.vars.len() {
                    if t.vars[i].smt != e.vars[i].smt {
                        let v = self.fresh(t.vars[i].sort, &t.vars[i].name);
                        facts.push(eq(&v, &format!("(ite {c} {} {})", t.vars[i].smt, e.vars[i].smt)));
                        m.vars[i].smt = v;
                    }
                }
                let then_extra = and_all(&t.facts[base..]);
                let else_extra = and_all(&e.facts[base..]);
                facts.push(format!("(or {then_extra} {else_extra})"));
                m.facts = facts;
                Some(m)
            }
        })
    }

    fn exec_loop(&mut self, mut st: State, kind: LoopKind, body: &[Stmt], spec: &LoopSpec) -> G<Option<State>> {
        // the hidden position of `لكل … في`: the loop lines read it as `المنجز` (rounds finished)
        let done_at = |s: &State| match &kind {
            LoopKind::Each { counter, .. } => s.find_idx(counter).map(|i| s.vars[i].smt.clone()),
            _ => None,
        };
        // 1. the invariants hold when the loop is entered
        let k0 = done_at(&st);
        for inv in &spec.invariants {
            let bound = self.bind_done(&mut st, k0.as_deref());
            let g = self.tr_spec(inv, &mut st);
            let v = st.clone();
            self.unbind_done(&mut st, bound);
            let g = g?;
            self.emit(&st, &v, VcKind::InvEntry, inv.span, inv.span, None, g);
        }
        // 2. havoc what the body assigns, then assume the invariants
        let mut h = st.clone();
        let mut havoc: Vec<usize> = vec![];
        let own = declared_names(body);
        for (name, sp) in assigned_names(body, &self.glob) {
            if let LoopKind::Range { var, .. } | LoopKind::Each { var, .. } = &kind {
                if name == *var {
                    return unsup(sp, concat!("لا يمكنك تغيير متغير «", w!(kw.for), "» داخل الحلقة."));
                }
            }
            // a variable the body declares itself starts again every round: nothing to carry across rounds. Only when the name
            // means nothing before the loop (an outer variable of the same name is still havocked: imprecise, never unsound).
            if own.contains(&name) && matches!(self.resolve(&st, &name), Res::Missing) {
                continue;
            }
            let i = self.local(&st, &name, sp)?;
            if !havoc.contains(&i) {
                havoc.push(i);
            }
        }
        let counter_idx = match &kind {
            LoopKind::Range { var, .. } => st.find_idx(var),
            LoopKind::Each { counter, .. } => st.find_idx(counter),
            LoopKind::While(_) => None,
        };
        if let Some(i) = counter_idx {
            havoc.push(i);
        }
        for &i in &havoc {
            let (sort, name) = (h.vars[i].sort, h.vars[i].name.clone());
            h.vars[i].smt = self.fresh(sort, &format!("{name} (داخل الحلقة)"));
        }
        let cond_t = match &kind {
            LoopKind::While(c) => {
                // facts first (range bounds are added below for `لكل`)
                for inv in &spec.invariants {
                    let g = self.tr_spec(inv, &mut h)?;
                    h.facts.push(g);
                }
                self.tr_bool(c, &mut h)?
            }
            LoopKind::Range { from, to, down, .. } => {
                let i = h.vars[counter_idx.unwrap()].smt.clone();
                // At the HEAD of the loop the counter is between the start and the value it has after the last round:
                // max(from, to + 1) going up, min(from, to - 1) going down. An empty range must NOT be contradictory
                // (`from <= i <= to + 1` with from > to + 1 would let the prover conclude anything afterwards).
                if *down {
                    h.facts.push(format!("(<= {i} {from})"));
                    h.facts.push(format!("(<= (ite (< (- {to} 1) {from}) (- {to} 1) {from}) {i})"));
                } else {
                    h.facts.push(format!("(<= {from} {i})"));
                    h.facts.push(format!("(<= {i} (ite (> (+ {to} 1) {from}) (+ {to} 1) {from}))"));
                }
                for inv in &spec.invariants {
                    let g = self.tr_spec(inv, &mut h)?;
                    h.facts.push(g);
                }
                // inside the body only `from <= i <= to` (going down `to <= i <= from`) holds: this is the round condition
                if *down {
                    format!("(>= {i} {to})")
                } else {
                    format!("(<= {i} {to})")
                }
            }
            LoopKind::Each { list, .. } => {
                // at the head 0 <= position <= length; a round runs while position < length
                let i = h.vars[counter_idx.unwrap()].smt.clone();
                h.facts.push(format!("(<= 0 {i})"));
                h.facts.push(format!("(<= {i} (seq.len {list}))"));
                for inv in &spec.invariants {
                    let bound = self.bind_done(&mut h, Some(&i));
                    let g = self.tr_spec(inv, &mut h);
                    self.unbind_done(&mut h, bound);
                    h.facts.push(g?);
                }
                format!("(< {i} (seq.len {list}))")
            }
        };
        // 3. one iteration
        let mut sb = h.clone();
        sb.facts.push(cond_t.clone());
        let outer = sb.vars.len();
        let k1 = done_at(&sb);
        // the measure is read BEFORE the round's element exists: the loop lines never see `س`, at the start or the end
        let mut m0 = None;
        if let Some(dec) = &spec.decreases {
            let bound = self.bind_done(&mut sb, k1.as_deref());
            let m = self.tr_int(dec, &mut sb);
            let view = sb.clone();
            self.unbind_done(&mut sb, bound);
            let v = self.define(&mut sb, &m?, "مقياس الإنقاص");
            self.emit(&sb, &view, VcKind::MeasureNonNeg, dec.span, dec.span, None, format!("(>= {v} 0)"));
            m0 = Some(v);
        }
        if let (LoopKind::Each { var, list, .. }, Some(ci)) = (&kind, counter_idx) {
            // the element of this round, visible in the body only
            let x = self.fresh(Sort::Int, var);
            sb.facts.push(eq(&x, &format!("(seq.nth {list} {})", sb.vars[ci].smt)));
            sb.vars.push(Var { name: var.clone(), smt: x, sort: Sort::Int });
        }
        // a broken round is shown with the state at its START: the position then is the rounds finished BEFORE it
        let mut head = sb.clone();
        if let Some(k) = &k1 {
            if matches!(self.resolve(&head, wn!(ctx.done)), Res::Missing) {
                head.vars.push(Var { name: format!("{} {}", w!(ctx.done), "قبل الدورة"), smt: k.clone(), sort: Sort::Int });
            }
        }
        if let Some(mut se) = self.exec_block(sb, body)? {
            if let (LoopKind::Range { down, .. }, Some(i)) = (&kind, counter_idx) {
                let old = se.vars[i].smt.clone();
                let nv = self.fresh(Sort::Int, "العداد بعد الدورة");
                se.facts.push(eq(&nv, &format!("({} {old} 1)", if *down { "-" } else { "+" })));
                se.vars[i].smt = nv;
            }
            if let (LoopKind::Each { .. }, Some(i)) = (&kind, counter_idx) {
                se.vars.truncate(outer);
                let nv = self.fresh(Sort::Int, "موقع الحلقة بعد الدورة");
                se.facts.push(eq(&nv, &format!("(+ {} 1)", se.vars[i].smt)));
                se.vars[i].smt = nv;
            }
            let k2 = done_at(&se);
            for inv in &spec.invariants {
                let bound = self.bind_done(&mut se, k2.as_deref());
                let g = self.tr_spec(inv, &mut se);
                self.unbind_done(&mut se, bound);
                self.emit(&se, &head, VcKind::InvKeep, inv.span, inv.span, None, g?);
            }
            if let (Some(dec), Some(m0)) = (&spec.decreases, &m0) {
                let bound = self.bind_done(&mut se, k2.as_deref());
                let m1 = self.tr_int(dec, &mut se);
                self.unbind_done(&mut se, bound);
                self.emit(&se, &head, VcKind::MeasureDrop, dec.span, dec.span, None, format!("(< {} {m0})", m1?.s));
            }
        }
        // 4. after the loop
        h.facts.push(format!("(not {cond_t})"));
        Ok(Some(h))
    }

    /// While a loop line of `لكل … في` is read, `المنجز` means the hidden position (rounds finished), unless the program gives
    /// the name a meaning of its own (a variable, parameter, global or function `المنجز` / `منجز`: theirs wins, as when running).
    /// Returns whether it was bound; `unbind_done` takes it away again, so the body and what follows the loop never see it.
    fn bind_done(&self, st: &mut State, k: Option<&str>) -> bool {
        let Some(k) = k else { return false };
        if !matches!(self.resolve(st, wn!(ctx.done)), Res::Missing) {
            return false;
        }
        st.vars.push(Var { name: wn!(ctx.done).to_string(), smt: k.to_string(), sort: Sort::Int });
        true
    }

    fn unbind_done(&self, st: &mut State, bound: bool) {
        if bound {
            let i = st.vars.iter().rposition(|v| v.name == wn!(ctx.done)).expect("bound above");
            st.vars.remove(i);
        }
    }

    // ----- expressions -----------------------------------------------------

    fn tr_spec(&mut self, e: &Expr, st: &mut State) -> G<String> {
        let old = std::mem::replace(&mut self.in_spec, true);
        let r = self.tr_bool(e, st);
        self.in_spec = old;
        r
    }

    fn tr_bool(&mut self, e: &Expr, st: &mut State) -> G<String> {
        let t = self.tr(e, st)?;
        if t.sort != Sort::Bool {
            return unsup(e.span, concat!("يجب أن يكون الشرط «", w!(kw.true), "» أو «", w!(kw.false), "» (مقارنة)."));
        }
        Ok(t.s)
    }

    fn tr_int(&mut self, e: &Expr, st: &mut State) -> G<T> {
        let t = self.tr(e, st)?;
        if t.sort != Sort::Int {
            return unsup(e.span, "يجب أن تكون القيمة هنا عددًا.");
        }
        Ok(t)
    }

    fn tr(&mut self, e: &Expr, st: &mut State) -> G<T> {
        match &e.kind {
            ExprKind::Int(n) => Ok(T { s: self.lit(*n, e.span)?, sort: Sort::Int }),
            ExprKind::Bool(b) => Ok(T { s: b.to_string(), sort: Sort::Bool }),
            ExprKind::Name(id) => {
                if id.name == wn!(ctx.result) {
                    if let Some((r, sort)) = &st.result {
                        return Ok(T { s: r.clone(), sort: *sort });
                    }
                    return unsup(e.span, concat!("لا تُستعمل «", w!(ctx.result), "» إلا داخل «", w!(ctx.ensures), "»، ولا بد أن تُرجع الدالة قيمة. اكتب «", w!(kw.return), "» مع قيمة في الدالة، واستعمل «", w!(ctx.result), "» في سطر «", w!(ctx.ensures), "» فقط."));
                }
                if let Res::Const(n) = self.resolve(st, &id.name) {
                    return Ok(T { s: self.lit(n, e.span)?, sort: Sort::Int });
                }
                if id.name == wn!(ctx.done) && matches!(self.resolve(st, &id.name), Res::Missing) {
                    return unsup(
                        e.span,
                        concat!(
                            "«", w!(ctx.done), "» (عدد الدورات المكتملة) لا تُستعمل إلا في أسطر «", w!(kw.const), " ", w!(ctx.loop), "» و«",
                            w!(ctx.decreases), "» تحت «", w!(kw.for), " س ", w!(kw.in), " القائمة»."
                        ),
                    );
                }
                let i = self.local(st, &id.name, e.span)?;
                Ok(T { s: st.vars[i].smt.clone(), sort: st.vars[i].sort })
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::Neg => {
                    let a = self.tr_int(expr, st)?;
                    Ok(T { s: if self.bv.is_some() { format!("(bvneg {})", a.s) } else { format!("(- {})", a.s) }, sort: Sort::Int })
                }
                UnaryOp::Not => {
                    let a = self.tr_bool(expr, st)?;
                    Ok(T { s: format!("(not {a})"), sort: Sort::Bool })
                }
            },
            ExprKind::Binary { op, left, right } => self.tr_binary(e, *op, left, right, st),
            ExprKind::Call { callee, args } => {
                let ExprKind::Name(id) = &callee.kind else {
                    return unsup(e.span, "استدعاء غير مدعوم بالمُتحقق.");
                };
                if self.bv.is_some() {
                    return unsup(e.span, "لا يدعم القانون ذو العرض الثابت استدعاء الدوال داخله (العمليات الحسابية والمقارنات فقط).");
                }
                match self.resolve(st, &id.name) {
                    Res::Builtin(w!(fn.abs)) if args.len() == 1 && args[0].name.is_none() => {
                        let a = self.tr_int(&args[0].value, st)?;
                        Ok(T { s: format!("(ite (>= {0} 0) {0} (- {0}))", a.s), sort: Sort::Int })
                    }
                    Res::Builtin(w!(fn.count) | w!(fn.len)) => {
                        let Some((word, x)) = len_arg(callee, args) else {
                            return unsup(e.span, format!("«{}» في المُتحقق تقبل وسيطًا واحدًا.", id.name));
                        };
                        if let Some(n) = literal_text_len(x) {
                            return Ok(T { s: int_lit(n), sort: Sort::Int });
                        }
                        let a = self.tr(x, st)?;
                        if !a.sort.is_seq() {
                            return unsup(x.span, format!("«{word}» في المُتحقق تقبل معاملًا من نوع قائمة أو نص أو قاموس، أو نصًا مكتوبًا."));
                        }
                        Ok(T { s: format!("(seq.len {})", a.s), sort: Sort::Int })
                    }
                    Res::Builtin(w!(fn.item) | crate::parser::INDEX_FN) => {
                        let Some((n, x)) = item_args(callee, args) else {
                            return unsup(e.span, concat!("بالتحقق تُقرأ عناصر القائمة بصيغة واحدة فقط: «", w!(fn.item), " N ", w!(kw.from), " القائمة». اكتب «", w!(fn.item), "» ثم رقم العنصر ثم «", w!(kw.from), "» ثم اسم القائمة."));
                        };
                        let n = self.tr_int(n, st)?;
                        let l = self.tr(x, st)?;
                        if l.sort != Sort::List {
                            return unsup(x.span, concat!("«", w!(fn.item), "» في المُتحقق تقرأ من قائمة أعداد صحيحة فقط."));
                        }
                        let len = format!("(seq.len {})", l.s);
                        // 1..len, counted from the start only (X005 otherwise: 0 and negative positions are errors)
                        let inside = format!("(and (>= {n} 1) (<= {n} {len}))", n = n.s, len = len);
                        let v = st.clone();
                        self.emit(st, &v, VcKind::Index, e.span, e.span, None, inside.clone());
                        // past this read the position was inside (the running program stops otherwise)
                        st.facts.push(inside);
                        Ok(T { s: format!("(seq.nth {} (- {n} 1))", l.s, n = n.s), sort: Sort::Int })
                    }
                    Res::User(def) => self.call(st, def, args, e.span, true),
                    Res::Missing => unsup(e.span, format!("الدالة «{}» غير معروفة للمُتحقق (يدعم دوال الملف و«{fn_abs}» فقط).", id.name, fn_abs = w!(fn.abs))),
                    _ => unsup(
                        e.span,
                        format!("الاسم «{}» قد لا يكون دالة معرّفة في ملفك، فلا يستطيع التحقق الاعتماد عليه. استدعِ دالة عرّفتها في الملف نفسه.", id.name),
                    ),
                }
            }
            ExprKind::List(_) if self.bv.is_some() => unsup(e.span, "لا يمكن استعمال القوائم في قانون له عرض بتات محدد. احذف القائمة من القانون، أو احذف العرض من سطر القانون."),
            ExprKind::List(xs) => {
                let mut items = vec![];
                for x in xs {
                    let t = self.tr(x, st)?;
                    if t.sort != Sort::Int {
                        return unsup(x.span, "في القائمة المكتوبة عنصر ليس عددًا صحيحًا، والتحقق يقبل الأعداد الصحيحة فقط. اجعل كل عناصر القائمة أعدادًا صحيحة.");
                    }
                    items.push(t.s);
                }
                Ok(T { s: seq_term(&items), sort: Sort::List })
            }
            ExprKind::Cond { .. } => unsup(e.span, concat!("التعبير الشرطي (قيمة ", w!(kw.if), " شرط ", w!(kw.else), " قيمة) غير مدعوم حاليًا في المُتحقق. اكتبه جملة «", w!(kw.if), "».")),
            ExprKind::Float(_) => unsup(e.span, "التحقق لا يقبل الأعداد العشرية مثل 2.5، بل الأعداد الصحيحة فقط. استبدل العدد العشري بعدد صحيح."),
            _ => unsup(e.span, "هذا التعبير لا يستطيع المُتحقق فحصه، فهو يفحص الأعداد الصحيحة وصح وخطأ فقط. استعمل في العقد أعدادًا صحيحة وصح وخطأ وحدها."),
        }
    }

    fn tr_binary(&mut self, whole: &Expr, op: BinOp, left: &Expr, right: &Expr, st: &mut State) -> G<T> {
        use BinOp::*;
        match op {
            And | Or => {
                let a = self.tr_bool(left, st)?;
                // the right side only runs when the left one lets it: its obligations assume that
                let mut sr = st.clone();
                sr.facts.push(if op == And { a.clone() } else { format!("(not {a})") });
                let b = self.tr_bool(right, &mut sr)?;
                let w = if op == And { "and" } else { "or" };
                Ok(T { s: format!("({w} {a} {b})"), sort: Sort::Bool })
            }
            Eq | NotEq => {
                let a = self.tr(left, st)?;
                let b = self.tr(right, st)?;
                // two lists of integers are equal when they have the same elements in the same order (like the running
                // program); a text or a dictionary is only measured, so comparing one stays outside the proof
                if a.sort == Sort::Coll || b.sort == Sort::Coll || a.sort.is_seq() != b.sort.is_seq() {
                    return unsup(whole.span, "التحقق يقارن قوائم الأعداد فقط، ولا يقارن نصوصًا أو قواميس كاملة. قارن أجزاء بسيطة مثل طول النص أو عنصرًا من القائمة.");
                }
                if a.sort != b.sort {
                    return unsup(whole.span, "لا يمكنك مقارنة عدد بقيمة منطقية.");
                }
                let q = eq(&a.s, &b.s);
                Ok(T { s: if op == Eq { q } else { format!("(not {q})") }, sort: Sort::Bool })
            }
            Lt | LtEq | Gt | GtEq => {
                let a = self.tr_int(left, st)?;
                let b = self.tr_int(right, st)?;
                let o = match (op, self.bv) {
                    (Lt, None) => "<",
                    (LtEq, None) => "<=",
                    (Gt, None) => ">",
                    (_, None) => ">=",
                    (Lt, Some(w)) => if w.signed { "bvslt" } else { "bvult" },
                    (LtEq, Some(w)) => if w.signed { "bvsle" } else { "bvule" },
                    (Gt, Some(w)) => if w.signed { "bvsgt" } else { "bvugt" },
                    (_, Some(w)) => if w.signed { "bvsge" } else { "bvuge" },
                };
                Ok(T { s: format!("({o} {} {})", a.s, b.s), sort: Sort::Bool })
            }
            Add | Sub | Mul => {
                let a = self.tr_int(left, st)?;
                let b = self.tr_int(right, st)?;
                let o = match (op, self.bv.is_some()) {
                    (Add, false) => "+",
                    (Sub, false) => "-",
                    (_, false) => "*",
                    (Add, true) => "bvadd",
                    (Sub, true) => "bvsub",
                    (_, true) => "bvmul",
                };
                Ok(T { s: format!("({o} {} {})", a.s, b.s), sort: Sort::Int })
            }
            IntDiv | Mod => {
                let a = self.tr_int(left, st)?;
                let b = self.tr_int(right, st)?;
                let lit = if let ExprKind::Int(k) = right.kind { Some(k) } else { None };
                if lit.map_or(true, |k| k == 0) {
                    let v = st.clone();
                    let zero = self.lit(0, whole.span)?;
                    self.emit(st, &v, VcKind::DivZero, whole.span, whole.span, None, format!("(not (= {} {zero}))", b.s));
                }
                if let Some(w) = self.bv {
                    return Ok(T { s: self.bv_divmod(w, op == IntDiv, &a.s, &b.s), sort: Sort::Int });
                }
                // floor semantics (the interpreter's), not SMT's Euclidean division
                let fdiv = match lit {
                    Some(k) if k > 0 => format!("(div {} {k})", a.s),
                    _ => format!("(ite (>= {1} 0) (div {0} {1}) (div (- {0}) (- {1})))", a.s, b.s),
                };
                let s = if op == IntDiv {
                    fdiv
                } else {
                    match lit {
                        Some(k) if k > 0 => format!("(mod {} {k})", a.s),
                        _ => format!("(- {} (* {} {fdiv}))", a.s, b.s),
                    }
                };
                Ok(T { s, sort: Sort::Int })
            }
            Pow => {
                let a = self.tr_int(left, st)?;
                match right.kind {
                    ExprKind::Int(k) if (0..=8).contains(&k) && self.bv.is_some() => {
                        let mut s = if k == 0 { self.lit(1, whole.span)? } else { a.s.clone() };
                        for _ in 1..k {
                            s = format!("(bvmul {s} {})", a.s);
                        }
                        Ok(T { s, sort: Sort::Int })
                    }
                    ExprKind::Int(k) if (0..=8).contains(&k) => {
                        let s = if k == 0 { "1".to_string() } else { format!("(* {})", vec![a.s.as_str(); k as usize].join(" ")) };
                        let s = if k == 1 { a.s.clone() } else { s };
                        Ok(T { s, sort: Sort::Int })
                    }
                    _ => unsup(whole.span, "الأس في التحقق لا بد أن يكون عددًا مكتوبًا من 0 إلى 8، وليس متغيرًا. اكتب الأس عددًا ثابتًا، أو اضرب العدد بنفسه."),
                }
            }
            Div => unsup(whole.span, "القسمة «/» تعطي عددًا عشريًا. استعمل «//» للقسمة الصحيحة."),
            In => unsup(whole.span, concat!("«", w!(kw.within), "» لا يعرف المُتحقق كيف يفحصها. احذفها من الدالة التي تريد فحصها، أو اكتب الفحص بطريقة أخرى.")),
        }
    }

    /// A modular call: obligations from the callee's `يشترط`, assumptions from its `يضمن`.
    fn call(&mut self, st: &mut State, def: &'a FnDef, args: &[Arg], span: Span, need_result: bool) -> G<T> {
        if self.in_spec {
            return unsup(span, concat!("لا يمكن استدعاء دالة كتبتها أنت داخل شرط من شروط «", w!(ctx.requires), "» أو «", w!(ctx.ensures), "» أو «", w!(kw.const), " ", w!(ctx.loop), "». اكتب الشرط بعمليات حسابية ومقارنات مباشرة."));
        }
        let name = def.name.name.as_str();
        let sig = self.sigs[name].clone();
        // the variable an `عدّل` call writes back to, checked BEFORE anything is evaluated
        let back = if writes_back(def) {
            let Some(ExprKind::Name(p)) = inout_arg(args).map(|a| &a.kind) else {
                return unsup(span, format!("أول قيمة تعطيها للدالة «{name}» (وهي دالة «{kw_modify}») ليست متغيرًا من متغيرات الدالة. مرّر اسم متغير معرّف داخل الدالة بدل القيمة المكتوبة.", kw_modify = w!(kw.modify)));
            };
            let i = self.local(st, &p.name, p.span)?;
            if !self.inout_ok.get(name).copied().unwrap_or(false) {
                return unsup(
                    span,
                    format!("لا يستطيع التحقق أن القيمة التي تعيدها «{name}» لـ«{}» عدد صحيح أو صح/خطأ من النوع نفسه. اجعل الدالة تعيد دائمًا عددًا صحيحًا فقط، أو صح/خطأ فقط.", p.name),
                );
            }
            Some(i)
        } else {
            None
        };
        if need_result && !self.ret_ok.get(name).copied().unwrap_or(false) {
            return unsup(
                span,
                format!("لا يضمن المُتحقق أن نتيجة «{name}» عدد صحيح أو قيمة منطقية (قسمة «/» أو مسار بلا «{kw_return}» أو قيمة غير مدعومة)، فلا يمكن الاعتماد عليها.", kw_return = w!(kw.return)),
            );
        }
        if !def.ensures.is_empty() && !self.deps.iter().any(|d| d == name) {
            self.deps.push(name.to_string());
        }
        // match arguments to parameters like the interpreter does
        let mut slots: Vec<Option<&Expr>> = vec![None; def.params.len()];
        let plain: Vec<usize> = (0..def.params.len()).filter(|&i| def.params[i].prep.is_none()).collect();
        let mut next = 0;
        for a in args {
            match &a.name {
                None => {
                    if next >= plain.len() {
                        return unsup(span, format!("وسائط «{name}» أكثر من المطلوب."));
                    }
                    slots[plain[next]] = Some(&a.value);
                    next += 1;
                }
                Some(n) => match (0..def.params.len()).find(|&i| def.params[i].prep.as_deref() == Some(n.name.as_str()) && slots[i].is_none()) {
                    Some(i) => slots[i] = Some(&a.value),
                    None => return unsup(span, format!("حرف الجر «{}» غير موجود بين معاملات «{name}».", n.name)),
                },
            }
        }
        let mut cs_vars = vec![];
        for (i, p) in def.params.iter().enumerate() {
            // an argument is evaluated in the caller's scope; a default value in the CALLEE's (earlier parameters visible)
            let (e, t) = match (slots[i], &p.default) {
                (Some(e), _) => (e, self.tr(e, st)?),
                (None, Some(d)) => {
                    let mut ds = State { vars: cs_vars.clone(), facts: st.facts.clone(), result: None };
                    let before = ds.facts.len();
                    let t = self.tr(d, &mut ds)?;
                    st.facts.extend(ds.facts[before..].iter().cloned());
                    (d, t)
                }
                (None, None) => return unsup(span, format!("ناقص وسيط «{}» بالاستدعاء.", p.name.name)),
            };
            if !t.sort.fits(sig.params[i]) {
                return unsup(e.span, format!("نوع الوسيط «{}» لا يطابق نوع المعامل.", p.name.name));
            }
            let v = self.define(st, &t, &format!("{} (وسيط {name})", p.name.name));
            cs_vars.push(Var { name: p.name.name.clone(), smt: v, sort: t.sort });
        }
        let mut cs = State { vars: cs_vars, facts: st.facts.clone(), result: None };
        for r in &def.requires {
            let g = self.tr_spec(r, &mut cs)?;
            self.emit(&cs, st, VcKind::CallPre, r.span, span, Some(name.to_string()), g);
        }
        let r = self.fresh(sig.ret, &format!("نتيجة {name}"));
        cs.result = Some((r.clone(), sig.ret));
        for e in &def.ensures {
            let g = self.tr_spec(e, &mut cs)?;
            st.facts.push(g);
        }
        if let Some(i) = back {
            // `يضمن` speaks about the entry values only, so nothing is known about the new value but its sort
            let (sort, var) = (st.vars[i].sort, st.vars[i].name.clone());
            st.vars[i].smt = self.fresh(sort, &format!("{var} بعد {name}"));
        }
        Ok(T { s: r, sort: sig.ret })
    }
}
