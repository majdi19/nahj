//! Name folding (`قرارات/11-تدقيق-النحو-بالدليل.md`, «التشكيل وأشكال الحروف»): `أ إ آ ٱ` are `ا`, `ة` is `ه`, `ى` is `ي` when two
//! names are compared (the harakat are already gone in the lexer). The first spelling of a name in the file is its canonical
//! one: every other spelling of it is read as that one (so the engines, which compare exact names, need no change), and the
//! formatter writes the canonical one. Two DEFINITIONS in one scope that differ only that way are an error (P049): merging
//! two names without a word is a silent mistake. The words of the language are never touched (`ALL_WORDS_FOLDED`), so a
//! built-in word keeps its own other spellings as before (`علي` stays a name, never `على`). Texts and data are never folded.

use std::collections::HashMap;

use crate::config::Kw;
use crate::diag::Diagnostic;
use crate::span::Span;
use crate::token::{Tok, Token};
use crate::value::fold_name;

/// Folded spelling -> the canonical spelling of the file.
pub(crate) type Canon = HashMap<String, String>;

/// Is this name (any spelling) one of the language's words?
fn is_word(name: &str) -> bool {
    crate::words::ALL_WORDS_FOLDED.binary_search(&fold_name(name).as_str()).is_ok()
}

/// Read every spelling of a name in a piece of the program (a text part `{...}`) as the canonical one of the file.
pub(crate) fn apply(toks: &mut [Token], canon: &Canon) {
    if canon.is_empty() {
        return;
    }
    for t in toks.iter_mut() {
        if let Tok::Ident(n) = &mut t.tok {
            if let Some(c) = canon.get(&fold_name(n)) {
                if c != n && !is_word(n) {
                    *n = c.clone();
                }
            }
        }
    }
}

/// The canonical spellings of a whole program, the formatter's edits (span, canonical spelling), and the collisions.
/// `known`: names that an earlier piece (a line of the session) already has: their spellings come first.
pub(crate) fn fold_names(toks: &mut [Token], src: Option<&str>, known: &[String]) -> (Canon, Vec<(Span, String)>, Vec<Diagnostic>) {
    let mut canon = Canon::new();
    for k in known {
        if !is_word(k) {
            canon.entry(fold_name(k)).or_insert_with(|| k.clone());
        }
    }
    let errors = collisions(toks, src);
    let mut edits = vec![];
    let mut in_use = false;
    for t in toks.iter_mut() {
        match &mut t.tok {
            Tok::Kw(Kw::Use) => in_use = true,
            Tok::Newline | Tok::Eof => in_use = false,
            Tok::Ident(n) if !in_use && !is_word(n) => {
                let c = canon.entry(fold_name(n)).or_insert_with(|| n.clone());
                if c != n {
                    edits.push((t.span, c.clone()));
                    *n = c.clone();
                }
            }
            _ => {}
        }
    }
    (canon, edits, errors)
}

/// The places that write a name differently from an earlier place that sees the same name (warning R011): the span, and the earlier
/// spelling. A place sees another when that one is in the same function (`عرّف`/`عدّل`) or in one that holds it, the top level
/// included; two functions that each have a parameter of their own, spelled differently, stay silent (they are not one name).
/// Once per name. Words of the language, `استخدم` lines and texts are left out, as in `fold_names`.
pub(crate) fn variants(toks: &[Token]) -> Vec<(Span, String)> {
    // the scopes of the program: (parent, depth at which it ends), as `collisions` finds them
    let mut parents: Vec<usize> = vec![0];
    let mut stack: Vec<(usize, i32)> = vec![(0, -1)];
    let mut depth = 0i32;
    let mut header = false;
    let mut in_use = false;
    // folded spelling -> the occurrences so far: (written, scope)
    let mut seen: HashMap<String, Vec<(String, usize)>> = HashMap::new();
    let mut said: std::collections::HashSet<String> = Default::default();
    let mut out = vec![];
    for i in 0..toks.len() {
        match &toks[i].tok {
            Tok::Indent => depth += 1,
            Tok::Dedent => {
                depth -= 1;
                while stack.len() > 1 && depth <= stack.last().map_or(-1, |s| s.1) {
                    stack.pop();
                }
            }
            Tok::Newline if header => {
                header = false;
                if !matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Indent)) && stack.len() > 1 {
                    stack.pop();
                }
            }
            Tok::Kw(Kw::Use) => in_use = true,
            Tok::Kw(Kw::Define | Kw::Modify) => {
                // the name of the function belongs to the scope that holds it; its parameters and body, to the new one
                if let Some(Token { tok: Tok::Ident(n), span }) = toks.get(i + 1) {
                    visit(n, *span, stack.last().map_or(0, |s| s.0), &parents, &mut seen, &mut said, &mut out);
                }
                parents.push(stack.last().map_or(0, |s| s.0));
                stack.push((parents.len() - 1, depth));
                header = true;
            }
            Tok::Ident(n) if !in_use => {
                let skip_name = matches!(toks.get(i.wrapping_sub(1)).map(|t| &t.tok), Some(Tok::Kw(Kw::Define | Kw::Modify)));
                if !skip_name {
                    visit(n, toks[i].span, stack.last().map_or(0, |s| s.0), &parents, &mut seen, &mut said, &mut out);
                }
            }
            _ => {}
        }
        if matches!(toks[i].tok, Tok::Newline | Tok::Eof) {
            in_use = false;
        }
    }
    out
}

fn visit(n: &str, span: Span, scope: usize, parents: &[usize], seen: &mut HashMap<String, Vec<(String, usize)>>, said: &mut std::collections::HashSet<String>, out: &mut Vec<(Span, String)>) {
    if is_word(n) {
        return;
    }
    let key = fold_name(n);
    let list = seen.entry(key.clone()).or_default();
    let sees = |at: usize| {
        let mut s = scope;
        loop {
            if s == at {
                return true;
            }
            if s == 0 {
                return false;
            }
            s = parents[s];
        }
    };
    if !said.contains(&key) {
        if let Some((first, _)) = list.iter().find(|(w, at)| w != n && sees(*at)) {
            said.insert(key);
            out.push((span, first.clone()));
        }
    }
    list.push((n.to_string(), scope));
}

/// Two definitions of one scope whose spellings differ but fold equal. A scope is the top level or one `عرّف`/`عدّل` (its
/// parameters and its body); a definition is `ليكن`/`ثابت`, the variable of `لكل`, a function or a type name, a parameter.
fn collisions(toks: &[Token], src: Option<&str>) -> Vec<Diagnostic> {
    struct Scope {
        end_depth: i32,
        defs: HashMap<String, (String, Span)>,
    }
    let mut scopes = vec![Scope { end_depth: -1, defs: HashMap::new() }];
    let mut errors = vec![];
    let mut depth = 0i32;
    // the scope of a `عرّف` whose header line has not ended yet
    let mut header = false;
    let name_at = |j: usize| match toks.get(j) {
        Some(Token { tok: Tok::Ident(n), span }) => Some((n.as_str(), *span)),
        _ => None,
    };
    let mut define = |scopes: &mut Vec<Scope>, errors: &mut Vec<Diagnostic>, n: &str, span: Span| {
        if is_word(n) {
            return;
        }
        let Some(scope) = scopes.last_mut() else { return };
        match scope.defs.get(&fold_name(n)) {
            Some((first, at)) if first != n => {
                let line = src.map(|s| s.as_bytes()[..(at.start as usize).min(s.len())].iter().filter(|b| **b == b'\n').count() + 1);
                let where_ = line.map_or(String::new(), |l| format!(" في السطر {l}"));
                errors.push(
                    Diagnostic::error("P049", span, format!("«{n}» و«{first}»{where_} اسمان يُقرآن اسمًا واحدًا في نهج."))
                        .with_help("الهمزة (أ إ آ ا) والتاء المربوطة والهاء (ة ه) والألف المقصورة والياء (ى ي) تُعدّ حرفًا واحدًا في الأسماء، فيُقرأ الاسمان اسمًا واحدًا. اختر لأحدهما اسمًا آخر، أو اكتبهما بالإملاء نفسه."),
                );
            }
            Some(_) => {}
            None => {
                scope.defs.insert(fold_name(n), (n.to_string(), span));
            }
        }
    };
    for i in 0..toks.len() {
        match &toks[i].tok {
            Tok::Indent => depth += 1,
            Tok::Dedent => {
                depth -= 1;
                while scopes.len() > 1 && depth <= scopes.last().map_or(-1, |s| s.end_depth) {
                    scopes.pop();
                }
            }
            Tok::Newline if header => {
                header = false;
                if !matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Indent)) && scopes.len() > 1 {
                    scopes.pop();
                }
            }
            Tok::Kw(Kw::Let | Kw::Const | Kw::For) => {
                let mut j = i + 1;
                while let Some(t) = toks.get(j) {
                    match &t.tok {
                        Tok::Ident(n) => define(&mut scopes, &mut errors, n, t.span),
                        Tok::Kw(Kw::And) | Tok::Comma => {}
                        _ => break,
                    }
                    j += 1;
                }
            }
            Tok::Kw(Kw::Type) => {
                if let Some((n, sp)) = name_at(i + 1) {
                    define(&mut scopes, &mut errors, n, sp);
                }
            }
            Tok::Kw(Kw::Define | Kw::Modify) => {
                if let Some((n, sp)) = name_at(i + 1) {
                    define(&mut scopes, &mut errors, n, sp);
                }
                scopes.push(Scope { end_depth: depth, defs: HashMap::new() });
                header = true;
                let mut j = i + 2;
                while let Some(t) = toks.get(j) {
                    if matches!(t.tok, Tok::Newline | Tok::Eof) {
                        break;
                    }
                    if let Tok::Ident(n) = &t.tok {
                        let after = &toks[j - 1].tok;
                        if j == i + 2 || matches!(after, Tok::Comma | Tok::LParen | Tok::Kw(Kw::In | Kw::From | Kw::To | Kw::With | Kw::On | Kw::At | Kw::About)) {
                            define(&mut scopes, &mut errors, n, t.span);
                        }
                    }
                    j += 1;
                }
            }
            _ => {}
        }
    }
    errors
}
