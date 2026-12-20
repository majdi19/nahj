//! Assignment targets ("places"): `س`, `علامة الطالب`, `علامة الطالب` chains ...
//!
//! A place is a root variable plus a path of field steps (or index steps from the generic AST
//! nodes). Updating takes the root value out of its slot, mutates along the path with
//! `Rc::make_mut` (copy-on-write), and puts it back.

use super::expr::norm_index;
use super::*;

pub enum Step {
    Field(String, Span),
    Index(Value, Span),
}

pub struct Place {
    pub root: String,
    pub root_span: Span,
    pub path: Vec<Step>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Assign,
    Mutate,
}

pub enum Loc {
    Local(usize),
    Global(String),
}

/// The leaf action of `walk`. The mutator is a trait object so `walk` (large) is compiled once, not per closure type.
pub enum LeafOp<'f, 'a> {
    Set(Value),
    Mutate(&'f mut dyn FnMut(&mut Interp<'a>, &mut Value) -> R<Value>),
}

fn bin_of(op: AssignOp) -> BinOp {
    match op {
        AssignOp::Set | AssignOp::Add => BinOp::Add,
        AssignOp::Sub => BinOp::Sub,
        AssignOp::Mul => BinOp::Mul,
        AssignOp::Div => BinOp::Div,
    }
}

fn field_index(fields: &[FieldInfo], name: &str) -> Option<usize> {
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
    pub fn resolve_place(&mut self, e: &Expr) -> R<Place> {
        // chain of steps from the outside in; the innermost expression is the root name
        enum Link<'x> {
            Field(&'x Ident),
            Index(&'x Expr),
        }
        let mut chain: Vec<Link> = Vec::new();
        let mut cur = e;
        let root = loop {
            match &cur.kind {
                ExprKind::Field { object, name } => {
                    chain.push(Link::Field(name));
                    cur = object;
                }
                ExprKind::Index { object, index } => {
                    chain.push(Link::Index(index));
                    cur = object;
                }
                ExprKind::Call { callee, args } if args.len() == 1 && args[0].name.is_none() => match &callee.kind {
                    ExprKind::Name(f) => {
                        chain.push(Link::Field(f));
                        cur = &args[0].value;
                    }
                    _ => return Err(self.x007_target(e.span).into()),
                },
                ExprKind::Name(id) => break id,
                _ => return Err(self.x007_target(e.span).into()),
            }
        };
        chain.reverse();
        let mut path = Vec::with_capacity(chain.len());
        for l in chain {
            match l {
                Link::Field(n) => path.push(Step::Field(n.name.clone(), n.span)),
                Link::Index(ix) => {
                    let v = self.eval(ix)?;
                    path.push(Step::Index(v, ix.span));
                }
            }
        }
        Ok(Place { root: root.name.clone(), root_span: root.span, path })
    }

    pub fn read_place(&self, p: &Place, _span: Span) -> R<Value> {
        let mut v = match self.lookup(&p.root) {
            Some(v) => v,
            None => return Err(self.x001(&p.root, p.root_span, false).into()),
        };
        for st in &p.path {
            v = match st {
                Step::Field(n, sp) => self.get_field_value(&v, &Ident { name: n.clone(), span: *sp }, *sp)?,
                Step::Index(i, sp) => self.index_value(&v, i, *sp, *sp)?,
            };
        }
        Ok(v)
    }

    /// Finds the variable slot of a root name (trying the `ال` spellings) and checks that it may change.
    fn locate_root(&self, name: &str, intent: Intent, span: Span, method: Option<&str>) -> R<Loc> {
        let f = self.frame();
        let mut spellings = vec![name.to_string()];
        spellings.extend(al_alternatives(name));
        for n in &spellings {
            if let Some(i) = f.vars.iter().rposition(|v| &v.name == n) {
                if !f.vars[i].mutable {
                    return Err(self.immutable_err(n, intent, span, method).into());
                }
                return Ok(Loc::Local(i));
            }
            if f.captures.iter().any(|v| &v.name == n) {
                return Err(self.x007_outer(n, span).into());
            }
            let g = f.globals.borrow();
            if let Some(b) = g.get(n) {
                if f.is_fn {
                    return Err(self.x007_outer(n, span).into());
                }
                if !b.mutable {
                    return Err(self.immutable_err(n, intent, span, method).into());
                }
                return Ok(Loc::Global(n.clone()));
            }
        }
        Err(self.x001(name, span, true).into())
    }

    fn immutable_err(&self, name: &str, intent: Intent, span: Span, method: Option<&str>) -> Diagnostic {
        if self.frame().recv.as_deref() == Some(name) {
            return self.x014(span, name, method, true);
        }
        if intent == Intent::Mutate {
            self.x014(span, name, method, false)
        } else {
            self.x007(span, name)
        }
    }

    pub fn check_place_mutable(&self, p: &Place, fname: &str) -> R<()> {
        self.locate_root(&p.root, Intent::Mutate, p.root_span, Some(fname)).map(|_| ())
    }

    fn take_root(&mut self, loc: &Loc) -> Value {
        match loc {
            Loc::Local(i) => std::mem::replace(&mut self.frame_mut().vars[*i].value, Value::Unit),
            Loc::Global(name) => {
                let g = self.frame().globals.clone();
                let mut b = g.borrow_mut();
                match b.get_mut(name) {
                    Some(x) => std::mem::replace(&mut x.value, Value::Unit),
                    None => Value::Unit,
                }
            }
        }
    }

    fn put_root(&mut self, loc: &Loc, v: Value) {
        match loc {
            Loc::Local(i) => self.frame_mut().vars[*i].value = v,
            Loc::Global(name) => {
                let g = self.frame().globals.clone();
                let mut b = g.borrow_mut();
                if let Some(x) = b.get_mut(name) {
                    x.value = v;
                }
            }
        }
    }

    pub fn assign_name(&mut self, name: &str, v: Value, span: Span) -> R<()> {
        let loc = self.locate_root(name, Intent::Assign, span, None)?;
        self.put_root(&loc, v);
        Ok(())
    }

    pub fn assign_place(&mut self, p: &Place, v: Value, span: Span) -> R<()> {
        if p.path.is_empty() {
            return self.assign_name(&p.root, v, p.root_span);
        }
        let loc = self.locate_root(&p.root, Intent::Assign, p.root_span, None)?;
        let mut root = self.take_root(&loc);
        let r = self.walk(&mut root, &p.path, LeafOp::Set(v), span);
        self.put_root(&loc, root);
        r.map(|_| ())
    }

    /// The plain name `name` means a text variable of this frame that may change (exact spelling only).
    fn text_var(&self, name: &str) -> bool {
        let f = self.frame();
        if let Some(v) = f.vars.iter().rev().find(|v| v.name == name) {
            return v.mutable && matches!(v.value, Value::Str(_));
        }
        if f.is_fn || f.captures.iter().any(|v| v.name == name) {
            return false;
        }
        let g = f.globals.borrow();
        matches!(g.get(name), Some(b) if b.mutable && matches!(b.value, Value::Str(_)))
    }

    /// Appends to the text variable `text_var` found: in place when the text is not shared, so a loop of joins is linear.
    fn push_text(&mut self, name: &str, add: &str) {
        let f = self.frame_mut();
        if let Some(v) = f.vars.iter_mut().rev().find(|v| v.name == name) {
            if let Value::Str(t) = &mut v.value {
                t.push_str(add);
            }
            return;
        }
        let g = f.globals.clone();
        let mut g = g.borrow_mut();
        if let Some(b) = g.get_mut(name) {
            if let Value::Str(t) = &mut b.value {
                t.push_str(add);
            }
        }
    }

    pub fn exec_assign(&mut self, target: &Expr, op: AssignOp, value: &Expr, span: Span) -> R<()> {
        if op == AssignOp::Set {
            // `ن = ن + نص`: joins onto the variable's own text. The result is the one of the general rule below; the
            // right-hand side cannot touch the variable (it does not mention it), so reading it after is the same.
            if let (ExprKind::Name(id), ExprKind::Binary { op: BinOp::Add, left, right }) = (&target.kind, &value.kind) {
                if matches!(&left.kind, ExprKind::Name(l) if l.name == id.name) && self.text_var(&id.name) && !expr_mentions(right, &id.name) {
                    let rhs = self.eval(right)?;
                    if let Value::Str(add) = &rhs {
                        self.push_text(&id.name, add);
                        return Ok(());
                    }
                    let old = match self.lookup(&id.name) {
                        Some(v) => v,
                        None => return Err(self.x001(&id.name, id.span, false).into()),
                    };
                    let newv = self.binary_values(BinOp::Add, &old, &rhs, value.span, left.span, right.span)?;
                    return self.assign_name(&id.name, newv, id.span);
                }
            }
        }
        let rhs = self.eval(value)?;
        match &target.kind {
            ExprKind::Name(id) => {
                let newv = if op == AssignOp::Set {
                    rhs
                } else {
                    let old = match self.lookup(&id.name) {
                        Some(v) => v,
                        None => return Err(self.x001(&id.name, id.span, true).into()),
                    };
                    self.binary_values(bin_of(op), &old, &rhs, span, target.span, value.span)?
                };
                self.assign_name(&id.name, newv, id.span)
            }
            ExprKind::Field { .. } | ExprKind::Index { .. } | ExprKind::Call { .. } => {
                if !super::expr::is_place_expr(target) {
                    return Err(self.x007_target(target.span).into());
                }
                let place = self.resolve_place(target)?;
                let newv = if op == AssignOp::Set {
                    rhs
                } else {
                    let old = self.read_place(&place, target.span)?;
                    self.binary_values(bin_of(op), &old, &rhs, span, target.span, value.span)?
                };
                self.assign_place(&place, newv, span)
            }
            _ => Err(self.x007_target(target.span).into()),
        }
    }

    /// Runs `f` on the current value of a place (in place, copy-on-write) after checking it may change.
    pub fn with_place_mut<F>(&mut self, place: &Place, method: Option<&str>, span: Span, f: F) -> R<Value>
    where
        F: FnOnce(&mut Interp<'a>, &mut Value) -> R<Value>,
    {
        let loc = self.locate_root(&place.root, Intent::Mutate, place.root_span, method)?;
        let mut root = self.take_root(&loc);
        let mut f = Some(f);
        let mut call = |i: &mut Interp<'a>, v: &mut Value| (f.take().expect("mutator runs once"))(i, v);
        let r = self.walk(&mut root, &place.path, LeafOp::Mutate(&mut call), span);
        self.put_root(&loc, root);
        r
    }

    pub(crate) fn walk(&mut self, cur: &mut Value, path: &[Step], op: LeafOp<'_, 'a>, span: Span) -> R<Value> {
        let Some((step, rest)) = path.split_first() else {
            return match op {
                LeafOp::Mutate(f) => f(self, cur),
                LeafOp::Set(v) => {
                    *cur = v;
                    Ok(Value::Unit)
                }
            };
        };
        match step {
            Step::Field(name, sp) => {
                let id = Ident { name: name.clone(), span: *sp };
                match &mut *cur {
                    Value::Struct(rc) => {
                        let Some(idx) = field_index(&rc.ty.fields, name) else {
                            let tmp = Value::Struct(rc.clone());
                            return Err(self.x010_field(*sp, &tmp, &id).into());
                        };
                        let sv = Rc::make_mut(rc);
                        if rest.is_empty() {
                            return match op {
                                LeafOp::Set(v) => {
                                    let info = sv.ty.clone();
                                    let v = match &info.fields[idx].ty {
                                        Some(t) => self.coerce(v, t, &format!("الحقل «{}» بـ«{}»", name, info.name), span)?,
                                        None => v,
                                    };
                                    sv.fields[idx] = v;
                                    Ok(Value::Unit)
                                }
                                LeafOp::Mutate(f) => f(self, &mut sv.fields[idx]),
                            };
                        }
                        self.walk(&mut sv.fields[idx], rest, op, span)
                    }
                    Value::Enum(rc) => {
                        let Some(idx) = field_index(&rc.info.variants[rc.idx].fields, name) else {
                            let tmp = Value::Enum(rc.clone());
                            return Err(self.x010_field(*sp, &tmp, &id).into());
                        };
                        let ev = Rc::make_mut(rc);
                        if rest.is_empty() {
                            return match op {
                                LeafOp::Set(v) => {
                                    let info = ev.info.clone();
                                    let v = match &info.variants[ev.idx].fields[idx].ty {
                                        Some(t) => self.coerce(v, t, &format!("الحقل «{}» بـ«{}»", name, info.name), span)?,
                                        None => v,
                                    };
                                    ev.payload[idx] = v;
                                    Ok(Value::Unit)
                                }
                                LeafOp::Mutate(f) => f(self, &mut ev.payload[idx]),
                            };
                        }
                        self.walk(&mut ev.payload[idx], rest, op, span)
                    }
                    other => {
                        let tmp = other.clone();
                        Err(self.x010_field(*sp, &tmp, &id).into())
                    }
                }
            }
            Step::Index(iv, sp) => match cur {
                Value::List(rc) => {
                    let i = self.int_index(iv, *sp)?;
                    let len = rc.len();
                    let Some(k) = norm_index(i, len) else {
                        return Err(self.x005(*sp, i, len, "القائمة").into());
                    };
                    let l = Rc::make_mut(rc);
                    if rest.is_empty() {
                        return match op {
                            LeafOp::Set(v) => {
                                l[k] = v;
                                Ok(Value::Unit)
                            }
                            LeafOp::Mutate(f) => f(self, &mut l[k]),
                        };
                    }
                    self.walk(&mut l[k], rest, op, span)
                }
                Value::Dict(rc) => {
                    let Some(key) = Key::from_value(iv) else {
                        return Err(self.x002_key(*sp, iv).into());
                    };
                    let d = Rc::make_mut(rc);
                    if rest.is_empty() {
                        if let LeafOp::Set(v) = op {
                            d.insert(key, v);
                            return Ok(Value::Unit);
                        }
                        return match (d.get_mut(&key), op) {
                            (Some(x), LeafOp::Mutate(f)) => f(self, x),
                            _ => Err(self.x006(*sp, iv).into()),
                        };
                    }
                    match d.get_mut(&key) {
                        Some(x) => self.walk(x, rest, op, span),
                        None => Err(self.x006(*sp, iv).into()),
                    }
                }
                Value::Str(_) => Err(self.x002_str_assign(*sp).into()),
                other => Err(self.x002_index_target(*sp, other).into()),
            },
        }
    }
}
