//! `س = 5` without «ليكن» (قرارات/تعريف-بلا-كلمة.md): a plain-name assignment becomes a definition when no variable of that
//! name is visible at that line. ONE rule for every engine: it is done here on the tree, right after parsing, so the
//! interpreter, the VM, the converters and the prover only ever see an ordinary `Bind`.
//!
//! Visible = what `ليكن` sees there: the names of the enclosing blocks bound above, parameters, loop and pattern names,
//! fields inside a type's functions; inside a function also EVERY name the file defines at top level (so assigning one of
//! them from a function stays the X007 it is today, never a silent new local).
//!
//! A new name that is almost a visible one is still a new variable; `near_names` gives `lint.rs` its soft hint (R004).
//!
//! `ليكن X = ...` (or `اجعل`) where X is already declared in an ENCLOSING block of the same function (or of the same top-level
//! body) assigns to it, exactly as `X = ...` does (قرارات/13-ليكن-داخل-كتلة-يسند.md): inside a loop body it used to create a
//! new variable that died with the iteration, which is never what a program written in the style of Python means. A function
//! boundary still starts a fresh scope (a name that exists only outside the function is declared again), the same block
//! keeps its old reading, and a constant is never assigned (`ثابت` outside, `ليكن` inside declares a new variable as before). The name
//! has to be spelled exactly as the earlier one: `سطر` after `السطر` stays a name of its own, as it always was.
//!
//! The same walk checks the definitions written `و NAME = ...` after another one on a `ليكن` line (`multi.rs`): their `Bind`
//! starts at the name, and the name must not be visible there (P044).

use std::collections::HashSet;

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::interp::al_alternatives;

/// Rewrites the definitions in `stmts`. `known` = names already defined outside this piece (the interactive session).
pub(crate) fn resolve(stmts: &mut [Stmt], known: Vec<String>) -> Vec<Diagnostic> {
    resolve_with(stmts, known, true)
}

/// `assign_redeclared`: false for the formatter, which works on the text and must see every `ليكن` as written.
pub(crate) fn resolve_with(stmts: &mut [Stmt], known: Vec<String>, assign_redeclared: bool) -> Vec<Diagnostic> {
    let mut top = Vec::new();
    declared(stmts, &mut top);
    // what a function sees from outside: every top-level definition, including the implicit ones (a plain assignment
    // at the top level whose name nothing else declares there is one of them)
    for s in stmts.iter() {
        if let StmtKind::Assign { target, .. } = &s.kind {
            if let ExprKind::Name(id) = &target.kind {
                top.push(id.name.clone());
            }
        }
    }
    top.extend(stmts.iter().filter_map(|s| put_target(s).map(|id| id.name.clone())));
    let decls = known.iter().map(|k| Decl { name: k.clone(), level: 1, mutable: true }).collect();
    let mut r = Resolver { names: known.clone(), top: known.into_iter().chain(top).collect(), errors: Vec::new(), near: Vec::new(), decls, floor: 0, level: 0, assign: assign_redeclared };
    r.run(stmts);
    r.errors
}

/// The new names written without a word that are almost a visible one, in a program already resolved: (name, the visible one).
pub(crate) fn near_names(stmts: &[Stmt]) -> Vec<(Ident, String)> {
    let mut stmts = stmts.to_vec();
    let mut top = Vec::new();
    declared(&stmts, &mut top);
    let mut r = Resolver { names: Vec::new(), top: top.into_iter().collect(), errors: Vec::new(), near: Vec::new(), decls: Vec::new(), floor: 0, level: 0, assign: false };
    r.run(&mut stmts);
    r.near
}

impl Resolver {
    fn run(&mut self, stmts: &mut [Stmt]) {
        // functions, types and variants of the file can be named before their line
        for s in stmts.iter() {
            match &s.kind {
                StmtKind::Fn(d) => self.names.push(d.name.name.clone()),
                StmtKind::Type(t) => self.names.push(t.name.name.clone()),
                StmtKind::Enum(e) => {
                    self.names.push(e.name.name.clone());
                    self.names.extend(e.variants.iter().map(|v| v.name.name.clone()));
                }
                _ => {}
            }
        }
        self.block(stmts);
    }
}

/// experiment (exp/da3-assign): `ضع X في NAME` (no `عند`, NAME a plain name) is `NAME = X`: the name it writes into, and the value.
fn put_parts(s: &Stmt) -> Option<(&Ident, &Expr)> {
    let StmtKind::Expr(e) = &s.kind else { return None };
    let ExprKind::Call { callee, args } = &e.kind else { return None };
    let (ExprKind::Name(f), [value, target]) = (&callee.kind, args.as_slice()) else { return None };
    if f.name != w!(fn.put) || value.name.is_some() || target.name.as_ref().map(|n| n.name.as_str()) != Some(wn!(kw.in)) {
        return None;
    }
    match &target.value.kind {
        ExprKind::Name(id) => Some((id, &value.value)),
        _ => None,
    }
}

fn put_target(s: &Stmt) -> Option<&Ident> {
    put_parts(s).map(|(id, _)| id)
}

/// The names the top level of the file declares with a word (`ليكن`, `ثابت`, `عرّف`, `نوع`, `تعداد`).
fn declared(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match &s.kind {
            StmtKind::Bind { name, .. } => out.push(name.name.clone()),
            StmtKind::Fn(d) => out.push(d.name.name.clone()),
            StmtKind::Type(t) => out.push(t.name.name.clone()),
            StmtKind::Enum(e) => {
                out.push(e.name.name.clone());
                out.extend(e.variants.iter().map(|v| v.name.name.clone()));
            }
            _ => {}
        }
    }
}

/// A variable declared in the function being read (or the top-level body): its name, the depth of the block that declares it
/// (a parameter and a loop name count as the block of the body), and whether `ليكن` made it (a constant is never assigned).
struct Decl {
    name: String,
    level: usize,
    mutable: bool,
}

struct Resolver {
    /// Visible names, innermost last; a block truncates back to its start.
    names: Vec<String>,
    /// The variables of the function being read, innermost last (`decls[floor..]`); a block truncates back to its start.
    decls: Vec<Decl>,
    floor: usize,
    /// Depth of the block being read (the top-level body is 1).
    level: usize,
    /// Rewrite the `ليكن` of a name an enclosing block declared into an assignment.
    assign: bool,
    /// What every function body also sees.
    top: HashSet<String>,
    errors: Vec<Diagnostic>,
    near: Vec<(Ident, String)>,
}

impl Resolver {
    fn visible(&self, name: &str) -> bool {
        let alts = al_alternatives(name);
        let is = |n: &String| n == name || alts.contains(n);
        self.names.iter().any(is)
    }

    /// The nearest declaration of `name`, spelled exactly so, in the function being read. A `ليكن` that spells the name with or
    /// without the article differently from an earlier one (`سطر` after `السطر`) is a name of its own, as it always was.
    fn declared_here(&self, name: &str) -> Option<&Decl> {
        self.decls[self.floor..].iter().rev().find(|d| d.name == name)
    }

    fn declare(&mut self, name: &str, level: usize, mutable: bool) {
        self.decls.push(Decl { name: name.to_string(), level, mutable });
    }

    fn block(&mut self, stmts: &mut [Stmt]) {
        let (start, start_d) = (self.names.len(), self.decls.len());
        self.level += 1;
        for s in stmts.iter_mut() {
            self.stmt(s);
        }
        self.level -= 1;
        self.names.truncate(start);
        self.decls.truncate(start_d);
    }

    fn stmt(&mut self, s: &mut Stmt) {
        let span = s.span;
        match &mut s.kind {
            StmtKind::Bind { mutable, name, value, .. } => {
                // it starts at its name: written `و NAME = ...`, or (in a resolved program) without a word
                if span.start == name.span.start {
                    if self.visible(&name.name) {
                        let n = &name.name;
                        self.errors.push(
                            Diagnostic::error("P044", name.span, format!("الاسم «{n}» معرف من قبل، لذلك «{and} {n} = ...» هنا ملتبسة.", and = w!(kw.and)))
                                .with_help(format!("إذا قصدت المقارنة فاكتب «{and} {n} == ...»، وإذا قصدت تغيير قيمته فاكتب «{n} = ...» في سطر مستقل.", and = w!(kw.and))),
                        );
                    } else if let Some(near) = self.almost(&name.name) {
                        self.near.push((name.clone(), near));
                    }
                } else if self.assign && *mutable && self.declared_here(&name.name).map_or(false, |d| d.mutable && d.level < self.level) {
                    // `ليكن X = ...` where an enclosing block of this function declared X: it assigns
                    let target = Expr { kind: ExprKind::Name(name.clone()), span: name.span };
                    let value = value.clone();
                    s.kind = StmtKind::Assign { target, op: AssignOp::Set, value };
                    return;
                }
                self.names.push(name.name.clone());
                let (level, mutable) = (self.level, *mutable);
                let n = name.name.clone();
                self.declare(&n, level, mutable);
            }
            StmtKind::Assign { target, value, op: AssignOp::Set } => {
                let ExprKind::Name(id) = &target.kind else { return };
                // `س += 1`, `زد س` and `س = س + 1` read the variable first: never a definition
                let reads_first = matches!(&value.kind, ExprKind::Binary { left, .. } if matches!(&left.kind, ExprKind::Name(l) if l.name == id.name));
                if reads_first || self.visible(&id.name) {
                    return;
                }
                let name = id.clone();
                self.names.push(name.name.clone());
                let level = self.level;
                self.declare(&name.name, level, true);
                let value = value.clone();
                s.kind = StmtKind::Bind { mutable: true, name, ty: None, value };
                s.span = span;
            }
            StmtKind::Expr(_) => {
                // `ضع X في NAME` where nothing named NAME is visible defines it (otherwise it is decided when the program runs)
                let Some((id, value)) = put_parts(s).map(|(id, v)| (id.clone(), v.clone())) else { return };
                let reads_first = matches!(&value.kind, ExprKind::Binary { left, .. } if matches!(&left.kind, ExprKind::Name(l) if l.name == id.name));
                if reads_first || self.visible(&id.name) {
                    return;
                }
                self.names.push(id.name.clone());
                let level = self.level;
                self.declare(&id.name, level, true);
                s.kind = StmtKind::Bind { mutable: true, name: id, ty: None, value };
                s.span = span;
            }
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    self.block(b);
                }
                if let Some(b) = else_block {
                    self.block(b);
                }
            }
            StmtKind::While { body, .. } | StmtKind::Test { body, .. } => self.block(body),
            StmtKind::For { var, body, .. } => {
                let (start, start_d) = (self.names.len(), self.decls.len());
                self.names.push(var.name.clone());
                let level = self.level;
                self.declare(&var.name, level, true);
                self.block(body);
                self.names.truncate(start);
                self.decls.truncate(start_d);
            }
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    let (start, start_d) = (self.names.len(), self.decls.len());
                    pattern_names(&a.pattern, &mut self.names);
                    let level = self.level;
                    for n in self.names[start..].to_vec() {
                        self.declare(&n, level, true);
                    }
                    self.block(&mut a.body);
                    self.names.truncate(start);
                    self.decls.truncate(start_d);
                }
            }
            StmtKind::Fn(d) => self.function(d, &[]),
            StmtKind::Type(t) => {
                let mut fields: Vec<String> = t.fields.iter().map(|f| f.name.name.clone()).collect();
                fields.push("هذا".to_string());
                fields.extend(t.methods.iter().map(|m| m.def.name.name.clone()));
                for m in &mut t.methods {
                    self.function(&mut m.def, &fields);
                }
            }
            _ => {}
        }
    }

    fn function(&mut self, d: &mut FnDef, extra: &[String]) {
        let (start, start_d, floor) = (self.names.len(), self.decls.len(), self.floor);
        // a function starts a fresh scope: what the blocks around it declared is not declared in it
        self.floor = start_d;
        self.names.push(d.name.name.clone());
        self.names.extend(extra.iter().cloned());
        self.names.extend(d.params.iter().map(|p| p.name.name.clone()));
        // a parameter belongs to the block of the body: `ليكن` of it at the top of the body keeps its old reading
        let level = self.level + 1;
        for p in &d.params {
            self.declare(&p.name.name, level, true);
        }
        let outer: Vec<String> = self.top.iter().cloned().collect();
        self.names.extend(outer);
        self.block(&mut d.body);
        self.names.truncate(start);
        self.decls.truncate(start_d);
        self.floor = floor;
    }

    /// A visible name that `name` is probably a misspelling of.
    fn almost(&self, name: &str) -> Option<String> {
        let a = plain(name);
        let mut best: Option<(usize, &String)> = None;
        for other in &self.names {
            let b = plain(other);
            let d = crate::interp::edit_distance(&a, &b);
            // short names differ by one letter all the time (س، ص): only the same letters written another way count.
            // from 4 letters one slip counts, from 6 two. Numbered names (علامة1، علامة2) are never a slip
            let shorter = a.len().min(b.len());
            let limit = if shorter >= 6 { 2 } else if shorter >= 4 { 1 } else { 0 };
            if d <= limit && !numbered_apart(&a, &b) && best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, other));
            }
        }
        best.map(|(_, n)| n.clone())
    }
}

/// The letters of a name as a slip sees them: no `_`, and the hamza forms, `ة`/`ه` and `ى`/`ي` as one.
fn plain(name: &str) -> Vec<char> {
    name.chars()
        .filter(|c| *c != '_' && *c != 'ـ')
        .map(|c| match c {
            'أ' | 'إ' | 'آ' => 'ا',
            'ة' => 'ه',
            'ى' => 'ي',
            c => c,
        })
        .collect()
}

/// Both end in a number and the numbers differ (or only one has one).
fn numbered_apart(a: &[char], b: &[char]) -> bool {
    let digits = |s: &[char]| s.iter().filter(|c| c.is_numeric()).collect::<String>();
    digits(a) != digits(b)
}

fn pattern_names(p: &Pattern, out: &mut Vec<String>) {
    match p {
        Pattern::Name(id) => out.push(id.name.clone()),
        Pattern::Ctor { args: items, .. } | Pattern::List(items, _) => items.iter().for_each(|q| pattern_names(q, out)),
        _ => {}
    }
}
