//! Which variables of a body can only ever hold numbers or booleans (a piece: one hook in the compiler's `clear`).
//!
//! A block empties the variables it declared when it ends (so a list or text one of them points to is not shared with the
//! outside, and an append there does not copy it). A variable that never holds a list, dict or text has nothing to
//! empty, so its `Clear` is not emitted. The rule is conservative: a name is a number-only variable only if
//!  - it is declared in this body (not a parameter, not a loop variable over a list, not bound by a `حسب` pattern),
//!  - every value written to it is an expression that is certainly a number or a boolean (numbers, `Bool`s, arithmetic and
//!    comparisons over such names), and a `لكل ... من ... إلى` variable counts as one,
//!  - nothing else can write to it: it is not an argument of a call (an in-out parameter could write a list into it),
//!    not the root of a place (`س[1] = ...`), and not mentioned in a nested function, lambda, type or `حسب`.
//!
//! Anything the scan does not recognise leaves the name out (doubt = clear). Names are compared with every leading `ال` cut,
//! so the spellings the compiler treats as one name are one name here too.

use crate::ast::*;
use std::collections::{HashMap, HashSet};

pub fn key(name: &str) -> String {
    let mut n = name.to_string();
    loop {
        // `al_alternatives` gives the name without its leading article, or with one when it has none
        match crate::interp::al_alternatives(&n).pop() {
            Some(rest) if rest.len() < n.len() => n = rest,
            _ => return n,
        }
    }
}

enum Write<'a> {
    /// `ليكن س = e` / `س = e`
    Value(&'a Expr),
    /// `س += e`: the result is `س` and `e` combined
    Combine(&'a Expr),
    /// the variable of `لكل س من أ إلى ب`
    Range,
}

#[derive(Default)]
struct Scan<'a> {
    declared: HashSet<String>,
    tainted: HashSet<String>,
    writes: Vec<(String, Write<'a>)>,
}

/// The number-only variables of a body (keys, see [`key`]); `params` are the parameter names.
pub fn number_only<'a>(params: &[&str], body: &'a [Stmt]) -> HashSet<String> {
    let mut sc = Scan::default();
    for p in params {
        sc.tainted.insert(key(p));
    }
    sc.stmts(body);
    let mut keep: HashSet<String> = sc.declared.difference(&sc.tainted).cloned().collect();
    let mut by: HashMap<&str, Vec<&Write>> = HashMap::new();
    for (k, w) in &sc.writes {
        by.entry(k.as_str()).or_default().push(w);
    }
    // start from "all candidates" and drop names with a write that is not certainly a number, until nothing changes
    loop {
        let before = keep.len();
        let known = keep.clone();
        keep.retain(|k| {
            by.get(k.as_str()).map_or(true, |ws| {
                ws.iter().all(|w| match w {
                    Write::Value(e) | Write::Combine(e) => number(e, &known),
                    Write::Range => true,
                })
            })
        });
        if keep.len() == before {
            return keep;
        }
    }
}

/// Is `e` certainly a number or a boolean, given the names known to hold only such values?
fn number(e: &Expr, known: &HashSet<String>) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
        ExprKind::Name(n) => known.contains(&key(&n.name)),
        ExprKind::Unary { op: UnaryOp::Not, .. } => true,
        ExprKind::Unary { expr, .. } => number(expr, known),
        ExprKind::Binary { op, left, right } => match op {
            BinOp::Eq | BinOp::NotEq | BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq | BinOp::In => true,
            _ => number(left, known) && number(right, known),
        },
        ExprKind::Cond { then, other, .. } => number(then, known) && number(other, known),
        _ => false,
    }
}

impl<'a> Scan<'a> {
    fn taint(&mut self, n: &str) {
        self.tainted.insert(key(n));
    }

    fn stmts(&mut self, b: &'a [Stmt]) {
        for s in b {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                let k = key(&name.name);
                self.declared.insert(k.clone());
                self.writes.push((k, Write::Value(value)));
                self.expr(value);
            }
            StmtKind::Assign { target, op, value } => {
                match &target.kind {
                    ExprKind::Name(n) => {
                        let k = key(&n.name);
                        self.writes.push((k, if *op == AssignOp::Set { Write::Value(value) } else { Write::Combine(value) }));
                    }
                    _ => self.all_names_expr(target),
                }
                self.expr(value);
            }
            StmtKind::Expr(e) => self.expr(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.stmts(b);
                }
                if let Some(b) = else_block {
                    self.stmts(b);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.expr(cond);
                self.stmts(body);
            }
            StmtKind::For { var, iter, body, .. } => {
                let range = matches!(&iter.kind, ExprKind::Call { callee, args } if args.len() == 2
                    && matches!(&callee.kind, ExprKind::Name(id) if crate::parser::range_direction(&id.name).is_some()));
                if range {
                    let k = key(&var.name);
                    self.declared.insert(k.clone());
                    self.writes.push((k, Write::Range));
                } else {
                    self.taint(&var.name);
                }
                self.expr(iter);
                self.stmts(body);
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            // anything that can bind or capture names in a way not modelled here: every name inside is out
            StmtKind::Fn(d) => self.all_names_fn(d),
            StmtKind::Type(t) => {
                self.taint(&t.name.name);
                for f in &t.fields {
                    if let Some(d) = &f.default {
                        self.all_names_expr(d);
                    }
                }
                for m in &t.methods {
                    self.all_names_fn(&m.def);
                }
            }
            StmtKind::Enum(_) | StmtKind::Use { .. } => {}
            StmtKind::Match { scrutinee, arms } => {
                self.all_names_expr(scrutinee);
                for a in arms {
                    self.all_names_pattern(&a.pattern);
                    self.all_names_block(&a.body);
                }
            }
            StmtKind::Test { body, .. } => self.all_names_block(body),
            StmtKind::Law(_) | StmtKind::Example(_) => {}
        }
    }

    /// An expression whose names stay as they are, except that a bare name given to a call may be written by it (in-out).
    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Name(_) => {}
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
            ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => self.expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Call { callee, args } => {
                let print = matches!(&callee.kind, ExprKind::Name(n) if n.name == w!(kw.say));
                if !matches!(&callee.kind, ExprKind::Name(_)) {
                    self.expr(callee);
                }
                for a in args {
                    if let (false, ExprKind::Name(n)) = (print, &a.value.kind) {
                        self.taint(&n.name);
                    }
                    self.expr(&a.value);
                }
            }
            ExprKind::Field { object, .. } => {
                if let ExprKind::Name(n) = &object.kind {
                    self.taint(&n.name);
                }
                self.expr(object);
            }
            ExprKind::Index { object, index } => {
                if let ExprKind::Name(n) = &object.kind {
                    self.taint(&n.name);
                }
                self.expr(object);
                self.expr(index);
            }
            ExprKind::Lambda { params, body } => {
                params.iter().for_each(|p| self.taint(&p.name));
                self.all_names_expr(body);
            }
            ExprKind::Cond { cond, then, other } => {
                self.expr(cond);
                self.expr(then);
                self.expr(other);
            }
        }
    }

    fn all_names_fn(&mut self, d: &'a FnDef) {
        self.taint(&d.name.name);
        for p in &d.params {
            self.taint(&p.name.name);
            if let Some(x) = &p.default {
                self.all_names_expr(x);
            }
        }
        self.all_names_block(&d.body);
        d.requires.iter().chain(d.ensures.iter()).for_each(|x| self.all_names_expr(x));
    }

    fn all_names_block(&mut self, b: &'a [Stmt]) {
        for s in b {
            self.all_names_stmt(s);
        }
    }

    fn all_names_stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                self.taint(&name.name);
                self.all_names_expr(value);
            }
            StmtKind::Assign { target, value, .. } => {
                self.all_names_expr(target);
                self.all_names_expr(value);
            }
            StmtKind::Expr(e) => self.all_names_expr(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    self.all_names_expr(c);
                    self.all_names_block(b);
                }
                if let Some(b) = else_block {
                    self.all_names_block(b);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.all_names_expr(cond);
                self.all_names_block(body);
            }
            StmtKind::For { var, iter, body, .. } => {
                self.taint(&var.name);
                self.all_names_expr(iter);
                self.all_names_block(body);
            }
            StmtKind::Return(Some(e)) => self.all_names_expr(e),
            StmtKind::Break | StmtKind::Continue | StmtKind::Return(None) | StmtKind::Use { .. } | StmtKind::Enum(_) => {}
            StmtKind::Fn(d) => self.all_names_fn(d),
            StmtKind::Type(t) => {
                self.taint(&t.name.name);
                t.methods.iter().for_each(|m| self.all_names_fn(&m.def));
            }
            StmtKind::Match { scrutinee, arms } => {
                self.all_names_expr(scrutinee);
                for a in arms {
                    self.all_names_pattern(&a.pattern);
                    self.all_names_block(&a.body);
                }
            }
            StmtKind::Test { body, .. } => self.all_names_block(body),
            StmtKind::Law(_) | StmtKind::Example(_) => {}
        }
    }

    fn all_names_pattern(&mut self, p: &'a Pattern) {
        match p {
            Pattern::Name(n) => self.taint(&n.name),
            Pattern::Ctor { path, args, .. } => {
                path.iter().for_each(|n| self.taint(&n.name));
                args.iter().for_each(|a| self.all_names_pattern(a));
            }
            Pattern::List(v, _) => v.iter().for_each(|a| self.all_names_pattern(a)),
            _ => {}
        }
    }

    fn all_names_expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Name(n) => self.taint(&n.name),
            ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => {}
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.all_names_expr(x);
                    }
                }
            }
            ExprKind::List(v) => v.iter().for_each(|x| self.all_names_expr(x)),
            ExprKind::Dict(v) => v.iter().for_each(|(a, b)| {
                self.all_names_expr(a);
                self.all_names_expr(b);
            }),
            ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => self.all_names_expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.all_names_expr(left);
                self.all_names_expr(right);
            }
            ExprKind::Call { callee, args } => {
                self.all_names_expr(callee);
                args.iter().for_each(|a| {
                    if let Some(n) = &a.name {
                        self.taint(&n.name);
                    }
                    self.all_names_expr(&a.value)
                });
            }
            ExprKind::Field { object, name } => {
                self.taint(&name.name);
                self.all_names_expr(object);
            }
            ExprKind::Index { object, index } => {
                self.all_names_expr(object);
                self.all_names_expr(index);
            }
            ExprKind::Lambda { params, body } => {
                params.iter().for_each(|p| self.taint(&p.name));
                self.all_names_expr(body);
            }
            ExprKind::Cond { cond, then, other } => {
                self.all_names_expr(cond);
                self.all_names_expr(then);
                self.all_names_expr(other);
            }
        }
    }
}
