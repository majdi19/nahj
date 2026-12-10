//! Arithmetic in words (قرارات/الحساب-بالكلمات.md). Every form stands beside the symbols, none replaces them:
//!   - `يساوي` where a definition or an assignment has `=` (`ليكن س يساوي 5`, `س يساوي س + 1`);
//!   - `أس`, `زائد`, `ناقص`, `ضرب`, `تقسيم` between two values;
//!   - numbers in words (`خمسة`, `خمسة وعشرون`, `ثلاثمئة وخمسة عشر`).
//! All of it is rewritten or read in the front end, so no engine knows these forms. A name the program defines wins over an
//! operator word (in the whole file) and over a number word (from its first definition on, with the warning R005 of `lint.rs`);
//! only a module may not take a number word (P046), because the file that imports it is read alone.

use super::*;
use std::collections::HashSet;

/// The place of an operator word in `Math::on`.
fn operator_index(w: &str) -> Option<usize> {
    match w {
        wp!(ctx.pow) => Some(0),
        wp!(ctx.plus) => Some(1),
        wp!(ctx.minus) => Some(2),
        wp!(ctx.mul) => Some(3),
        wp!(ctx.div) => Some(4),
        _ => None,
    }
}

/// Which operator words a program may use: those it does not define itself.
#[derive(Clone, Default)]
pub(super) struct Math {
    /// `false` for a parser that must not read any word as an operator.
    pub on: [bool; 5],
    /// The names that are not numbers: (name as written, the byte it is a name from).
    pub own: std::rc::Rc<Vec<(String, u32)>>,
}

/// What the front end does before parsing: the operator words the program leaves free (a name it defines, or a name the
/// session already has, wins), then the numbers written in words (and P045).
pub(super) fn front(toks: &mut Vec<Token>, known: &[String]) -> (Math, Vec<Diagnostic>) {
    let defined = defined_at(toks);
    let mut on = [true; 5];
    let mut take = |n: &str| {
        // the folded form of an operator word (`اس`) is one of its accepted spellings
        if let Some(k) = operator_index(&crate::value::fold_name(n)) {
            on[k] = false;
        }
    };
    for &i in &defined {
        if let Some(Tok::Ident(n)) = tk(toks, i) {
            take(n);
        }
    }
    for n in known {
        take(n);
    }
    let mut own: Vec<(String, u32)> = taken_at(toks, &defined).into_iter().map(|(w, span)| (w.to_string(), span.start)).collect();
    own.extend(known.iter().map(|n| (n.clone(), 0)));
    let mut errors = vec![];
    read_numbers(toks, &own, &mut errors);
    (Math { on, own: std::rc::Rc::new(own) }, errors)
}

// ------------------------------------------------------------------------------------------------ «يساوي» as «=»

fn tk(toks: &[Token], i: usize) -> Option<&Tok> {
    toks.get(i).map(|t| &t.tok)
}

/// Makes the token at `i` a `=`.
pub(super) fn assign(toks: &mut [Token], i: usize) {
    if let Some(t) = toks.get_mut(i) {
        t.tok = Tok::Assign;
    }
}

fn is_ident(toks: &[Token], i: usize) -> bool {
    matches!(tk(toks, i), Some(Tok::Ident(_)))
}

fn is_equals(toks: &[Token], i: usize) -> bool {
    matches!(tk(toks, i), Some(Tok::Kw(Kw::Equals)))
}

/// Is the statement that starts at `at` written `TARGET يساوي ...`? The index of the `يساوي`. A target is names only
/// (`س`, `علامة الطالب`, `أ و ب`), so a comparison anywhere else keeps its meaning.
pub(super) fn target_equals(toks: &[Token], at: usize) -> Option<usize> {
    if !is_ident(toks, at) {
        return None;
    }
    let mut i = at + 1;
    if matches!(tk(toks, i), Some(Tok::Kw(Kw::And))) {
        while matches!(tk(toks, i), Some(Tok::Kw(Kw::And))) && is_ident(toks, i + 1) {
            i += 2;
        }
    } else {
        while is_ident(toks, i) {
            i += 1;
        }
        // `يضمن النتيجة يساوي 5` is a clause with a comparison, not an assignment
        if i > at + 1 && matches!(tk(toks, at), Some(Tok::Ident(w)) if matches!(w.as_str(), wp!(ctx.requires) | wp!(ctx.ensures) | wp!(ctx.decreases))) {
            return None;
        }
    }
    is_equals(toks, i).then_some(i)
}

/// Rewrites `يساوي` to `=` where it defines or assigns: at the start of a line, after `ليكن` / `ثابت`, before the default
/// value of a parameter, and before the next definition of a `ليكن` line. Inside the lines of a vertical list or dictionary
/// it stays a comparison.
pub(crate) fn resolve_equals(toks: &mut [Token]) {
    // (the next definitions of a `ليكن` line, resolved after the rest: they need to know the program's names)
    let mut more: Vec<usize> = vec![];
    // one bit per open indented block, the innermost lowest: are its lines items? (the parser stops at 64 levels)
    let mut literal = 0u64;
    let mut i = 0;
    while i < toks.len() {
        match toks[i].tok {
            Tok::Indent => {
                // `قائمة` / `قاموس` alone at the end of a line: the indented lines are its items
                let opens = i >= 2 && matches!(toks[i - 1].tok, Tok::Newline) && matches!(toks[i - 2].tok, Tok::Kw(Kw::List | Kw::Dict));
                literal = literal << 1 | u64::from(opens);
            }
            Tok::Dedent => {
                literal >>= 1;
            }
            _ => {}
        }
        let starts = i == 0 || matches!(toks[i - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent);
        if starts && literal & 1 == 0 {
            match toks[i].tok {
                Tok::Ident(_) => {
                    if let Some(at) = target_equals(toks, i) {
                        assign(toks, at);
                    }
                }
                Tok::Kw(Kw::Define | Kw::Modify) => {
                    let mut j = i + 1;
                    while j < toks.len() && !matches!(toks[j].tok, Tok::Newline | Tok::Eof) {
                        if is_equals(toks, j) && j >= 2 && is_ident(toks, j - 1) && (matches!(toks[j - 2].tok, Tok::Comma) || matches!(toks[j - 2].tok, Tok::Kw(k) if is_prep(k))) {
                            assign(toks, j);
                        }
                        j += 1;
                    }
                }
                _ => {}
            }
        }
        if matches!(toks[i].tok, Tok::Kw(Kw::Let | Kw::Const)) {
            let mut j = i + 1;
            while is_ident(toks, j) && matches!(tk(toks, j + 1), Some(Tok::Kw(Kw::And))) && is_ident(toks, j + 2) {
                j += 2;
            }
            if is_ident(toks, j) && is_equals(toks, j + 1) {
                assign(toks, j + 1);
            }
            if matches!(toks[i].tok, Tok::Kw(Kw::Let)) {
                let mut parens = 0usize;
                let mut conditions = 0usize;
                let mut k = j + 1;
                while k < toks.len() {
                    match toks[k].tok {
                        Tok::LParen | Tok::LBracket | Tok::LBrace => parens += 1,
                        Tok::RParen | Tok::RBracket | Tok::RBrace => parens = parens.saturating_sub(1),
                        Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Eof => break,
                        Tok::Kw(Kw::If) => conditions += 1,
                        Tok::Kw(Kw::Else) => conditions = conditions.saturating_sub(1),
                        Tok::Kw(Kw::And) if parens == 0 && conditions == 0 && is_ident(toks, k + 1) && is_equals(toks, k + 2) => more.push(k + 1),
                        _ => {}
                    }
                    k += 1;
                }
            }
        }
        i += 1;
    }
    // `ليكن س يساوي 1 و ص يساوي 2`: a definition only for a name the program defines nowhere else; otherwise `و` and `يساوي`
    // keep their old meaning (`ليكن صالح = موجود و العدد يساوي 2`).
    if !more.is_empty() {
        let names = user_names(toks, &defined_at(toks));
        for at in more {
            let Some(Tok::Ident(n)) = tk(toks, at) else { continue };
            if !names.contains(&crate::value::fold_name(n)) {
                assign(toks, at + 1);
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ the program's names

/// The tokens that define a name: variables, constants, loop variables, functions and their parameters, types, their fields
/// and variants, pattern names, modules. Unlike `bound_names` it does not count the names a line only uses.
fn defined_at(toks: &[Token]) -> Vec<usize> {
    let mut at = Vec::new();
    // (a position that holds no name may be listed: every reader looks at names only)
    let mut add = |i: usize| at.push(i);
    let line_start = |i: usize| i == 0 || matches!(toks[i - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent);
    for i in 0..toks.len() {
        match &toks[i].tok {
            Tok::Kw(Kw::Let | Kw::Const) => {
                add(i + 1);
                let mut j = i + 1;
                while matches!(tk(toks, j + 1), Some(Tok::Kw(Kw::And))) && is_ident(toks, j + 2) && !matches!(tk(toks, i + 2), Some(Tok::Assign)) {
                    j += 2;
                    add(j);
                }
            }
            Tok::Kw(Kw::For | Kw::Use) => add(i + 1),
            Tok::Kw(Kw::Gives) | Tok::Assign if i > 0 => add(i - 1),
            Tok::Kw(Kw::And) if multi::in_target_list(toks, i) => add(i - 1),
            Tok::Kw(Kw::Define | Kw::Modify) => {
                add(i + 1);
                add(i + 2);
                let mut j = i + 2;
                while j < toks.len() && !matches!(toks[j].tok, Tok::Newline | Tok::Eof) {
                    if matches!(toks[j].tok, Tok::Comma | Tok::LParen) || matches!(toks[j].tok, Tok::Kw(k) if is_prep(k)) {
                        add(j + 1);
                    }
                    j += 1;
                }
            }
            Tok::Kw(Kw::Type) => {
                // the header line, and the indented lines under it
                let (mut j, mut indented) = (i + 1, false);
                while j < toks.len() {
                    match toks[j].tok {
                        Tok::Ident(_) => add(j),
                        Tok::Indent => indented = true,
                        Tok::Newline if !indented && !matches!(tk(toks, j + 1), Some(Tok::Indent)) => break,
                        Tok::Newline | Tok::Comma | Tok::Kw(Kw::And | Kw::Or | Kw::Has | Kw::Either | Kw::From) => {}
                        _ => break,
                    }
                    j += 1;
                }
            }
            Tok::Kw(Kw::Case) => {
                // `حالة نجاح ق`, `حالة دائرة ر`: the names after the first word of the pattern; one word alone is a variant
                // or a literal
                let mut j = i + 2;
                while j < toks.len() && !matches!(toks[j].tok, Tok::Newline | Tok::Eof) {
                    // `حالة خمسة عشر` is one literal, not a name
                    if !matches!(tk(toks, j - 1), Some(Tok::Ident(w)) if number_word(w.strip_prefix('و').unwrap_or(w)).is_some()) {
                        add(j);
                    }
                    j += 1;
                }
            }
            Tok::Ident(_) if line_start(i) && matches!(tk(toks, i + 1), Some(Tok::Ident(w)) if w == wn!(ctx.is)) => add(i),
            _ => {}
        }
    }
    at
}

/// The names a program defines, folded.
fn user_names(toks: &[Token], defined: &[usize]) -> HashSet<String> {
    let mut names = HashSet::new();
    for &i in defined {
        if let Some(Tok::Ident(n)) = tk(toks, i) {
            names.insert(crate::value::fold_name(n));
        }
    }
    names
}

// ------------------------------------------------------------------------------------------------ numbers in words

/// The value of a number word and the place it fills: thousand 0, hundreds 1, units 2, tens 3 (`عشرة` too), `صفر` 4, and 5
/// for `أحد` / `اثنا`, which only stand before `عشر`. The words are grouped by value in `NUMBER_WORDS`.
fn number_word(w: &str) -> Option<(i64, u8)> {
    let mut g = 0i64;
    for x in crate::words::NUMBER_WORDS.split(' ') {
        if x == w {
            return Some(number_of(g));
        }
        g += i64::from(x == ",");
    }
    None
}

fn number_of(g: i64) -> (i64, u8) {
    match g {
        0 => (0, 4),
        1..=9 => (g, 2),
        10 => (10, 3),
        11 | 12 => (g - 10, 5),
        13..=20 => ((g - 11) * 10, 3),
        21..=29 => ((g - 20) * 100, 1),
        _ => (1000, 0),
    }
}

/// The number words a program takes as names of its own: each with the span of its first definition.
pub(crate) fn taken(toks: &[Token]) -> Vec<(&str, Span)> {
    taken_at(toks, &defined_at(toks))
}

fn taken_at<'t>(toks: &'t [Token], defined: &[usize]) -> Vec<(&'t str, Span)> {
    // in source order (kept by hand: a sort would add kilobytes to the web builds)
    let mut out: Vec<(&str, Span)> = vec![];
    for &i in defined {
        let Some(&Token { tok: Tok::Ident(ref w), span }) = toks.get(i) else { continue };
        if number_word(w).is_none() || !creates(toks, i) {
            continue;
        }
        let k = out.iter().position(|e| e.1.start > span.start).unwrap_or(out.len());
        if !out[..k].iter().any(|e| e.0 == &w[..]) {
            out.retain(|e| e.0 != &w[..]);
            out.insert(k, (w, span));
        }
    }
    out
}

/// `defined_at` also lists some words that are only read: one compared with `=` in a condition, and one in a pattern that is
/// not the name after the variant (`حالة 1 ...`). Those stay numbers.
fn creates(toks: &[Token], i: usize) -> bool {
    let mut j = i;
    while j > 0 && !matches!(toks[j - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent) {
        j -= 1;
        match toks[j].tok {
            Tok::Kw(Kw::If | Kw::While) => return !matches!(tk(toks, i + 1), Some(Tok::Assign)),
            Tok::Kw(Kw::Case) => {
                let variant = match tk(toks, j + 1) {
                    Some(Tok::Ident(head)) => number_word(head).is_none(),
                    Some(Tok::Kw(Kw::Success | Kw::Fail)) => true,
                    _ => false,
                };
                return variant && i == j + 2;
            }
            _ => {}
        }
    }
    true
}

/// A module may not take a number word (P046): the file that imports it is read alone and would read a number there.
pub(super) fn module_errors(src: &str, file: crate::span::FileId) -> Vec<Diagnostic> {
    let Ok(toks) = crate::lexer::lex(src, file) else { return vec![] };
    taken(&toks)
        .into_iter()
        .map(|(w, span)| {
            let other = format!("{w}_");
            Diagnostic::error("P046", span, format!("«{w}» كلمة عدد، فلا تصلح اسمًا."))
                .with_help(format!("اختر اسمًا آخر، مثل «{other}»."))
                .with_suggestion(other)
        })
        .collect()
}

/// A part of a number as written: its value, the places it fills and the token after it.
struct Piece {
    value: i64,
    first: u8,
    last: u8,
    end: usize,
}

/// The word of token `i` as a number word, unless it is a name there (`own`). `glued`: it must start with `و`.
fn part_at(toks: &[Token], i: usize, glued: bool, own: &[(String, u32)]) -> Option<(i64, u8)> {
    let Some(&Token { tok: Tok::Ident(ref w), span }) = toks.get(i) else { return None };
    if own.iter().any(|(n, from)| span.start >= *from && n.as_str() == &w[..]) {
        return None;
    }
    number_word(if glued { w.strip_prefix('و')? } else { w })
}

/// The piece that starts at token `i`: a word, or a unit with `عشر` after it (11..19).
fn piece_at(toks: &[Token], i: usize, glued: bool, own: &[(String, u32)]) -> Option<Piece> {
    let (value, place) = part_at(toks, i, glued, own)?;
    if (place == 2 && value >= 3 || place == 5) && part_at(toks, i + 1, false, own) == Some((10, 3)) {
        return Some(Piece { value: 10 + value, first: 2, last: 3, end: i + 2 });
    }
    (place != 5).then_some(Piece { value, first: place, last: place, end: i + 1 })
}

/// Reads the numbers written in words into integer tokens (`ثلاثمئة وخمسة وعشرون` is one). A part joins the number before it
/// when its `و` is glued to it (a `و` with a space after it stays the logical «و»). The order is: thousand, hundreds, units,
/// tens; anything else is P045.
pub(super) fn read_numbers(toks: &mut Vec<Token>, own: &[(String, u32)], errors: &mut Vec<Diagnostic>) {
    let (mut w, mut i) = (0, 0);
    while i < toks.len() {
        if let Some(head) = piece_at(toks, i, false, own) {
            let (mut value, mut last, mut end) = (head.value, head.last, head.end);
            let mut bad = false;
            while let Some(p) = piece_at(toks, end, true, own) {
                // nothing joins `صفر`, `صفر` joins nothing, and a place is filled once, in order (ten may stand alone after the
                // hundreds, but not after a unit: `خمسة وعشرة` is not a number)
                bad |= last == 4 || p.first == 4 || p.first <= last || (last == 2 && p.value == 10);
                value += p.value;
                last = p.last;
                end = p.end;
            }
            let span = toks[i].span.to(toks[end - 1].span);
            if bad {
                errors.push(
                    Diagnostic::error("P045", span, "ترتيب هذا العدد المكتوب بالكلمات غير صحيح.")
                        .with_help(concat!("الترتيب: ألف، مئات، آحاد، عشرات، وكل «", w!(kw.and), "» ملتصقة بما بعدها. للجمع اكتب «", w!(ctx.plus), "».")),
                );
            }
            // the number takes the place of its last token, and moves down with the rest
            i = end - 1;
            toks[i] = Token { tok: Tok::Int(value), span };
        }
        toks.swap(w, i);
        w += 1;
        i += 1;
    }
    toks.truncate(w);
}

// ------------------------------------------------------------------------------------------------ operator words

impl<'s> Parser<'s> {
    /// The operator the word at offset `n` stands for, if it is one there: only after a complete value and before something
    /// that can start one.
    pub(super) fn word_operator(&self, n: usize) -> Option<BinOp> {
        let Tok::Ident(w) = self.peek_at(n) else { return None };
        let k = operator_index(w)?;
        let at = self.pos + n;
        if !self.math.on[k] || at == 0 || at >= self.toks.len() || !self.ends_value(at - 1) || !self.starts_value(n + 1) {
            return None;
        }
        Some([BinOp::Pow, BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div][k])
    }

    /// Does the token at `i` end a value? A function that takes an argument does not: what follows it is the argument.
    fn ends_value(&self, i: usize) -> bool {
        let Some(tok) = tk(&self.toks, i) else { return false };
        match tok {
            Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::RParen | Tok::Bang | Tok::Question | Tok::Kw(Kw::True | Kw::False) => true,
            Tok::Ident(w) => {
                if w == wn!(ctx.is) || (operator_index(w).is_some() && i > 0 && self.ends_value(i - 1)) {
                    return false;
                }
                !self.names_function(w, i)
            }
            _ => false,
        }
    }

    fn starts_value(&self, n: usize) -> bool {
        match self.peek_at(n) {
            Tok::Ident(w) => !(config::comparison_word(w).is_some() && self.kw_at(n + 1, Kw::From)),
            Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::LParen | Tok::Minus => true,
            Tok::Kw(Kw::True | Kw::False | Kw::Try) => true,
            _ => false,
        }
    }
}
