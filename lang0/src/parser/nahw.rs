//! Grammar as meaning: optional pieces, each behind its switch (`config::Nahw`, all off), each only a rewriting of the parser
//! into ordinary code that can be written by hand (spec: `قرارات/نحو-مواصفة.md`, `قرارات/قطع.md`). With a switch off nothing
//! here runs. With it on, a piece still stays off in a program that gives its words a meaning of its own.

use super::*;
use std::collections::HashSet;

/// Which pieces are live in this program (switch on, and its words are free).
#[derive(Clone, Copy, Default)]
pub(super) struct Live {
    pub hua: bool,
    pub after: bool,
}

/// Is the name bound anywhere, with or without the article?
pub(super) fn owns(bound: &HashSet<String>, name: &str) -> bool {
    let f = crate::value::fold_name(name);
    match f.strip_prefix("ال") {
        Some(rest) => bound.contains(&f) || bound.contains(rest),
        None => bound.contains(&f) || bound.contains(&format!("ال{f}")),
    }
}

pub(super) fn live(on: config::Nahw, bound: &HashSet<String>, opaque: bool) -> Live {
    let free = |words: &[&str]| !opaque && words.iter().all(|w| !owns(bound, w));
    Live {
        hua: on.huwa && free(&[wn!(ctx.is)]),
        after: on.baad && free(&[wn!(ctx.after_op)]),
    }
}

/// The names an expression certainly reads when it is evaluated (not inside a short function, not on a branch or a right side
/// that may be skipped): a cycle through these can only ever recurse for ever.
fn certain(e: &Expr, out: &mut Vec<String>) {
    match &e.kind {
        ExprKind::Name(n) => out.push(n.name.clone()),
        ExprKind::Str(parts) => parts.iter().for_each(|p| {
            if let StrPart::Expr(x) = p {
                certain(x, out)
            }
        }),
        ExprKind::List(items) => items.iter().for_each(|x| certain(x, out)),
        ExprKind::Dict(pairs) => pairs.iter().for_each(|(k, v)| {
            certain(k, out);
            certain(v, out)
        }),
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => certain(expr, out),
        ExprKind::Binary { op: BinOp::And | BinOp::Or, left, .. } => certain(left, out),
        ExprKind::Binary { left, right, .. } => {
            certain(left, out);
            certain(right, out)
        }
        ExprKind::Cond { cond, .. } => certain(cond, out),
        ExprKind::Call { callee, args } => {
            certain(callee, out);
            let fallback = matches!(&callee.kind, ExprKind::Name(n) if n.name == FALLBACK_FN);
            let take = if fallback { 1 } else { args.len() };
            args.iter().take(take).for_each(|a| certain(&a.value, out))
        }
        ExprKind::Field { object, .. } => certain(object, out),
        ExprKind::Index { object, index } => {
            certain(object, out);
            certain(index, out)
        }
        ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Lambda { .. } => {}
    }
}

impl<'s> Parser<'s> {
    /// `المجموع هو مجموع العلامات`: `عرّف المجموع` with the body `أرجع مجموع العلامات`.
    #[inline(never)]
    pub(super) fn parse_hua(&mut self) -> PResult<Stmt> {
        let name = self.expect_ident("اسم")?;
        self.bump(); // هو
        let value = self.parse_expr()?;
        let span = name.span.to(value.span);
        if self.block_depth > 0 {
            let d = Diagnostic::error("P033", span, concat!("«", w!(ctx.is), "» تُكتب في أول السطر فقط، ولا تصح داخل كتلة أو دالة."))
                .with_help(concat!("اكتب «", w!(kw.let), "» بدلها داخل الكتلة، أو انقل السطر إلى أول البرنامج."));
            return Err(self.error(d));
        }
        let taken = crate::words::GLOBAL_NAMES.iter().any(|g| lexer::normalize_ident(g) == name.name)
            || owns(&self.bound, &name.name)
            || self.live_defs.iter().any(|(n, _)| n.name == name.name);
        if taken {
            let d = Diagnostic::error("P038", name.span, format!("الاسم «{}» مستعمل أو مدمج، فلا يصلح لتعريف دائم.", name.name))
                .with_help("اختر اسمًا ليس له معنى آخر في البرنامج.");
            return Err(self.error(d));
        }
        self.live_defs.push((name.clone(), value.clone()));
        let ret = Stmt { kind: StmtKind::Return(Some(value)), span };
        let def = FnDef { public: false, mutating: false, name, params: vec![], ret: None, body: vec![ret], requires: vec![], ensures: vec![], span };
        Ok(Stmt { kind: StmtKind::Fn(def), span })
    }

    /// P032: the permanent definitions must not certainly need themselves. Names are followed as the interpreter looks them up:
    /// the written spelling first (a user's name or a built-in wins), then the other article form.
    pub(super) fn live_cycles(&mut self) {
        let defs = std::mem::take(&mut self.live_defs);
        let target = |m: &str| -> Option<usize> {
            if let Some(i) = defs.iter().position(|(n, _)| n.name == m) {
                return Some(i);
            }
            if self.bound.contains(&crate::value::fold_name(m)) || crate::words::GLOBAL_NAMES.iter().any(|g| lexer::normalize_ident(g) == m) {
                return None;
            }
            let alts = crate::interp::al_alternatives(m);
            defs.iter().position(|(n, _)| alts.contains(&n.name))
        };
        let edges: Vec<Vec<usize>> = defs
            .iter()
            .map(|(_, e)| {
                let mut v = Vec::new();
                certain(e, &mut v);
                v.iter().filter_map(|m| target(m)).collect()
            })
            .collect();
        // depth-first, iterative: `path` is the chain being followed
        let mut done = vec![false; defs.len()];
        let mut found = None;
        for start in 0..defs.len() {
            let mut path = vec![(start, 0usize)];
            while found.is_none() {
                let Some(&(at, k)) = path.last() else { break };
                if done[at] || k >= edges[at].len() {
                    done[at] = true;
                    path.pop();
                    continue;
                }
                path.last_mut().unwrap().1 += 1;
                let next = edges[at][k];
                if let Some(from) = path.iter().position(|p| p.0 == next) {
                    found = Some(path[from..].iter().map(|p| p.0).collect::<Vec<_>>());
                } else {
                    path.push((next, 0));
                }
            }
        }
        if let Some(cycle) = found {
            let mut chain: Vec<&str> = cycle.iter().map(|&i| defs[i].0.name.as_str()).collect();
            chain.push(chain[0]);
            let d = Diagnostic::error("P032", defs[cycle[0]].0.span, format!("تعريف دائري: {}.", chain.join(" ← ")))
                .with_help(concat!("تعريف «", w!(ctx.is), "» يُحسب في كل مرة، فلا يمكن أن يعتمد على نفسه."));
            self.errors.push(d);
        }
    }

    /// Is the value of this definition `بعد <operation>`?
    pub(super) fn after_here(&self) -> bool {
        self.live.after && self.ident_is(0, wn!(ctx.after_op)) && matches!(self.peek_at(1), Tok::Ident(_))
    }

    /// `ليكن ك = بعد أضف 5 إلى ق`: `ليكن ك = ق` then `أضف 5 إلى ك`.
    #[inline(never)]
    pub(super) fn parse_after(&mut self, start: Span, mutable: bool, name: Ident) -> PResult<Stmt> {
        let word = self.bump().span; // بعد
        let mut op = self.parse_expr()?;
        let help = concat!("اكتبها في سطرين هما ", w!(kw.let), " نسخة = الأصل، ثم العملية على «نسخة».");
        let bad = |what: &str, at: Span| Diagnostic::error("P037", at, what.to_string()).with_help(help);
        if !mutable {
            let d = bad(concat!("«", w!(ctx.after_op), "» تعطي نسخة قابلة للتعديل، فلا تصلح مع «", w!(kw.const), "»."), start);
            return Err(self.error(d));
        }
        let whole = op.span;
        let place = match &mut op.kind {
            ExprKind::Call { callee, args } => match &callee.kind {
                ExprKind::Name(f) => {
                    let f = f.name.as_str();
                    // which argument the operation changes: the preposition for the built-ins, the first one otherwise
                    let prep = match f {
                        _ if f == wn!(fn.append) => Some(Some(Kw::To)),
                        _ if f == wn!(fn.remove) => Some(Some(Kw::From)),
                        _ if f == wn!(fn.put) => Some(Some(Kw::In)),
                        _ if f == wn!(fn.sort) || f == wn!(fn.reverse) => Some(None),
                        _ if self.modifiers.contains(f) => Some(None),
                        _ => None,
                    };
                    prep.and_then(|p| args.iter().position(|a| a.name.as_ref().map(|n| n.name.as_str()) == p.map(kw_name))).map(|i| (i, args))
                }
                _ => None,
            },
            _ => None,
        };
        let Some((i, args)) = place else {
            let d = bad(concat!("بعد «", w!(ctx.after_op), "» اكتب عملية تعديل مثل ", w!(fn.append), "، ", w!(fn.remove), "، ", w!(fn.sort), "، ", w!(fn.reverse), "، ", w!(fn.put), "، ", w!(kw.or), " دالة «", w!(kw.modify), "»."), whole);
            return Err(self.error(d));
        };
        if !is_place(&args[i].value) {
            let d = bad("يجب أن يكون هدف التعديل متغيرًا أو حقلًا.", args[i].value.span);
            return Err(self.error(d));
        }
        let mut said = Vec::new();
        args.iter().enumerate().filter(|(j, _)| *j != i).for_each(|(_, a)| crate::interp::collect_names(&a.value, &mut said));
        let mine: HashSet<String> = [crate::value::fold_name(&name.name)].into_iter().collect();
        if said.iter().any(|n| owns(&mine, n)) {
            let d = bad("يذكر باقي العملية الاسم الجديد نفسه، فيلتبس المعنى.", whole);
            return Err(self.error(d));
        }
        let nsp = args[i].value.span;
        let source = std::mem::replace(&mut args[i].value, Expr { kind: ExprKind::Name(Ident { name: name.name.clone(), span: nsp }), span: nsp });
        let first = Stmt { span: start.to(source.span), kind: StmtKind::Bind { mutable, name, ty: None, value: source } };
        let second = Stmt { span: word.to(op.span), kind: StmtKind::Expr(op) };
        self.after.push((first.span.start, second));
        Ok(first)
    }
}

/// Puts the second statement of every `بعد` right after its first one, in whatever block it is.
pub(super) fn insert_after(block: &mut Block, after: &mut Vec<(u32, Stmt)>) {
    let mut i = 0;
    while i < block.len() && !after.is_empty() {
        match &mut block[i].kind {
            StmtKind::If { branches, else_block } => {
                branches.iter_mut().for_each(|(_, b)| insert_after(b, after));
                if let Some(b) = else_block {
                    insert_after(b, after);
                }
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } | StmtKind::Test { body, .. } => insert_after(body, after),
            StmtKind::Fn(d) => insert_after(&mut d.body, after),
            StmtKind::Type(t) => t.methods.iter_mut().for_each(|m| insert_after(&mut m.def.body, after)),
            StmtKind::Match { arms, .. } => arms.iter_mut().for_each(|a| insert_after(&mut a.body, after)),
            _ => {}
        }
        let start = block[i].span.start;
        if matches!(block[i].kind, StmtKind::Bind { .. }) {
            if let Some(k) = after.iter().position(|(s, _)| *s == start) {
                let (_, second) = after.remove(k);
                block.insert(i + 1, second);
                i += 1;
            }
        }
        i += 1;
    }
}
