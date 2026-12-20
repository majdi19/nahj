//! Lexer: Arabic source text -> tokens.
//!
//! Responsibilities:
//! - identifier normalization (NFKC, strip harakat/tatweel/ZWNJ/ZWJ, fold ی ک ى, digits -> ASCII)
//! - Arabic and Western digits, `٫` decimal point, `_` and `٬` digit separators
//! - Arabic punctuation: `،` comma, `؛` statement separator, `؟` question
//! - indentation (spaces only) -> Indent/Dedent, newlines ignored inside brackets
//! - string literals with `{expr}` interpolation
//! - rejection of hidden bidi control characters outside strings/comments

use crate::config;
use crate::diag::Diagnostic;
use crate::span::{FileId, Span};
use crate::token::{StrPiece, Tok, Token};

/// Normalize an identifier so that spelling variants compare equal.
pub fn normalize_ident(raw: &str) -> String {
    crate::nfkc::nfkc(raw)
        .chars()
        .filter(|&c| !is_ignorable_in_ident(c))
        .map(|c| match c {
            'ی' => 'ي', // Persian yeh -> yeh (alef maqsura ى is NOT folded: على != علي)
            'ک' => 'ك',       // keheh -> kaf
            c => match digit_value(c) {
                Some(d) => char::from(b'0' + d as u8),
                None => c,
            },
        })
        .collect()
}

/// Harakat, Quranic marks, tatweel, zero-width joiners.
pub(crate) fn is_ignorable_in_ident(c: char) -> bool {
    matches!(c as u32,
        0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640 | 0x200C | 0x200D)
}

/// Value of an ASCII, Arabic-Indic (٠-٩) or Extended Arabic-Indic (۰-۹) digit.
pub fn digit_value(c: char) -> Option<u32> {
    match c {
        '0'..='9' => Some(c as u32 - '0' as u32),
        '٠'..='٩' => Some(c as u32 - '٠' as u32),
        '۰'..='۹' => Some(c as u32 - '۰' as u32),
        _ => None,
    }
}

fn is_ident_start(c: char) -> bool {
    c == '_' || (c.is_alphabetic() && digit_value(c).is_none())
}

fn is_ident_continue(c: char) -> bool {
    is_ident_start(c) || digit_value(c).is_some() || is_ignorable_in_ident(c) || c.is_alphanumeric()
}

/// Does the text of a string so far look like the start of a Windows path: `C:` or `C:\...`?
fn is_drive_path(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || b[2] == b'\\')
}

/// Explicit bidi embedding/override/isolate controls ("Trojan Source").
fn is_bidi_control(c: char) -> bool {
    matches!(c as u32, 0x202A..=0x202E | 0x2066..=0x2069)
}

/// Harmless direction marks that editors sometimes insert: skipped silently.
fn is_direction_mark(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{061C}' | '\u{FEFF}')
}

/// A token that can end a value: what a soft word may follow when it is the word of a statement or of a count.
fn ends_value(t: &Tok) -> bool {
    matches!(
        t,
        Tok::Ident(_) | Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::RParen | Tok::RBracket | Tok::RBrace | Tok::Bang | Tok::Question
            | Tok::Kw(config::Kw::True | config::Kw::False)
    )
}

/// The soft keywords (`قرارات/11`, n4): a word that means something only in a fixed place is an ordinary name anywhere else.
/// - `نوع` `حالة` `كرر`: the keyword only as the first word of a line;
/// - `توقف` `تابع`: the first word of a line, after `وإلا`, or the one-line body at the end of an `إذا`/`طالما` line (`إذا س > 3 توقف`);
/// - `مرات` `مرة`: only right after the count of a `كرر` line.
/// The value words (`صح` `خطأ` `لا` `قائمة` `قاموس` `نجاح` `فشل`) stay reserved everywhere.
fn soften_keywords(src: &str, base: usize, toks: &mut [Token], expr_mode: bool) {
    use config::Kw;
    let soft = |k: Kw| matches!(k, Kw::Times | Kw::Break | Kw::Continue | Kw::Type | Kw::Case | Kw::Repeat);
    if !toks.iter().any(|t| matches!(t.tok, Tok::Kw(k) if soft(k))) {
        return;
    }
    let is_break = |t: &Tok| matches!(t, Tok::Newline | Tok::Indent | Tok::Dedent);
    let mut first: Option<Kw> = None; // the keyword that opens the current line
    let mut count_open = false; // a `كرر` line that has not met its `مرات` yet
    let mut depth = 0usize;
    for i in 0..toks.len() {
        let line_start = !expr_mode && (i == 0 || is_break(&toks[i - 1].tok));
        if line_start {
            first = match toks[i].tok {
                Tok::Kw(k) => Some(k),
                _ => None,
            };
            count_open = first == Some(Kw::Repeat);
            depth = 0;
        }
        match toks[i].tok {
            Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
            Tok::RParen | Tok::RBracket | Tok::RBrace => depth = depth.saturating_sub(1),
            _ => {}
        }
        let Tok::Kw(k) = toks[i].tok else { continue };
        if !soft(k) {
            continue;
        }
        let prev = i.checked_sub(1).map(|p| &toks[p].tok);
        let ends_line = matches!(toks.get(i + 1).map(|t| &t.tok), None | Some(Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Kw(Kw::Else)));
        let keep = match k {
            Kw::Type | Kw::Case | Kw::Repeat => line_start,
            Kw::Break | Kw::Continue => {
                line_start
                    || matches!(prev, Some(Tok::Kw(Kw::Else)))
                    || (matches!(first, Some(Kw::If | Kw::While | Kw::Else)) && ends_line && prev.is_some_and(ends_value))
            }
            _ => {
                let hit = count_open && depth == 0 && prev.is_some_and(ends_value);
                if hit {
                    count_open = false;
                }
                hit
            }
        };
        if !keep {
            let (a, b) = (toks[i].span.start as usize, toks[i].span.end as usize);
            if let Some(raw) = src.get(a.saturating_sub(base)..b.saturating_sub(base)) {
                toks[i].tok = Tok::Ident(normalize_ident(raw));
            }
        }
    }
}

/// The prose style's phrases and soft words (`كلمات.txt`, column 7), decided after the plain lexing:
/// - a phrase (`متى كان`, two names on one line with only blanks between them) is ONE keyword when it starts a line or follows
///   `وإلا`: anywhere else the two names keep their old meaning;
/// - a soft word (`اكتب`) is its keyword only when the program leaves no doubt: every use of the name starts a line, none is an
///   assignment, and the line has no `في` (`اكتب "نص" في "ملف"` is the file function). One use that does not fit, anywhere,
///   and the name stays a plain name in the whole program, as before.
fn resolve_prose_words(src: &str, toks: &mut Vec<Token>) {
    join_pipe_lines(toks);
    // before the soft words: a `يساوي` that assigns counts as a `=`
    crate::parser::resolve_equals(toks);
    let starts_line = |t: &[Token], i: usize| i == 0 || matches!(t[i - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent);
    // one pass, compacting in place (removing token by token was quadratic: seconds for a long prose file)
    let (mut w, mut i) = (0, 0);
    while i < toks.len() {
        let mut merged = None;
        if let (Tok::Ident(a), Some(Tok::Ident(b))) = (&toks[i].tok, toks.get(i + 1).map(|t| &t.tok)) {
            if let Some((_, _, kw)) = crate::words::PHRASES.iter().find(|(x, y, _)| x == a && y == b) {
                let gap = src.get(toks[i].span.end as usize..toks[i + 1].span.start as usize).unwrap_or("x");
                let starts = w == 0 || matches!(toks[w - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Kw(config::Kw::Else));
                if !gap.is_empty() && gap.chars().all(|c| c == ' ' || c == '\t') && starts {
                    merged = Some(Token { tok: Tok::Kw(*kw), span: toks[i].span.to(toks[i + 1].span) });
                }
            }
        }
        match merged {
            Some(t) => {
                toks[w] = t;
                i += 2;
            }
            None => {
                toks.swap(w, i);
                i += 1;
            }
        }
        w += 1;
    }
    toks.truncate(w);
    // an import of a file or of a Python library may give the soft word its own meaning (`اكتب` of the turtle): no doubt is possible then
    let native = [w!(mod.files), w!(mod.math), w!(mod.net), w!(mod.bits), w!(mod.memory), w!(mod.danger), w!(mod.server), w!(mod.hash), w!(mod.term), w!(mod.db)];
    let hidden = (0..toks.len()).any(|i| {
        matches!(toks[i].tok, Tok::Kw(config::Kw::Use)) && matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Ident(n)) if !native.iter().any(|m| normalize_ident(m) == *n))
    });
    for (word, kw) in crate::words::SOFT_WORDS {
        if hidden {
            break;
        }
        let uses: Vec<usize> = (0..toks.len()).filter(|&i| matches!(&toks[i].tok, Tok::Ident(n) if n == word)).collect();
        let binds = |i: usize| matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Assign | Tok::PlusAssign | Tok::MinusAssign | Tok::StarAssign | Tok::SlashAssign | Tok::PercentAssign));
        if uses.is_empty() || uses.iter().any(|&i| !starts_line(toks, i) || binds(i)) {
            continue;
        }
        for i in uses {
            let has_in = toks[i + 1..].iter().take_while(|t| !matches!(t.tok, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Eof)).any(|t| matches!(t.tok, Tok::Kw(config::Kw::In)));
            if !has_in {
                toks[i].tok = Tok::Kw(*kw);
            }
        }
    }
}

/// Does the program give `ثم` a meaning of its own (a variable, a function, a parameter, a field)? Then it is never the pipe: it was
/// a free name before, and that program keeps its old reading.
pub(crate) fn then_is_a_name(toks: &[Token]) -> bool {
    use config::Kw;
    let mut header = false; // on a `عرّف` / `عدّل` / `نوع` / `حالة` line
    for i in 0..toks.len() {
        match &toks[i].tok {
            Tok::Newline => header = false,
            Tok::Kw(Kw::Define | Kw::Modify | Kw::Type | Kw::Case) => header = true,
            Tok::Ident(w) if w == wn!(ctx.then) => {
                let named = matches!(i.checked_sub(1).map(|j| &toks[j].tok), Some(Tok::Kw(Kw::Let | Kw::Const | Kw::For | Kw::Has)));
                let bound = matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Assign | Tok::Kw(Kw::Gives)));
                if header || named || bound {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// A line that starts with the pipe word `ثم` (before a function name) and is indented deeper than the line above continues it:
/// `Newline Indent ثم ...` becomes a plain continuation, and the block's closing `Dedent` goes.
fn join_pipe_lines(toks: &mut Vec<Token>) {
    let pipe = |t: &[Token], i: usize| {
        matches!(t.get(i).map(|x| &x.tok), Some(Tok::Ident(w)) if w == wn!(ctx.then))
            && matches!(t.get(i + 1).map(|x| &x.tok), Some(Tok::Ident(_) | Tok::Kw(config::Kw::Say | config::Kw::Who)))
    };
    if !(0..toks.len()).any(|i| pipe(toks, i)) || then_is_a_name(toks) {
        return;
    }
    let mut out: Vec<Token> = Vec::with_capacity(toks.len());
    let (mut i, mut inside) = (0, false);
    while i < toks.len() {
        let is_nl = matches!(toks[i].tok, Tok::Newline);
        if is_nl && !inside && matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Indent)) && pipe(toks, i + 2) {
            inside = true;
            i += 2;
            continue;
        }
        if is_nl && inside && pipe(toks, i + 1) {
            i += 1;
            continue;
        }
        if is_nl && inside && matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::Dedent)) {
            out.push(toks[i].clone());
            inside = false;
            i += 2;
            continue;
        }
        out.push(toks[i].clone());
        i += 1;
    }
    *toks = out;
}

/// Lex a whole file.
pub fn lex(src: &str, file: FileId) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Lexer::new(src, file, 0, false).run()
}

/// Lex an interpolated expression found inside a string. `base` is the absolute
/// byte offset of `src` in the file. No Newline/Indent/Dedent tokens are produced.
pub fn lex_expr(src: &str, file: FileId, base: u32) -> Result<Vec<Token>, Vec<Diagnostic>> {
    Lexer::new(src, file, base as usize, true).run()
}

struct Lexer<'a> {
    src: &'a str,
    file: FileId,
    base: usize,
    expr_mode: bool,
    pos: usize,
    tokens: Vec<Token>,
    errors: Vec<Diagnostic>,
    indents: Vec<usize>,
    depth: usize,
    at_line_start: bool,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str, file: FileId, base: usize, expr_mode: bool) -> Self {
        Lexer {
            src,
            file,
            base,
            expr_mode,
            pos: 0,
            tokens: vec![],
            errors: vec![],
            indents: vec![0],
            depth: 0,
            at_line_start: !expr_mode,
        }
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::new(self.file, self.base + start, self.base + end)
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn peek2(&self) -> Option<char> {
        let mut it = self.src[self.pos..].chars();
        it.next();
        it.next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn push(&mut self, tok: Tok, start: usize) {
        let span = self.span(start, self.pos);
        self.tokens.push(Token { tok, span });
    }

    fn err(&mut self, d: Diagnostic) {
        self.errors.push(d);
    }

    /// Is the `!` at `at` stuck to a value (a number, a name, a closing bracket or another `!`) right before it?
    fn bang_follows_value(&self, at: usize) -> bool {
        let glued = self.src[..at].chars().next_back().map_or(false, |p| !p.is_whitespace());
        glued && matches!(self.tokens.last().map(|t| &t.tok), Some(Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Ident(_) | Tok::RParen | Tok::RBracket | Tok::Bang))
    }

    fn last_is_newline_or_empty(&self) -> bool {
        matches!(
            self.tokens.last().map(|t| &t.tok),
            None | Some(Tok::Newline) | Some(Tok::Indent) | Some(Tok::Dedent)
        )
    }

    fn run(mut self) -> Result<Vec<Token>, Vec<Diagnostic>> {
        while self.pos < self.src.len() {
            if self.at_line_start && self.depth == 0 {
                self.handle_indentation();
                if self.pos >= self.src.len() {
                    break;
                }
            }
            let start = self.pos;
            let c = self.peek().unwrap();
            match c {
                '\n' => {
                    self.bump();
                    if self.depth == 0 && !self.expr_mode {
                        if !self.last_is_newline_or_empty() {
                            self.push(Tok::Newline, start);
                        }
                        self.at_line_start = true;
                    }
                }
                '\r' => {
                    self.bump();
                }
                ' ' => {
                    self.bump();
                }
                '\t' => {
                    self.bump();
                    // Tabs in the middle of a line are harmless spacing.
                }
                '#' => self.skip_comment(),
                '-' if self.peek2() == Some('-') => self.skip_comment(),
                '"' => self.lex_string(),
                c if is_direction_mark(c) => {
                    self.bump();
                }
                c if is_bidi_control(c) => {
                    self.bump();
                    let sp = self.span(start, self.pos);
                    self.err(
                        Diagnostic::error("L001", sp, "في برنامجك رمز اتجاه مخفي لا يظهر على الشاشة، وقد يغيّر ترتيب ظهور الكتابة.")
                            .with_help("هذا الرمز مسموح فقط داخل النصوص والتعليقات. امسح السطر الذي فيه الخطأ ثم أعد كتابته بيدك، ولا تنسخه من موقع آخر."),
                    );
                }
                c if digit_value(c).is_some() => self.lex_number(),
                c if is_ident_start(c) => self.lex_ident(),
                _ => self.lex_punct(),
            }
        }
        // End of input.
        let end = self.src.len();
        if !self.expr_mode {
            if !self.last_is_newline_or_empty() {
                self.tokens.push(Token { tok: Tok::Newline, span: self.span(end, end) });
            }
            while self.indents.len() > 1 {
                self.indents.pop();
                self.tokens.push(Token { tok: Tok::Dedent, span: self.span(end, end) });
            }
        }
        self.tokens.push(Token { tok: Tok::Eof, span: self.span(end, end) });
        if self.errors.is_empty() {
            if !self.expr_mode {
                resolve_prose_words(self.src, &mut self.tokens);
            }
            // after the prose phrases: `متى كان س > 3 توقف` opens its line with the keyword of the phrase
            soften_keywords(self.src, self.base, &mut self.tokens, self.expr_mode);
            Ok(self.tokens)
        } else {
            Err(self.errors)
        }
    }

    /// At the start of a physical line (outside brackets): measure indentation,
    /// skip blank/comment-only lines, emit Indent/Dedent.
    fn handle_indentation(&mut self) {
        loop {
            let line_start = self.pos;
            let mut width = 0usize;
            let mut tab_at: Option<usize> = None;
            while let Some(c) = self.peek() {
                match c {
                    ' ' => width += 1,
                    '\t' => {
                        if tab_at.is_none() {
                            tab_at = Some(self.pos);
                        }
                        width += 4;
                    }
                    c if is_direction_mark(c) => {}
                    _ => break,
                }
                self.bump();
            }
            match self.peek() {
                None => {
                    self.at_line_start = false;
                    return;
                }
                Some('\n') | Some('\r') => {
                    // blank line
                    while matches!(self.peek(), Some('\r')) {
                        self.bump();
                    }
                    if self.peek() == Some('\n') {
                        self.bump();
                    }
                    continue;
                }
                Some('#') => {
                    self.skip_comment();
                    if self.peek() == Some('\n') {
                        self.bump();
                    }
                    continue;
                }
                Some('-') if self.peek2() == Some('-') => {
                    self.skip_comment();
                    if self.peek() == Some('\n') {
                        self.bump();
                    }
                    continue;
                }
                _ => {}
            }
            if let Some(t) = tab_at {
                let sp = self.span(t, t + 1);
                self.err(
                    Diagnostic::error("L002", sp, "استخدمت زر الجدولة (تاب) للمسافة البادئة.")
                        .with_help("اكتب المسافة البادئة بمسافات عادية فقط (أربع لكل مستوى) لتظهر بالطريقة نفسها في كل محرر."),
                );
            }
            self.at_line_start = false;
            let current = *self.indents.last().unwrap();
            if width > current {
                self.indents.push(width);
                let sp = self.span(line_start, self.pos);
                self.tokens.push(Token { tok: Tok::Indent, span: sp });
            } else if width < current {
                while width < *self.indents.last().unwrap() {
                    self.indents.pop();
                    let sp = self.span(self.pos, self.pos);
                    self.tokens.push(Token { tok: Tok::Dedent, span: sp });
                }
                if width != *self.indents.last().unwrap() {
                    let sp = self.span(line_start, self.pos);
                    self.err(
                        Diagnostic::error("L003", sp, "المسافة البادئة في هذا السطر لا تطابق أي مستوى سابق.")
                            .with_help("عند تقليل المسافة، طابق مستوى سطر سابق. عدّ المسافات واجعلها من مضاعفات الأربعة."),
                    );
                    self.indents.push(width);
                }
            }
            return;
        }
    }

    fn skip_comment(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' {
                break;
            }
            self.bump();
        }
    }

    fn lex_ident(&mut self) {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if is_ident_continue(c) {
                self.bump();
            } else {
                break;
            }
        }
        let raw = &self.src[start..self.pos];
        let norm = normalize_ident(raw);
        // كلمة كلها تطويل أو حركات تصير اسمًا فارغًا: خطأ بدل أن تتطابق كل هذه الكلمات
        if norm.is_empty() {
            let sp = self.span(start, self.pos);
            self.err(
                Diagnostic::error("L012", sp, format!("الرمز «{raw}» غير مفهوم هنا."))
                    .with_help("الاسم لا بد أن يحوي حرفًا غير التطويل والحركات. اكتب حرفًا أو أكثر."),
            );
            return;
        }
        let tok = match config::keyword(&norm) {
            Some(kw) => Tok::Kw(kw),
            // وليكن / فليكن / ولتكن / فلتكن: the keyword only as the first word of a line.
            None if config::LINE_START_LET.contains(&norm.as_str()) && self.last_is_newline_or_empty() => {
                Tok::Kw(config::Kw::Let)
            }
            // بينما: the loop word of other languages, `طالما` as the first word of a line
            None if config::LINE_START_WHILE.contains(&norm.as_str()) && self.last_is_newline_or_empty() => Tok::Kw(config::Kw::While),
            None => Tok::Ident(norm),
        };
        self.push(tok, start);
    }

    fn lex_number(&mut self) {
        let start = self.pos;
        let mut text = String::new();
        let mut is_float = false;
        loop {
            match self.peek() {
                Some(c) if digit_value(c).is_some() => {
                    self.bump();
                    text.push(char::from(b'0' + digit_value(c).unwrap() as u8));
                }
                Some('_') | Some('٬') => {
                    // digit separator only if followed by a digit
                    if self.peek2().map_or(false, |d| digit_value(d).is_some()) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                Some('.') | Some('٫') if !is_float => {
                    if self.peek2().map_or(false, |d| digit_value(d).is_some()) {
                        self.bump();
                        is_float = true;
                        text.push('.');
                    } else {
                        break;
                    }
                }
                _ => break,
            }
        }
        // `1e6`, `1.0e20`, `2.5e-3`: the exponent of a scientific literal (Western digits), which makes the number a float
        if matches!(self.peek(), Some('e' | 'E')) {
            let sign = matches!(self.peek2(), Some('+' | '-'));
            let digit_at = if sign { self.src[self.pos..].chars().nth(2) } else { self.peek2() };
            if digit_at.map_or(false, |d| d.is_ascii_digit()) {
                self.bump();
                text.push('e');
                if sign {
                    text.push(self.bump().unwrap_or('+'));
                }
                while let Some(d) = self.peek().filter(|d| d.is_ascii_digit()) {
                    self.bump();
                    text.push(d);
                }
                is_float = true;
            }
        }
        // A number immediately followed by letters (e.g. `٣س`) is a mistake.
        if let Some(c) = self.peek() {
            if is_ident_start(c) {
                let bad_start = start;
                while let Some(c) = self.peek() {
                    if is_ident_continue(c) {
                        self.bump();
                    } else {
                        break;
                    }
                }
                let sp = self.span(bad_start, self.pos);
                let raw = self.src[bad_start..self.pos].to_string();
                self.err(
                    Diagnostic::error("L004", sp, format!("«{raw}» ليس عددًا ولا اسمًا صالحًا."))
                        .with_help("لا تبدأ الأسماء برقم. ابدأ بحرف إن أردت اسمًا، أو ضع × أو * إن أردت الضرب."),
                );
                return;
            }
        }
        if is_float {
            match text.parse::<f64>() {
                Ok(v) if v.is_finite() => self.push(Tok::Float(v), start),
                _ => {
                    let sp = self.span(start, self.pos);
                    self.err(Diagnostic::error("L005", sp, "هذا العدد العشري غير صالح."));
                }
            }
        } else {
            match text.parse::<i64>() {
                Ok(v) => self.push(Tok::Int(v), start),
                Err(_) => match text.trim_start_matches('0') {
                    digits if !digits.is_empty() && digits.len() <= crate::num::MAX_LITERAL_DIGITS => {
                        self.push(Tok::BigInt(std::sync::Arc::from(digits)), start)
                    }
                    _ => {
                        let sp = self.span(start, self.pos);
                        self.err(
                            Diagnostic::error("L006", sp, "هذا العدد الصحيح أكبر من الحد المسموح.")
                                .with_help("الحد الأقصى نحو ٣٠١ ألف خانة (مليون بت)."),
                        );
                    }
                },
            }
        }
    }

    fn lex_string(&mut self) {
        let start = self.pos;
        self.bump(); // opening quote
        let mut pieces: Vec<StrPiece> = vec![];
        let mut text = String::new();
        loop {
            let Some(c) = self.peek() else {
                let sp = self.span(start, self.pos);
                self.err(
                    Diagnostic::error("L007", sp, "النص غير مغلق. تنقصه علامة \" في آخره.")
                        .with_help("يجب أن يبدأ كل نص وينتهي بعلامة تنصيص \"."),
                );
                return;
            };
            match c {
                '"' => {
                    self.bump();
                    break;
                }
                '\n' => {
                    let sp = self.span(start, self.pos);
                    self.err(
                        Diagnostic::error("L007", sp, "النص غير مغلق. تنقصه علامة \" في آخر السطر.")
                            .with_help("يجب أن ينتهي النص في السطر نفسه. لسطر جديد داخل النص اكتب \\س (أو \\n)."),
                    );
                    return;
                }
                '\\' => {
                    let esc_start = self.pos;
                    self.bump();
                    match self.bump() {
                        Some('n') => text.push('\n'),
                        Some('t') => text.push('\t'),
                        // The Arabic letters of the same two (سطر, جدولة). In a string that starts like a Windows path (`"C:\سطح"`)
                        // they stay the error they always were: silently turning a folder name into a new line would be worse.
                        Some(c @ ('س' | 'ج')) if pieces.is_empty() && is_drive_path(&text) => {
                            let sp = self.span(esc_start, self.pos);
                            self.err(
                                Diagnostic::error("L008", sp, format!("يبدو أن هذا مسار ملف، و\\{c} داخل النص تعني {}.", if c == 'س' { "سطر جديد" } else { "مسافة جدولة" }))
                                    .with_help("كرّر كل شرطة في المسار \\\\ (أو استعمل شرطة القسمة /)."),
                            );
                        }
                        Some('س') => text.push('\n'),
                        Some('ج') => text.push('\t'),
                        Some('\\') => text.push('\\'),
                        Some('"') => text.push('"'),
                        Some('{') => text.push('{'),
                        Some('}') => text.push('}'),
                        other => {
                            let sp = self.span(esc_start, self.pos);
                            let shown = other.map(|c| c.to_string()).unwrap_or_default();
                            let allowed = "الرموز المسموحة: \\س (أو \\n) سطر جديد، \\ج (أو \\t) مسافة جدولة، \\\\ شرطة، \\\" علامة تنصيص، \\{ و\\} أقواس.";
                            // `\s` is the whitespace of other languages: say which of the known ones it may stand for
                            let help = if other == Some('s') {
                                format!("إن قصدت سطرًا جديدًا فاكتب \\س (أو \\n)، وإن قصدت مسافة فاكتب المسافة نفسها، وإن قصدت الشرطة والحرف s فاكتب \\\\s. {allowed}")
                            } else {
                                allowed.to_string()
                            };
                            self.err(Diagnostic::error("L008", sp, format!("الرمز \\{shown} غير معروف داخل النص.")).with_help(help));
                        }
                    }
                }
                '{' => {
                    if self.peek2() == Some('{') {
                        self.bump();
                        self.bump();
                        text.push('{');
                        continue;
                    }
                    let brace = self.pos;
                    self.bump();
                    let code_start = self.pos;
                    // a text inside the braces (`"{"ا" + "ب"}"`) is skipped as a whole, so its quotes do not end the outer one
                    self.skip_code();
                    if self.peek() != Some('}') {
                        let sp = self.span(brace, self.pos);
                        self.err(
                            Diagnostic::error("L009", sp, "فتحت القوس { داخل النص ولم تغلقه.")
                                .with_help("يدرج القوس { قيمة داخل النص ويجب إغلاقه بـ }. لكتابة القوس نفسه اكتب {{."),
                        );
                        return;
                    }
                    let code = self.src[code_start..self.pos].to_string();
                    self.bump(); // closing }
                    if !text.is_empty() {
                        pieces.push(StrPiece::Text(std::mem::take(&mut text)));
                    }
                    pieces.push(StrPiece::Code(code, (self.base + code_start) as u32));
                }
                '}' => {
                    self.bump();
                    if self.peek() == Some('}') {
                        self.bump();
                    }
                    text.push('}');
                }
                c => {
                    self.bump();
                    text.push(c);
                }
            }
        }
        if !text.is_empty() || pieces.is_empty() {
            pieces.push(StrPiece::Text(text));
        }
        self.push(Tok::Str(pieces), start);
    }

    /// Skip the code of an interpolation up to its closing `}` (left unread), a text inside it (and the code inside that
    /// one) included. It stops at the end of the line, or of the source, where the brace was never closed.
    fn skip_code(&mut self) {
        let mut depth = 1;
        while let Some(c) = self.peek() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                }
                '"' => {
                    self.bump();
                    if !self.skip_text() {
                        return;
                    }
                    continue;
                }
                '\n' => return,
                _ => {}
            }
            self.bump();
        }
    }

    /// Skip the rest of a text whose opening quote was read; false when the line ends before it closes.
    fn skip_text(&mut self) -> bool {
        while let Some(c) = self.peek() {
            match c {
                '"' => {
                    self.bump();
                    return true;
                }
                '\n' => return false,
                '\\' => {
                    self.bump();
                    if self.peek().map_or(false, |c| c != '\n') {
                        self.bump();
                    }
                    continue;
                }
                '{' if self.peek2() == Some('{') => {
                    self.bump();
                }
                '{' => {
                    self.bump();
                    self.skip_code();
                    if self.peek() != Some('}') {
                        return false;
                    }
                }
                _ => {}
            }
            self.bump();
        }
        false
    }

    fn lex_punct(&mut self) {
        let start = self.pos;
        let c = self.bump().unwrap();
        let next = self.peek();
        let two = |l: &mut Self, t: Tok| {
            l.bump();
            t
        };
        let tok = match (c, next) {
            ('(', _) => {
                self.depth += 1;
                Tok::LParen
            }
            ('[', _) => {
                self.depth += 1;
                Tok::LBracket
            }
            ('{', _) => {
                self.depth += 1;
                Tok::LBrace
            }
            (')', _) | (']', _) | ('}', _) => {
                if self.depth == 0 {
                    let sp = self.span(start, self.pos);
                    self.err(
                        Diagnostic::error("L010", sp, format!("أُغلق القوس «{c}» دون فتحه."))
                            .with_help("يجب أن يسبق كل قوس إغلاق قوس فتح من النوع نفسه."),
                    );
                    return;
                }
                self.depth -= 1;
                match c {
                    ')' => Tok::RParen,
                    ']' => Tok::RBracket,
                    _ => Tok::RBrace,
                }
            }
            (',', _) | ('،', _) => Tok::Comma,
            (':', _) => Tok::Colon,
            // A full stop ends a statement (like `؛`), so several statements fit one line; a trailing one is ignored.
            // `طالب.علامة` (no space on either side) stays a Dot token so the parser can teach the word-order form.
            ('.', _) | ('۔', _) => {
                let glued = c == '.'
                    && next.map_or(false, is_ident_start)
                    && self.src[..start].chars().next_back().map_or(false, |p| !p.is_whitespace());
                if glued || self.expr_mode || self.depth > 0 {
                    Tok::Dot
                } else if self.last_is_newline_or_empty() {
                    return;
                } else {
                    Tok::Newline
                }
            }
            ('?', _) | ('؟', _) => Tok::Question,
            (';', _) | ('؛', _) => {
                if self.expr_mode || self.depth > 0 {
                    let sp = self.span(start, self.pos);
                    self.err(Diagnostic::error("L011", sp, "الفاصلة المنقوطة في غير موضعها."));
                    return;
                }
                if self.last_is_newline_or_empty() {
                    return;
                }
                Tok::Newline
            }
            ('=', Some('=')) => two(self, Tok::EqEq),
            ('=', _) => Tok::Assign,
            // `!` glued to the value before it is the factorial; `!=` is always "not equal" (`5!=120` is true), so the
            // factorial compared with `=` is written `5! = 120`, `5!==120` (this arm) or `(5!)==120`
            ('!', Some('=')) if self.src[self.pos..].starts_with("==") && self.bang_follows_value(start) => Tok::Bang,
            ('!', Some('=')) => two(self, Tok::NotEq),
            ('!', _) if self.bang_follows_value(start) => Tok::Bang,
            ('≠', _) => Tok::NotEq,
            ('≤', _) => Tok::LtEq,
            ('≥', _) => Tok::GtEq,
            ('<', Some('=')) => two(self, Tok::LtEq),
            ('<', _) => Tok::Lt,
            ('>', Some('=')) => two(self, Tok::GtEq),
            ('>', _) => Tok::Gt,
            ('+', Some('=')) => two(self, Tok::PlusAssign),
            ('+', _) => Tok::Plus,
            ('-', Some('=')) => two(self, Tok::MinusAssign),
            ('-', _) => Tok::Minus,
            // `**` is another spelling of `^`
            ('*', Some('*')) => two(self, Tok::Caret),
            ('*', Some('=')) => two(self, Tok::StarAssign),
            ('*', _) | ('×', _) => Tok::Star,
            ('/', Some('/')) => two(self, Tok::SlashSlash),
            ('/', Some('=')) => two(self, Tok::SlashAssign),
            ('/', _) | ('÷', _) => Tok::Slash,
            ('%', Some('=')) | ('٪', Some('=')) => two(self, Tok::PercentAssign),
            ('%', _) | ('٪', _) => Tok::Percent,
            ('^', _) => Tok::Caret,
            _ => {
                // `&&` and `||` are one mistake, not two
                let doubled = matches!(c, '&' | '|') && next == Some(c);
                if doubled {
                    self.bump();
                }
                let sp = self.span(start, self.pos);
                let help = match c {
                    '!' => concat!("إذا قصدت النفي فاكتب كلمة ", w!(kw.not), "، ولعدم المساواة اكتب !=."),
                    '&' => concat!("اكتب كلمة «", w!(kw.and), "» بدلًا منه، مثل: ", w!(kw.if), " س > 0 ", w!(kw.and), " س < 10"),
                    '|' => concat!("اكتب كلمة «", w!(kw.or), "» بدلًا منه، مثل: ", w!(kw.if), " س < 0 ", w!(kw.or), " س > 10"),
                    '\'' => "اكتب النص بين علامتي تنصيص مزدوجتين مثل \"نص\".",
                    '«' | '»' | '“' | '”' | '„' => "اكتب النص بين علامتي تنصيص مزدوجتين مثل \"نص\".",
                    '\\' => "اكتب الشرطة \\ داخل النص فقط (\\س سطر جديد، \\ج مسافة جدولة). للقسمة اكتب /.",
                    _ => "احذف هذا الرمز، أو ضعه في نص بين علامتي تنصيص.",
                };
                self.err(
                    Diagnostic::error("L012", sp, format!("الرمز «{}» غير مفهوم هنا.", &self.src[start..self.pos]))
                        .with_help(help),
                );
                return;
            }
        };
        self.push(tok, start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Kw;

    fn toks(src: &str) -> Vec<Tok> {
        lex(src, FileId(0)).expect("lex ok").into_iter().map(|t| t.tok).collect()
    }

    fn err_codes(src: &str) -> Vec<&'static str> {
        lex(src, FileId(0)).expect_err("should fail").into_iter().map(|d| d.code).collect()
    }

    #[test]
    fn normalization() {
        assert_eq!(normalize_ident("كَتَبَ"), "كتب");
        assert_eq!(normalize_ident("بـــاب"), "باب");
        assert_eq!(normalize_ident("علی"), "علي");
        // alef maksura is kept: على (preposition) != علي (a name)
        assert_eq!(normalize_ident("على"), "على");
        assert_ne!(normalize_ident("على"), normalize_ident("علي"));
        assert_eq!(normalize_ident("إلى"), "إلى");
        assert_eq!(normalize_ident("کتاب"), "كتاب");
        assert_eq!(normalize_ident("س١"), "س1");
        // the lexer keeps the hamza and the ta marbuta: the PARSER folds the names (`parser/fold.rs`), the first spelling of a name in the file wins
        assert_ne!(normalize_ident("أمل"), normalize_ident("امل"));
    }

    #[test]
    fn numbers_both_scripts() {
        assert_eq!(toks("١٢٣"), vec![Tok::Int(123), Tok::Newline, Tok::Eof]);
        assert_eq!(toks("123"), vec![Tok::Int(123), Tok::Newline, Tok::Eof]);
        assert_eq!(toks("٣٫٥"), vec![Tok::Float(3.5), Tok::Newline, Tok::Eof]);
        assert_eq!(toks("3.5"), vec![Tok::Float(3.5), Tok::Newline, Tok::Eof]);
        assert_eq!(toks("1_000_000"), vec![Tok::Int(1_000_000), Tok::Newline, Tok::Eof]);
        assert_eq!(toks("١٬٠٠٠"), vec![Tok::Int(1000), Tok::Newline, Tok::Eof]);
    }

    #[test]
    fn number_then_method_is_not_float() {
        assert_eq!(
            toks("٥.نص"),
            vec![Tok::Int(5), Tok::Dot, Tok::Ident("نص".into()), Tok::Newline, Tok::Eof]
        );
    }

    #[test]
    fn keywords_and_aliases() {
        assert_eq!(toks("إذا")[0], Tok::Kw(Kw::If));
        assert_eq!(toks("اذا")[0], Tok::Kw(Kw::If));
        assert_eq!(toks("إِذَا")[0], Tok::Kw(Kw::If)); // with harakat
        assert_eq!(toks("وإلا")[0], Tok::Kw(Kw::Else));
        assert_eq!(toks("إلى")[0], Tok::Kw(Kw::To));
        assert_eq!(toks("الى")[0], Tok::Kw(Kw::To));
        assert_eq!(toks("عرّف")[0], Tok::Kw(Kw::Define));
        assert_eq!(toks("لها")[0], Tok::Kw(Kw::Has));
        assert_eq!(toks("اطبع")[0], Tok::Kw(Kw::Say));
        assert_eq!(toks("خطأ")[0], Tok::Kw(Kw::False));
        assert_eq!(toks("على")[0], Tok::Kw(Kw::On));
        assert_eq!(toks("علي")[0], Tok::Ident("علي".into()));
        assert_eq!(toks("ليكن")[0], Tok::Kw(Kw::Let));
        assert_eq!(toks("والعدد")[0], Tok::Ident("والعدد".into()));
    }

    #[test]
    fn soft_words_are_keywords_only_in_place() {
        // names anywhere but their place
        for w in ["مرات", "مرة", "نوع", "حالة", "توقف", "تابع", "كرر"] {
            let t = toks(&format!("ليكن {w} = 1\nاطبع {w} + {w}"));
            assert_eq!(t[1], Tok::Ident(w.into()), "{w}");
            assert!(t.iter().skip(2).all(|x| !matches!(x, Tok::Kw(Kw::Times | Kw::Break | Kw::Continue | Kw::Type | Kw::Case | Kw::Repeat))), "{w}");
        }
        // keywords in place
        assert_eq!(toks("كرر 3 مرات\n    توقف")[0], Tok::Kw(Kw::Repeat));
        assert_eq!(toks("كرر 3 مرات")[2], Tok::Kw(Kw::Times));
        assert_eq!(toks("كرر ن مرة")[2], Tok::Kw(Kw::Times));
        assert_eq!(toks("نوع طالب له اسم")[0], Tok::Kw(Kw::Type));
        assert_eq!(toks("حسب س\n    حالة 1\n        توقف")[4], Tok::Kw(Kw::Case));
        // the count may itself be named like the word
        let t = toks("كرر مرات مرات");
        assert_eq!((&t[1], &t[2]), (&Tok::Ident("مرات".into()), &Tok::Kw(Kw::Times)));
        let t = toks("كرر مرات + 1 مرات");
        assert_eq!((&t[1], &t[4]), (&Tok::Ident("مرات".into()), &Tok::Kw(Kw::Times)));
        // one-line bodies
        assert_eq!(toks("إذا س > 3 توقف")[4], Tok::Kw(Kw::Break));
        assert_eq!(toks("طالما صح تابع")[2], Tok::Kw(Kw::Continue));
        assert_eq!(toks("إذا س > 3 فتوقف وإلا تابع")[6], Tok::Kw(Kw::Continue));
        // but a name after an operator or in a text part
        assert_eq!(toks("إذا س > توقف")[3], Tok::Ident("توقف".into()));
        assert_eq!(toks("اطبع توقف")[1], Tok::Ident("توقف".into()));
        let inner = lex_expr("مرات + 1", FileId(0), 0).unwrap();
        assert_eq!(inner[0].tok, Tok::Ident("مرات".into()));
        // the value words stay reserved
        assert_eq!(toks("ليكن نجاح = 1")[1], Tok::Kw(Kw::Success));
    }

    #[test]
    fn variants_lex_to_the_same_keywords() {
        for w in ["ليكن", "لتكن", "وليكن", "فليكن", "ولتكن", "فلتكن"] {
            assert_eq!(toks(&format!("{w} س = 1"))[0], Tok::Kw(Kw::Let), "{w}");
        }
        // the و/ف prefixed forms count only as the first word of a line
        assert_eq!(toks("اطبع وليكن")[1], Tok::Ident("وليكن".into()));
        assert_eq!(toks("اطبع فلتكن")[1], Tok::Ident("فلتكن".into()));
        for (w, k) in [
            ("ارجع", Kw::Return), ("اطبع", Kw::Say), ("استعمل", Kw::Use), ("حاله", Kw::Case),
            ("اللتي", Kw::Who), ("فأرجع", Kw::ThenReturn), ("فارجع", Kw::ThenReturn),
            ("فتوقف", Kw::ThenBreak), ("فتابع", Kw::ThenContinue), ("فاطبع", Kw::ThenSay), ("فاطبع", Kw::ThenSay),
        ] {
            assert_eq!(toks(w)[0], Tok::Kw(k), "{w}");
        }
    }

    #[test]
    fn never_strip_waw_or_fa() {
        for w in ["فشل", "في", "فارغة", "وعد", "ولد", "فرق", "وقت", "وصف", "فاتورة"] {
            let t = toks(&format!("اطبع {w}"));
            assert!(!matches!(t[1], Tok::Kw(Kw::Let | Kw::ThenReturn | Kw::ThenBreak | Kw::ThenContinue | Kw::ThenSay)), "{w}");
        }
        assert_eq!(toks("فشل")[0], Tok::Kw(Kw::Fail));
        assert_eq!(toks("في")[0], Tok::Kw(Kw::In));
        assert_eq!(toks("فارغة")[0], Tok::Ident("فارغة".into()));
        assert_eq!(toks("وعد")[0], Tok::Ident("وعد".into()));
        assert_eq!(toks("ولد")[0], Tok::Ident("ولد".into()));
    }

    #[test]
    fn arabic_punctuation() {
        assert_eq!(
            toks("[١، ٢]"),
            vec![Tok::LBracket, Tok::Int(1), Tok::Comma, Tok::Int(2), Tok::RBracket, Tok::Newline, Tok::Eof]
        );
        assert_eq!(toks("س؟")[1], Tok::Question);
        assert_eq!(
            toks("ليكن س = ١؛ ليكن ص = ٢"),
            vec![
                Tok::Kw(Kw::Let), Tok::Ident("س".into()), Tok::Assign, Tok::Int(1), Tok::Newline,
                Tok::Kw(Kw::Let), Tok::Ident("ص".into()), Tok::Assign, Tok::Int(2), Tok::Newline, Tok::Eof
            ]
        );
    }

    #[test]
    fn operators() {
        assert_eq!(
            toks("أ >= ب != ج // د"),
            vec![
                Tok::Ident("أ".into()), Tok::GtEq, Tok::Ident("ب".into()), Tok::NotEq,
                Tok::Ident("ج".into()), Tok::SlashSlash, Tok::Ident("د".into()), Tok::Newline, Tok::Eof
            ]
        );
        assert_eq!(toks("٢ × ٣")[1], Tok::Star);
        assert_eq!(toks("٦ ÷ ٣")[1], Tok::Slash);
    }

    #[test]
    fn indentation() {
        let src = "إذا صح:\n    اطبع(١)\n    اطبع(٢)\nاطبع(٣)\n";
        let t = toks(src);
        assert!(t.contains(&Tok::Indent));
        assert_eq!(t.iter().filter(|t| **t == Tok::Indent).count(), 1);
        assert_eq!(t.iter().filter(|t| **t == Tok::Dedent).count(), 1);
    }

    #[test]
    fn nested_dedent_at_eof() {
        let t = toks("إذا صح:\n    إذا صح:\n        اطبع(١)");
        assert_eq!(t.iter().filter(|t| **t == Tok::Dedent).count(), 2);
        assert_eq!(t.last(), Some(&Tok::Eof));
    }

    #[test]
    fn dash_comments() {
        assert_eq!(toks("اطبع ١ -- تعليق"), vec![Tok::Kw(Kw::Say), Tok::Int(1), Tok::Newline, Tok::Eof]);
        assert!(!toks("ليكن س = ١\n    -- تعليق مزاح\nاطبع س").contains(&Tok::Indent));
        assert_eq!(toks("٥ - ٣")[1], Tok::Minus);
    }

    #[test]
    fn blank_and_comment_lines_ignored() {
        let t = toks("ليكن س = ١\n\n    # تعليق\nاطبع(س)  # كمان\n");
        assert!(!t.contains(&Tok::Indent));
    }

    #[test]
    fn newlines_ignored_inside_brackets() {
        let t = toks("ليكن ق = [\n    ١،\n    ٢\n]\n");
        assert!(!t.contains(&Tok::Indent));
        assert_eq!(t.iter().filter(|t| **t == Tok::Newline).count(), 1);
    }

    #[test]
    fn strings_and_interpolation() {
        assert_eq!(toks("\"مرحبا\"")[0], Tok::Str(vec![StrPiece::Text("مرحبا".into())]));
        match &toks("\"أهلا {الاسم}!\"")[0] {
            Tok::Str(p) => {
                assert_eq!(p.len(), 3);
                assert!(matches!(&p[1], StrPiece::Code(c, _) if c == "الاسم"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(toks("\"{{حرفي}}\"")[0], Tok::Str(vec![StrPiece::Text("{حرفي}".into())]));
        assert_eq!(toks("\"\"")[0], Tok::Str(vec![StrPiece::Text(String::new())]));
    }

    #[test]
    fn interpolation_offset_is_absolute() {
        let src = "اطبع(\"س = {س}\")";
        let t = lex(src, FileId(0)).unwrap();
        if let Tok::Str(p) = &t[2].tok {
            if let StrPiece::Code(code, off) = &p[1] {
                assert_eq!(&src[*off as usize..*off as usize + code.len()], "س");
                let inner = lex_expr(code, FileId(0), *off).unwrap();
                assert_eq!(inner[0].tok, Tok::Ident("س".into()));
                assert_eq!(inner[0].span.start, *off);
                return;
            }
        }
        panic!("bad tokens");
    }

    #[test]
    fn errors() {
        assert_eq!(err_codes("إذا صح:\n\tاطبع(١)"), vec!["L002"]);
        assert_eq!(err_codes("إذا صح:\n    اطبع(١)\n  اطبع(٢)"), vec!["L003"]);
        assert_eq!(err_codes("ليكن ٣س = ١"), vec!["L004"]);
        assert_eq!(err_codes("\"مفتوح"), vec!["L007"]);
        assert_eq!(err_codes("ليكن س = \u{202E}١"), vec!["L001"]);
        assert_eq!(err_codes("س & ص"), vec!["L012"]);
        assert_eq!(err_codes(&"9".repeat(400_000)), vec!["L006"]);
        assert_eq!(toks("99999999999999999999").len(), 3);
        assert_eq!(err_codes(")"), vec!["L010"]);
    }

    #[test]
    fn direction_marks_skipped() {
        assert_eq!(toks("\u{200F}ليكن س = ١")[0], Tok::Kw(Kw::Let));
    }
}
