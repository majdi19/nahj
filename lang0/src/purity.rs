//! Inferred purity (D15, piece «نقاء», قرارات/النقاء-القواعد.md): which functions give the same result for the same
//! arguments and have no effect anyone can see. Analysis only: nothing in the engines depends on it yet.
//!
//! Conservative by construction: whatever is not recognised (an unknown name, a call of an unknown value, a library
//! word that is not on the list) makes the function impure. A function starts pure and loses it when its body breaks a
//! rule or when it reaches an impure one through calls (so recursion alone never does).

use crate::ast::*;
use crate::interp::al_alternatives;
use crate::lexer::normalize_ident;
use crate::parser::{FALLBACK_FN, FILTER_FN, RANGE_DOWN_FN, RANGE_FN};

/// One analysed function: the name as the parser normalised it, and whether it is pure.
pub struct Purity {
    pub name: String,
    pub method: bool,
    pub pure: bool,
}

struct Func<'p> {
    def: &'p FnDef,
    /// Name of the receiver inside a method.
    recv: Option<String>,
}

#[derive(Default)]
struct World<'p> {
    /// Top-level functions first, then the methods of every type.
    funcs: Vec<Func<'p>>,
    top: usize,
    constants: Vec<&'p str>,
    mutables: Vec<&'p str>,
    types: Vec<&'p TypeDef>,
    variants: Vec<&'p str>,
    /// Field names of every type and variant.
    fields: Vec<&'p str>,
    uses_math: bool,
}

/// The first spelling of `name` (as written, then with `ال` removed or added) that `hit` accepts.
fn spelled<T>(name: &str, mut hit: impl FnMut(&str) -> Option<T>) -> Option<T> {
    if let Some(t) = hit(name) {
        return Some(t);
    }
    al_alternatives(name).iter().find_map(|n| hit(n))
}

fn one_of(name: &str, words: &[&str]) -> bool {
    words.iter().any(|w| normalize_ident(w) == name)
}

impl<'p> World<'p> {
    fn collect(&mut self, block: &'p [Stmt], top_level: bool) {
        for s in block {
            match &s.kind {
                StmtKind::Fn(f) => self.funcs.push(Func { def: f, recv: None }),
                StmtKind::Bind { mutable, name, .. } => {
                    if *mutable { &mut self.mutables } else { &mut self.constants }.push(&name.name)
                }
                StmtKind::Type(t) => {
                    self.types.push(t);
                    self.fields.extend(t.fields.iter().map(|f| f.name.name.as_str()));
                }
                StmtKind::Enum(e) => {
                    for v in &e.variants {
                        self.variants.push(&v.name.name);
                        self.fields.extend(v.fields.iter().map(|f| f.name.name.as_str()));
                    }
                }
                StmtKind::Use { path } => {
                    self.uses_math |= top_level && path.len() == 1 && one_of(&path[0].name, &[w!(mod.math)]);
                }
                StmtKind::If { branches, else_block } => {
                    branches.iter().for_each(|(_, b)| self.collect(b, false));
                    else_block.iter().for_each(|b| self.collect(b, false));
                }
                StmtKind::While { body, .. } => self.collect(body, false),
                StmtKind::For { var, body, .. } => {
                    self.mutables.push(&var.name);
                    self.collect(body, false);
                }
                StmtKind::Match { arms, .. } => arms.iter().for_each(|a| self.collect(&a.body, false)),
                _ => {}
            }
        }
    }

    /// Built-in words that only compute from their arguments.
    fn pure_builtin(&self, name: &str) -> bool {
        const WORDS: &[&str] = &[
            RANGE_FN, RANGE_DOWN_FN, FILTER_FN, FALLBACK_FN, crate::parser::INDEX_FN,
            w!(fn.len), w!(fn.count), w!(fn.int), w!(fn.float), w!(fn.text), w!(fn.sum), w!(fn.avg), w!(fn.max), w!(fn.min),
            w!(fn.abs), w!(fn.round), w!(fn.first), w!(fn.last), w!(fn.item), w!(fn.sorted), w!(fn.reversed),
            w!(fn.contains), w!(fn.map), w!(fn.join), w!(fn.value), w!(fn.keys), w!(fn.values), w!(fn.split), w!(fn.lines),
            w!(fn.trim), w!(fn.replace), w!(fn.chars), w!(fn.starts), w!(fn.ends), w!(fn.succeeded), w!(fn.type_of), w!(fn.ord), w!(fn.chr), w!(fn.upper), w!(fn.lower), w!(fn.slice), w!(fn.sqrt),
            w!(kw.success), w!(kw.fail), w!(variant.some), w!(variant.none),
        ];
        const MATH: &[&str] = &[
            w!(lib.math.sin), w!(lib.math.cos), w!(lib.math.tan), w!(lib.math.ln), w!(lib.math.log10), w!(lib.math.floor),
            w!(lib.math.ceil), w!(lib.math.factorial), w!(lib.math.pi), w!(lib.math.e),
        ];
        let name = crate::words::BUILTIN_ALIASES.iter().find(|(a, _, own)| *own && *a == name).map_or(name, |(_, w, _)| *w);
        one_of(name, WORDS) || (self.uses_math && one_of(name, MATH))
    }
}

/// The scan of one function body.
struct Scan<'w, 'p> {
    w: &'w World<'p>,
    locals: Vec<String>,
    impure: bool,
    calls: Vec<usize>,
}

impl<'w, 'p> Scan<'w, 'p> {
    fn local(&self, name: &str) -> bool {
        spelled(name, |n| self.locals.iter().any(|l| l == n).then_some(())).is_some()
    }

    /// Adds an edge to every function this name can run: the top-level ones, and the methods (any type: the receiver is
    /// only known at run time). False when there is none.
    fn reach(&mut self, name: &str) -> bool {
        let w = self.w;
        let mut found = false;
        spelled(name, |n| {
            for (i, f) in w.funcs.iter().enumerate() {
                if f.def.name.name == n {
                    self.calls.push(i);
                    found = true;
                }
            }
            found.then_some(())
        });
        found
    }

    /// A name read as a value (a bare function of no parameters is a call; any other function is a value that can
    /// only be called through an unknown name, which is impure by itself).
    fn name(&mut self, name: &str) {
        if name.starts_with('%') || self.local(name) {
            return;
        }
        if spelled(name, |n| self.w.constants.contains(&n).then_some(())).is_some() {
            return;
        }
        if self.reach(name) {
            return;
        }
        if spelled(name, |n| self.w.mutables.contains(&n).then_some(())).is_some() {
            self.impure = true;
            return;
        }
        let known = spelled(name, |n| {
            (self.w.types.iter().any(|t| t.name.name == n) || self.w.variants.contains(&n) || self.w.pure_builtin(n)).then_some(())
        });
        self.impure |= known.is_none();
    }

    /// A function handed to `طبّق` / the filter clause: it must be one whose body is seen.
    fn function_value(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Lambda { .. } => self.expr(e),
            ExprKind::Name(id) if !self.local(&id.name) && (self.reach(&id.name) || self.w.pure_builtin(&id.name)) => {}
            _ => self.impure = true,
        }
    }

    /// The root variable of `place` must be local: writing it is seen by nobody else.
    fn write(&mut self, place: &Expr) {
        match &place.kind {
            ExprKind::Name(id) => self.impure |= !self.local(&id.name),
            ExprKind::Call { args, .. } if args.len() == 1 => self.write(&args[0].value),
            ExprKind::Field { object, .. } => self.write(object),
            ExprKind::Index { object, index } => {
                self.expr(index);
                self.write(object);
            }
            _ => self.impure = true,
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Arg]) {
        let ExprKind::Name(head) = &callee.kind else {
            match &callee.kind {
                ExprKind::Lambda { .. } => self.expr(callee),
                _ => self.impure = true,
            }
            args.iter().for_each(|a| self.expr(&a.value));
            return;
        };
        let name = head.name.as_str();
        let prep = |p: &str| args.iter().find(|a| a.name.as_ref().is_some_and(|n| one_of(&n.name, &[p])));
        // a type's constructor: its fields' default values run here
        let ty = spelled(name, |n| self.w.types.iter().find(|t| t.name.name == n).copied());
        if let Some(t) = ty {
            t.fields.iter().filter_map(|f| f.default.as_ref()).for_each(|d| self.expr(d));
            args.iter().for_each(|a| self.expr(&a.value));
            return;
        }
        // the interpreter resolves a local name first: a parameter named like a function is not that function
        let user = !self.local(name) && self.reach(name);
        let field = spelled(name, |n| self.w.fields.contains(&n).then_some(())).is_some();
        if !user && self.local(name) {
            // a field read, or a call of a function held in a variable (unknown)
            self.impure |= !field;
        } else if !user && !field {
            let target = if one_of(name, &[w!(fn.append)]) {
                Some(prep(w!(kw.to)))
            } else if one_of(name, &[w!(fn.remove)]) {
                Some(prep(w!(kw.from)))
            } else if one_of(name, &[w!(fn.put), crate::parser::PUT_HIDDEN]) {
                Some(prep(w!(kw.in)))
            } else if one_of(name, &[w!(fn.sort), w!(fn.reverse)]) {
                Some(args.first())
            } else {
                None
            };
            match target {
                Some(Some(t)) => self.write(&t.value),
                Some(None) => self.impure = true,
                None => {
                    let variant = spelled(name, |n| self.w.variants.contains(&n).then_some(())).is_some();
                    self.impure |= !(variant || self.w.pure_builtin(name));
                }
            }
        }
        let higher = !user && one_of(name, &[w!(fn.map), FILTER_FN]);
        for (i, a) in args.iter().enumerate() {
            // `طبّق F على L` takes the function first, the filter takes it second
            if higher && i == usize::from(name == FILTER_FN) {
                self.function_value(&a.value);
            } else {
                self.expr(&a.value);
            }
        }
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) => {}
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Name(id) => self.name(&id.name),
            ExprKind::List(items) => items.iter().for_each(|x| self.expr(x)),
            ExprKind::Dict(pairs) => pairs.iter().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            ExprKind::Unary { expr, .. } => self.expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Call { callee, args } => self.call(callee, args),
            ExprKind::Field { object, .. } => self.expr(object),
            ExprKind::Index { object, index } => {
                self.expr(object);
                self.expr(index);
            }
            ExprKind::Try(x) => self.expr(x),
            ExprKind::Cond { cond, then, other } => {
                self.expr(cond);
                self.expr(then);
                self.expr(other);
            }
            ExprKind::Lambda { params, body } => {
                let mark = self.locals.len();
                self.locals.extend(params.iter().map(|p| p.name.clone()));
                self.expr(body);
                self.locals.truncate(mark);
            }
        }
    }

    fn pattern(&mut self, p: &Pattern) {
        match p {
            Pattern::Name(id) => self.locals.push(id.name.clone()),
            Pattern::Ctor { args, .. } => args.iter().for_each(|a| self.pattern(a)),
            Pattern::List(items, _) => items.iter().for_each(|a| self.pattern(a)),
            _ => {}
        }
    }

    fn block(&mut self, block: &[Stmt]) {
        let mark = self.locals.len();
        // functions defined here can be called anywhere in the block
        for s in block {
            if let StmtKind::Fn(f) = &s.kind {
                self.locals.push(f.name.name.clone());
            }
        }
        for s in block {
            self.stmt(s);
        }
        self.locals.truncate(mark);
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                self.expr(value);
                self.locals.push(name.name.clone());
            }
            StmtKind::Assign { target, value, .. } => {
                self.expr(value);
                self.write(target);
            }
            StmtKind::Expr(e) => self.expr(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.block(b);
                }
                else_block.iter().for_each(|b| self.block(b));
            }
            StmtKind::While { cond, body, .. } => {
                self.expr(cond);
                self.block(body);
            }
            StmtKind::For { var, iter, body, .. } => {
                self.expr(iter);
                let mark = self.locals.len();
                self.locals.push(var.name.clone());
                self.block(body);
                self.locals.truncate(mark);
            }
            StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Return(e) => e.iter().for_each(|e| self.expr(e)),
            // a function inside a function: whatever it does counts as the outer one's
            StmtKind::Fn(f) => self.function(f, None),
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                for a in arms {
                    let mark = self.locals.len();
                    self.pattern(&a.pattern);
                    self.block(&a.body);
                    self.locals.truncate(mark);
                }
            }
            StmtKind::Type(_) | StmtKind::Enum(_) | StmtKind::Use { .. } | StmtKind::Test { .. } | StmtKind::Law(_) | StmtKind::Example(_) => self.impure = true,
        }
    }

    fn function(&mut self, f: &FnDef, recv: Option<&str>) {
        let mark = self.locals.len();
        self.impure |= f.mutating;
        if let Some(r) = recv {
            self.locals.push(r.to_string());
        }
        for p in &f.params {
            p.default.iter().for_each(|d| self.expr(d));
            self.locals.push(p.name.name.clone());
        }
        f.requires.iter().for_each(|c| self.expr(c));
        self.block(&f.body);
        if !f.ensures.is_empty() {
            self.locals.push(normalize_ident(w!(ctx.result)));
            f.ensures.iter().for_each(|c| self.expr(c));
        }
        self.locals.truncate(mark);
    }
}

/// Every top-level function, then every method, with its verdict.
pub fn analyze(prog: &Program) -> Vec<Purity> {
    let mut w = World::default();
    w.collect(&prog.stmts, true);
    w.top = w.funcs.len();
    for t in w.types.clone() {
        w.funcs.extend(t.methods.iter().map(|m| Func { def: &m.def, recv: Some(m.recv.clone()) }));
    }
    let mut pure = Vec::with_capacity(w.funcs.len());
    let mut calls = Vec::with_capacity(w.funcs.len());
    for (i, f) in w.funcs.iter().enumerate() {
        let mut s = Scan { w: &w, locals: Vec::new(), impure: i >= w.top && f.def.mutating, calls: Vec::new() };
        s.function(f.def, f.recv.as_deref());
        pure.push(!s.impure);
        calls.push(s.calls);
    }
    loop {
        let mut changed = false;
        for i in 0..pure.len() {
            if pure[i] && calls[i].iter().any(|&c| !pure[c]) {
                pure[i] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    w.funcs
        .iter()
        .enumerate()
        .map(|(i, f)| Purity { name: f.def.name.name.clone(), method: i >= w.top, pure: pure[i] })
        .collect()
}
