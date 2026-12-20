//! The two directions between the grammar pieces and the ordinary code they stand for (`parser/nahw.rs`). Text rewrites, one at a
//! time, and each is kept only if the whole file still reads as the same tree with every switch on; so a rewrite that would change
//! anything is simply not made, and the line stays as the author wrote it.

use crate::ast::*;
use crate::config::{self, Nahw};
use crate::diag::Diagnostic;
use crate::span::FileId;

const FID: FileId = FileId(0);
const ALL: Nahw = Nahw { huwa: true, baad: true, hayy: false };

fn parse_all(src: &str) -> Result<Program, Vec<Diagnostic>> {
    config::set_nahw_here(Some(ALL));
    let r = crate::parser::parse_for_format(src, FID).map(|x| x.0);
    config::set_nahw_here(None);
    r
}

struct Text<'a> {
    src: &'a str,
    lines: Vec<&'a str>,
    starts: Vec<usize>,
}

impl<'a> Text<'a> {
    fn new(src: &'a str) -> Self {
        let lines: Vec<&str> = src.split('\n').collect();
        let mut at = 0;
        let starts = lines.iter().map(|l| {
            let s = at;
            at += l.len() + 1;
            s
        });
        let starts = starts.collect();
        Text { src, lines, starts }
    }
    fn line(&self, pos: u32) -> usize {
        self.starts.partition_point(|&s| s <= pos as usize) - 1
    }
    fn indent(&self, i: usize) -> usize {
        self.lines[i].len() - self.lines[i].trim_start_matches(' ').len()
    }
    fn at(&self, from: u32, to: u32) -> &'a str {
        &self.src[from as usize..(to as usize).max(from as usize)]
    }
    /// The first line after `i` that is not blank and not deeper than `indent`.
    fn block_end(&self, i: usize, indent: usize) -> usize {
        let mut j = i + 1;
        while j < self.lines.len() && (self.lines[j].trim().is_empty() || self.indent(j) > indent) {
            j += 1;
        }
        while j > i + 1 && self.lines[j - 1].trim().is_empty() {
            j -= 1;
        }
        j
    }
}

/// A rewrite: the lines `from..to` become `with`.
struct Edit {
    from: usize,
    to: usize,
    with: Vec<String>,
}

fn blocks<'p>(stmts: &'p [Stmt], depth: usize, f: &mut dyn FnMut(&'p [Stmt], usize, usize)) {
    for (i, s) in stmts.iter().enumerate() {
        f(stmts, i, depth);
        match &s.kind {
            StmtKind::If { branches, else_block } => {
                branches.iter().for_each(|(_, b)| blocks(b, depth + 1, f));
                if let Some(b) = else_block {
                    blocks(b, depth + 1, f);
                }
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } | StmtKind::Test { body, .. } => blocks(body, depth + 1, f),
            StmtKind::Fn(d) => blocks(&d.body, depth + 1, f),
            StmtKind::Type(t) => t.methods.iter().for_each(|m| blocks(&m.def.body, depth + 1, f)),
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| blocks(&a.body, depth + 1, f)),
            _ => {}
        }
    }
}

fn callee<'p>(e: &'p Expr) -> Option<(&'p str, &'p [Arg])> {
    let ExprKind::Call { callee, args } = &e.kind else { return None };
    let ExprKind::Name(n) = &callee.kind else { return None };
    Some((n.name.as_str(), args))
}

/// The rewrite of statement `i` of its block, towards the grammar form or towards the ordinary one.
fn edit_for(t: &Text, block: &[Stmt], i: usize, depth: usize, to_grammar: bool) -> Option<Edit> {
    let s = &block[i];
    let first = t.line(s.span.start);
    let ind = t.indent(first);
    let pad = " ".repeat(ind);
    let head = t.lines[first].trim();
    match &s.kind {
        StmtKind::Fn(d) if depth == 0 && d.params.is_empty() && !d.mutating && d.requires.is_empty() && d.ensures.is_empty() => {
            let [Stmt { kind: StmtKind::Return(Some(v)), .. }] = d.body.as_slice() else { return None };
            let name = t.at(d.name.span.start, d.name.span.end);
            let value = t.at(v.span.start, v.span.end);
            let written_as_function = head.split_whitespace().next().map_or(false, |w| crate::lexer::normalize_ident(w) == wn!(kw.define));
            if !to_grammar && !written_as_function {
                let rest = t.src[v.span.end as usize..].split('\n').next().unwrap_or("").trim_end();
                Some(Edit { from: first, to: first + 1, with: vec![format!("{} {name}{rest}", w!(kw.define)), format!("    {} {value}", w!(kw.return))] })
            } else if to_grammar && written_as_function {
                let end = t.block_end(first, ind);
                let plain = end == first + 2 && t.lines[first].trim() == format!("{} {name}", w!(kw.define)) && t.lines[first + 1].trim() == format!("{} {value}", w!(kw.return));
                plain.then(|| Edit { from: first, to: end, with: vec![format!("{name} {} {value}", w!(ctx.is))] })
            } else {
                None
            }
        }
        StmtKind::Bind { mutable: true, name, value, .. } => {
            let next = block.get(i + 1)?;
            let StmtKind::Expr(op) = &next.kind else { return None };
            let (_, args) = callee(op)?;
            let new = t.at(name.span.start, name.span.end);
            let source = t.at(value.span.start, value.span.end);
            let written = lexed_has(t.lines[first], wn!(ctx.after_op));
            let target = args.iter().find(|a| matches!(&a.value.kind, ExprKind::Name(n) if n.name == name.name))?;
            let second = t.line(next.span.start);
            if !to_grammar && written {
                // both statements come from the one line: `ليكن ك = بعد <op>`
                if second != first {
                    return None;
                }
                let (os, oe) = (op.span.start as usize, op.span.end as usize);
                let (ts, te) = (target.value.span.start as usize, target.value.span.end as usize);
                let call = format!("{}{new}{}", &t.src[os..ts], &t.src[te..oe]);
                let rest = t.src[oe..].split('\n').next().unwrap_or("").trim_end();
                Some(Edit { from: first, to: first + 1, with: vec![format!("{pad}{} {new} = {source}{rest}", w!(kw.let)), format!("{pad}{call}")] })
            } else if to_grammar && !written && second == first + 1 && t.lines[first].trim() == format!("{} {new} = {source}", w!(kw.let)) {
                let (os, oe) = (op.span.start as usize, op.span.end as usize);
                let (ts, te) = (target.value.span.start as usize, target.value.span.end as usize);
                if t.lines[second].trim() != &t.src[os..oe] {
                    return None;
                }
                let call = format!("{}{source}{}", &t.src[os..ts], &t.src[te..oe]);
                Some(Edit { from: first, to: first + 2, with: vec![format!("{pad}{} {new} = {} {call}", w!(kw.let), w!(ctx.after_op))] })
            } else {
                None
            }
        }
        _ => None,
    }
}

fn lexed_has(line: &str, word: &str) -> bool {
    line.split(|c: char| c.is_whitespace() || c == '(').any(|w| crate::lexer::normalize_ident(w) == word)
}

/// Rewrites every place that can be rewritten without changing the tree: to the grammar forms (`to_grammar`) or to ordinary code.
pub fn convert(src: &str, to_grammar: bool) -> Result<String, Vec<Diagnostic>> {
    let mut text = src.strip_prefix('\u{FEFF}').unwrap_or(src).replace('\r', "");
    let want = parse_all(&text)?;
    let mut refused: std::collections::HashSet<String> = std::collections::HashSet::new();
    loop {
        let prog = parse_all(&text)?;
        let t = Text::new(&text);
        // كل التعديلات المستقلة (مواضع أسطر لا تتداخل) من مرور واحد
        let mut found: Vec<(String, Edit)> = Vec::new();
        blocks(&prog.stmts, 0, &mut |block, i, depth| {
            let Some(e) = edit_for(&t, block, i, depth, to_grammar) else { return };
            let key = t.lines[e.from..e.to].join("\n");
            if refused.contains(&key) {
                return;
            }
            found.push((key, e));
        });
        found.sort_by_key(|(_, e)| e.from);
        let mut end = 0;
        found.retain(|(_, e)| {
            let ok = e.from >= end;
            if ok {
                end = e.to;
            }
            ok
        });
        if found.is_empty() {
            return Ok(text);
        }
        // دفعة واحدة مطبّقة من آخر الملف لأوله؛ عند الفشل نرجع إلى أول تعديل وحده
        if found.len() > 1 {
            let mut lines: Vec<String> = t.lines.iter().map(|l| l.to_string()).collect();
            for (_, e) in found.iter().rev() {
                lines.splice(e.from..e.to, e.with.iter().cloned());
            }
            let candidate = lines.join("\n");
            if let Ok(p) = parse_all(&candidate) {
                if crate::span::ignoring_spans(|| p == want) {
                    text = candidate;
                    continue;
                }
            }
        }
        let (key, e) = found.swap_remove(0);
        let mut lines: Vec<String> = t.lines[..e.from].iter().map(|l| l.to_string()).collect();
        lines.extend(e.with);
        lines.extend(t.lines[e.to..].iter().map(|l| l.to_string()));
        let candidate = lines.join("\n");
        match parse_all(&candidate) {
            Ok(p) if crate::span::ignoring_spans(|| p == want) => text = candidate,
            _ => {
                refused.insert(key);
            }
        }
    }
}
