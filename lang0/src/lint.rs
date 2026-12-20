//! Warnings: code that is legal but probably does not do what it did before.
//!
//! `R001` (decision page 02, «الكود القديم»): `لكل س من أ إلى ب` used to count DOWN when `أ > ب`; now it is empty and the
//! descending loop has its own word (`نزولًا`). A warning, never an error, with a ready correction, in exactly two situations:
//!   1. both bounds are written numbers and `أ > ب`                          (`لكل س من 10 إلى 1`)
//!   2. the start is not a written number and the end is a written number <= 1   (`لكل س من ن إلى 1`)
//! A written number is an integer literal, optionally negated (`-3`), in any digit style (the lexer already turned Arabic-Indic
//! digits into the number). Everything else stays silent: the warnings of a program are found by walking its syntax tree, so
//! text inside comments and strings never matters.
//!
//! `R002` (decision page «عربي-بالكامل»): `قل 3,5` (or `3،5`) prints two numbers, and the writer may mean 3.5. Only for a `قل` of
//! exactly two written integers with nothing but the comma between them, so lists and spaced commas stay silent.
//!
//! `R003`: `\س` or `\ج` (new line, tab) where a Windows path was surely meant: after a drive letter inside a text
//! (`"المسار C:\سطح"`; at the very start of a text it is the error L008), or in a written path of a file function
//! (`اقرأ "مجلد\جديد"`). A relative path anywhere else looks exactly like a text with a new line, so it stays silent.
//!
//! `R004` (قرارات/تعريف-بلا-كلمة.md): `NAME = value` made a new variable whose name is almost a visible one (`العلامه` beside
//! `العلامة`): maybe a slip of spelling. It was the error P039; now the program runs, and the editor shows the hint.
//!
//! `R005` (قرارات/تعريف-المستخدم-يغلب-مبدئي.md): a number word (`خمسة`) defined as a name is the program's name from there on
//! (`parser/math_words.rs`). It was the error P046; now the program runs, with this note at the first definition.
//!
//! `R006` (نهج 0.2): the binding rule of prepositions (`parser/binding.rs`) reads this place differently from 0.1
//! (`parser/upgrade.rs`), so a program written then changed its meaning. Parentheses say which is meant and end the
//! warning; `نسّق --ترقية` adds the ones that keep the meaning of 0.1.
//!
//! `R007` (نهج 0.2): a `:` at the end of a block header (`إذا س > 3:`) is accepted, because it is what a writer used to other
//! languages types; the formatter removes it, and this warning says so.
//!
//! `R008` (نهج 0.2, ن10): `لكل ي من 1 إلى طول س - 1` (or from 0) whose body reads `س[ي]` / `عنصر ي من س`: the range of Nahj
//! includes both ends, so the loop never reaches the last element (a habit from languages where the end is left out).
//!
//! `R009` / `R010` (نهج 0.2, تدقيق الرسائل): counting from 0 in a program that runs without an error, so the answer is wrong in silence.
//! `R009`: a variable that starts at `0` and is read as a position (`س[يسار]`, `عنصر وسط من س`, where `وسط` is worked out from it)
//! before anything moved it; a variable moved first (`ي = ي + 1` before the read) is the usual 1-based counter and stays silent.
//! `R010`: `يمين = طول س - 1` taken as an inclusive bound (`يسار <= يمين`) of a `طالما` loop that reads positions of `س`.
//! A loop that also reads the neighbour (`س[ي + 1]`) is the legal `ي <= طول س - 1`, and stays silent.
//!
//! `R011` (نهج 0.5): a name written with a spelling that differs from the first spelling of the file only by what Nahj folds
//! (`أ إ آ ا`, `ة ه`, `ى ي`; `parser/fold.rs`): `ليكن العلامة = 5` and then `العلامه = 6` changes `العلامة`, silently. Once per name.

use crate::ast::*;
use crate::config::Kw;
use crate::diag::Diagnostic;
use crate::lexer;
use crate::parser::{INDEX_FN, RANGE_FN, REPEAT_VAR, SAY_FN};
use crate::span::Span;
use crate::token::Tok;
use crate::value::fold_name;
use std::collections::{HashMap, HashSet};

pub const OLD_RANGE_CODE: &str = "R001";
pub const TIGHT_COMMA_CODE: &str = "R002";
pub const PATH_ESCAPE_CODE: &str = "R003";
pub const NEAR_NAME_CODE: &str = "R004";
pub const NUMBER_NAME_CODE: &str = "R005";
pub const BINDING_CODE: &str = "R006";
pub const HEADER_COLON_CODE: &str = "R007";
pub const SHORT_LOOP_CODE: &str = "R008";
pub const ZERO_BASED_CODE: &str = "R009";
pub const LEN_MINUS_ONE_CODE: &str = "R010";
pub const SPELLING_CODE: &str = "R011";

/// The warnings of a parsed program (`src` is its text, used to quote the bounds in the correction).
pub fn warnings(prog: &Program, src: &str) -> Vec<Diagnostic> {
    let mut out = vec![];
    // the walk visits statements in source order (a loop before its body), so the warnings come out in source order
    block(&prog.stmts, src, &mut out);
    path_escapes(prog, src, &mut out);
    near_names(prog, src, &mut out);
    number_names(prog, src, &mut out);
    binding(prog, src, &mut out);
    header_colons(prog, src, &mut out);
    zero_based(prog, src, &mut out);
    spelling_variants(prog, src, &mut out);
    out.sort_by_key(|d| d.span.start);
    out
}

/// The `:` that ends a header line: the parser accepted it (a colon anywhere else is an error, so a program that parsed has no other).
fn header_colons(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    if !src.contains(':') {
        return;
    }
    let Some(file) = prog.stmts.first().map(|s| s.span.file) else { return };
    let Ok(tokens) = lexer::lex(src, file) else { return };
    for (i, t) in tokens.iter().enumerate() {
        if t.tok != Tok::Colon || tokens.get(i + 1).map(|n| &n.tok) != Some(&Tok::Newline) {
            continue;
        }
        let at = t.span.start as usize;
        let line_start = src[..at].rfind('\n').map_or(0, |n| n + 1);
        let line = src[line_start..at].trim_end();
        let d = Diagnostic::warning(HEADER_COLON_CODE, t.span, "لا حاجة إلى النقطتين «:» في آخر العنوان، وقد قُبلتا.")
            .with_help("العنوان في نهج ينتهي دون نقطتين، ويبدأ الجسم في السطر التالي بإزاحة. يشيلها الأمر «نسّق».")
            .with_suggestion(line.trim_start());
        out.push(d);
    }
}

fn binding(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    let Some(file) = prog.stmts.first().map(|s| s.span.file) else { return };
    let Ok((_, changes)) = crate::parser::old_parse(src, file) else { return };
    for c in changes {
        let span = Span::new(file, c.start as usize, c.end as usize);
        let p = c.prep;
        let message = match &c.head {
            Some(h) => format!("في نهج 0.2 يأخذ «{h}» حرف الجر «{p}» لنفسه، وكان في 0.1 يذهب إلى ما قبله."),
            None => format!("في نهج 0.2 تنتهي قيمة «{p}» قبل العملية الحسابية، وكانت في 0.1 تشملها."),
        };
        // no `suggestion`: the brackets keep the meaning of 0.1, which may not be what the writer of this line wants
        let help = format!("لمعنى 0.1 اكتب «({})»، أو أضف الأقواس كلها بالأمر «نسّق --ترقية». وإن قصدت المعنى الجديد فضع الأقواس حول ما تقصده.", text(src, span));
        out.push(Diagnostic::warning(BINDING_CODE, span, message).with_help(help));
    }
}

fn number_names(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    let Some(file) = prog.stmts.first().map(|s| s.span.file) else { return };
    let Ok(tokens) = lexer::lex(src, file) else { return };
    for (n, span) in crate::parser::number_names(&tokens) {
        out.push(
            Diagnostic::warning(NUMBER_NAME_CODE, span, format!("انتبه: «{n}» كلمة عدد، وصارت من هنا اسمًا من عندك."))
                .with_help(format!("لن تُقرأ بعد هذا الموضع عددًا. إن لم تقصد ذلك فاختر اسمًا آخر، مثل «{n}_».")),
        );
    }
}

/// The letters that differ between a written name and its first spelling, as the sentence says them: «بين ه وة».
fn folded_difference(written: &str, first: &str) -> String {
    let mut pairs: Vec<(char, char)> = vec![];
    for (a, b) in written.chars().zip(first.chars()) {
        if a != b && !pairs.contains(&(a, b)) {
            pairs.push((a, b));
        }
    }
    let parts: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} و{b}")).collect();
    format!("بين {}", parts.join("، وبين "))
}

fn spelling_variants(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    let Some(file) = prog.stmts.first().map(|s| s.span.file) else { return };
    for (span, first) in crate::parser::spelling_variants(src, file) {
        let Some(written) = src.get(span.start as usize..span.end as usize) else { continue };
        let diff = folded_difference(written, &first);
        out.push(
            Diagnostic::warning(SPELLING_CODE, span, format!("«{written}» هو نفسه «{first}» (نهج لا يفرّق {diff} في الأسماء)؛ اكتبه «{first}»."))
                .with_help(format!("الاسمان يُقرآن اسمًا واحدًا، فما تفعله بأحدهما تفعله بالآخر، والأسبق كتابةً هو «{first}». إن أردت متغيرين مختلفين فاختر لهما اسمين يختلفان بحرف غير هذه الحروف. الأمر «نسّق» يوحّد الكتابة."))
                .with_suggestion(first),
        );
    }
}

fn near_names(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    for (name, near) in crate::parser::near_names(&prog.stmts) {
        // only a statement that opens with the name: not `و NAME = ...`
        let line = src.get(..name.span.start as usize).and_then(|s| s.rsplit('\n').next());
        if !line.map_or(false, |l| l.trim_start_matches('\u{FEFF}').trim().is_empty()) {
            continue;
        }
        let n = &name.name;
        out.push(
            Diagnostic::warning(NEAR_NAME_CODE, name.span, format!("«{n}» متغير جديد، واسمه قريب جدا من «{near}»."))
                .with_help(format!("إذا قصدت «{near}» فصحح الاسم. وإذا أردت متغيرا جديدا فاكتب «{kw}» قبله ليختفي هذا التنبيه.", kw = w!(kw.let)))
                .with_suggestion(near),
        );
    }
}

/// The byte offset (in the raw text of a string, quotes included) of its first Arabic escape at or after `from`, and the letter.
fn arabic_escape(raw: &str, from: usize) -> Option<(usize, char)> {
    let mut it = raw.char_indices().skip_while(|(i, _)| *i < from);
    while let Some((i, c)) = it.next() {
        if c == '\\' {
            if let Some((_, e @ ('س' | 'ج'))) = it.next() {
                return Some((i, e));
            }
        }
    }
    None
}

/// The first Arabic escape inside a `X:\...` path of the raw text (a path ends at a space, a quote or a brace).
fn drive_path_escape(raw: &str) -> Option<(usize, char)> {
    let b = raw.as_bytes();
    for i in 1..b.len().saturating_sub(2) {
        if b[i].is_ascii_alphabetic() && &b[i + 1..i + 3] == b":\\" && !b[i - 1].is_ascii_alphanumeric() {
            let end = raw[i..].find([' ', '"', '{', '}']).map_or(raw.len(), |n| i + n);
            if let Some(found) = arabic_escape(&raw[..end], i + 2) {
                return Some(found);
            }
        }
    }
    None
}

fn path_escapes(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    if !(src.contains("\\س") || src.contains("\\ج")) {
        return;
    }
    let Some(file) = prog.stmts.first().map(|s| s.span.file) else { return };
    let Ok(tokens) = lexer::lex(src, file) else { return };
    const READERS: [&str; 3] = [w!(lib.files.read), w!(lib.files.read_lines), w!(lib.files.exists)];
    const WRITERS: [&str; 2] = [w!(lib.files.write), w!(lib.files.append)];
    let is = |t: &Tok, names: &[&str]| matches!(t, Tok::Ident(n) if names.iter().any(|w| fold_name(w) == fold_name(&crate::lexer::normalize_ident(crate::words::canon(n)))));
    // a program may define a function with one of these names: then its arguments are not our paths
    let own = |names: &[&str]| tokens.windows(2).any(|w| matches!(w[0].tok, Tok::Kw(Kw::Define | Kw::Modify)) && is(&w[1].tok, names));
    let (own_read, own_write) = (own(&READERS), own(&WRITERS));
    let mut writing = false; // `اكتب ... في PATH` on this line
    for (i, t) in tokens.iter().enumerate() {
        match &t.tok {
            Tok::Newline | Tok::Indent | Tok::Dedent => writing = false,
            n if is(n, &WRITERS) => writing = !own_write,
            Tok::Str(_) if i > 0 => {
                let Some(raw) = src.get(t.span.start as usize..t.span.end as usize) else { continue };
                let before = &tokens[i - 1].tok;
                let is_path = (!own_read && is(before, &READERS)) || (writing && matches!(before, Tok::Kw(Kw::In)));
                let found = if is_path { arabic_escape(raw, 0) } else { drive_path_escape(raw) };
                let Some((at, c)) = found else { continue };
                let start = t.span.start as usize + at;
                let what = if c == 'س' { "سطر جديد" } else { "مسافة جدولة" };
                out.push(
                    Diagnostic::warning(PATH_ESCAPE_CODE, Span::new(file, start, start + 1 + c.len_utf8()), format!("\\{c} تعني هنا {what}، ويبدو أن هذا مسار ملف."))
                        .with_help("كرّر كل شرطة في المسار \\\\ (أو استعمل شرطة القسمة /)."),
                );
            }
            _ => {}
        }
    }
}

fn block(stmts: &[Stmt], src: &str, out: &mut Vec<Diagnostic>) {
    for s in stmts {
        match &s.kind {
            StmtKind::For { var, iter, body, .. } => {
                if var.name != REPEAT_VAR {
                    old_range(var, iter, src, out);
                    short_loop(s, var, iter, src, out);
                }
                block(body, src, out);
            }
            StmtKind::Expr(e) => tight_comma(e, src, out),
            StmtKind::While { body, .. } | StmtKind::Test { body, .. } => block(body, src, out),
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    block(b, src, out);
                }
                if let Some(b) = else_block {
                    block(b, src, out);
                }
            }
            StmtKind::Fn(d) => block(&d.body, src, out),
            StmtKind::Type(t) => {
                for m in &t.methods {
                    block(&m.def.body, src, out);
                }
            }
            StmtKind::Match { arms, .. } => {
                for a in arms {
                    block(&a.body, src, out);
                }
            }
            _ => {}
        }
    }
}

/// A written number as (negative?, decimal digits without leading zeros): the front end never needs the value, only the order.
#[derive(Clone, PartialEq, Eq)]
struct Written {
    neg: bool,
    mag: String,
}

impl Written {
    fn is_zero(&self) -> bool {
        self.mag == "0"
    }
    fn neg(mut self) -> Written {
        if !self.is_zero() {
            self.neg = !self.neg;
        }
        self
    }
    fn at_most_one(&self) -> bool {
        self.neg || self.mag == "0" || self.mag == "1"
    }
}

impl PartialOrd for Written {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Written {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        let mags = (self.mag.len(), &self.mag).cmp(&(other.mag.len(), &other.mag));
        match (self.neg, other.neg) {
            (false, true) => Greater,
            (true, false) => Less,
            (false, false) => mags,
            (true, true) => mags.reverse(),
        }
    }
}

/// The value of a written number (`5`, `-3`, a big literal), if `e` is one.
fn written(e: &Expr) -> Option<Written> {
    match &e.kind {
        ExprKind::Int(n) => Some(Written { neg: *n < 0, mag: n.unsigned_abs().to_string() }),
        ExprKind::BigInt(n) => Some(Written { neg: false, mag: n.to_string() }),
        ExprKind::Unary { op: UnaryOp::Neg, expr } => written(expr).map(Written::neg),
        _ => None,
    }
}

fn is_big(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::BigInt(_) => true,
        ExprKind::Unary { op: UnaryOp::Neg, expr } => is_big(expr),
        _ => false,
    }
}

fn text(src: &str, sp: Span) -> &str {
    src.get(sp.start as usize..sp.end as usize).unwrap_or("").trim()
}

fn tight_comma(e: &Expr, src: &str, out: &mut Vec<Diagnostic>) {
    let ExprKind::Call { callee, args } = &e.kind else { return };
    if !matches!(&callee.kind, ExprKind::Name(n) if n.name == SAY_FN) || args.len() != 2 {
        return;
    }
    let (a, b) = (&args[0].value, &args[1].value);
    if !matches!((&a.kind, &b.kind), (ExprKind::Int(_), ExprKind::Int(_))) {
        return;
    }
    let Some(between) = src.get(a.span.end as usize..b.span.start as usize) else { return };
    if between != "," && between != "،" {
        return;
    }
    let (x, y) = (text(src, a.span), text(src, b.span));
    out.push(
        Diagnostic::warning(TIGHT_COMMA_CODE, a.span.to(b.span), format!("«{x}{between}{y}» عددان ({x} و{y}) وليسا عددًا عشريًا واحدًا."))
            .with_help(format!("للعدد العشري اكتب نقطة هكذا {x}.{y}. وإن أردت عددين، فضع مسافة بعد الفاصلة.")),
    );
}

fn old_range(var: &Ident, iter: &Expr, src: &str, out: &mut Vec<Diagnostic>) {
    let ExprKind::Call { callee, args } = &iter.kind else { return };
    if !matches!(&callee.kind, ExprKind::Name(n) if n.name == RANGE_FN) || args.len() != 2 {
        return;
    }
    let (a, b) = (&args[0].value, &args[1].value);
    // a bound beyond i64 is an error when the loop starts (X004), so «it is empty» would be a second, wrong, message
    if is_big(a) || is_big(b) {
        return;
    }
    let (wa, wb) = (written(a), written(b));
    let span = a.span.to(b.span);
    let (from, to) = (text(src, a.span), text(src, b.span));
    let old = format!("{kw_for} {} {kw_from} {from} {kw_to} {to}", var.name, kw_for = w!(kw.for), kw_from = w!(kw.from), kw_to = w!(kw.to));
    let fix = format!("{kw_for} {} {kw_from} {from} {kw_down} {kw_to} {to}", var.name, kw_for = w!(kw.for), kw_from = w!(kw.from), kw_down = w!(kw.down), kw_to = w!(kw.to));
    match (wa, wb) {
        (Some(x), Some(y)) if x > y => out.push(
            Diagnostic::warning(
                OLD_RANGE_CODE,
                span,
                format!("«{old}» فارغة. تعدّ «{kw_to}» تصاعديًا فقط، والبداية {from} أكبر من النهاية {to}.", kw_to = w!(kw.to)),
            )
            .with_help(concat!("كانت هذه الحلقة تعدّ تنازليًا، وللعدّ التنازلي الآن كلمة خاصة. اكتب «", w!(kw.down), "» بعد البداية، أو بدّل ترتيب العددين للعدّ التصاعدي."))
            .with_suggestion(fix),
        ),
        (None, Some(y)) if y.at_most_one() => out.push(
            Diagnostic::warning(
                OLD_RANGE_CODE,
                span,
                format!("تفرغ «{old}» حين تكون {from} أكبر من {to}، لأن «{kw_to}» تعدّ تصاعديًا فقط.", kw_to = w!(kw.to)),
            )
            .with_help(concat!("كانت هذه الحلقة تعدّ تنازليًا حين تكون البداية أكبر من النهاية. إذا أردت ذلك فاكتب «", w!(kw.down), "» بعد البداية، وأبقها كما هي للعدّ التصاعدي."))
            .with_suggestion(fix),
        ),
        _ => {}
    }
}

/// `لكل ي من 1 إلى طول س - 1` over the positions of `س`, whose body reads `س[ي]`: the last element is never visited.
fn short_loop(s: &Stmt, var: &Ident, iter: &Expr, src: &str, out: &mut Vec<Diagnostic>) {
    let ExprKind::Call { callee, args } = &iter.kind else { return };
    if !matches!(&callee.kind, ExprKind::Name(n) if n.name == RANGE_FN) || args.len() != 2 {
        return;
    }
    let (a, b) = (&args[0].value, &args[1].value);
    if !matches!(&a.kind, ExprKind::Int(0 | 1)) {
        return;
    }
    // `طول س - 1`
    let ExprKind::Binary { op: BinOp::Sub, left, right } = &b.kind else { return };
    if !matches!(&right.kind, ExprKind::Int(1)) {
        return;
    }
    let ExprKind::Call { callee: f, args: inner } = &left.kind else { return };
    let (ExprKind::Name(f), [list]) = (&f.kind, inner.as_slice()) else { return };
    let ExprKind::Name(list) = &list.value.kind else { return };
    let folded = fold_name(&f.name);
    if folded != fold_name(w!(fn.len)) && folded != fold_name(w!(fn.count)) {
        return;
    }
    // the body is what follows the header line
    let whole = text(src, s.span);
    let Some(body) = whole.split_once('\n').map(|(_, b)| b) else { return };
    let (v, l) = (&var.name, &list.name);
    let reads = body.contains(&format!("{l}[{v}]"))
        || body.contains(&format!("{} {v} {} {l}", w!(fn.item), w!(kw.from)))
        || body.contains(&format!("{}{} {v} {} {l}", "ال", w!(fn.item), w!(kw.from)));
    if !reads {
        return;
    }
    let (from, to) = (text(src, a.span), text(src, b.span));
    let fix = format!("{kw_for} {v} {kw_from} 1 {kw_to} {} {l}", f.name, kw_for = w!(kw.for), kw_from = w!(kw.from), kw_to = w!(kw.to));
    out.push(
        Diagnostic::warning(
            SHORT_LOOP_CODE,
            a.span.to(b.span),
            format!("هكذا لا تصل الحلقة «{} {v} {} {from} {} {to}» إلى آخر عنصر في «{l}».", w!(kw.for), w!(kw.from), w!(kw.to)),
        )
        .with_help(format!("المدى في نهج شامل الطرفين: {fix}، أو الأحسن {} {} {} {l}.", w!(kw.for), w!(fn.item), w!(kw.in)))
        .with_suggestion(fix),
    );
}

// ------------------------------------------------------------------------------------------------ R009 / R010: counting from 0

/// Every scope of the program (the top level, each function and each method), as the blocks to scan.
fn scopes<'a>(stmts: &'a [Stmt], f: &mut dyn FnMut(&'a [Stmt])) {
    f(stmts);
    fn nested<'a>(stmts: &'a [Stmt], f: &mut dyn FnMut(&'a [Stmt])) {
        for s in stmts {
            match &s.kind {
                StmtKind::Fn(d) => scopes(&d.body, f),
                StmtKind::Type(t) => t.methods.iter().for_each(|m| scopes(&m.def.body, f)),
                StmtKind::For { body, .. } | StmtKind::While { body, .. } | StmtKind::Test { body, .. } => nested(body, f),
                StmtKind::If { branches, else_block } => {
                    branches.iter().for_each(|(_, b)| nested(b, f));
                    if let Some(b) = else_block {
                        nested(b, f);
                    }
                }
                StmtKind::Match { arms, .. } => arms.iter().for_each(|a| nested(&a.body, f)),
                _ => {}
            }
        }
    }
    nested(stmts, f);
}

fn zero_based(prog: &Program, src: &str, out: &mut Vec<Diagnostic>) {
    scopes(&prog.stmts, &mut |block| {
        let mut sc = Scan { src, out: &mut *out, vars: HashMap::new(), dicts: HashSet::new(), warned: HashSet::new() };
        sc.block(block);
    });
}

/// What the scan knows of a variable of the scope.
#[derive(Default)]
struct Var {
    /// Set to `0` by this statement, and nothing moved it since: (the `0`, the name as written).
    zero: Option<(Span, String)>,
    /// Worked out from this still-zero variable (its name).
    from: Option<String>,
    /// `طول س - 1`: (the list, the whole expression).
    len_minus_one: Option<(String, Span)>,
    /// The last value written for it, when it is a written number.
    lit: Option<i64>,
}

struct Scan<'a> {
    src: &'a str,
    out: &'a mut Vec<Diagnostic>,
    vars: HashMap<String, Var>,
    dicts: HashSet<String>,
    warned: HashSet<String>,
}

/// `طول س - 1` (or `عدد س - 1`): the list.
fn len_minus_one(e: &Expr) -> Option<&Ident> {
    let ExprKind::Binary { op: BinOp::Sub, left, right } = &e.kind else { return None };
    if !matches!(&right.kind, ExprKind::Int(1)) {
        return None;
    }
    let ExprKind::Call { callee, args } = &left.kind else { return None };
    let (ExprKind::Name(f), [list]) = (&callee.kind, args.as_slice()) else { return None };
    let ExprKind::Name(list) = &list.value.kind else { return None };
    let folded = fold_name(&f.name);
    (folded == fold_name(w!(fn.len)) || folded == fold_name(w!(fn.count))).then_some(list)
}

/// A position read by `س[ي]`, `عنصر ي من س`, or written by `ضع ق في س عند ي`: (the list, the position).
fn position_of(e: &Expr) -> Option<(&Expr, &Expr)> {
    let ExprKind::Call { callee, args } = &e.kind else { return None };
    let ExprKind::Name(f) = &callee.kind else { return None };
    if f.name == INDEX_FN && args.len() == 2 {
        return Some((&args[0].value, &args[1].value));
    }
    let named = |prep: &str| args.iter().find(|a| a.name.as_ref().is_some_and(|n| fold_name(&n.name) == fold_name(prep))).map(|a| &a.value);
    let folded = fold_name(&f.name);
    if folded == fold_name(w!(fn.item)) {
        let pos = args.iter().find(|a| a.name.is_none())?;
        return Some((named(w!(kw.from))?, &pos.value));
    }
    if folded == fold_name(w!(fn.put)) {
        return Some((named(w!(kw.in))?, named(w!(kw.at))?));
    }
    None
}

fn children<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    match &e.kind {
        ExprKind::List(v) => v.iter().for_each(|x| f(x)),
        ExprKind::Dict(v) => v.iter().for_each(|(k, x)| {
            f(k);
            f(x)
        }),
        ExprKind::Str(parts) => parts.iter().for_each(|p| {
            if let StrPart::Expr(x) = p {
                f(x)
            }
        }),
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) => f(expr),
        ExprKind::Binary { left, right, .. } => {
            f(left);
            f(right)
        }
        ExprKind::Call { callee, args } => {
            f(callee);
            args.iter().for_each(|a| f(&a.value))
        }
        ExprKind::Field { object, .. } => f(object),
        ExprKind::Index { object, index } => {
            f(object);
            f(index)
        }
        ExprKind::Lambda { body, .. } => f(body),
        ExprKind::Cond { cond, then, other } => {
            f(cond);
            f(then);
            f(other)
        }
        _ => {}
    }
}

fn all_exprs<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    f(e);
    children(e, &mut |c| all_exprs(c, f));
}

/// Does the statement list read, anywhere inside, a position of the list `list`; and does it read a neighbour (`ي + 1`) of one?
fn reads_positions(stmts: &[Stmt], list: &str) -> (bool, bool) {
    let (mut any, mut neighbour) = (false, false);
    let mut visit = |e: &Expr| {
        all_exprs(e, &mut |x| {
            if let Some((c, k)) = position_of(x) {
                if matches!(&c.kind, ExprKind::Name(n) if fold_name(&n.name) == list) {
                    any = true;
                    neighbour |= matches!(&k.kind, ExprKind::Binary { op: BinOp::Add, left, right }
                        if matches!(&right.kind, ExprKind::Int(1..)) || matches!(&left.kind, ExprKind::Int(1..)));
                }
            }
        })
    };
    each_expr(stmts, &mut visit);
    (any, neighbour)
}

/// Every expression written in the statements, at any depth of blocks (not in nested definitions of functions).
fn each_expr<'a>(stmts: &'a [Stmt], f: &mut dyn FnMut(&'a Expr)) {
    for s in stmts {
        match &s.kind {
            StmtKind::Bind { value, .. } => f(value),
            StmtKind::Assign { target, value, .. } => {
                f(target);
                f(value)
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => f(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    f(c);
                    each_expr(b, f);
                }
                if let Some(b) = else_block {
                    each_expr(b, f);
                }
            }
            StmtKind::While { cond, body, .. } => {
                f(cond);
                each_expr(body, f)
            }
            StmtKind::For { iter, body, .. } => {
                f(iter);
                each_expr(body, f)
            }
            StmtKind::Match { scrutinee, arms } => {
                f(scrutinee);
                arms.iter().for_each(|a| each_expr(&a.body, f))
            }
            _ => {}
        }
    }
}

impl Scan<'_> {
    fn block(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Bind { name, value, .. } => {
                self.expr(value);
                self.define(&name.name, value, s.span);
            }
            StmtKind::Assign { target, op, value } => {
                self.expr(target);
                self.expr(value);
                if let ExprKind::Name(n) = &target.kind {
                    if *op == AssignOp::Set {
                        self.define(&n.name, value, s.span);
                    } else {
                        // `ي += 1`: moved
                        self.moved(&n.name);
                    }
                }
            }
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => self.expr(e),
            StmtKind::If { branches, else_block } => {
                for (c, b) in branches {
                    self.expr(c);
                    self.guard(c);
                    self.block(b);
                }
                if let Some(b) = else_block {
                    self.block(b);
                }
            }
            StmtKind::While { cond, body, .. } => {
                self.expr(cond);
                self.long_bound(cond, body);
                self.guard(cond);
                self.block(body);
            }
            StmtKind::For { var, iter, body, .. } => {
                self.expr(iter);
                self.moved(&var.name);
                self.block(body);
            }
            StmtKind::Match { scrutinee, arms } => {
                self.expr(scrutinee);
                arms.iter().for_each(|a| self.block(&a.body));
            }
            _ => {}
        }
    }

    /// `إذا ي أكبر من 0`: the writer tests the variable against a written number, so its `0` is a mark («لا شيء بعد»), not a position.
    fn guard(&mut self, cond: &Expr) {
        let mut names = vec![];
        all_exprs(cond, &mut |x| {
            if let ExprKind::Binary { op: BinOp::Eq | BinOp::NotEq | BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq, left, right } = &x.kind {
                match (&left.kind, &right.kind) {
                    (ExprKind::Name(n), ExprKind::Int(_)) | (ExprKind::Int(_), ExprKind::Name(n)) => names.push(n.name.clone()),
                    _ => {}
                }
            }
        });
        names.iter().for_each(|n| self.moved(n));
    }

    fn moved(&mut self, name: &str) {
        self.vars.remove(&fold_name(name));
    }

    fn define(&mut self, name: &str, value: &Expr, stmt: Span) {
        let n = fold_name(name);
        self.dicts.remove(&n);
        if matches!(&value.kind, ExprKind::Dict(_)) {
            self.dicts.insert(n.clone());
        }
        let mut var = Var::default();
        if let ExprKind::Int(k) = &value.kind {
            var.lit = Some(*k);
        }
        if matches!(&value.kind, ExprKind::Int(0)) {
            var.zero = Some((value.span, name.to_string()));
        } else if let Some(list) = len_minus_one(value) {
            var.len_minus_one = Some((fold_name(&list.name), value.span));
            let _ = stmt;
        } else {
            // worked out from a variable that is still at its first `0`, with no `+ 1` to make it a position from 1
            let (mut from, mut adjusted) = (None, false);
            all_exprs(value, &mut |x| match &x.kind {
                ExprKind::Name(m) if self.vars.get(&fold_name(&m.name)).is_some_and(|v| v.zero.is_some()) && fold_name(&m.name) != n => from = Some(fold_name(&m.name)),
                ExprKind::Binary { op: BinOp::Add, left, right } => adjusted |= matches!(&right.kind, ExprKind::Int(1..)) || matches!(&left.kind, ExprKind::Int(1..)),
                _ => {}
            });
            if !adjusted {
                var.from = from;
            }
        }
        self.vars.insert(n, var);
    }

    /// The positions read inside the expression.
    fn expr(&mut self, e: &Expr) {
        all_exprs(e, &mut |x| {
            let Some((list, pos)) = position_of(x) else { return };
            let ExprKind::Name(pn) = &pos.kind else { return };
            if matches!(&list.kind, ExprKind::Name(l) if self.dicts.contains(&fold_name(&l.name))) {
                return;
            }
            let (p, name) = (fold_name(&pn.name), pn.name.clone());
            let zero_var = match self.vars.get(&p) {
                Some(Var { zero: Some(_), .. }) => Some(p),
                Some(Var { from: Some(v), .. }) => Some(v.clone()),
                _ => None,
            };
            let Some(v) = zero_var else { return };
            let Some((zero, zname)) = self.vars.get(&v).and_then(|v| v.zero.clone()) else { return };
            if !self.warned.insert(v.clone()) {
                return;
            }
            let list_text = text(self.src, list.span).to_string();
            let fix = line_with(self.src, zero, "1");
            let why = if fold_name(&name) == v {
                format!("«{name}» تبدأ من 0 ثم تُستعمل موضعًا في «{list_text}»")
            } else {
                format!("«{name}» تُحسب من «{zname}» التي تبدأ من 0، وتُستعمل موضعًا في «{list_text}»")
            };
            self.out.push(
                Diagnostic::warning(ZERO_BASED_CODE, zero, format!("يبدو أنك تعدّ من الصفر؛ العد بنهج من 1: {why}."))
                    .with_help(format!(
                        "أول عنصر موضعه 1 لا 0، وآخر عنصر موضعه «{} {list_text}». اكتب: {fix}، ولا تضف 1 إلى الموضع عند إرجاعه.",
                        w!(fn.len)
                    ))
                    .with_suggestion(fix),
            );
        });
    }

    /// `طالما يسار <= يمين` with `يمين = طول س - 1`, in a loop that reads positions of `س`.
    fn long_bound(&mut self, cond: &Expr, body: &[Stmt]) {
        let mut hits: Vec<(String, Span)> = vec![];
        all_exprs(cond, &mut |x| {
            let ExprKind::Binary { op, left, right } = &x.kind else { return };
            let (bound, other) = match op {
                BinOp::LtEq => (right, left),
                BinOp::GtEq => (left, right),
                _ => return,
            };
            // the other side is a counter that started at a written 0 or 1, or the bound itself is moved by the loop (bisection)
            let counter = matches!(&other.kind, ExprKind::Name(o) if self.vars.get(&fold_name(&o.name)).is_some_and(|v| matches!(v.lit, Some(0 | 1))));
            if let Some(list) = len_minus_one(bound) {
                // written in the condition itself: `طالما ي <= طول س - 1`
                if counter {
                    hits.push((fold_name(&list.name), bound.span));
                }
            } else if let ExprKind::Name(b) = &bound.kind {
                if let Some((list, whole)) = self.vars.get(&fold_name(&b.name)).and_then(|v| v.len_minus_one.clone()) {
                    if counter || assigns(body, &fold_name(&b.name)) {
                        hits.push((list, whole));
                    }
                }
            }
        });
        for (list, whole) in hits {
            let (any, neighbour) = reads_positions(body, &list);
            if !any || neighbour || !self.warned.insert(format!("%{}", whole.start)) {
                continue;
            }
            let list_text = body_list_name(self.src, whole, &list);
            let shorter = format!("{} {list_text}", w!(fn.len));
            let fix = line_with(self.src, whole, &shorter);
            self.out.push(
                Diagnostic::warning(
                    LEN_MINUS_ONE_CODE,
                    whole,
                    format!("يبدو أنك تعدّ من الصفر؛ العد بنهج من 1: آخر موضع في «{list_text}» هو «{shorter}» لا «{}».", text(self.src, whole)),
                )
                .with_help(format!("اكتب: {fix}. وأول موضع هو 1، فابدأ من 1 ولا تضف 1 إلى الموضع عند إرجاعه."))
                .with_suggestion(fix),
            );
        }
    }
}

/// Does the block (at any depth) write the variable `name` (folded)?
fn assigns(stmts: &[Stmt], name: &str) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Bind { name: n, .. } => fold_name(&n.name) == name,
        StmtKind::Assign { target, .. } => matches!(&target.kind, ExprKind::Name(n) if fold_name(&n.name) == name),
        StmtKind::If { branches, else_block } => branches.iter().any(|(_, b)| assigns(b, name)) || else_block.as_ref().is_some_and(|b| assigns(b, name)),
        StmtKind::While { body, .. } | StmtKind::For { body, .. } => assigns(body, name),
        StmtKind::Match { arms, .. } => arms.iter().any(|a| assigns(&a.body, name)),
        _ => false,
    })
}

/// The source line holding `sp`, with the spanned text replaced.
fn line_with(src: &str, sp: Span, rep: &str) -> String {
    let (s, e) = (sp.start as usize, sp.end as usize);
    let ls = src[..s].rfind('\n').map_or(0, |i| i + 1);
    let le = src[e..].find('\n').map_or(src.len(), |i| e + i);
    format!("{}{}{}", &src[ls..s], rep, &src[e..le]).trim().to_string()
}

/// The list's name as the writer spelled it inside `طول س - 1`.
fn body_list_name(src: &str, whole: Span, folded: &str) -> String {
    let t = text(src, whole);
    t.split(|c: char| !(c.is_alphanumeric() || c == '_')).find(|w| fold_name(w) == folded).unwrap_or(folded).to_string()
}
