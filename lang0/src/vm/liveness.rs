//! Last-use moves (piece «نقل», A3, قرارات/قطع.md): which reads of a variable are the last ones before it is
//! overwritten or dies. The compiler turns such a read into `TakeLocal` / `TakeGlobal`: the value is MOVED out instead of
//! shared, so the function that receives it can change it in place instead of copying it (`ق = زد ق مع س` in a loop is
//! linear). Nothing here is observable by a program.
//!
//! A top-level variable is moved only when the same statement writes it again (`ق = زد ق مع س`, a `عدّل` call): a
//! plain alias keeps sharing, so what a program may hold under `--ذاكرة` is what it was.
//!
//! Native builds only (`cfg(moves)`, build.rs): the web core keeps the copies, for its size budget.
//!
//! A backward liveness walk over one body, in the reverse of the order the compiled code evaluates. Whatever is not
//! certain counts as a use (the read stays a copy):
//! * only variables declared exactly once in the body, never mentioned by a lambda or a function inside it (at the top
//!   level that is every function and method of the program, so a moved global is one no function can look at);
//! * never the receiver, a capture, or the in-out parameter (they are not declared by the body);
//! * the arguments of a call whose head is not understood, and the places that mutating words and `عدّل` calls write;
//! * a first argument that can be a place (`زيد (ع ب)`): a method picked at run time may write into it;
//! * names are matched without any leading `ال` (`الالب` finds `الب`, which finds `ب`).
//!
//! The compiler adds: nothing is moved under `--ذاكرة` (the copies are what that limit counts), and a function never
//! moves a global.

use crate::ast::*;
use crate::interp::collect_names;
use std::collections::{HashMap, HashSet};

/// What the program says about the names that can head a call.
#[derive(Default)]
pub struct Heads<'p> {
    /// functions and methods that write their first argument back, and everything else a head can mean
    writes: HashSet<&'p str>,
    reads: HashSet<&'p str>,
    /// plain functions, and the field names: only `(plain x)` is surely not a place
    plain: HashSet<&'p str>,
    fields: HashSet<&'p str>,
}

impl<'p> Heads<'p> {
    pub fn collect(&mut self, block: &'p [Stmt]) {
        for s in block {
            match &s.kind {
                StmtKind::Fn(d) => {
                    if !d.mutating {
                        self.plain.insert(key(&d.name.name));
                    }
                    self.function(d, d.mutating)
                }
                StmtKind::Type(t) => {
                    self.fields.extend(t.fields.iter().map(|f| key(&f.name.name)));
                    self.reads.insert(key(&t.name.name));
                    self.reads.extend(t.fields.iter().map(|f| key(&f.name.name)));
                    for m in &t.methods {
                        self.function(&m.def, m.mutating);
                    }
                }
                StmtKind::Enum(e) => {
                    for v in &e.variants {
                        self.fields.extend(v.fields.iter().map(|f| key(&f.name.name)));
                        self.reads.insert(key(&v.name.name));
                        self.reads.extend(v.fields.iter().map(|f| key(&f.name.name)));
                    }
                }
                StmtKind::If { branches, else_block } => {
                    branches.iter().for_each(|(_, b)| self.collect(b));
                    else_block.iter().for_each(|b| self.collect(b));
                }
                StmtKind::While { body, .. } | StmtKind::For { body, .. } => self.collect(body),
                StmtKind::Match { arms, .. } => arms.iter().for_each(|a| self.collect(&a.body)),
                _ => {}
            }
        }
    }

    fn function(&mut self, d: &'p FnDef, writes: bool) {
        if writes { &mut self.writes } else { &mut self.reads }.insert(key(&d.name.name));
        self.collect(&d.body);
    }

    /// Whether `e` can name a place inside a variable: a field of it, which `Heads` may not even know (modules).
    fn may_be_place(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Field { .. } | ExprKind::Index { .. } => true,
            ExprKind::Call { callee, args } if args.len() == 1 && args[0].name.is_none() => {
                !matches!(&callee.kind, ExprKind::Name(f) if has(&self.plain, &f.name) && !has(&self.fields, &f.name))
            }
            _ => false,
        }
    }
}

fn has(names: &HashSet<&str>, name: &str) -> bool {
    names.contains(key(name))
}

/// `الاسم` and `اسم` can be one variable (and `الالاسم` finds `الاسم`): every leading `ال` is dropped.
fn key(mut name: &str) -> &str {
    while let Some(rest) = name.strip_prefix("ال").filter(|r| !r.is_empty()) {
        name = rest;
    }
    name
}

type Live = Vec<bool>;

fn union(a: &mut Live, b: &[bool]) {
    a.iter_mut().zip(b).for_each(|(x, y)| *x |= *y);
}

struct Walk<'p, 'h> {
    heads: &'h Heads<'p>,
    /// the variables that may be moved: key -> place in the live sets
    vars: HashMap<&'p str, usize>,
    /// live after the loop / at the top of the loop, for `توقف` and `تابع`
    loops: Vec<(Live, Live)>,
    /// off while a loop is still being iterated to its fixed point
    record: bool,
    takes: Vec<Take>,
    /// the variable the statement being walked writes again
    rewriting: Option<usize>,
}

/// A read that may move its variable; `rewritten`: its statement stores the variable again.
pub struct Take {
    pub expr: *const Expr,
    pub rewritten: bool,
}

/// The declarations of one body and the names its inner functions mention.
#[derive(Default)]
struct Names<'p> {
    declared: Vec<&'p str>,
    hidden: Vec<String>,
}

impl<'p> Names<'p> {
    fn pattern(&mut self, p: &'p Pattern) {
        match p {
            Pattern::Name(id) => self.declared.push(&id.name),
            Pattern::Ctor { args, .. } => args.iter().for_each(|a| self.pattern(a)),
            Pattern::List(items, _) => items.iter().for_each(|a| self.pattern(a)),
            _ => {}
        }
    }

    /// Everything mentioned anywhere in an inner function (it may look at any of it): body, defaults, conditions.
    fn function(&mut self, d: &'p FnDef) {
        d.params.iter().filter_map(|p| p.default.as_ref()).for_each(|e| collect_names(e, &mut self.hidden));
        d.requires.iter().chain(&d.ensures).for_each(|e| collect_names(e, &mut self.hidden));
        let mut inner = Names::default();
        inner.block(&d.body, true);
        // a parameter is the function's own variable from its first line: `ق` there is not the outer `ق`
        // (exact spelling only: another spelling could still reach an outer name)
        inner.hidden.retain(|n| !d.params.iter().any(|p| p.name.name == *n));
        self.hidden.append(&mut inner.hidden);
    }

    fn expr(&mut self, e: &'p Expr, everything: bool) {
        if everything {
            collect_names(e, &mut self.hidden);
        } else {
            lambdas(e, &mut self.hidden);
        }
    }

    fn block(&mut self, block: &'p [Stmt], everything: bool) {
        for s in block {
            match &s.kind {
                StmtKind::Bind { name, value, .. } => {
                    self.declared.push(&name.name);
                    self.expr(value, everything);
                }
                StmtKind::Assign { target, value, .. } => {
                    self.expr(target, everything);
                    self.expr(value, everything);
                }
                StmtKind::Expr(e) => self.expr(e, everything),
                StmtKind::If { branches, else_block } => {
                    for (c, b) in branches {
                        self.expr(c, everything);
                        self.block(b, everything);
                    }
                    else_block.iter().for_each(|b| self.block(b, everything));
                }
                StmtKind::While { cond, body, .. } => {
                    self.expr(cond, everything);
                    self.block(body, everything);
                }
                StmtKind::For { var, iter, body, .. } => {
                    self.declared.push(&var.name);
                    self.expr(iter, everything);
                    self.block(body, everything);
                }
                StmtKind::Return(e) => e.iter().for_each(|e| self.expr(e, everything)),
                StmtKind::Fn(d) => {
                    self.hidden.push(d.name.name.clone());
                    self.function(d);
                }
                StmtKind::Type(t) => {
                    t.fields.iter().filter_map(|f| f.default.as_ref()).for_each(|e| collect_names(e, &mut self.hidden));
                    t.methods.iter().for_each(|m| self.function(&m.def));
                }
                StmtKind::Match { scrutinee, arms } => {
                    self.expr(scrutinee, everything);
                    for a in arms {
                        self.pattern(&a.pattern);
                        self.block(&a.body, everything);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The names used inside the lambdas of `e`.
fn lambdas(e: &Expr, out: &mut Vec<String>) {
    match &e.kind {
        ExprKind::Lambda { body, .. } => collect_names(body, out),
        ExprKind::Str(parts) => parts.iter().for_each(|p| {
            if let StrPart::Expr(x) = p {
                lambdas(x, out)
            }
        }),
        ExprKind::List(items) => items.iter().for_each(|x| lambdas(x, out)),
        ExprKind::Dict(pairs) => pairs.iter().for_each(|(k, v)| {
            lambdas(k, out);
            lambdas(v, out);
        }),
        ExprKind::Unary { expr: x, .. } | ExprKind::Try(x) | ExprKind::Field { object: x, .. } => lambdas(x, out),
        ExprKind::Binary { left: a, right: b, .. } | ExprKind::Index { object: a, index: b } => {
            lambdas(a, out);
            lambdas(b, out);
        }
        ExprKind::Cond { cond, then, other } => {
            lambdas(cond, out);
            lambdas(then, out);
            lambdas(other, out);
        }
        ExprKind::Call { callee, args } => {
            lambdas(callee, out);
            args.iter().for_each(|a| lambdas(&a.value, out));
        }
        _ => {}
    }
}

/// The reads in `body` that may move their variable. `params`: the parameters that may be moved too (not the in-out one).
pub fn last_uses<'p>(heads: &Heads<'p>, body: &'p [Stmt], params: &[&'p str]) -> Vec<Take> {
    let mut names = Names::default();
    names.declared.extend_from_slice(params);
    names.block(body, false);
    let hidden: HashSet<&str> = names.hidden.iter().map(|n| key(n)).collect();
    let mut declared: HashMap<&str, u32> = HashMap::new();
    names.declared.iter().for_each(|n| *declared.entry(key(n)).or_default() += 1);
    let once = names.declared.iter().map(|n| key(n)).filter(|k| declared[k] == 1 && !hidden.contains(k));
    let vars: HashMap<&str, usize> = once.enumerate().map(|(i, k)| (k, i)).collect();
    let mut w = Walk { heads, loops: Vec::new(), record: true, takes: Vec::new(), rewriting: None, vars };
    let mut live = vec![false; w.vars.len()];
    w.block(body, &mut live);
    w.takes
}

impl<'p, 'h> Walk<'p, 'h> {
    fn var(&self, name: &str) -> Option<usize> {
        self.vars.get(key(name)).copied()
    }

    fn set(&self, name: &str, live: &mut Live, on: bool) {
        if let Some(i) = self.var(name) {
            live[i] = on;
        }
    }

    /// Every name of `e` is used here and must stay.
    fn keep(&self, e: &Expr, live: &mut Live) {
        let mut names = Vec::new();
        collect_names(e, &mut names);
        names.iter().for_each(|n| self.set(n, live, true));
    }

    fn block(&mut self, block: &'p [Stmt], live: &mut Live) {
        for s in block.iter().rev() {
            self.stmt(s, live);
        }
    }

    /// A loop: `cond` runs before every round, `var` is bound anew by every round. `live` is what is live after it.
    fn rounds(&mut self, cond: Option<&'p Expr>, var: Option<&str>, body: &'p [Stmt], live: &mut Live) {
        let after = live.clone();
        let mut top = after.clone();
        let record = self.record;
        self.record = false;
        loop {
            let next = self.round(cond, var, body, &after, &top);
            if next == top {
                break;
            }
            top = next;
        }
        self.record = record;
        *live = self.round(cond, var, body, &after, &top);
    }

    fn round(&mut self, cond: Option<&'p Expr>, var: Option<&str>, body: &'p [Stmt], after: &Live, top: &Live) -> Live {
        let mut live = top.clone();
        self.loops.push((after.clone(), top.clone()));
        self.block(body, &mut live);
        self.loops.pop();
        if let Some(v) = var {
            self.set(v, &mut live, false);
        }
        union(&mut live, after);
        if let Some(c) = cond {
            self.expr(c, &mut live);
        }
        // never less than what is already known to be needed
        union(&mut live, top);
        live
    }

    fn stmt(&mut self, s: &'p Stmt, live: &mut Live) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                self.set(&name.name, live, false);
                self.expr(value, live);
            }
            StmtKind::Assign { target, op, value } => {
                match &target.kind {
                    ExprKind::Name(id) => {
                        self.set(&id.name, live, *op != AssignOp::Set);
                        self.rewriting = self.var(&id.name).filter(|_| *op == AssignOp::Set);
                    }
                    _ => self.keep(target, live),
                }
                self.expr(value, live);
                self.rewriting = None;
            }
            StmtKind::Expr(e) => self.expr(e, live),
            StmtKind::If { branches, else_block } => {
                let after = live.clone();
                if let Some(b) = else_block {
                    self.block(b, live);
                }
                for (c, b) in branches.iter().rev() {
                    let mut taken = after.clone();
                    self.block(b, &mut taken);
                    union(live, &taken);
                    self.expr(c, live);
                }
            }
            StmtKind::While { cond, body, .. } => self.rounds(Some(cond), None, body, live),
            StmtKind::For { var, iter, body, .. } => {
                self.rounds(None, Some(&var.name), body, live);
                self.expr(iter, live);
            }
            StmtKind::Break => {
                if let Some(l) = self.loops.last() {
                    live.clone_from(&l.0);
                }
            }
            StmtKind::Continue => {
                if let Some(l) = self.loops.last() {
                    live.clone_from(&l.1);
                }
            }
            StmtKind::Return(e) => {
                live.iter_mut().for_each(|x| *x = false);
                if let Some(e) = e {
                    self.expr(e, live);
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                let after = live.clone();
                for a in arms {
                    let mut taken = after.clone();
                    self.block(&a.body, &mut taken);
                    union(live, &taken);
                }
                self.expr(scrutinee, live);
            }
            StmtKind::Fn(_) | StmtKind::Type(_) | StmtKind::Enum(_) | StmtKind::Use { .. } | StmtKind::Test { .. } | StmtKind::Law(_) | StmtKind::Example(_) => {}
        }
    }

    fn expr(&mut self, e: &'p Expr, live: &mut Live) {
        match &e.kind {
            ExprKind::Name(id) => {
                if let Some(i) = self.var(&id.name) {
                    if !live[i] && self.record {
                        self.takes.push(Take { expr: e, rewritten: self.rewriting == Some(i) });
                    }
                    live[i] = true;
                }
            }
            ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Lambda { .. } => {}
            ExprKind::Str(parts) => {
                for p in parts.iter().rev() {
                    if let StrPart::Expr(x) = p {
                        self.expr(x, live);
                    }
                }
            }
            ExprKind::List(items) => items.iter().rev().for_each(|x| self.expr(x, live)),
            ExprKind::Dict(pairs) => pairs.iter().rev().for_each(|(k, v)| {
                self.expr(v, live);
                self.expr(k, live);
            }),
            ExprKind::Unary { expr: x, .. } | ExprKind::Try(x) | ExprKind::Field { object: x, .. } => self.expr(x, live),
            ExprKind::Binary { left: a, right: b, .. } | ExprKind::Index { object: a, index: b } => {
                self.expr(b, live);
                self.expr(a, live);
            }
            ExprKind::Call { callee, args } => self.call(callee, args, live),
            // one of the two branches runs, after the condition
            ExprKind::Cond { cond, then, other } => {
                let mut taken = live.clone();
                self.expr(then, &mut taken);
                self.expr(other, live);
                union(live, &taken);
                self.expr(cond, live);
            }
        }
    }

    fn call(&mut self, callee: &'p Expr, args: &'p [Arg], live: &mut Live) {
        let ExprKind::Name(head) = &callee.kind else {
            args.iter().rev().for_each(|a| self.expr(&a.value, live));
            self.keep(callee, live);
            return;
        };
        let name = head.name.as_str();
        let (writes, reads) = (has(&self.heads.writes, name), has(&self.heads.reads, name));
        let builtin = name.starts_with('%') || crate::stdlib::GLOBAL_NAMES.contains(&name);
        let mutating = crate::stdlib::mutating_place(name);
        // a variable holding a function is read around the arguments
        self.set(name, live, true);
        let outer = self.rewriting;
        // the argument a mutating word / `عدّل` call writes
        let place = match mutating {
            Some("") => args.iter().position(|a| a.name.is_none()),
            Some(prep) => args.iter().position(|a| a.name.as_ref().is_some_and(|n| n.name == prep)),
            None => args.iter().position(|a| a.name.is_none()),
        };
        if writes && !reads && !builtin {
            // `زيد ق مع س`: like `ق = زيد ق مع س`
            match place.map(|p| &args[p].value.kind) {
                Some(ExprKind::Name(id)) => {
                    self.set(&id.name, live, false);
                    self.rewriting = self.var(&id.name);
                }
                _ => args.iter().for_each(|a| self.keep(&a.value, live)),
            }
        } else if writes || !(reads || builtin) {
            args.iter().for_each(|a| self.keep(&a.value, live));
        } else if mutating.is_some() {
            if let Some(p) = place {
                self.keep(&args[p].value, live);
            }
        }
        if let Some(a) = args.iter().find(|a| a.name.is_none()).filter(|a| self.heads.may_be_place(&a.value)) {
            self.keep(&a.value, live);
        }
        args.iter().rev().for_each(|a| self.expr(&a.value, live));
        self.rewriting = outer;
    }
}
