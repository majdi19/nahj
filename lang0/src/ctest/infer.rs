//! What type each parameter is meant to have, guessed from how the functions use it. Never an error: evidence that does
//! not fit is ignored, and what stays unknown gets several candidates (the caller tries them).

use crate::ast::*;
use crate::interp::al_alternatives;
use crate::lexer::normalize_ident;
use crate::parser::{FALLBACK_FN, FILTER_FN, RANGE_DOWN_FN, RANGE_FN};
use crate::smap::SMap;

#[derive(Clone, PartialEq, Debug)]
pub enum Ty {
    Int,
    Float,
    Bool,
    Text,
    List(Box<Ty>),
}

#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Unknown,
    Int,
    Float,
    Bool,
    Text,
    List(usize),
    /// A dictionary, a user type, a function: nothing to generate.
    Other,
}

#[derive(Default)]
pub struct Infer {
    parent: Vec<usize>,
    shape: Vec<Shape>,
    /// (container, element): a list of it, or a text of texts.
    elems: Vec<(usize, usize)>,
    sigs: SMap<Sig>,
    scope: SMap<usize>,
    ret: usize,
}

#[derive(Clone)]
struct Sig {
    params: Vec<(Option<String>, usize)>,
    ret: usize,
}

fn is(name: &str, word: &str) -> bool {
    normalize_ident(word) == name
}

impl Infer {
    fn fresh(&mut self, s: Shape) -> usize {
        self.parent.push(self.parent.len());
        self.shape.push(s);
        self.parent.len() - 1
    }

    fn root(&self, mut v: usize) -> usize {
        while self.parent[v] != v {
            v = self.parent[v];
        }
        v
    }

    fn unify(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return;
        }
        let keep = match (self.shape[a], self.shape[b]) {
            (Shape::Unknown, s) | (s, Shape::Unknown) => s,
            (Shape::List(x), Shape::List(y)) => {
                self.parent[b] = a;
                return self.unify(x, y);
            }
            (x, y) if x == y => x,
            (Shape::Int, Shape::Float) | (Shape::Float, Shape::Int) => return, // a number with a number: both stay
            _ => return,
        };
        self.parent[b] = a;
        self.shape[a] = keep;
    }

    fn want(&mut self, v: usize, s: Shape) {
        let t = self.fresh(s);
        self.unify(v, t);
    }

    fn list_of(&mut self, e: usize) -> usize {
        self.fresh(Shape::List(e))
    }

    fn var(&mut self, name: &str) -> usize {
        if let Some(&v) = self.scope.get(name) {
            return v;
        }
        for n in al_alternatives(name) {
            if let Some(&v) = self.scope.get(&n) {
                return v;
            }
        }
        let v = self.fresh(Shape::Unknown);
        self.scope.insert(name.to_string(), v);
        v
    }

    fn sig(&self, name: &str) -> Option<Sig> {
        self.sigs.get(name).cloned().or_else(|| al_alternatives(name).iter().find_map(|n| self.sigs.get(n).cloned()))
    }

    fn annotation(&mut self, t: &TypeExpr) -> usize {
        match t.name.name.as_str() {
            wp!(type.int) => self.fresh(Shape::Int),
            wp!(type.float) => self.fresh(Shape::Float),
            wp!(type.bool) => self.fresh(Shape::Bool),
            wp!(type.text) => self.fresh(Shape::Text),
            wp!(type.list) => {
                let e = match t.args.first() {
                    Some(a) => self.annotation(a),
                    None => self.fresh(Shape::Unknown),
                };
                self.list_of(e)
            }
            wp!(type.any) => self.fresh(Shape::Unknown),
            _ => self.fresh(Shape::Other),
        }
    }

    /// Reads every function (and the constants) of the program.
    pub fn program(defs: &[&FnDef], consts: &[(&Ident, &Expr)]) -> Infer {
        let mut i = Infer::default();
        for d in defs {
            let params = d
                .params
                .iter()
                .map(|p| {
                    let v = match &p.ty {
                        Some(t) => i.annotation(t),
                        None => i.fresh(Shape::Unknown),
                    };
                    (p.prep.clone(), v)
                })
                .collect();
            let ret = match &d.ret {
                Some(t) => i.annotation(t),
                None => i.fresh(Shape::Unknown),
            };
            i.sigs.insert(d.name.name.clone(), Sig { params, ret });
        }
        let mut globals = SMap::new();
        for (id, e) in consts {
            let v = i.expr(e);
            globals.insert(id.name.clone(), v);
            i.scope = globals.clone();
        }
        for d in defs {
            let s = i.sig(&d.name.name).expect("just added");
            i.scope = globals.clone();
            i.ret = s.ret;
            for (p, (_, v)) in d.params.iter().zip(&s.params) {
                i.scope.insert(p.name.name.clone(), *v);
                if let Some(e) = &p.default {
                    let t = i.expr(e);
                    i.unify(*v, t);
                }
            }
            for c in &d.requires {
                i.expr(c);
            }
            i.block(&d.body);
            // the guarantee sees the parameters and the result
            for (p, (_, v)) in d.params.iter().zip(&s.params) {
                i.scope.insert(p.name.name.clone(), *v);
            }
            i.scope.insert(normalize_ident(w!(ctx.result)), s.ret);
            for n in al_alternatives(&normalize_ident(w!(ctx.result))) {
                i.scope.insert(n, s.ret);
            }
            for c in &d.ensures {
                i.expr(c);
            }
        }
        i.settle();
        i
    }

    /// Containers whose element is known, until nothing changes.
    fn settle(&mut self) {
        for _ in 0..6 {
            for k in 0..self.elems.len() {
                let (c, e) = self.elems[k];
                match self.shape[self.root(c)] {
                    Shape::Text => self.want(e, Shape::Text),
                    Shape::List(x) => self.unify(x, e),
                    Shape::Unknown => {
                        if !matches!(self.shape[self.root(e)], Shape::Unknown | Shape::Text) {
                            let l = self.list_of(e);
                            self.unify(c, l);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn container(&mut self, c: usize) -> usize {
        let e = self.fresh(Shape::Unknown);
        self.elems.push((c, e));
        e
    }

    fn block(&mut self, b: &[Stmt]) {
        for s in b {
            match &s.kind {
                StmtKind::Bind { name, value, .. } => {
                    let t = self.expr(value);
                    self.scope.insert(name.name.clone(), t);
                }
                StmtKind::Assign { target, value, .. } => {
                    let t = self.expr(value);
                    if let ExprKind::Name(id) = &target.kind {
                        let v = self.var(&id.name);
                        self.unify(v, t);
                    }
                }
                StmtKind::Expr(e) => {
                    self.expr(e);
                }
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
                StmtKind::For { var, iter, body, .. } => {
                    let c = self.expr(iter);
                    let e = self.container(c);
                    self.scope.insert(var.name.clone(), e);
                    self.block(body);
                }
                StmtKind::Return(Some(e)) => {
                    let t = self.expr(e);
                    let r = self.ret;
                    self.unify(r, t);
                }
                StmtKind::Match { scrutinee, arms } => {
                    let t = self.expr(scrutinee);
                    for a in arms {
                        match &a.pattern {
                            Pattern::Int(..) | Pattern::BigInt(..) | Pattern::Float(..) => self.want(t, Shape::Int),
                            Pattern::Str(..) => self.want(t, Shape::Text),
                            Pattern::Bool(..) => self.want(t, Shape::Bool),
                            _ => {}
                        }
                        self.block(&a.body);
                    }
                }
                _ => {}
            }
        }
    }

    fn expr(&mut self, e: &Expr) -> usize {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) => self.fresh(Shape::Int),
            ExprKind::Bool(_) => self.fresh(Shape::Bool),
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.expr(x);
                    }
                }
                self.fresh(Shape::Text)
            }
            ExprKind::Name(id) => match self.scope.get(&id.name).copied() {
                Some(v) => v,
                None => {
                    if let Some(s) = self.sig(&id.name) {
                        if s.params.is_empty() {
                            return s.ret;
                        }
                    }
                    self.var(&id.name)
                }
            },
            ExprKind::List(items) => {
                let t = self.fresh(Shape::Unknown);
                for x in items {
                    let v = self.expr(x);
                    self.unify(t, v);
                }
                self.list_of(t)
            }
            ExprKind::Dict(pairs) => {
                for (k, v) in pairs {
                    self.expr(k);
                    self.expr(v);
                }
                self.fresh(Shape::Other)
            }
            ExprKind::Unary { op: UnaryOp::Neg, expr } => {
                let t = self.expr(expr);
                self.want(t, Shape::Int);
                t
            }
            ExprKind::Unary { expr, .. } => {
                let t = self.expr(expr);
                self.want(t, Shape::Bool);
                t
            }
            ExprKind::Binary { op, left, right } => {
                let (l, r) = (self.expr(left), self.expr(right));
                match op {
                    BinOp::Add => {
                        self.unify(l, r);
                        l
                    }
                    BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::IntDiv | BinOp::Mod | BinOp::Pow => {
                        self.want(l, Shape::Int);
                        self.want(r, Shape::Int);
                        self.fresh(Shape::Int)
                    }
                    BinOp::And | BinOp::Or => {
                        self.want(l, Shape::Bool);
                        self.want(r, Shape::Bool);
                        self.fresh(Shape::Bool)
                    }
                    BinOp::In => {
                        self.elems.push((r, l));
                        self.fresh(Shape::Bool)
                    }
                    _ => {
                        self.unify(l, r);
                        self.fresh(Shape::Bool)
                    }
                }
            }
            ExprKind::Call { callee, args } => self.call(callee, args),
            ExprKind::Field { object, .. } => {
                self.expr(object);
                self.fresh(Shape::Unknown)
            }
            ExprKind::Index { object, index } => {
                let c = self.expr(object);
                self.expr(index);
                self.container(c)
            }
            ExprKind::Try(x) => {
                self.expr(x);
                self.fresh(Shape::Unknown)
            }
            ExprKind::Lambda { params, body } => {
                let old = self.scope.clone();
                for p in params {
                    let v = self.fresh(Shape::Unknown);
                    self.scope.insert(p.name.clone(), v);
                }
                self.expr(body);
                self.scope = old;
                self.fresh(Shape::Other)
            }
            ExprKind::Cond { cond, then, other } => {
                let c = self.expr(cond);
                self.want(c, Shape::Bool);
                let (a, b) = (self.expr(then), self.expr(other));
                self.unify(a, b);
                a
            }
        }
    }

    /// The type of `f x` for each element x of type `elem` (a lambda, or a function of the program).
    fn apply(&mut self, f: &Expr, elem: usize) -> usize {
        match &f.kind {
            ExprKind::Lambda { params, body } => {
                let old = self.scope.clone();
                if let Some(p) = params.first() {
                    self.scope.insert(p.name.clone(), elem);
                }
                let t = self.expr(body);
                self.scope = old;
                t
            }
            ExprKind::Name(id) => match self.sig(&id.name) {
                Some(s) if !s.params.is_empty() => {
                    self.unify(s.params[0].1, elem);
                    s.ret
                }
                _ => self.fresh(Shape::Unknown),
            },
            _ => self.fresh(Shape::Unknown),
        }
    }

    fn call(&mut self, callee: &Expr, args: &[Arg]) -> usize {
        let ExprKind::Name(head) = &callee.kind else {
            self.expr(callee);
            for a in args {
                self.expr(&a.value);
            }
            return self.fresh(Shape::Unknown);
        };
        let name = crate::words::canon(&head.name).to_string();
        let name = name.as_str();
        if let Some(s) = self.sig(&head.name) {
            let mut used = vec![false; s.params.len()];
            for a in args {
                let t = self.expr(&a.value);
                let prep = a.name.as_ref().map(|n| n.name.as_str());
                if let Some(k) = (0..used.len()).find(|&k| !used[k] && s.params[k].0.as_deref() == prep) {
                    used[k] = true;
                    self.unify(s.params[k].1, t);
                }
            }
            return s.ret;
        }
        if is(name, w!(fn.map)) || name == FILTER_FN {
            let filter = name == FILTER_FN;
            let on = if filter { args.first() } else { args.get(1) };
            let f = if filter { args.get(1) } else { args.first() };
            let (Some(on), Some(f)) = (on, f) else { return self.fresh(Shape::Unknown) };
            let c = self.expr(&on.value);
            let e = self.container(c);
            let t = self.apply(&f.value, e);
            if filter {
                self.want(t, Shape::Bool);
                return c;
            }
            return self.list_of(t);
        }
        let ts: Vec<usize> = args.iter().map(|a| self.expr(&a.value)).collect();
        let arg = |k: usize| ts.get(k).copied();
        let prep = |w: &str| args.iter().position(|a| a.name.as_ref().is_some_and(|n| n.name == normalize_ident(w))).map(|k| ts[k]);
        let Some(first) = arg(0) else { return self.fresh(Shape::Unknown) };
        if name == RANGE_FN || name == RANGE_DOWN_FN {
            for &t in &ts {
                self.want(t, Shape::Int);
            }
            let i = self.fresh(Shape::Int);
            return self.list_of(i);
        }
        if name == FALLBACK_FN {
            return self.fresh(Shape::Unknown);
        }
        if name == crate::parser::INDEX_FN {
            return self.container(first);
        }
        if is(name, w!(fn.len)) || is(name, w!(fn.count)) {
            self.container(first);
            return self.fresh(Shape::Int);
        }
        if is(name, w!(fn.item)) || is(name, w!(fn.remove)) {
            self.want(first, Shape::Int);
            return match prep(w!(kw.from)) {
                Some(c) => self.container(c),
                None => self.fresh(Shape::Unknown),
            };
        }
        if is(name, w!(fn.first)) || is(name, w!(fn.last)) {
            return self.container(first);
        }
        if is(name, w!(fn.slice)) {
            for k in [w!(kw.from), w!(kw.to)] {
                if let Some(c) = prep(k) {
                    self.want(c, Shape::Int);
                }
            }
            return first;
        }
        if is(name, w!(fn.sum)) || is(name, w!(fn.avg)) {
            let i = self.fresh(Shape::Int);
            let l = self.list_of(i);
            self.unify(first, l);
            return self.fresh(Shape::Int);
        }
        if (is(name, w!(fn.max)) || is(name, w!(fn.min))) && ts.len() == 1 {
            let e = self.fresh(Shape::Unknown);
            let l = self.list_of(e);
            self.unify(first, l);
            return e;
        }
        if is(name, w!(fn.max)) || is(name, w!(fn.min)) {
            for &t in &ts[1..] {
                self.unify(first, t);
            }
            return first;
        }
        if is(name, w!(fn.abs)) || is(name, w!(fn.round)) || is(name, w!(fn.sqrt)) || name == crate::parser::FACTORIAL_FN {
            self.want(first, Shape::Int);
            return self.fresh(Shape::Int);
        }
        if is(name, w!(fn.ord)) || is(name, w!(fn.chr)) {
            let ord = is(name, w!(fn.ord));
            self.want(first, if ord { Shape::Text } else { Shape::Int });
            return self.fresh(if ord { Shape::Int } else { Shape::Text });
        }
        if is(name, w!(fn.int)) || is(name, w!(fn.float)) {
            return self.fresh(Shape::Int);
        }
        if is(name, w!(fn.text)) {
            return self.fresh(Shape::Text);
        }
        if is(name, w!(fn.sorted)) || is(name, w!(fn.sort)) {
            let e = self.fresh(Shape::Unknown);
            let l = self.list_of(e);
            self.unify(first, l);
            return first;
        }
        if is(name, w!(fn.reversed)) || is(name, w!(fn.reverse)) {
            self.container(first);
            return first;
        }
        if is(name, w!(fn.contains)) {
            if let Some(x) = prep(w!(kw.on)) {
                self.elems.push((first, x));
            }
            return self.fresh(Shape::Bool);
        }
        if is(name, w!(fn.append)) {
            let l = self.list_of(first);
            if let Some(c) = prep(w!(kw.to)) {
                self.unify(c, l);
            }
            return self.fresh(Shape::Unknown);
        }
        if is(name, w!(fn.put)) || name == crate::parser::PUT_HIDDEN {
            return self.fresh(Shape::Unknown);
        }
        if is(name, w!(fn.join)) {
            let t = self.fresh(Shape::Text);
            let l = self.list_of(t);
            self.unify(first, l);
            for &t in &ts[1..] {
                self.want(t, Shape::Text);
            }
            return self.fresh(Shape::Text);
        }
        if [w!(fn.split), w!(fn.lines), w!(fn.chars)].iter().any(|w| is(name, w)) {
            for &t in &ts {
                self.want(t, Shape::Text);
            }
            let t = self.fresh(Shape::Text);
            return self.list_of(t);
        }
        if [w!(fn.trim), w!(fn.replace), w!(fn.starts), w!(fn.ends), w!(fn.upper), w!(fn.lower)].iter().any(|w| is(name, w)) {
            for &t in &ts {
                self.want(t, Shape::Text);
            }
            let b = is(name, w!(fn.starts)) || is(name, w!(fn.ends));
            return self.fresh(if b { Shape::Bool } else { Shape::Text });
        }
        if is(name, w!(fn.value)) || is(name, w!(fn.keys)) || is(name, w!(fn.values)) {
            let d = if is(name, w!(fn.value)) { prep(w!(kw.from)) } else { Some(first) };
            if let Some(d) = d {
                self.want(d, Shape::Other);
            }
            return self.fresh(Shape::Unknown);
        }
        self.fresh(Shape::Unknown)
    }

    /// The combinations of parameter types to try for one function, the likeliest first. `None`: a type nothing generates.
    pub fn combos(&self, name: &str) -> Option<Vec<Vec<Ty>>> {
        let s = self.sig(name)?;
        let mut open: Vec<usize> = Vec::new(); // unknown roots, shared between parameters
        for (_, p) in &s.params {
            self.open_roots(*p, &mut open, 0);
        }
        let mut picks: Vec<Vec<(usize, Ty)>> = vec![vec![]];
        for r in &open {
            let container = self.elems.iter().any(|(c, _)| self.root(*c) == *r);
            let element = self.elems.iter().any(|(_, e)| self.root(*e) == *r);
            let int_list = Ty::List(Box::new(Ty::Int));
            let options = if container {
                vec![int_list, Ty::Text, Ty::List(Box::new(Ty::Text))]
            } else if element {
                vec![Ty::Int, Ty::Text]
            } else {
                vec![Ty::Int, int_list, Ty::Text, Ty::Bool]
            };
            picks = picks
                .iter()
                .flat_map(|p| options.iter().map(move |o| p.iter().cloned().chain([(*r, o.clone())]).collect::<Vec<_>>()))
                .collect();
            picks.truncate(24);
        }
        let mut out = Vec::new();
        for p in &picks {
            let tys: Option<Vec<Ty>> = s.params.iter().map(|(_, v)| self.resolve(*v, p, 0)).collect();
            let tys = tys?;
            // a container and its element must agree
            let agree = self.elems.iter().all(|(c, e)| {
                let pick = |v: usize| p.iter().find(|(r, _)| *r == self.root(v)).map(|(_, t)| t);
                match (pick(*c), pick(*e)) {
                    (Some(Ty::List(x)), Some(t)) => **x == *t,
                    (Some(Ty::Text), Some(t)) => *t == Ty::Text,
                    (Some(Ty::List(x)), None) => match self.shape[self.root(*e)] {
                        Shape::Text => **x == Ty::Text,
                        Shape::Int => **x == Ty::Int,
                        _ => true,
                    },
                    _ => true,
                }
            });
            if agree && !out.contains(&tys) {
                out.push(tys);
            }
        }
        Some(out)
    }

    fn open_roots(&self, v: usize, out: &mut Vec<usize>, depth: u32) {
        let r = self.root(v);
        match self.shape[r] {
            Shape::Unknown if !out.contains(&r) => out.push(r),
            Shape::List(e) if depth < 4 => self.open_roots(e, out, depth + 1),
            _ => {}
        }
    }

    fn resolve(&self, v: usize, picks: &[(usize, Ty)], depth: u32) -> Option<Ty> {
        let r = self.root(v);
        Some(match self.shape[r] {
            Shape::Unknown => picks.iter().find(|(x, _)| *x == r)?.1.clone(),
            Shape::Int => Ty::Int,
            Shape::Float => Ty::Float,
            Shape::Bool => Ty::Bool,
            Shape::Text => Ty::Text,
            Shape::List(e) if depth < 3 => Ty::List(Box::new(self.resolve(e, picks, depth + 1)?)),
            _ => return None,
        })
    }
}
