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
//! The same walk checks the definitions written `و NAME = ...` after another one on a `ليكن` line (`multi.rs`): their `Bind`
//! starts at the name, and the name must not be visible there (P044).

use std::collections::HashSet;

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::interp::al_alternatives;

/// Rewrites the definitions in `stmts`. `known` = names already defined outside this piece (the interactive session).
pub(crate) fn resolve(stmts: &mut [Stmt], known: Vec<String>) -> Vec<Diagnostic> {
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
    let mut r = Resolver { names: known.clone(), top: known.into_iter().chain(top).collect(), errors: Vec::new(), near: Vec::new() };
    r.run(stmts);
    r.errors
}

/// The new names written without a word that are almost a visible one, in a program already resolved: (name, the visible one).
pub(crate) fn near_names(stmts: &[Stmt]) -> Vec<(Ident, String)> {
    let mut stmts = stmts.to_vec();
    let mut top = Vec::new();
    declared(&stmts, &mut top);
    let mut r = Resolver { names: Vec::new(), top: top.into_iter().collect(), errors: Vec::new(), near: Vec::new() };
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

struct Resolver {
    /// Visible names, innermost last; a block truncates back to its start.
    names: Vec<String>,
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

    fn block(&mut self, stmts: &mut [Stmt]) {
        let start = self.names.len();
        for s in stmts.iter_mut() {
            self.stmt(s);
        }
        self.names.truncate(start);
    }

    fn stmt(&mut self, s: &mut Stmt) {
        let span = s.span;
        match &mut s.kind {
            StmtKind::Bind { name, .. } => {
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
                }
                self.names.push(name.name.clone());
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
                let value = value.clone();
                s.kind = StmtKind::Bind { mutable: true, name, ty: None, value };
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
                let start = self.names.len();
                self.names.push(var.name.clone());
                self.block(body);
                self.names.truncate(start);
            }
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    let start = self.names.len();
                    pattern_names(&a.pattern, &mut self.names);
                    self.block(&mut a.body);
                    self.names.truncate(start);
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
        let start = self.names.len();
        self.names.push(d.name.name.clone());
        self.names.extend(extra.iter().cloned());
        self.names.extend(d.params.iter().map(|p| p.name.name.clone()));
        let outer: Vec<String> = self.top.iter().cloned().collect();
        self.names.extend(outer);
        self.block(&mut d.body);
        self.names.truncate(start);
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
