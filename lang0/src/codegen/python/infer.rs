//! Flow-insensitive type inference used only to keep the generated Python clean
//! (`print(x)` instead of `print(_nahj_show(x))`, f-strings without helpers ...).
//! Unknown is always a safe answer.

use super::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Ty {
    Bot,
    Unknown,
    Int,
    Float,
    Num,
    /// int, float or string (what `اسأل` returns)
    Prim,
    Str,
    Bool,
    List(Box<Ty>),
    Dict,
    Struct(String),
    Variant(String),
    Res,
    Opt,
    Fn,
    Unit,
}

impl Ty {
    pub fn join(&self, o: &Ty) -> Ty {
        use Ty::*;
        match (self, o) {
            (Bot, x) | (x, Bot) => x.clone(),
            (a, b) if a == b => a.clone(),
            (List(a), List(b)) => List(Box::new(a.join(b))),
            (Int, Float) | (Float, Int) | (Num, Int) | (Int, Num) | (Num, Float) | (Float, Num) => Num,
            (Prim, x) | (x, Prim) if matches!(x, Int | Float | Num | Str) => Prim,
            _ => Unknown,
        }
    }
    pub fn is_scalar(&self) -> bool {
        matches!(self, Ty::Int | Ty::Float | Ty::Num | Ty::Prim | Ty::Str | Ty::Bool | Ty::Unit | Ty::Fn)
    }
    pub fn is_numeric(&self) -> bool {
        matches!(self, Ty::Int | Ty::Float | Ty::Num)
    }
    pub fn fin(self) -> Ty {
        match self {
            Ty::Bot => Ty::Unknown,
            Ty::List(t) => Ty::List(Box::new(t.fin())),
            t => t,
        }
    }
    pub fn elem(&self) -> Ty {
        match self {
            Ty::List(t) => (**t).clone(),
            Ty::Str => Ty::Str,
            Ty::Bot => Ty::Bot,
            _ => Ty::Unknown,
        }
    }
}

pub enum Member {
    Field(String),
    Method(String),
}

fn always_returns(body: &[Stmt]) -> bool {
    match body.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_)) => true,
        Some(StmtKind::If { branches, else_block: Some(e) }) => branches.iter().all(|(_, b)| always_returns(b)) && always_returns(e),
        Some(StmtKind::Match { arms, .. }) => {
            arms.iter().any(|a| matches!(a.pattern, Pattern::Wildcard(_))) && arms.iter().all(|a| always_returns(&a.body))
        }
        _ => false,
    }
}

/// Which argument index fills each parameter (plain ones in order, prepositional ones by word).
pub fn map_args(def: &FnDef, args: &[Arg]) -> Vec<Option<usize>> {
    let mut slots: Vec<Option<usize>> = vec![None; def.params.len()];
    let plain: Vec<usize> = (0..def.params.len()).filter(|&i| def.params[i].prep.is_none()).collect();
    let mut next = 0;
    for (ai, a) in args.iter().enumerate() {
        match &a.name {
            None => {
                if next < plain.len() {
                    slots[plain[next]] = Some(ai);
                    next += 1;
                }
            }
            Some(n) => {
                if let Some(i) = (0..def.params.len()).find(|&i| def.params[i].prep.as_deref() == Some(n.name.as_str()) && slots[i].is_none()) {
                    slots[i] = Some(ai);
                }
            }
        }
    }
    slots
}

/// Python forbids a required parameter after a defaulted one; from the first such parameter on, all
/// parameters become keyword-only (`def f(a, b=1, *, c)`). Returns that index.
pub fn kw_start(params: &[Param]) -> Option<usize> {
    let mut seen_default = false;
    for (i, p) in params.iter().enumerate() {
        if p.default.is_some() {
            seen_default = true;
        } else if seen_default {
            return Some(i);
        }
    }
    None
}

/// Which argument index fills each field (positional in order, named by field name).
pub fn map_fields(fields: &[String], args: &[Arg]) -> Vec<Option<usize>> {
    let mut slots: Vec<Option<usize>> = vec![None; fields.len()];
    let find = |n: &str| -> Option<usize> {
        fields.iter().position(|f| f == n).or_else(|| al_alts(n).iter().find_map(|a| fields.iter().position(|f| f == a)))
    };
    let mut pos = 0;
    for (ai, a) in args.iter().enumerate() {
        match &a.name {
            None => {
                while pos < slots.len() && slots[pos].is_some() {
                    pos += 1;
                }
                if pos < slots.len() {
                    slots[pos] = Some(ai);
                }
            }
            Some(n) => {
                if let Some(i) = find(&n.name) {
                    slots[i] = Some(ai);
                }
            }
        }
    }
    slots
}

impl Gen {
    pub(super) fn run_inference(&mut self, prog: &Program) {
        let mut round = 0;
        while round < 5 || self.lows_changed {
            self.lows_changed = false;
            self.lows_widen = round >= 3;
            self.scope_name = String::new();
            self.walk_block(&prog.stmts);
            round += 1;
        }
        self.scope_name = String::new();
    }

    /// A variable of this name (in any scope) may hold a value that is at least `l`.
    fn join_low(&mut self, name: &str, l: Option<i64>) {
        let k = canon(name);
        let new = match self.lows.get(&k) {
            None => l,
            Some(&old) => match (old, l) {
                (Some(a), Some(b)) if b < a && self.lows_widen => None,
                (Some(a), Some(b)) => Some(a.min(b)),
                _ => None,
            },
        };
        if self.lows.get(&k) != Some(&new) {
            self.lows_changed = true;
            self.lows.insert(k, new);
        }
    }

    /// A whole number that `e` is never below; None = not known (or not a whole number).
    pub(super) fn low_expr(&self, e: &Expr) -> Option<i64> {
        match &e.kind {
            ExprKind::Int(k) => Some(*k),
            ExprKind::Unary { op: UnaryOp::Neg, expr } => match expr.kind {
                ExprKind::Int(k) => k.checked_neg(),
                _ => None,
            },
            ExprKind::Name(id) if matches!(self.resolve(&id.name).0, Res::Var(_) | Res::None) => self.lows.get(&canon(&id.name)).copied().flatten(),
            ExprKind::Binary { op, left, right } => {
                let l = self.low_expr(left)?;
                match op {
                    BinOp::Sub => match right.kind {
                        ExprKind::Int(c) => l.checked_sub(c),
                        _ => None,
                    },
                    _ => {
                        let r = self.low_expr(right)?;
                        match op {
                            BinOp::Add => l.checked_add(r),
                            BinOp::Mul if l >= 0 && r >= 0 => l.checked_mul(r),
                            BinOp::IntDiv | BinOp::Mod if l >= 0 && r >= 1 => Some(0),
                            _ => None,
                        }
                    }
                }
            }
            ExprKind::Cond { then, other, .. } => Some(self.low_expr(then)?.min(self.low_expr(other)?)),
            ExprKind::Call { callee, args } => match (&callee.kind, args.as_slice()) {
                (ExprKind::Name(h), [a]) if a.name.is_none() && !self.tys.contains_key(&self.var_key(&h.name)) && self.member_kind(&h.name).is_none() => {
                    matches!(self.resolve(&h.name).0, Res::Builtin("len")).then_some(0)
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The values `lo..` of a `لكل` over a range.
    fn low_iter(&self, iter: &Expr) -> Option<i64> {
        let ExprKind::Call { callee, args } = &iter.kind else { return None };
        let ExprKind::Name(h) = &callee.kind else { return None };
        let down = crate::parser::range_direction(&h.name)?;
        self.low_expr(&args.get(down as usize)?.value)
    }

    /// scope and canonical name as one string (the key of `tys`)
    fn var_key(&self, name: &str) -> String {
        format!("{}\u{1}{}", self.scope_name, canon(name))
    }

    fn join_var(&mut self, name: &str, t: Ty) {
        let k = self.var_key(name);
        let old = self.tys.get(&k).cloned().unwrap_or(Ty::Bot);
        self.tys.insert(k, old.join(&t));
    }

    fn walk_block(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.walk_stmt(s);
        }
    }

    fn walk_fn(&mut self, def: &FnDef, key: String, method: bool) {
        let saved = std::mem::replace(&mut self.scope_name, key.clone());
        let ptys = if method { self.method_params.get(&def.name.name).cloned() } else { self.fn_params.get(&def.name.name).cloned() }.unwrap_or_default();
        for (i, p) in def.params.iter().enumerate() {
            let t = ptys.get(i).cloned().unwrap_or(Ty::Bot);
            // parameters are re-set (not joined with older rounds) only when still unknown
            self.join_var(&p.name.name, t);
            self.join_low(&p.name.name, None);
            if let Some(d) = &p.default {
                let dt = self.ty_expr(d);
                self.join_var(&p.name.name, dt);
            }
        }
        self.walk_block(&def.body);
        // falling off the end returns Unit
        if !always_returns(&def.body) {
            self.note_ret(Ty::Unit);
        }
        let name = def.name.name.clone();
        if method {
            if !self.method_ret.contains_key(&name) {
                self.method_ret.insert(name, Ty::Bot);
            }
        } else {
            if !self.fn_ret.contains_key(&name) {
                self.fn_ret.insert(name, Ty::Bot);
            }
        }
        self.scope_name = saved;
    }

    fn note_ret(&mut self, t: Ty) {
        let sn = self.scope_name.clone();
        if let Some(n) = sn.strip_prefix("F::") {
            let o = self.fn_ret.get(n).cloned().unwrap_or(Ty::Bot);
            self.fn_ret.insert(n.to_string(), o.join(&t));
        } else if let Some(n) = sn.strip_prefix("M::") {
            let o = self.method_ret.get(n).cloned().unwrap_or(Ty::Bot);
            self.method_ret.insert(n.to_string(), o.join(&t));
        }
    }

    fn walk_stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                self.walk_expr(value);
                let t = self.ty_expr(value);
                self.join_var(&name.name, t);
                let l = self.low_expr(value);
                self.join_low(&name.name, l);
            }
            StmtKind::Assign { target, value, .. } => {
                self.walk_expr(value);
                let t = self.ty_expr(value);
                match &target.kind {
                    ExprKind::Name(id) => {
                        self.join_var(&id.name, t);
                        let l = self.low_expr(value);
                        self.join_low(&id.name, l);
                    }
                    ExprKind::Call { callee, .. } => {
                        if let ExprKind::Name(f) = &callee.kind {
                            let k = self.field_key(&f.name);
                            let o = self.field_ty.get(&k).cloned().unwrap_or(Ty::Bot);
                            self.field_ty.insert(k, o.join(&t));
                        }
                    }
                    _ => {}
                }
            }
            StmtKind::Expr(e) => self.walk_expr(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    self.walk_expr(c);
                    self.walk_block(b);
                }
                if let Some(b) = else_block {
                    self.walk_block(b);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.walk_expr(cond);
                self.walk_block(body);
            }
            StmtKind::For { var, iter, body, .. } => {
                self.walk_expr(iter);
                let t = match &iter.kind {
                    ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Name(n) if crate::parser::range_direction(&n.name).is_some()) => Ty::Int,
                    _ => match self.ty_expr(iter) {
                        Ty::List(t) => *t,
                        Ty::Str => Ty::Str,
                        Ty::Bot => Ty::Bot,
                        _ => Ty::Unknown,
                    },
                };
                self.join_var(&var.name, t);
                let l = self.low_iter(iter);
                self.join_low(&var.name, l);
                self.walk_block(body);
            }
            StmtKind::Return(e) => {
                let t = match e {
                    Some(e) => {
                        self.walk_expr(e);
                        self.ty_expr(e)
                    }
                    None => Ty::Unit,
                };
                self.note_ret(t);
            }
            StmtKind::Fn(d) => {
                self.join_low(&d.name.name, None);
                let key = format!("F::{}", d.name.name);
                self.walk_fn(d, key, false);
            }
            StmtKind::Type(t) => {
                self.join_low(&t.name.name, None);
                for m in &t.methods {
                    let key = format!("M::{}", m.def.name.name);
                    // the receiver is the type
                    let saved = std::mem::replace(&mut self.scope_name, key.clone());
                    self.join_var(&format!("ال{}", t.name.name), Ty::Struct(t.name.name.clone()));
                    self.scope_name = saved;
                    self.walk_fn(&m.def, key, true);
                }
            }
            StmtKind::Match { scrutinee, arms } => {
                self.walk_expr(scrutinee);
                for a in arms {
                    self.pattern_vars(&a.pattern);
                    self.walk_block(&a.body);
                }
            }
            _ => {}
        }
    }

    fn pattern_vars(&mut self, p: &Pattern) {
        match p {
            Pattern::Name(id) => {
                if self.variants.get(&id.name).is_none() && id.name != w!(variant.none) {
                    self.join_var(&id.name, Ty::Unknown);
                    self.join_low(&id.name, None);
                }
            }
            Pattern::Ctor { args, .. } => args.iter().for_each(|a| self.pattern_vars(a)),
            Pattern::List(ps, _) => ps.iter().for_each(|a| self.pattern_vars(a)),
            _ => {}
        }
    }

    pub(super) fn field_key(&self, f: &str) -> String {
        if self.field_names.contains(f) {
            return f.to_string();
        }
        for a in al_alts(f) {
            if self.field_names.contains(&a) {
                return a;
            }
        }
        f.to_string()
    }

    fn walk_expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Call { callee, args } => {
                for a in args {
                    self.walk_expr(&a.value);
                    // an in-out function may write its argument back
                    if let ExprKind::Name(id) = &a.value.kind {
                        if matches!(&callee.kind, ExprKind::Name(h) if self.mutating_fns.iter().any(|m| canon(m) == canon(&h.name))) {
                            self.join_low(&id.name, None);
                        }
                    }
                }
                if let ExprKind::Name(h) = &callee.kind {
                    let local = self.tys.contains_key(&self.var_key(&h.name));
                    let pos0 = args.iter().find(|a| a.name.is_none());
                    let member = pos0.map_or(false, |p| matches!(self.member_applies(&h.name, &p.value), Ok(Some(_))));
                    if member {
                        if let Ok(Some(Member::Method(n))) = self.member_applies(&h.name, &pos0.unwrap().value) {
                            if let Some((tn, _)) = self.method_names.get(&n).and_then(|v| v.first().cloned()) {
                                let def = self.types[&tn].methods[&n].def.clone();
                                let pi = args.iter().position(|a| a.name.is_none()).unwrap();
                                let rest: Vec<Arg> = args.iter().enumerate().filter(|(i, _)| *i != pi).map(|(_, a)| a.clone()).collect();
                                let slots = map_args(&def, &rest);
                                let mut cur = self.method_params.get(&n).cloned().unwrap_or_else(|| vec![Ty::Bot; def.params.len()]);
                                for (i, sl) in slots.iter().enumerate() {
                                    if let Some(ai) = sl {
                                        let t = self.ty_expr(&rest[*ai].value);
                                        cur[i] = cur[i].join(&t);
                                    }
                                }
                                self.method_params.insert(n, cur);
                            }
                        }
                    }
                    if !local && !member && matches!(self.resolve(&h.name).0, Res::Builtin("append")) {
                        let l = args.iter().find(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.to)));
                        if let (Some(v), Some(Expr { kind: ExprKind::Name(id), .. })) = (pos0, l.map(|a| &a.value)) {
                            let t = self.ty_expr(&v.value);
                            self.join_var(&id.name, Ty::List(Box::new(t)));
                        }
                    }
                    if !local && !member {
                        match self.resolve(&h.name).0 {
                            Res::Fn(k) => {
                                let def = self.fns[&k].def.clone();
                                let slots = map_args(&def, args);
                                let n = def.params.len();
                                let mut cur = self.fn_params.get(&k).cloned().unwrap_or_else(|| vec![Ty::Bot; n]);
                                for (i, s) in slots.iter().enumerate() {
                                    if let Some(ai) = s {
                                        let t = self.ty_expr(&args[*ai].value);
                                        cur[i] = cur[i].join(&t);
                                    }
                                }
                                self.fn_params.insert(k, cur);
                            }
                            Res::Type(k) => {
                                let fields: Vec<String> = self.types[&k].def.fields.iter().map(|f| f.name.name.clone()).collect();
                                self.note_fields(&fields, args);
                            }
                            Res::Variant(v) => self.note_fields(&v.fields.clone(), args),
                            _ => {}
                        }
                    }
                } else {
                    self.walk_expr(callee);
                }
            }
            ExprKind::Unary { expr, .. } => self.walk_expr(expr),
            ExprKind::Binary { left, right, .. } => {
                self.walk_expr(left);
                self.walk_expr(right);
            }
            ExprKind::List(items) => items.iter().for_each(|x| self.walk_expr(x)),
            ExprKind::Dict(ps) => ps.iter().for_each(|(k, v)| {
                self.walk_expr(k);
                self.walk_expr(v)
            }),
            ExprKind::Try(x) => self.walk_expr(x),
            ExprKind::Cond { cond, then, other } => {
                self.walk_expr(cond);
                self.walk_expr(then);
                self.walk_expr(other);
            }
            ExprKind::Lambda { params, body } => {
                for p in params {
                    self.join_var(&p.name, Ty::Unknown);
                    self.join_low(&p.name, None);
                }
                self.walk_expr(body);
            }
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Expr(x) = p {
                        self.walk_expr(x)
                    }
                }
            }
            _ => {}
        }
    }

    fn note_fields(&mut self, fields: &[String], args: &[Arg]) {
        let slots = map_fields(fields, args);
        for (i, s) in slots.iter().enumerate() {
            if let Some(ai) = s {
                let t = self.ty_expr(&args[*ai].value);
                let o = self.field_ty.get(&fields[i]).cloned().unwrap_or(Ty::Bot);
                self.field_ty.insert(fields[i].clone(), o.join(&t));
            }
        }
    }

    // ------------------------------------------------------------ members

    pub(super) fn member_kind(&self, f: &str) -> Option<Member> {
        let mut sp = vec![f.to_string()];
        sp.extend(al_alts(f));
        for n in &sp {
            if self.field_names.contains(n) {
                return Some(Member::Field(n.clone()));
            }
            if self.method_names.contains_key(n) {
                return Some(Member::Method(n.clone()));
            }
        }
        None
    }

    /// `f x`: does it mean a field/method of x? `Err(())` = ambiguous with a function/builtin.
    pub(super) fn member_applies(&self, f: &str, first: &Expr) -> Result<Option<Member>, ()> {
        let Some(m) = self.member_kind(f) else { return Ok(None) };
        let local = self.lookup_var(f).is_some() || self.tys.contains_key(&self.var_key(f));
        let other = local || !matches!(self.resolve(f).0, Res::None);
        if !other {
            return Ok(Some(m));
        }
        let name = match &m {
            Member::Field(n) | Member::Method(n) => n.clone(),
        };
        match self.ty_expr(first).fin() {
            Ty::Struct(t) => {
                let ok = self.types.get(&t).map_or(false, |tg| {
                    tg.def.fields.iter().any(|x| x.name.name == name) || tg.methods.contains_key(&name)
                });
                Ok(if ok { Some(m) } else { None })
            }
            Ty::Variant(en) => {
                let ok = self.variants.values().flatten().any(|v| v.enum_name == en && v.fields.contains(&name));
                Ok(if ok { Some(m) } else { None })
            }
            Ty::Unknown => Err(()),
            _ => Ok(None),
        }
    }

    // ------------------------------------------------------------ expression types

    pub(super) fn ty(&self, e: &Expr) -> Ty {
        self.ty_expr(e).fin()
    }

    pub(super) fn ty_expr(&self, e: &Expr) -> Ty {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::BigInt(_) => Ty::Int,
            ExprKind::Float(_) => Ty::Float,
            ExprKind::Str(_) => Ty::Str,
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::List(items) => {
                let mut t = Ty::Bot;
                for i in items {
                    t = t.join(&self.ty_expr(i));
                }
                Ty::List(Box::new(t))
            }
            ExprKind::Dict(_) => Ty::Dict,
            ExprKind::Name(id) => {
                if let Some(t) = self.tys.get(&self.var_key(&id.name)) {
                    return t.clone();
                }
                if self.scope_name != "" {
                    if let Some(t) = self.tys.get(&format!("\u{1}{}", canon(&id.name))) {
                        return t.clone();
                    }
                }
                match self.resolve(&id.name).0 {
                    Res::Fn(k) => {
                        if self.fns[&k].def.params.is_empty() {
                            self.fn_ret.get(&k).cloned().unwrap_or(Ty::Bot)
                        } else {
                            Ty::Fn
                        }
                    }
                    Res::Variant(v) => Ty::Variant(v.enum_name),
                    Res::Builtin("nothing") => Ty::Opt,
                    Res::Builtin("pi" | "e") => Ty::Float,
                    _ => Ty::Unknown,
                }
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::Not => Ty::Bool,
                UnaryOp::Neg => {
                    let t = self.ty_expr(expr);
                    if t.is_numeric() || t == Ty::Bot {
                        t
                    } else {
                        Ty::Unknown
                    }
                }
            },
            ExprKind::Binary { op, left, right } => self.ty_bin(*op, &self.ty_expr(left), &self.ty_expr(right), right),
            ExprKind::Call { callee, args } => self.ty_call(callee, args),
            ExprKind::Try(_) => Ty::Unknown,
            ExprKind::Lambda { .. } => Ty::Fn,
            ExprKind::Cond { then, other, .. } => self.ty_expr(then).join(&self.ty_expr(other)),
            ExprKind::Field { .. } | ExprKind::Index { .. } => Ty::Unknown,
        }
    }

    fn ty_bin(&self, op: BinOp, a: &Ty, b: &Ty, rhs: &Expr) -> Ty {
        use BinOp::*;
        use Ty::*;
        if matches!(op, Eq | NotEq | Lt | LtEq | Gt | GtEq | And | Or | In) {
            return Bool;
        }
        if *a == Bot || *b == Bot {
            return Bot;
        }
        let primish = |t: &Ty| matches!(t, Int | Float | Num | Str | Prim);
        if (*a == Prim || *b == Prim) && primish(a) && primish(b) && !matches!(op, Div) {
            return Prim;
        }
        match op {
            Add => match (a, b) {
                (Int, Int) => Int,
                (Str, Str) => Str,
                (List(x), List(y)) => List(Box::new(x.join(y))),
                (x, y) if x.is_numeric() && y.is_numeric() => {
                    if *x == Float || *y == Float {
                        Float
                    } else {
                        Num
                    }
                }
                _ => Unknown,
            },
            Sub => match (a, b) {
                (Int, Int) => Int,
                (x, y) if x.is_numeric() && y.is_numeric() => {
                    if *x == Float || *y == Float {
                        Float
                    } else {
                        Num
                    }
                }
                _ => Unknown,
            },
            Mul => match (a, b) {
                (Int, Int) => Int,
                (Str, Int) | (Int, Str) => Str,
                (List(x), Int) | (Int, List(x)) => List(x.clone()),
                (x, y) if x.is_numeric() && y.is_numeric() => {
                    if *x == Float || *y == Float {
                        Float
                    } else {
                        Num
                    }
                }
                _ => Unknown,
            },
            Div => Float,
            IntDiv | Mod => match (a, b) {
                (Int, Int) => Int,
                (x, y) if x.is_numeric() && y.is_numeric() => {
                    if *x == Float || *y == Float {
                        Float
                    } else {
                        Num
                    }
                }
                _ => Unknown,
            },
            Pow => match (a, b) {
                (Int, Int) => {
                    if matches!(rhs.kind, ExprKind::Int(n) if n >= 0) {
                        Int
                    } else {
                        Num
                    }
                }
                (x, y) if x.is_numeric() && y.is_numeric() => Num,
                _ => Unknown,
            },
            _ => Unknown,
        }
    }

    fn ty_call(&self, callee: &Expr, args: &[Arg]) -> Ty {
        let ExprKind::Name(h) = &callee.kind else { return Ty::Unknown };
        let pos0 = args.iter().find(|a| a.name.is_none());
        let a0 = pos0.map(|a| self.ty_expr(&a.value)).unwrap_or(Ty::Unknown);
        if h.name == FILTER_FN {
            return a0;
        }
        if h.name == crate::parser::FACTORIAL_FN {
            return Ty::Int;
        }
        if crate::parser::range_direction(&h.name).is_some() {
            return Ty::List(Box::new(Ty::Int));
        }
        if h.name == FALLBACK_FN {
            // `صحيح س عند الفشل 0`: the payload type of the conversion joined with the default
            let dflt = args.get(1).map(|a| self.ty_expr(&a.value)).unwrap_or(Ty::Unknown);
            if let Some(Expr { kind: ExprKind::Call { callee: c2, args: a2 }, .. }) = args.first().map(|a| &a.value) {
                if let ExprKind::Name(n2) = &c2.kind {
                    if let Res::Builtin(b) = self.resolve(&n2.name).0 {
                        let arg_is_str = a2.first().map_or(false, |a| matches!(self.ty_expr(&a.value), Ty::Str | Ty::Prim));
                        if (b == "int" || b == "float") && arg_is_str {
                            return (if b == "int" { Ty::Int } else { Ty::Float }).join(&dflt);
                        }
                    }
                }
            }
            return Ty::Unknown;
        }
        if let Some(p) = pos0 {
            if let Ok(Some(m)) = self.member_applies(&h.name, &p.value) {
                return match m {
                    Member::Field(n) => self.field_ty.get(&n).cloned().unwrap_or(Ty::Bot),
                    Member::Method(n) => self.method_ret.get(&n).cloned().unwrap_or(Ty::Bot),
                };
            }
        }
        if self.tys.contains_key(&self.var_key(&h.name)) || self.lookup_var(&h.name).is_some() {
            return Ty::Unknown;
        }
        match self.resolve(&h.name).0 {
            Res::Fn(k) => self.fn_ret.get(&k).cloned().unwrap_or(Ty::Bot),
            Res::Type(k) => Ty::Struct(k),
            Res::Variant(v) => Ty::Variant(v.enum_name),
            Res::Builtin(b) => self.ty_builtin(b, &a0, args),
            _ => Ty::Unknown,
        }
    }

    fn ty_builtin(&self, b: &str, a0: &Ty, args: &[Arg]) -> Ty {
        let elem = a0.elem();
        match b {
            "len" | "item_len" => Ty::Int,
            "text" | "join" | "trim" | "replace" | "upper" | "lower" => Ty::Str,
            "int" => match a0 {
                Ty::Str | Ty::Prim => Ty::Res,
                Ty::Bot => Ty::Bot,
                Ty::Unknown => Ty::Unknown,
                _ => Ty::Int,
            },
            "float" => match a0 {
                Ty::Str | Ty::Prim => Ty::Res,
                Ty::Bot => Ty::Bot,
                Ty::Unknown => Ty::Unknown,
                _ => Ty::Float,
            },
            "sum" => match elem {
                Ty::Bot => Ty::Bot,
                Ty::Int => Ty::Int,
                Ty::Float => Ty::Float,
                Ty::Num => Ty::Num,
                _ => Ty::Unknown,
            },
            "avg" | "sqrt" | "sin" | "cos" | "tan" | "ln" | "log10" => Ty::Float,
            "floor" | "ceil" | "factorial" => Ty::Int,
            "max" | "min" => elem,
            "abs" => a0.clone(),
            "round" => {
                let digits = args.iter().any(|a| a.name.is_some());
                match a0 {
                    Ty::Bot => Ty::Bot,
                    Ty::Int => Ty::Int,
                    Ty::Float | Ty::Num if !digits => Ty::Int,
                    Ty::Float | Ty::Num => Ty::Float,
                    _ => Ty::Unknown,
                }
            }
            "first" | "last" => elem,
            "item" => {
                let src = args.iter().find(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from))).map(|a| self.ty_expr(&a.value)).unwrap_or(Ty::Unknown);
                src.elem()
            }
            "sorted" | "reversed" | "slice" => a0.clone(),
            "contains" | "starts" | "ends" | "succeeded" | "exists" => Ty::Bool,
            "split" | "lines" | "chars" => Ty::List(Box::new(Ty::Str)),
            "ord" => Ty::Int,
            "chr" => Ty::Str,
            "keys" | "values" => Ty::List(Box::new(Ty::Unknown)),
            "map" => {
                let f = args.iter().find(|a| a.name.is_none()).map(|a| &a.value);
                match f {
                    Some(Expr { kind: ExprKind::Lambda { body, .. }, .. }) => Ty::List(Box::new(self.ty_expr(body))),
                    Some(Expr { kind: ExprKind::Name(n), .. }) => match self.resolve(&n.name).0 {
                        Res::Builtin("text") => Ty::List(Box::new(Ty::Str)),
                        Res::Fn(k) => Ty::List(Box::new(self.fn_ret.get(&k).cloned().unwrap_or(Ty::Bot))),
                        _ => Ty::List(Box::new(Ty::Unknown)),
                    },
                    _ => Ty::List(Box::new(Ty::Unknown)),
                }
            }
            "ok" | "fail" | "read" | "write" | "append_file" | "readlines" => Ty::Res,
            "some" => Ty::Opt,
            "ask" => Ty::Prim,
            "asknum" => Ty::Num,
            _ => Ty::Unknown,
        }
    }
}
