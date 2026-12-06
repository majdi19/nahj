//! Automatic memoisation of explosively recursive pure functions (A5, piece «تذكّر»), behind `--تذكر` (`--memo`), off by default.
//!
//! A function is kept only when all of this holds, and anything not recognised leaves it out:
//!  - it is a top-level `عرّف` found pure by D15 (`purity.rs`), and nothing else in the program has its name,
//!  - it calls itself from at least two places (a linear recursion gains nothing and would only fill the table), and calls no
//!    other function of the program, builds no function value, has no contracts and no `حاول`: so the whole call tree under
//!    it is made of its own frames, and the depth it reaches is known exactly,
//!  - a call is looked up only when every argument is an integer, a float, a text or a boolean (the type is part of the key, so
//!    `1` and `1.0` are two keys); a result is stored only when it is a plain value (no function, module or object).
//! A result is not handed to a caller that is so deep that the call itself would have reached the recursion limit (X015):
//! each entry remembers how many frames it used. Errors are never stored, the table is capped, and a memory limit
//! (`--ذاكرة`), a session and the tree interpreter run without it. The program cannot tell, except by the time.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use super::scalar::key as name_key;
use crate::ast::*;
use crate::interp::MAX_DEPTH;
use crate::value::{Text, Value};

static ON: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The table stops growing here (a result is still right, it is just not kept).
const CAP: usize = 400_000;

// ------------------------------------------------------------------------------------------ which functions

/// Does `def` have the shape worth keeping (and safe to keep)? `fns` are the keys of every function, method and type of the program.
pub fn shape(def: &FnDef, fns: &HashSet<String>) -> bool {
    if def.mutating || def.params.is_empty() || !def.requires.is_empty() || !def.ensures.is_empty() {
        return false;
    }
    let mut sc = Shape { me: name_key(&def.name.name), fns, selfs: 0, ok: true };
    for p in &def.params {
        if p.default.is_some() {
            return false;
        }
    }
    sc.block(&def.body);
    sc.ok && sc.selfs >= 2
}

struct Shape<'a> {
    me: String,
    fns: &'a HashSet<String>,
    selfs: usize,
    ok: bool,
}

impl Shape<'_> {
    fn block(&mut self, b: &[Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { value, .. } => self.expr(value),
            StmtKind::Assign { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            StmtKind::Expr(e) => self.expr(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.block(b);
                }
                if let Some(b) = else_block {
                    self.block(b);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.expr(cond);
                self.block(body);
            }
            StmtKind::For { iter, body, .. } => {
                self.expr(iter);
                self.block(body);
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                arms.iter().for_each(|a| self.block(&a.body));
            }
            // a nested function, a type, an enum, `استخدم`, a test: not a plain recursion
            _ => self.ok = false,
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => {}
            ExprKind::Name(n) => {
                // a function of the program used as a value
                if self.fns.contains(&name_key(&n.name)) {
                    self.ok = false;
                }
            }
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::List(v) => v.iter().for_each(|x| self.expr(x)),
            ExprKind::Dict(v) => v.iter().for_each(|(a, b)| {
                self.expr(a);
                self.expr(b);
            }),
            ExprKind::Unary { expr, .. } => self.expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Call { callee, args } => {
                match &callee.kind {
                    ExprKind::Name(n) => {
                        let k = name_key(&n.name);
                        if k == self.me {
                            self.selfs += 1;
                        } else if self.fns.contains(&k) {
                            self.ok = false;
                        }
                    }
                    _ => self.ok = false,
                }
                args.iter().for_each(|a| self.expr(&a.value));
            }
            ExprKind::Field { object, .. } => self.expr(object),
            ExprKind::Index { object, index } => {
                self.expr(object);
                self.expr(index);
            }
            ExprKind::Cond { cond, then, other } => {
                self.expr(cond);
                self.expr(then);
                self.expr(other);
            }
            // `حاول` and a lambda
            ExprKind::Try(_) | ExprKind::Lambda { .. } => self.ok = false,
        }
    }
}

/// The keys of every name that is a function, method or type of the program (top level and inside types).
pub fn program_names(prog: &Program) -> HashSet<String> {
    let mut v = HashSet::new();
    for s in &prog.stmts {
        match &s.kind {
            StmtKind::Fn(f) => {
                v.insert(name_key(&f.name.name));
            }
            StmtKind::Type(t) => {
                v.insert(name_key(&t.name.name));
                for m in &t.methods {
                    v.insert(name_key(&m.def.name.name));
                }
            }
            _ => {}
        }
    }
    v
}

/// The top-level functions that are pure (D15), have a name no other function has, and have the shape.
pub fn chosen(prog: &Program) -> HashSet<String> {
    let names = program_names(prog);
    let verdicts = crate::purity::analyze(prog);
    let mut out = HashSet::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for s in &prog.stmts {
        if let StmtKind::Fn(f) = &s.kind {
            *seen.entry(name_key(&f.name.name)).or_default() += 1;
        }
    }
    for s in &prog.stmts {
        if let StmtKind::Fn(f) = &s.kind {
            let pure = verdicts.iter().any(|p| !p.method && p.pure && p.name == f.name.name);
            let once = seen.get(&name_key(&f.name.name)) == Some(&1);
            // a method with the same name makes the name ambiguous: `names` has one entry per spelling, so count methods too
            if pure && once && shape(f, &names) {
                out.insert(name_key(&f.name.name));
            }
        }
    }
    // a type's method with the name of a function: out
    for s in &prog.stmts {
        if let StmtKind::Type(t) = &s.kind {
            for m in &t.methods {
                out.remove(&name_key(&m.def.name.name));
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------ at run time

#[derive(PartialEq, Eq, Hash)]
enum K {
    Int(i64),
    Float(u64),
    Bool(bool),
    Str(Text),
}

fn key(args: &[Value]) -> Option<Vec<K>> {
    args.iter()
        .map(|a| match a {
            Value::Int(i) => Some(K::Int(*i)),
            Value::Float(f) => Some(K::Float(f.to_bits())),
            Value::Bool(b) => Some(K::Bool(*b)),
            Value::Str(s) => Some(K::Str(s.clone())),
            _ => None,
        })
        .collect()
}

fn plain(v: &Value) -> bool {
    #[cfg(feature = "python")]
    if matches!(v, Value::Python(_)) {
        return false;
    }
    !matches!(
        v,
        Value::Func(_) | Value::Builtin(_) | Value::Module(_) | Value::TypeCtor(_) | Value::EnumType(_) | Value::EnumCtor(..)
    )
}

struct Pending {
    chunk: u32,
    /// frames after the call was pushed
    count: usize,
    key: (u32, Vec<K>),
    /// the deepest frame count seen before this call began
    outer_deepest: usize,
}

pub enum Enter {
    /// the stored result
    Hit(Value),
    /// not a candidate (or a table that is full): run the call as usual
    Run,
}

#[derive(Default)]
pub struct Memo {
    table: HashMap<(u32, Vec<K>), (Value, usize)>,
    pending: Vec<Pending>,
    deepest: usize,
}

impl Memo {
    /// A call of the kept function `chunk` with these `args`; `count` = the number of frames once it is pushed.
    pub fn enter(&mut self, chunk: u32, args: &[Value], count: usize) -> Enter {
        self.deepest = self.deepest.max(count);
        let Some(k) = key(args) else { return Enter::Run };
        let k = (chunk, k);
        if let Some((v, span)) = self.table.get(&k) {
            // the call itself would have gone `span` frames deeper: it must still fit under the recursion limit
            if count + span < MAX_DEPTH {
                self.deepest = self.deepest.max(count + span);
                return Enter::Hit(v.clone());
            }
            return Enter::Run;
        }
        if self.table.len() >= CAP {
            return Enter::Run;
        }
        self.pending.push(Pending { chunk, count, key: k, outer_deepest: self.deepest });
        self.deepest = count;
        Enter::Run
    }

    /// The frame `chunk` (counted `count` before it is popped) returns `v`.
    #[inline]
    pub fn leave(&mut self, chunk: usize, count: usize, v: &Value) {
        // entries of calls that never came back (an error went by): not this frame's
        while self.pending.last().is_some_and(|p| p.count > count) {
            self.pending.pop();
        }
        if self.pending.last().is_some_and(|p| p.count == count && p.chunk as usize == chunk) {
            let p = self.pending.pop().expect("pending");
            let span = self.deepest.saturating_sub(p.count);
            self.deepest = self.deepest.max(p.outer_deepest);
            if plain(v) {
                self.table.insert(p.key, (v.clone(), span));
            }
        }
    }
}
