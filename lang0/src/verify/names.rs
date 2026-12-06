//! ONE name resolver for the prover, mirroring the lookup order of the running program (`Interp::lookup`): for the written
//! name and then for its `ال` variant, in this order: a local of the function being modelled, the globals of the file
//! (functions, variables, types, variants, anything an `استخدم` brings), the built-in variants, the built-in functions, the
//! built-in modules. The prover understands exactly three outcomes: a local it models, a user function that nothing else
//! could be bound to, and the built-ins `مطلق` and `قل`. EVERYTHING else is `Blocked` («تعذّر التحقق»): a name that a global,
//! an import, a type or a built-in could also mean must never be read as the thing the proof is about.

use std::collections::{HashMap, HashSet};

use crate::ast::*;
use crate::interp::al_alternatives;
use crate::stdlib::NameMap;
use crate::value::{fold_name, BuiltinFn};

pub enum Res<'a> {
    /// Index into the state's variables.
    Local(usize),
    /// The one top-level function of this name, with nothing else bound to the name.
    User(&'a FnDef),
    /// A built-in function of the running program (`مطلق`, `قل`, ...).
    Builtin(&'static str),
    /// Something the prover cannot model could be (or is) bound to the name.
    Blocked,
    /// A top-level `ثابت NAME = <integer literal>`, the only thing bound to the name: the prover uses its value.
    Const(i64),
    /// Nothing is bound to the name at all.
    Missing,
}

/// What `استخدم` can bring into scope.
#[derive(Default)]
struct Imports {
    /// A file import (or anything unknown): it can bind ANY name.
    opaque: bool,
    names: HashSet<String>,
}

impl Imports {
    fn may_bind(&self, name: &str) -> bool {
        self.opaque || self.names.contains(name) || self.names.iter().any(|n| fold_name(n) == fold_name(name))
    }
}

pub struct Globals<'a> {
    fns: HashMap<String, Vec<&'a FnDef>>,
    /// Names bound at the top level by anything that is not a function definition (variables, assignments, types, variants).
    other: HashSet<String>,
    /// Top-level constants with an integer literal value (`ثابت رسوم = 2`), bound once and never assigned.
    consts: HashMap<String, i64>,
    imports: Imports,
    builtins: NameMap<&'static BuiltinFn>,
    modules: HashSet<String>,
}

/// Variants the language itself defines (`نجاح`, `فشل`, `بعض`, `لا_شيء`) and the error type.
const BUILTIN_BINDINGS: &[&str] = &[w!(kw.success), w!(kw.fail), w!(variant.some), w!(variant.none), w!(type.error)];

impl<'a> Globals<'a> {
    pub fn scan(prog: &'a Program) -> Self {
        let mut g = Globals {
            fns: HashMap::new(),
            other: BUILTIN_BINDINGS.iter().map(|s| s.to_string()).collect(),
            consts: HashMap::new(),
            imports: Imports::default(),
            builtins: crate::stdlib::register_globals(),
            modules: crate::stdlib::native_modules().keys().cloned().collect(),
        };
        let natives = crate::stdlib::native_modules();
        for s in &prog.stmts {
            match &s.kind {
                StmtKind::Fn(d) => g.fns.entry(d.name.name.clone()).or_default().push(d),
                StmtKind::Bind { mutable: false, name, value, .. } if int_literal(value).is_some() && !g.consts.contains_key(&name.name) => {
                    g.consts.insert(name.name.clone(), int_literal(value).unwrap_or(0));
                }
                StmtKind::Bind { name, .. } => {
                    g.other.insert(name.name.clone());
                }
                StmtKind::Type(t) => {
                    g.other.insert(t.name.name.clone());
                }
                StmtKind::Enum(e) => {
                    g.other.insert(e.name.name.clone());
                    for v in &e.variants {
                        g.other.insert(v.name.name.clone());
                    }
                }
                StmtKind::Use { path } => g.add_import(path, &natives),
                _ => {}
            }
            g.collect_assigned(s);
        }
        g
    }

    /// Top-level assignments (also inside top-level blocks) rebind a global name; assignments inside functions cannot (X007).
    fn collect_assigned(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Assign { target, .. } => {
                if let Some(n) = root_name(target) {
                    self.other.insert(n);
                }
            }
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    b.iter().for_each(|x| self.collect_assigned(x));
                }
                if let Some(b) = else_block {
                    b.iter().for_each(|x| self.collect_assigned(x));
                }
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } | StmtKind::Test { body, .. } => body.iter().for_each(|x| self.collect_assigned(x)),
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    a.body.iter().for_each(|x| self.collect_assigned(x));
                }
            }
            _ => {}
        }
    }

    fn add_import(&mut self, path: &[Ident], natives: &crate::smap::SMap<crate::value::Value>) {
        let [only] = path else {
            self.imports.opaque = true;
            return;
        };
        let want = fold_name(&only.name);
        if let Some((k, crate::value::Value::Module(m))) = natives.iter().find(|(k, _)| fold_name(k) == want) {
            self.imports.names.insert(k.clone());
            self.imports.names.extend(m.members.keys().cloned());
        }
        if let Some(pm) = crate::pylib::registry().module(&only.name) {
            self.imports.names.extend(pm.member_names());
            self.imports.names.extend(pm.names.iter().cloned());
        } else if !natives.keys().any(|k| fold_name(k) == want) {
            self.imports.opaque = true; // a NAME.l0 file: its names are unknown
        }
        self.imports.names.insert(only.name.clone());
    }

    /// The global part of the lookup for ONE spelling of a name (`None` = this spelling is bound to nothing global).
    fn global(&self, c: &str) -> Option<Res<'a>> {
        let user = self.fns.get(c).map_or(0, |v| v.len());
        let other = self.other.contains(c);
        let imported = self.imports.may_bind(c);
        let konst = self.consts.get(c).copied();
        if user > 0 || other || imported || konst.is_some() {
            return Some(match (user, other, imported, konst) {
                (1, false, false, None) => Res::User(self.fns[c][0]),
                (0, false, false, Some(n)) => Res::Const(n),
                _ => Res::Blocked,
            });
        }
        if let Some(b) = self.builtins.get(c) {
            return Some(Res::Builtin(b.name));
        }
        if self.modules.contains(c) {
            return Some(Res::Blocked);
        }
        None
    }

    /// The full lookup: locals first for each spelling, then the globals of that spelling.
    pub fn resolve(&self, locals: &[&str], name: &str) -> Res<'a> {
        for c in std::iter::once(name.to_string()).chain(al_alternatives(name)) {
            if let Some(i) = locals.iter().rposition(|l| *l == c) {
                return Res::Local(i);
            }
            if let Some(r) = self.global(&c) {
                return r;
            }
        }
        Res::Missing
    }
}

/// `5` or `-5`: the value of an integer literal, written plainly.
fn int_literal(e: &Expr) -> Option<i64> {
    match &e.kind {
        ExprKind::Int(n) => Some(*n),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => match expr.kind {
            ExprKind::Int(n) => n.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

fn root_name(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Name(id) => Some(id.name.clone()),
        ExprKind::Field { object, .. } | ExprKind::Index { object, .. } => root_name(object),
        ExprKind::Call { args, .. } => args.first().and_then(|a| root_name(&a.value)),
        _ => None,
    }
}
