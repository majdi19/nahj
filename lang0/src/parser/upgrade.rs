//! Programs written for نهج 0.1: where does the binding rule of 0.2 (`parser/binding.rs`) read them differently?
//!
//! With `Parser::upgrade` set the parser reads by the rule of 0.1 (an inner application takes no preposition, and the value
//! of a preposition is a whole arithmetic expression), and records the places where 0.2 differs, each with the byte range
//! to put in parentheses so that both readings agree (`نسّق --ترقية`, and the warning R006 of `lint.rs`). A place that 0.1
//! could not run (the outer head does not take that preposition, or has it already) is not recorded: there the line is
//! simply one that only 0.2 accepts. Where 0.2 widens an argument to a whole expression (a closed argument, or the last
//! argument of a sentence: `parser/binding.rs`) it reads the arithmetic after the value as 0.1 did, so nothing is recorded.

use super::*;
use std::collections::HashMap;

/// One place that 0.2 reads differently.
#[derive(Clone, Debug)]
pub struct Change {
    /// The bytes to wrap in parentheses.
    pub start: u32,
    pub end: u32,
    /// The preposition concerned, as written in the table.
    pub prep: &'static str,
    /// `Some(name)`: the inner application `name` takes the preposition. `None`: its value stops before the arithmetic
    /// that follows.
    pub head: Option<String>,
}

/// Off in the module of published pages, which warns about nothing: the hooks below are then empty.
pub(super) const DETECT: bool = !cfg!(all(target_arch = "wasm32", feature = "lawha"));

#[derive(Default)]
pub(super) struct Upgrade {
    /// token index of a preposition -> the outermost inner application that 0.2 gives it to
    pending: HashMap<usize, (u32, u32, String)>,
    pub(super) found: Vec<Change>,
}

impl<'s> Parser<'s> {
    /// Is the program read by the rule of 0.1?
    pub(super) fn old_rule(&self) -> bool {
        DETECT && self.upgrade.is_some()
    }

    /// After an application (or a bare name) in an inner position, which started at the token `i`: would 0.2 give it the
    /// preposition at the cursor?
    #[inline(never)]
    pub(super) fn note_inner(&mut self, e: &Expr, i: usize) {
        if !self.old_rule() {
            return;
        }
        let Some(k) = self.prep_here() else { return };
        let Tok::Ident(name) = &self.toks[i].tok else { return };
        // the filled prepositions of the application itself; a `التي` or `!` around it changes nothing here
        let args: &[Arg] = match &e.kind {
            ExprKind::Name(n) if n.name == *name => &[],
            ExprKind::Call { callee, args } if matches!(&callee.kind, ExprKind::Name(n) if n.name == *name) => args,
            _ => return,
        };
        if matches!(self.toks.get(i + 1).map(|t| &t.tok), Some(Tok::Kw(Kw::Has | Kw::Gives))) {
            return;
        }
        if self.inner_takes(name, i, args, k, 0) {
            let (start, end, name) = (self.toks[i].span.start, self.last.end, name.clone());
            let at = self.pos;
            if let Some(u) = &mut self.upgrade {
                // the outer application completes after the inner one: it replaces it
                u.pending.insert(at, (start, end, name));
            }
        }
    }

    /// The head `name` (written at the token `i`, with the arguments `args` so far) takes the preposition `k` at the cursor.
    #[inline(never)]
    pub(super) fn note_taken(&mut self, k: Kw, name: &str, i: usize, args: &[Arg]) {
        if !self.old_rule() {
            return;
        }
        let pos = self.pos;
        let prep = kw_name(k);
        let filled = args.iter().any(|a| a.name.as_ref().map_or(false, |x| x.name == prep));
        // 0.1 could not run a call that takes one preposition twice, so nothing in it can differ:
        // `عنصر 1 من أ + عنصر 1 من ب`
        if filled && name != wn!(lib.python.call) && !self.module_from(k, 0) && self.slots_of(name, i).is_some() {
            let from = self.toks[i].span.start;
            if let Some(u) = &mut self.upgrade {
                u.pending.remove(&pos);
                u.found.retain(|c| c.start < from);
            }
            return;
        }
        let Some((start, end, inner)) = self.upgrade.as_mut().and_then(|u| u.pending.remove(&pos)) else { return };
        // could 0.1 run it? An unknown head (a variable, a function of another file) may take anything.
        let possible = self.module_from(k, 0) || self.hidden(&crate::value::fold_name(name), i) || {
            let slots = self.slots_of(name, i).or_else(|| crate::stdlib::is_global(name).then_some(0));
            slots.map_or(true, |s| s & binding::bit(k) != 0)
        };
        if let (true, Some(u)) = (possible, &mut self.upgrade) {
            u.found.push(Change { start, end, prep, head: Some(inner) });
        }
    }

    /// The value of a preposition that started at the token `i`: 0.2 stops it before any arithmetic.
    #[inline(never)]
    pub(super) fn note_value(&mut self, v: &Expr, i: usize, k: Kw) {
        if !self.old_rule() {
            return;
        }
        let arith = |e: &Expr| matches!(&e.kind, ExprKind::Binary { op, .. } if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::IntDiv | BinOp::Mod | BinOp::Pow));
        let start = self.toks[i].span.start;
        let end = self.last.end;
        let differs = match &v.kind {
            _ if arith(v) => true,
            // `-a^2`: the sign is part of the value, the power is not
            ExprKind::Unary { op: UnaryOp::Neg, expr } => arith(expr) && !self.wrapped(expr.span.start, expr.span.end),
            _ => false,
        };
        // the whole value in parentheses is one atom
        if differs && !self.wrapped(start, end) {
            if let Some(u) = &mut self.upgrade {
                u.found.push(Change { start, end, prep: kw_name(k), head: None });
            }
        }
    }

    /// Are the bytes `start..end` one pair of parentheses and what is inside?
    fn wrapped(&self, start: u32, end: u32) -> bool {
        let from = self.toks.partition_point(|t| t.span.start < start);
        let at = self.toks[from..].iter().take_while(|t| t.span.start == start).position(|t| t.tok == Tok::LParen);
        let Some(open) = at.map(|k| from + k) else { return false };
        let mut depth = 0usize;
        for t in &self.toks[open..] {
            match t.tok {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return t.span.end == end;
                    }
                }
                _ => {}
            }
        }
        false
    }
}
