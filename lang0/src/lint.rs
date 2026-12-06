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

use crate::ast::*;
use crate::config::Kw;
use crate::diag::Diagnostic;
use crate::lexer;
use crate::parser::{RANGE_FN, REPEAT_VAR, SAY_FN};
use crate::span::Span;
use crate::token::Tok;
use crate::value::fold_name;

pub const OLD_RANGE_CODE: &str = "R001";
pub const TIGHT_COMMA_CODE: &str = "R002";
pub const PATH_ESCAPE_CODE: &str = "R003";
pub const NEAR_NAME_CODE: &str = "R004";
pub const NUMBER_NAME_CODE: &str = "R005";

/// The warnings of a parsed program (`src` is its text, used to quote the bounds in the correction).
pub fn warnings(prog: &Program, src: &str) -> Vec<Diagnostic> {
    let mut out = vec![];
    // the walk visits statements in source order (a loop before its body), so the warnings come out in source order
    block(&prog.stmts, src, &mut out);
    path_escapes(prog, src, &mut out);
    near_names(prog, src, &mut out);
    number_names(prog, src, &mut out);
    out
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
