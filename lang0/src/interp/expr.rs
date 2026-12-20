//! Expression evaluation, calls (application resolution), operators and pattern matching.

use std::cell::RefCell;
use std::rc::Rc;

use crate::seq::Dict;

use super::*;
use crate::stdlib;

/// An evaluated call argument. `name` is None for positional ones, otherwise a
/// preposition (`مع`، `إلى`...) or a constructor field name.
pub struct CallArg {
    pub name: Option<String>,
    pub value: Value,
    pub span: Span,
}


/// The text of a missing parameter in X008: its preposition and name.
pub(crate) fn missing_label(prep: Option<&str>, name: &str) -> String {
    match prep {
        Some(pr) => format!("{pr} {name}"),
        None => name.to_string(),
    }
}

/// A method of a struct type by the name written at the call (exact spelling, then the `ال` alternatives).
pub(crate) fn find_method<'t>(ty: &'t TypeInfo, name: &str) -> Option<&'t MethodInfo> {
    ty.methods.get(name).or_else(|| al_alternatives(name).iter().find_map(|a| ty.methods.get(a)))
}

pub(crate) fn takes_no_params(c: &Closure) -> bool {
    if c.recv.is_some() {
        return false;
    }
    match &c.kind {
        ClosureKind::Def(d) => d.params.is_empty(),
        ClosureKind::Lambda(l) => l.params.is_empty(),
    }
}

pub(crate) fn field_pos(fields: &[FieldInfo], name: &str) -> Option<usize> {
    if let Some(i) = fields.iter().position(|f| f.name == name) {
        return Some(i);
    }
    for alt in al_alternatives(name) {
        if let Some(i) = fields.iter().position(|f| f.name == alt) {
            return Some(i);
        }
    }
    None
}

impl<'a> Interp<'a> {
    pub fn eval(&mut self, e: &Expr) -> R<Value> {
        match &e.kind {
            ExprKind::Int(i) => Ok(Value::Int(*i)),
            ExprKind::BigInt(b) => self.big_literal(b, e.span),
            ExprKind::Float(f) => Ok(Value::Float(*f)),
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Str(parts) => self.eval_str(parts),
            ExprKind::Name(id) => match self.lookup(&id.name) {
                Some(Value::Func(c)) if takes_no_params(&c) => Ok(self.call_closure(&c, None, Vec::new(), e.span)?.0),
                Some(Value::Builtin(b)) if stdlib::terminal::is_nullary(b) => (b.f)(self, Args::default(), e.span),
                Some(v) => Ok(v),
                None => match self.py_bare_name(&id.name, e.span)? {
                    Some(v) => Ok(v),
                    None => Err(self.x001(&id.name, id.span, false).into()),
                },
            },
            ExprKind::List(items) => {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    out.push(self.eval(it)?);
                }
                Ok(Value::list(out))
            }
            ExprKind::Dict(pairs) => {
                let mut d = Dict::default();
                for (k, v) in pairs {
                    let kv = self.eval(k)?;
                    let key = match Key::from_value(&kv) {
                        Some(k) => k,
                        None => return Err(self.x002_key(k.span, &kv).into()),
                    };
                    let val = self.eval(v)?;
                    d.insert(key, val);
                }
                Ok(Value::Dict(Rc::new(d)))
            }
            ExprKind::Unary { op, expr } => self.eval_unary(*op, expr, e.span),
            ExprKind::Binary { op, left, right } => self.eval_binary(*op, left, right, e.span),
            ExprKind::Call { callee, args } => self.eval_call(e, callee, args),
            ExprKind::Field { object, name } => {
                if name.name == crate::parser::FN_VALUE {
                    return self.fn_value_of(object);
                }
                let o = self.eval(object)?;
                self.get_field_value(&o, name, e.span)
            }
            ExprKind::Index { object, index } => {
                let o = self.eval(object)?;
                let i = self.eval(index)?;
                self.index_value(&o, &i, e.span, index.span)
            }
            ExprKind::Try(inner) => self.eval_try(inner, e.span),
            ExprKind::Cond { cond, then, other } => {
                if self.eval_cond(cond)? {
                    self.eval(then)
                } else {
                    self.eval(other)
                }
            }
            ExprKind::Lambda { params, body } => {
                let def = self.rc_lambda(params, body);
                let mut caps = self.snapshot();
                // lambdas capture by value: also freeze the mutable globals they use, where the global is what the name means
                // here (a captured local of that name is nearer: the snapshot is searched from its end)
                let mut extra: Vec<Var> = Vec::new();
                {
                    let g = self.frame().globals.borrow();
                    for n in &def.free {
                        let mut s: &str = n;
                        let mut alts = Vec::new();
                        let mut k = 0;
                        // the spellings in the order of `lookup`, up to the one that means something
                        while !caps.iter().any(|v| v.name == s) {
                            if let Some(b) = g.get(s) {
                                if b.mutable && !matches!(b.value, Value::Func(_)) && !extra.iter().any(|v| v.name == s) {
                                    extra.push(Var { name: s.to_string(), value: b.value.clone(), mutable: false });
                                }
                                break;
                            }
                            if self.lookup_std(s).is_some() {
                                break;
                            }
                            if k == 0 {
                                alts = super::al_alternatives(n);
                            }
                            let Some(a) = alts.get(k) else { break };
                            s = a;
                            k += 1;
                        }
                    }
                }
                if !extra.is_empty() {
                    let mut v: Vec<Var> = caps.as_ref().clone();
                    v.extend(extra);
                    caps = Rc::new(v);
                }
                Ok(Value::Func(Rc::new(Closure {
                    name: String::new(),
                    recv: None,
                    kind: ClosureKind::Lambda(def),
                    captures: RefCell::new(caps),
                    globals: self.frame().globals.clone(),
                    vm_chunk: 0,
                })))
            }
        }
    }

    fn eval_str(&mut self, parts: &[StrPart]) -> R<Value> {
        if parts.len() == 1 {
            if let StrPart::Text(t) = &parts[0] {
                return Ok(Value::str(t));
            }
        }
        let mut s = String::new();
        for p in parts {
            match p {
                StrPart::Text(t) => s.push_str(t),
                StrPart::Expr(e) => {
                    let v = self.eval(e)?;
                    fmt_value(&v, false, &mut s);
                }
            }
        }
        Ok(Value::string(s))
    }

    fn eval_unary(&mut self, op: UnaryOp, inner: &Expr, span: Span) -> R<Value> {
        let v = self.eval(inner)?;
        match (op, &v) {
            (UnaryOp::Neg, Value::Int(_) | Value::Big(_)) => crate::num::neg(&v).map_err(|e| self.num_err(e, span)),
            (UnaryOp::Neg, Value::Float(f)) => Ok(Value::Float(-f)),
            (UnaryOp::Neg, other) => Err(self.x002_unary(span, other).into()),
            (UnaryOp::Not, other) => match other.truth() {
                Some(b) => Ok(Value::Bool(!b)),
                None => Err(self.x018(inner.span, other).into()),
            },
        }
    }

    fn eval_binary(&mut self, op: BinOp, l: &Expr, r: &Expr, span: Span) -> R<Value> {
        if matches!(op, BinOp::And | BinOp::Or) {
            let lv = self.eval_cond(l)?;
            if (op == BinOp::And && !lv) || (op == BinOp::Or && lv) {
                return Ok(Value::Bool(lv));
            }
            return Ok(Value::Bool(self.eval_cond(r)?));
        }
        let a = self.eval(l)?;
        let b = self.eval(r)?;
        self.binary_values(op, &a, &b, span, l.span, r.span)
    }

    pub fn binary_values(&self, op: BinOp, a: &Value, b: &Value, span: Span, ls: Span, rs: Span) -> R<Value> {
        use BinOp::*;
        match op {
            Eq => Ok(Value::Bool(values_eq(a, b))),
            NotEq => Ok(Value::Bool(!values_eq(a, b))),
            Lt | LtEq | Gt | GtEq => {
                use std::cmp::Ordering::*;
                match compare_values(a, b) {
                    Some(o) => Ok(Value::Bool(match op {
                        Lt => o == Less,
                        LtEq => o != Greater,
                        Gt => o == Greater,
                        _ => o != Less,
                    })),
                    None if a.is_num() && b.is_num() => Ok(Value::Bool(false)), // NaN
                    None => Err(self.x002_binary(op, a, b, span, ls, rs).into()),
                }
            }
            In => match b {
                // a short list is walked exactly as before the index existed (the index only helps a long one)
                Value::List(l) => Ok(Value::Bool(if l.len() < crate::seq::INDEX_MIN { crate::seq::walk_has(l, a) } else { crate::seq::list_contains(l, a) })),
                Value::Str(s) => match a {
                    Value::Str(t) => Ok(Value::Bool(crate::stdlib::contains_whole(s, t))),
                    _ => Err(self.x002_binary(op, a, b, span, ls, rs).into()),
                },
                Value::Dict(d) => Ok(Value::Bool(Key::from_value(a).map_or(false, |k| d.contains_key(&k)))),
                _ => Err(self.x002_binary(op, a, b, span, ls, rs).into()),
            },
            And | Or => Err(self.x002_binary(op, a, b, span, ls, rs).into()),
            Add | Sub | Mul | Div | IntDiv | Mod | Pow => self.arith(op, a, b, span, ls, rs),
        }
    }

    fn arith(&self, op: BinOp, a: &Value, b: &Value, span: Span, ls: Span, rs: Span) -> R<Value> {
        use BinOp::*;
        match (a, b) {
            (Value::Int(_) | Value::Big(_), Value::Int(_) | Value::Big(_)) => self.int_arith(op, a, b, span),
            (Value::Int(_) | Value::Big(_) | Value::Float(_), Value::Int(_) | Value::Big(_) | Value::Float(_)) => {
                // an integer meets a float: the integer becomes the nearest float; outside the float range = X004
                let x = crate::num::value_to_f64(a).map_err(|e| self.num_err(e, span))?;
                let y = crate::num::value_to_f64(b).map_err(|e| self.num_err(e, span))?;
                match op {
                    Add => Ok(Value::Float(x + y)),
                    Sub => Ok(Value::Float(x - y)),
                    Mul => Ok(Value::Float(x * y)),
                    Div => {
                        if y == 0.0 {
                            Err(self.x003(span).into())
                        } else {
                            Ok(Value::Float(x / y))
                        }
                    }
                    IntDiv => {
                        if y == 0.0 {
                            Err(self.x003(span).into())
                        } else {
                            Ok(Value::Float((x / y).floor()))
                        }
                    }
                    Mod => {
                        if y == 0.0 {
                            Err(self.x003(span).into())
                        } else {
                            // باقٍ دقيق (fmod) ثم تصحيح الإشارة لتطابق إشارة المقسوم عليه كما في بايثون
                            let mut r = x % y;
                            if r == 0.0 {
                                r = 0.0f64.copysign(y);
                            } else if (r < 0.0) != (y < 0.0) {
                                r += y;
                            }
                            Ok(Value::Float(r))
                        }
                    }
                    _ => Ok(Value::Float(x.powf(y))),
                }
            }
            (Value::Str(x), Value::Str(y)) if op == Add => {
                let mut s = String::with_capacity(x.len() + y.len());
                s.push_str(x);
                s.push_str(y);
                Ok(Value::string(s))
            }
            (Value::List(x), Value::List(y)) if op == Add => {
                let mut v = Vec::with_capacity(x.len() + y.len());
                v.extend(x.iter().cloned());
                v.extend(y.iter().cloned());
                Ok(Value::list(v))
            }
            (Value::Str(_) | Value::List(_), Value::Big(n)) | (Value::Big(n), Value::Str(_) | Value::List(_)) if op == Mul => {
                Err(crate::interp::small_int_diag(span, "عدد التكرار", &Value::Big(n.clone())).into())
            }
            (Value::Str(s), Value::Int(n)) | (Value::Int(n), Value::Str(s)) if op == Mul => {
                let n = (*n).max(0) as usize;
                if s.len().saturating_mul(n) > 1 << 30 {
                    return Err(self.x004(span).into());
                }
                stdlib::mem::reserve(s.len() * n, span)?;
                Ok(Value::string(s.repeat(n)))
            }
            (Value::List(l), Value::Int(n)) | (Value::Int(n), Value::List(l)) if op == Mul => {
                // an empty list repeated is empty at once, however large the count
                let n = if l.len() == 0 { 0 } else { (*n).max(0) as usize };
                if l.len().saturating_mul(n) > 1 << 26 {
                    return Err(self.x004(span).into());
                }
                stdlib::mem::reserve(l.len() * n * std::mem::size_of::<Value>(), span)?;
                let mut v = Vec::with_capacity(l.len() * n);
                for _ in 0..n {
                    v.extend(l.iter().cloned());
                }
                Ok(Value::list(v))
            }
            _ => Err(self.x002_binary(op, a, b, span, ls, rs).into()),
        }
    }

    /// The value of a big integer literal; built once per literal (keyed by its text's address), then shared.
    fn big_literal(&mut self, text: &std::sync::Arc<str>, span: Span) -> R<Value> {
        let key = std::sync::Arc::as_ptr(text) as *const u8 as usize;
        if let Some(v) = self.big_lits.get(&key) {
            return Ok(v.clone());
        }
        match crate::num::parse_int(text) {
            Some(v) => {
                self.big_lits.insert(key, v.clone());
                Ok(v)
            }
            None => Err(self.x004(span).into()),
        }
    }

    pub fn num_err(&self, e: crate::num::NumErr, span: Span) -> Ctl {
        match e {
            crate::num::NumErr::Overflow => self.x004(span).into(),
            crate::num::NumErr::DivZero => self.x003(span).into(),
        }
    }

    fn int_arith(&self, op: BinOp, a: &Value, b: &Value, span: Span) -> R<Value> {
        use crate::num::IntOp;
        let io = match op {
            BinOp::Add => IntOp::Add,
            BinOp::Sub => IntOp::Sub,
            BinOp::Mul => IntOp::Mul,
            BinOp::IntDiv => IntOp::FloorDiv,
            BinOp::Mod => IntOp::Mod,
            BinOp::Div => {
                return crate::num::true_div(a, b).map(Value::Float).map_err(|e| self.num_err(e, span));
            }
            _ => IntOp::Pow,
        };
        crate::num::int_arith(io, a, b).map_err(|e| self.num_err(e, span))
    }

    /// `دالة اسم`: what the name holds, without calling it.
    fn fn_value_of(&mut self, object: &Expr) -> R<Value> {
        match &object.kind {
            ExprKind::Name(id) => match self.lookup(&id.name) {
                Some(v) => Ok(v),
                None => Err(self.x001(&id.name, id.span, false).into()),
            },
            _ => self.eval(object),
        }
    }

    // ------------------------------------------------------------ fields / indexing (generic helpers)

    pub fn get_field_value(&self, obj: &Value, name: &Ident, span: Span) -> R<Value> {
        match obj {
            Value::Struct(sv) => match field_pos(&sv.ty.fields, &name.name) {
                Some(i) => Ok(sv.fields[i].clone()),
                None => Err(self.x010_field(span, obj, name).into()),
            },
            Value::Enum(ev) => match field_pos(&ev.info.variants[ev.idx].fields, &name.name) {
                Some(i) => Ok(ev.payload[i].clone()),
                None => Err(self.x010_field(span, obj, name).into()),
            },
            Value::Module(m) => match m.get(&name.name) {
                Some(v) => Ok(v),
                None => Err(self.x010_module(span, m, name).into()),
            },
            Value::EnumType(info) => match info.variants.iter().position(|v| v.name == name.name) {
                Some(i) => Ok(variant_value(info, i)),
                None => Err(self.x010_variant(span, info, name).into()),
            },
            _ => Err(self.x010_field(span, obj, name).into()),
        }
    }

    pub fn index_value(&self, obj: &Value, idx: &Value, span: Span, ispan: Span) -> R<Value> {
        if let Some(b) = stdlib::mem::live(obj, span)? {
            return stdlib::mem::buf_item(self, b, self.int_index(idx, ispan)?, span);
        }
        match obj {
            Value::List(l) => {
                let i = self.int_index(idx, ispan)?;
                match norm_index(i, l.len()) {
                    Some(k) => Ok(l[k].clone()),
                    None => Err(self.x005(span, i, l.len(), "القائمة").into()),
                }
            }
            Value::Str(s) => {
                let i = self.int_index(idx, ispan)?;
                let n = s.count();
                match norm_index(i, n) {
                    Some(k) => Ok(Value::str(s.nth(k))),
                    None => Err(self.x005(span, i, n, "النص").into()),
                }
            }
            Value::Dict(d) => match Key::from_value(idx) {
                Some(k) => match d.get(&k) {
                    Some(v) => Ok(v.clone()),
                    None => Err(self.x006(span, idx).into()),
                },
                None => Err(self.x002_key(ispan, idx).into()),
            },
            _ => Err(self.x002_index_target(span, obj).into()),
        }
    }

    pub fn int_index(&self, idx: &Value, ispan: Span) -> R<i64> {
        match idx {
            Value::Int(i) => Ok(*i),
            // a big integer is beyond every position: out of range, never a truncated index
            Value::Big(_) => Err(crate::interp::big_position_diag(ispan, idx).into()),
            other => Err(self.x002_index_kind(ispan, other).into()),
        }
    }

    // ------------------------------------------------------------ calls

    pub fn eval_args(&mut self, args: &[Arg]) -> R<Vec<CallArg>> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            let v = self.eval(&a.value)?;
            out.push(CallArg { name: a.name.as_ref().map(|n| n.name.clone()), value: v, span: a.value.span });
        }
        Ok(out)
    }

    fn eval_call(&mut self, e: &Expr, callee: &Expr, args: &[Arg]) -> R<Value> {
        let ExprKind::Name(head) = &callee.kind else {
            let f = self.eval(callee)?;
            let a = self.eval_args(args)?;
            return self.call_value(&f, a, e.span, callee.span);
        };
        // Arabic names of Python libraries, explicit form: `جذر 16 من رياضيات`
        if !args.is_empty() {
            if let Some(v) = self.py_try_explicit(head, args, e.span)? {
                return Ok(v);
            }
        }
        if let Some(sp) = stdlib::mem::free_needs_name(&head.name, args) {
            if matches!(self.lookup(&head.name), Some(Value::Builtin(b)) if b.name == stdlib::mem::FREE) {
                return Err(self.x014_not_place(sp, stdlib::mem::FREE).into());
            }
        }
        let mut ev = self.eval_args(args)?;
        // `س من وحدة`: the module the line names wins over every other meaning of `س`
        if let Some((i, f)) = module_member(head, args, &ev) {
            let mut rest = args.to_vec();
            rest.remove(i);
            ev.remove(i);
            return self.call_resolved(f, &rest, ev, e.span, callee.span);
        }
        // (1) `f x`: a field or method of x's type wins
        if let Some(pi) = ev.iter().position(|a| a.name.is_none()) {
            if let Some(r) = self.dispatch_on_receiver(head, args, &mut ev, pi, e.span)? {
                return Ok(r);
            }
        }
        // (2) a user function / variable, (3) a builtin
        let Some(f) = self.lookup(&head.name) else {
            // (4) an Arabic member of an imported Python library: `متوسط العلامات`
            return match self.py_try_bare(head, ev, e.span)? {
                Ok(v) => Ok(v),
                Err(_) => Err(self.x001(&head.name, head.span, false).into()),
            };
        };
        self.call_resolved(f, args, ev, e.span, callee.span)
    }

    /// The method `name` of a struct or `إما` value, and whether it is a `عدّل` one.
    pub(crate) fn method_of(&self, v: &Value, name: &str) -> Option<(Rc<Closure>, bool)> {
        let ty = match v {
            Value::Struct(sv) => &sv.ty,
            Value::Enum(ev) if !ev.info.builtin => self.enum_methods.get(&ev.info.name)?,
            _ => return None,
        };
        find_method(ty, name).map(|m| (m.closure.clone(), m.mutating))
    }

    /// `f x ...` where x is a struct/variant/module value that has `f`.
    fn dispatch_on_receiver(&mut self, head: &Ident, args: &[Arg], ev: &mut Vec<CallArg>, pi: usize, span: Span) -> R<Option<Value>> {
        let x = ev[pi].value.clone();
        match &x {
            Value::Struct(_) | Value::Enum(_) => {
                if let Value::Struct(sv) = &x {
                    if let Some(i) = field_pos(&sv.ty.fields, &head.name) {
                        return Ok(Some(sv.fields[i].clone()));
                    }
                } else if let Value::Enum(evl) = &x {
                    if let Some(i) = field_pos(&evl.info.variants[evl.idx].fields, &head.name) {
                        return Ok(Some(evl.payload[i].clone()));
                    }
                }
                let Some((closure, mutating)) = self.method_of(&x, &head.name) else { return Ok(None) };
                let mut rest: Vec<CallArg> = Vec::new();
                for (i, a) in std::mem::take(ev).into_iter().enumerate() {
                    if i != pi {
                        rest.push(a);
                    }
                }
                if !mutating {
                    let (ret, _) = self.call_closure(&closure, Some((x, false)), rest, span)?;
                    return Ok(Some(ret));
                }
                // mutating method (`عدّل`): the receiver must be a place; the new value is written back
                let place = self.place_for_mutation(&args[pi].value, &head.name)?;
                let (ret, new_this) = self.call_closure(&closure, Some((x, true)), rest, span)?;
                if let Some(nt) = new_this {
                    self.assign_place(&place, nt, span)?;
                }
                Ok(Some(ret))
            }
            Value::Module(m) => match m.get(&head.name) {
                Some(Value::Func(c)) if takes_no_params(&c) => Ok(Some(self.call_closure(&c, None, Vec::new(), span)?.0)),
                Some(Value::Builtin(b)) if stdlib::terminal::is_nullary(b) => (b.f)(self, Args::default(), span).map(Some),
                Some(v) if !matches!(v, Value::Builtin(_) | Value::Func(_)) => Ok(Some(v)),
                _ => Ok(None),
            },
            _ => Ok(None),
        }
    }

    /// Resolves a place for an in-out argument and checks it may be changed.
    fn place_for_mutation(&mut self, e: &Expr, fname: &str) -> R<place::Place> {
        if !is_place_expr(e) {
            return Err(self.x014_not_place(e.span, fname).into());
        }
        let place = self.resolve_place(e)?;
        self.check_place_mutable(&place, fname)?;
        Ok(place)
    }

    fn call_resolved(&mut self, f: Value, args: &[Arg], mut ev: Vec<CallArg>, span: Span, callee_span: Span) -> R<Value> {
        match &f {
            Value::Func(c) => {
                let inout = matches!(&c.kind, ClosureKind::Def(d) if d.mutating && c.recv.is_none() && d.params.first().map_or(false, |p| p.prep.is_none()));
                if inout {
                    let Some(pi) = ev.iter().position(|a| a.name.is_none()) else {
                        return Ok(self.call_closure(c, None, ev, span)?.0);
                    };
                    let place = self.place_for_mutation(&args[pi].value, &c.name)?;
                    let (ret, new_first) = self.call_closure(c, None, ev, span)?;
                    if let Some(v) = new_first {
                        self.assign_place(&place, v, span)?;
                    }
                    return Ok(ret);
                }
                Ok(self.call_closure(c, None, ev, span)?.0)
            }
            Value::Builtin(b) => {
                if let Some(prep) = stdlib::mutating_place(b.name) {
                    return self.call_builtin_mutating(b, prep, args, ev, span);
                }
                (b.f)(self, to_args(ev), span)
            }
            Value::TypeCtor(info) => self.construct_struct(info, ev, span),
            Value::EnumCtor(info, idx) => self.construct_variant(info, *idx, ev, span),
            // `استخدم توافيق` then `توافيق ق مع 2`: the module and its function of the same name
            Value::Module(m) if !ev.is_empty() && m.own_callable().is_some() => {
                let g = m.own_callable().unwrap_or(Value::Unit);
                self.call_resolved(g, args, ev, span, callee_span)
            }
            other => {
                if ev.is_empty() {
                    return Ok(other.clone());
                }
                ev.clear();
                Err(self.x009(callee_span, other).into())
            }
        }
    }

    fn call_builtin_mutating(&mut self, b: &'static BuiltinFn, prep: &str, args: &[Arg], mut ev: Vec<CallArg>, span: Span) -> R<Value> {
        let pi = if prep.is_empty() {
            ev.iter().position(|a| a.name.is_none())
        } else {
            ev.iter().position(|a| a.name.as_deref() == Some(prep))
        };
        let Some(pi) = pi else {
            return Err(self
                .x008_msg(span, &format!("«{}» تفتقد «{}».", b.name, if prep.is_empty() { "القيمة" } else { prep }), "اكتب المتغير الذي تريد تغييره.")
                .into());
        };
        let pexpr = &args[pi].value;
        if !is_place_expr(pexpr) {
            // never on a temporary copy: the change would be lost without a word
            return Err(self.x014_not_place(pexpr.span, temp_target(pexpr, b.name)).into());
        }
        let mut a = Args::default();
        let mut leaf_val = Value::Unit;
        for (i, ca) in ev.drain(..).enumerate() {
            if i == pi {
                leaf_val = ca.value;
                continue;
            }
            match ca.name {
                None => a.pos.push(ca.value),
                Some(n) => a.preps.push((n, ca.value)),
            }
        }
        drop(leaf_val);
        let place = self.resolve_place(pexpr)?;
        let name = b.name;
        // experiment (exp/da3-assign): `ضع X في NAME` without `عند` is `NAME = X` unless NAME holds a container
        let plain_put = name == w!(fn.put) && matches!(&pexpr.kind, ExprKind::Name(_)) && a.pos.len() == 1 && a.preps.is_empty();
        self.with_place_mut(&place, Some(name), span, move |it, leaf| {
            if plain_put && !matches!(leaf, Value::List(_) | Value::Dict(_) | Value::Buf(_)) {
                *leaf = a.pos[0].clone();
                return Ok(Value::Unit);
            }
            stdlib::apply_mutating(it, name, leaf, a, span)
        })
    }

    pub fn call_value(&mut self, f: &Value, args: Vec<CallArg>, span: Span, callee_span: Span) -> R<Value> {
        match f {
            Value::Func(c) => Ok(self.call_closure(c, None, args, span)?.0),
            Value::Builtin(b) => (b.f)(self, to_args(args), span),
            Value::TypeCtor(info) => self.construct_struct(info, args, span),
            Value::EnumCtor(info, idx) => self.construct_variant(info, *idx, args, span),
            Value::Module(m) if m.own_callable().is_some() => {
                let g = m.own_callable().unwrap_or(Value::Unit);
                self.call_value(&g, args, span, callee_span)
            }
            other => Err(self.x009(callee_span, other).into()),
        }
    }

    /// Calls a function value with plain positional values (used by `طبّق`, `التي`).
    pub fn call_fn_values(&mut self, f: &Value, args: Vec<Value>, span: Span) -> R<Value> {
        let a = args.into_iter().map(|v| CallArg { name: None, value: v, span }).collect();
        self.call_value(f, a, span, span)
    }

    /// Runs a closure. Returns the result and, for in-out functions/methods, the final value of the
    /// receiver / first parameter.
    pub fn call_closure(
        &mut self,
        c: &Rc<Closure>,
        this: Option<(Value, bool)>,
        args: Vec<CallArg>,
        span: Span,
    ) -> R<(Value, Option<Value>)> {
        if c.vm_chunk != 0 && self.vm.is_some() {
            // a closure the bytecode VM made (called here by a builtin such as `طبّق`): its body is bytecode
            return crate::vm::vm::call_closure(self, c, this, args, span);
        }
        self.check_stack(span)?;
        struct P<'x> {
            prep: Option<&'x str>,
            name: &'x str,
            ty: Option<&'x TypeExpr>,
            default: Option<&'x Expr>,
        }
        let def_rc;
        let lam_rc;
        let (params, body_block, body_expr, ret, mutating_def): (Vec<P>, Option<&Vec<Stmt>>, Option<&Expr>, Option<&TypeExpr>, bool) =
            match &c.kind {
                ClosureKind::Def(d) => {
                    def_rc = d.clone();
                    let d: &FnDef = &def_rc;
                    (
                        d.params
                            .iter()
                            .map(|p| P { prep: p.prep.as_deref(), name: &p.name.name, ty: p.ty.as_ref(), default: p.default.as_ref() })
                            .collect(),
                        Some(&d.body),
                        None,
                        d.ret.as_ref(),
                        d.mutating,
                    )
                }
                ClosureKind::Lambda(l) => {
                    lam_rc = l.clone();
                    let l: &LambdaDef = &lam_rc;
                    (
                        l.params.iter().map(|p| P { prep: None, name: &p.name, ty: None, default: None }).collect(),
                        None,
                        Some(&l.body),
                        None,
                        false,
                    )
                }
            };
        let slots = self.bind_call_args(&c.name, params.len(), &|i| (params[i].prep, params[i].name), args, span)?;
        let (requires, ensures): (&[Expr], &[Expr]) = match &c.kind {
            ClosureKind::Def(d) => (&d.requires, &d.ensures),
            _ => (&[], &[]),
        };
        let mut captures = c.captures.borrow().clone();
        if c.vm_chunk != 0 && captures.iter().any(|v| crate::vm::vm::is_unset(&v.value)) {
            // made by the VM in the program of this session: a capture that had no value yet is the live global
            captures = Rc::new(captures.iter().filter(|v| !crate::vm::vm::is_unset(&v.value)).cloned().collect());
        }
        let mut frame = Frame::new(c.globals.clone(), true, captures);
        frame.recv = if this.is_some() { c.recv.clone() } else { None };
        self.frames.push(frame);
        let has_this = this.is_some();
        let first_inout = mutating_def && (has_this || params.first().map_or(false, |p| p.prep.is_none()));
        let res = (|| -> R<(Value, Option<Value>)> {
            if let Some((tv, m)) = this {
                let n = c.recv.clone().unwrap_or_else(|| "هذا".to_string());
                self.frame_mut().vars.push(Var { name: n, value: tv, mutable: m });
            }
            for (p, slot) in params.iter().zip(slots.into_iter()) {
                let (mut v, sp) = match slot {
                    Some(x) => x,
                    None => match p.default {
                        Some(d) => (self.eval(d)?, d.span),
                        None => {
                            let missing = missing_label(p.prep, p.name);
                            return Err(self.x008_missing(span, &c.name, &missing, params.iter().map(|p| p.name).collect()).into());
                        }
                    },
                };
                if let Some(t) = p.ty {
                    v = self.coerce(v, t, &format!("الوسيط «{}» بالدالة «{}»", p.name, c.name), sp)?;
                }
                self.frame_mut().vars.push(Var { name: p.name.to_string(), value: v, mutable: true });
            }
            // runtime check of the contract (the verifier proves it ahead of time)
            for r in requires {
                if !self.eval_cond(r)? {
                    // on entry the frame ends with the parameters, in order
                    let vals = last_values(&self.frame().vars, params.len());
                    return Err(self.x021(&c.name, r.span, span, &vals).into());
                }
            }
            let entry_vars = if ensures.is_empty() { vec![] } else { self.frame().vars.clone() };
            let mut result = if let Some(b) = body_block {
                match self.exec_flow(b) {
                    Ok(_) => Value::Unit,
                    Err(Ctl::Ret(v)) => v,
                    Err(e) => return Err(e),
                }
            } else if let Some(e) = body_expr {
                match self.eval(e) {
                    Ok(v) => v,
                    Err(Ctl::Ret(v)) => v,
                    Err(e) => return Err(e),
                }
            } else {
                Value::Unit
            };
            if !ensures.is_empty() {
                // the postcondition sees the entry values of the parameters and `النتيجة`
                let keep = self.frame().vars.len();
                self.frame_mut().vars.extend(entry_vars);
                self.frame_mut().vars.push(Var { name: w!(ctx.result).to_string(), value: result.clone(), mutable: false });
                let mut failed = None;
                for e in ensures {
                    match self.eval_cond(e) {
                        Ok(true) => {}
                        Ok(false) => {
                            // the frame ends with the entry copies of the parameters, then the result
                            let vals = last_values(&self.frame().vars, params.len() + 1);
                            failed = Some(self.x022(&c.name, e.span, span, &vals).into());
                            break;
                        }
                        Err(e) => {
                            failed = Some(e);
                            break;
                        }
                    }
                }
                self.frame_mut().vars.truncate(keep);
                if let Some(e) = failed {
                    return Err(e);
                }
            }
            if let Some(rt) = ret {
                result = self.finish_return(result, rt, &c.name)?;
            }
            let inout = if first_inout { self.frame().vars.first().map(|v| v.value.clone()) } else { None };
            Ok((result, inout))
        })();
        self.frames.pop();
        res
    }

    /// Matches the arguments of a call to parameters: plain ones in order, prepositional ones by preposition.
    /// `param(i)` gives (preposition, name) of parameter i. One implementation for the tree interpreter and the VM.
    pub(crate) fn bind_call_args<'x>(
        &self,
        fname: &str,
        n: usize,
        param: &dyn Fn(usize) -> (Option<&'x str>, &'x str),
        args: Vec<CallArg>,
        span: Span,
    ) -> R<Vec<Option<(Value, Span)>>> {
        let mut slots: Vec<Option<(Value, Span)>> = (0..n).map(|_| None).collect();
        let plain: Vec<usize> = (0..n).filter(|&i| param(i).0.is_none()).collect();
        let mut next_plain = 0usize;
        for a in args {
            match a.name {
                None => {
                    if next_plain >= plain.len() {
                        return Err(self.x008_count(span, fname, (0..n).map(|i| param(i).1).collect(), next_plain + 1).into());
                    }
                    slots[plain[next_plain]] = Some((a.value, a.span));
                    next_plain += 1;
                }
                Some(nm) => match (0..n).find(|&i| param(i).0 == Some(nm.as_str()) && slots[i].is_none()) {
                    Some(i) => slots[i] = Some((a.value, a.span)),
                    None => {
                        let preps: Vec<&str> = (0..n).filter_map(|i| param(i).0).collect();
                        return Err(self.x008_prep(a.span, fname, &nm, preps).into());
                    }
                },
            }
        }
        Ok(slots)
    }

    /// The declared return type of a function: a plain value of a `نتيجة` function becomes `نجاح`, then the type is checked.
    pub(crate) fn finish_return(&mut self, mut result: Value, rt: &TypeExpr, fname: &str) -> R<Value> {
        if rt.name.name == RESULT_TYPE && !self.is_result_value(&result) {
            result = self.wrap_success(result);
        }
        self.coerce(result, rt, &format!("قيمة الإرجاع من الدالة «{fname}»"), rt.span)
    }

    /// `حاول` on a value: `Ok(Ok(x))` = the payload of a success, `Ok(Err(v))` = a failure (the caller returns it from
    /// the function, or stops the program with X012 outside functions), `Err` = not a result at all (X002).
    pub(crate) fn try_split(&self, v: Value, inner: Span) -> R<Result<Value, Value>> {
        let ok = match &v {
            Value::Enum(ev) if ev.info.builtin => {
                if ev.idx == 0 {
                    Some(ev.payload[0].clone())
                } else {
                    None
                }
            }
            _ => return Err(self.x002_try(inner, &v).into()),
        };
        Ok(match ok {
            Some(x) => Ok(x),
            None => Err(v),
        })
    }

    fn is_result_value(&self, v: &Value) -> bool {
        matches!(v, Value::Enum(e) if e.info.builtin && e.info.name == RESULT_TYPE)
    }

    pub fn wrap_success(&self, v: Value) -> Value {
        Value::Enum(Rc::new(EnumVal { info: self.result_info.clone(), idx: 0, payload: vec![v] }))
    }

    pub fn make_error(&self, msg: &str) -> Value {
        Value::Struct(Rc::new(StructVal { ty: self.error_info.clone(), fields: vec![Value::str(msg)] }))
    }

    pub fn make_failure(&self, msg: &str) -> Value {
        Value::Enum(Rc::new(EnumVal { info: self.result_info.clone(), idx: 1, payload: vec![self.make_error(msg)] }))
    }

    pub fn make_some(&self, v: Value) -> Value {
        Value::Enum(Rc::new(EnumVal { info: self.option_info.clone(), idx: 0, payload: vec![v] }))
    }

    pub fn make_none(&self) -> Value {
        Value::Enum(Rc::new(EnumVal { info: self.option_info.clone(), idx: 1, payload: vec![] }))
    }

    /// Binds constructor arguments (positional in field order, or by field name) to fields.
    fn bind_fields(
        &mut self,
        what: &str,
        fields: &[FieldInfo],
        args: Vec<CallArg>,
        globals: Option<Globals>,
        span: Span,
    ) -> R<Vec<Value>> {
        let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
        let mut slots: Vec<Option<(Value, Span)>> = (0..fields.len()).map(|_| None).collect();
        let mut pos = 0usize;
        for a in args {
            match a.name {
                None => {
                    while pos < slots.len() && slots[pos].is_some() {
                        pos += 1;
                    }
                    if pos >= slots.len() {
                        return Err(self.x008_count(span, what, names, pos + 1).into());
                    }
                    slots[pos] = Some((a.value, a.span));
                }
                Some(n) => match field_pos(fields, &n) {
                    Some(i) => {
                        if slots[i].is_some() {
                            return Err(self
                                .x008_msg(a.span, &format!("أُعطيت قيمة الحقل «{n}» مرتين."), "اكتب كل حقل مرة واحدة.")
                                .into());
                        }
                        slots[i] = Some((a.value, a.span));
                    }
                    None => return Err(self.x008_unknown_named(a.span, what, &n, names).into()),
                },
            }
        }
        let mut out = Vec::with_capacity(slots.len());
        for (f, slot) in fields.iter().zip(slots.into_iter()) {
            let (v, sp) = match slot {
                Some(x) => x,
                None => match (&f.default, &globals) {
                    (Some(d), Some(g)) => (self.eval_in_globals(g, d)?, span),
                    _ => {
                        return Err(self
                            .x008_missing(span, what, &f.name, fields.iter().map(|f| f.name.as_str()).collect())
                            .into())
                    }
                },
            };
            let v = match &f.ty {
                Some(t) => self.coerce(v, t, &format!("الحقل «{}» بـ«{}»", f.name, what), sp)?,
                None => v,
            };
            out.push(v);
        }
        Ok(out)
    }

    pub fn construct_struct(&mut self, info: &Rc<TypeInfo>, args: Vec<CallArg>, span: Span) -> R<Value> {
        if let Some(m) = &info.missing {
            return Err(self.x_required(span, &info.name, m).into());
        }
        let fields = self.bind_fields(&info.name, &info.fields, args, Some(info.globals.clone()), span)?;
        Ok(Value::Struct(Rc::new(StructVal { ty: info.clone(), fields })))
    }

    /// Evaluates an expression in a fresh frame that sees only the given module globals.
    pub fn eval_in_globals(&mut self, globals: &Globals, e: &Expr) -> R<Value> {
        self.check_stack(e.span)?;
        self.frames.push(Frame::new(globals.clone(), true, Rc::new(Vec::new())));
        let r = self.eval(e);
        self.frames.pop();
        match r {
            Err(Ctl::Ret(v)) => Ok(v),
            other => other,
        }
    }

    pub fn construct_variant(&mut self, info: &Rc<EnumInfo>, idx: usize, args: Vec<CallArg>, span: Span) -> R<Value> {
        let var = &info.variants[idx];
        let mut payload = self.bind_fields(&var.name, &var.fields, args, None, span)?;
        if info.builtin && info.name == RESULT_TYPE && idx == 1 {
            payload = payload
                .into_iter()
                .map(|v| match &v {
                    Value::Struct(s) if s.ty.name == ERROR_TYPE => v,
                    Value::Str(s) => self.make_error(s),
                    other => self.make_error(&display(other)),
                })
                .collect();
        }
        Ok(Value::Enum(Rc::new(EnumVal { info: info.clone(), idx, payload })))
    }

    // ------------------------------------------------------------ حاول

    fn eval_try(&mut self, inner: &Expr, span: Span) -> R<Value> {
        let v = self.eval(inner)?;
        match self.try_split(v, inner.span)? {
            Ok(x) => Ok(x),
            // فشل / لا شيء
            Err(v) => {
                if self.frame().is_fn {
                    return Err(Ctl::Ret(v));
                }
                Err(self.x012(span, &v).into())
            }
        }
    }

    // ------------------------------------------------------------ patterns

    fn resolve_variant(&self, name: &str, scrut: &Value) -> Option<(Rc<EnumInfo>, usize)> {
        if let Value::Enum(ev) = scrut {
            if let Some(cands) = self.variants.get(name) {
                if let Some((e, i)) = cands.iter().find(|(e, _)| e.name == ev.info.name) {
                    return Some((e.clone(), *i));
                }
            }
        }
        self.find_variant(name)
    }

    pub fn match_pattern(&mut self, p: &Pattern, v: &Value, binds: &mut Vec<(String, Value)>) -> R<bool> {
        match p {
            Pattern::Wildcard(_) => Ok(true),
            Pattern::Int(i, _) => Ok(match v {
                Value::Int(x) => x == i,
                Value::Float(_) => crate::num::cmp_numbers(v, &Value::Int(*i)) == Some(std::cmp::Ordering::Equal),
                _ => false,
            }),
            Pattern::BigInt(b, _) => Ok(crate::num::parse_int(b).map_or(false, |lit| values_eq(v, &lit))),
            Pattern::Float(f, _) => Ok(match v {
                Value::Float(x) => x == f,
                Value::Int(_) | Value::Big(_) => crate::num::cmp_numbers(v, &Value::Float(*f)) == Some(std::cmp::Ordering::Equal),
                _ => false,
            }),
            Pattern::Str(s, _) => Ok(matches!(v, Value::Str(x) if &**x == s.as_str())),
            Pattern::Bool(b, _) => Ok(matches!(v, Value::Bool(x) if x == b)),
            Pattern::Name(id) => {
                if id.name == "_" {
                    return Ok(true);
                }
                if let Some((info, idx)) = self.resolve_variant(&id.name, v) {
                    return Ok(matches!(v, Value::Enum(ev) if ev.info.name == info.name && ev.idx == idx));
                }
                // اسم بديل في أكثر من تعداد لا يصير ربطًا يطابق كل شيء
                if self.variant_ambiguous(&id.name) {
                    return Err(self.x001(&id.name, id.span, false).into());
                }
                binds.push((id.name.clone(), v.clone()));
                Ok(true)
            }
            Pattern::List(pats, _) => {
                let Value::List(items) = v else { return Ok(false) };
                if items.len() != pats.len() {
                    return Ok(false);
                }
                let mark = binds.len();
                for (sp, x) in pats.iter().zip(items.iter()) {
                    if !self.match_pattern(sp, x, binds)? {
                        binds.truncate(mark);
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            Pattern::Ctor { path, args, span } => {
                let (info, idx) = if path.len() >= 2 {
                    match self.lookup(&path[0].name) {
                        Some(Value::EnumType(info)) => match info.variants.iter().position(|x| x.name == path[1].name) {
                            Some(i) => (info, i),
                            None => return Err(self.x010_variant(path[1].span, &info, &path[1]).into()),
                        },
                        Some(_) | None => return Err(self.x001(&path[0].name, path[0].span, false).into()),
                    }
                } else {
                    match self.resolve_variant(&path[0].name, v) {
                        Some(x) => x,
                        None => return Err(self.x001(&path[0].name, path[0].span, false).into()),
                    }
                };
                let var = &info.variants[idx];
                let Value::Enum(ev) = v else { return Ok(false) };
                if ev.info.name != info.name || ev.idx != idx {
                    return Ok(false);
                }
                let mark = binds.len();
                // `حالة VARIANT x`: x is the single payload, or the whole value when there are several fields
                let parts: Vec<Value> = if args.len() == var.fields.len() {
                    ev.payload.clone()
                } else if args.len() == 1 {
                    vec![v.clone()]
                } else {
                    return Err(self.x008_variant(*span, &info, idx, args.len()).into());
                };
                for (sp, x) in args.iter().zip(parts.iter()) {
                    if !self.match_pattern(sp, x, binds)? {
                        binds.truncate(mark);
                        return Ok(false);
                    }
                }
                Ok(true)
            }
        }
    }
}

pub fn to_args(ev: Vec<CallArg>) -> Args {
    let mut a = Args::default();
    for c in ev {
        match c.name {
            None => a.pos.push(c.value),
            Some(n) => a.preps.push((n, c.value)),
        }
    }
    a
}

/// 1-based position (counted from 1, no wrap-around: 0 and negative positions are errors); `None` when out of range.
pub fn norm_index(i: i64, len: usize) -> Option<usize> {
    if i >= 1 && i <= len as i64 {
        Some((i - 1) as usize)
    } else {
        None
    }
}

/// An assignable / in-out place: a name, or a field chain like `علامة الطالب`.
/// The name X014 shows for a mutating word on a temporary: empty when it is an element read (`عنصر i من ق`,
/// `قيمة م من ق`), which has its own message.
pub fn temp_target<'x>(e: &Expr, fname: &'x str) -> &'x str {
    match &e.kind {
        ExprKind::Call { callee, args } if args.len() == 2 && matches!(&callee.kind, ExprKind::Name(f) if f.name == wn!(fn.item) || f.name == wn!(fn.value) || f.name == crate::parser::INDEX_FN) => "",
        _ => fname,
    }
}

pub fn is_place_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(_) => true,
        ExprKind::Field { object, .. } => is_place_expr(object),
        ExprKind::Index { object, .. } => is_place_expr(object),
        ExprKind::Call { callee, args } => {
            matches!(&callee.kind, ExprKind::Name(_)) && args.len() == 1 && args[0].name.is_none() && is_place_expr(&args[0].value)
        }
        _ => false,
    }
}

/// The names and values of the last `n` variables (what a contract error shows).
fn last_values(vars: &[Var], n: usize) -> Vec<(&str, &Value)> {
    vars[vars.len().saturating_sub(n)..].iter().map(|v| (&*v.name, &v.value)).collect()
}

/// `… من M` where `M` is the module's own name (what `استخدم M` binds) and the module has `head`: (the index of the `من`
/// argument, the member). The VM decides the same at compile time (`Compiler::from_module`).
fn module_member(head: &Ident, args: &[Arg], ev: &[CallArg]) -> Option<(usize, Value)> {
    let i = args.iter().position(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from)))?;
    let ExprKind::Name(m) = &args[i].value.kind else { return None };
    match &ev.get(i)?.value {
        Value::Module(mv) if mv.name == m.name => mv.get(&head.name).map(|f| (i, f)),
        _ => None,
    }
}
