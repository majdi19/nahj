//! The formatter: `lang0 نسّق ملف.l0` and the WASM export `format` (the editor's «وحّد التنسيق» button).
//!
//! It rewrites a file to ONE canonical form without changing what the program does:
//! - spelling variants and synonyms -> the canonical keyword (`ارجع` -> `أرجع`, `اطبع` -> `قل`,
//!   `استعمل` -> `استخدم`, `حاله` -> `حالة`, `اللتي` -> `التي`, `وليكن` -> `ليكن`, ...; table in `config`);
//! - comparison phrases -> `أكبر من` / `أصغر من` / `لا يقل عن` / `لا يزيد عن` (the parser reports which phrases
//!   are comparisons, so a variable that happens to be called `اكبر` is never touched);
//! - agreement forms are kept as written (`لتكن`، `تقل`، `تساوي`، `لها`، `مرة`...): they are grammar;
//! - indentation = 4 spaces per level, trailing spaces trimmed, at most one blank line in a row,
//!   exactly one final newline; comments and the user's punctuation (`،` vs `و`, a trailing `.`) are kept.
//!
//! Guarantees (tested on every golden / playground program): idempotent, and the result parses to the
//! same AST (spans ignored). The AST check also runs on every call; if it ever fails the formatter
//! refuses (F001) instead of touching the file.

use crate::ast::{BinOp, ExprKind, Stmt, StmtKind, UnaryOp};
use crate::config::{self};
use crate::diag::Diagnostic;
use crate::lexer;
use crate::parser;
use crate::span::{FileId, Span};
use crate::token::Tok;

const FID: FileId = FileId(0);

/// The style a file is written in. `Keep` is the plain formatter (the author's words stay, only spelling variants are unified);
/// `Short` is the symbolic form (`ليكن`، `قل`، `إذا`، `> >= == !=`، `+=`), `Prose` the form that reads like sentences (`اجعل`، `اكتب`،
/// `متى كان`، `أكبر من`، `لا يقل عن`، `يساوي`، `س = س + 1`، `جواب`). Both print the same program: the formatter checks it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Keep,
    Short,
    Prose,
}

/// Format `src`. `Err` = the file does not parse (the diagnostics point into `src`) or, never in
/// practice, the safety check refused (F001).
pub fn format_source(src: &str) -> Result<String, Vec<Diagnostic>> {
    format_with(src, Style::Keep)
}

/// Format `src` in a style. The risky rewrites (a soft word, the name of a built-in, `+=`) are tried first; when the program
/// does not read the same after them, they are left out and the rest is done; when it still does not, the file is refused.
pub fn format_with(src: &str, style: Style) -> Result<String, Vec<Diagnostic>> {
    match format_inner(src, style, true) {
        Err(d) if style != Style::Keep && d.first().map_or(false, |d| d.code == "F001") => format_inner(src, style, false),
        r => r,
    }
}

/// `نسّق --ترقية`: for a program written for 0.1, the parentheses that keep its meaning under the binding rule of 0.2
/// (`parser/upgrade.rs`). Nothing else changes (not even the layout or the line ends), and the program stays the same one
/// (F001 otherwise).
pub fn upgrade(src: &str) -> Result<String, Vec<Diagnostic>> {
    let body = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let bom = &src[..src.len() - body.len()];
    let (old, mut changes) = parser::old_parse(body, FID)?;
    if changes.is_empty() {
        // nothing to add; an error of the file (an example that shows one) is reported as it is
        parser::parse(body, FID)?;
        return Ok(src.to_string());
    }
    let mut text = body.to_string();
    for _ in 0..8 {
        if changes.is_empty() {
            // the program of 0.1 still, and one that 0.2 reads
            return match (parser::old_parse(&text, FID), parser::parse(&text, FID)) {
                (Ok((p2, _)), Ok(_)) if crate::span::ignoring_spans(|| p2 == old) => Ok(format!("{bom}{text}")),
                _ => break,
            };
        }
        // an opening bracket per start and a closing one per end; at one place the closing ones come first
        let mut marks: Vec<(usize, bool)> = changes.iter().flat_map(|c| [(c.start as usize, true), (c.end as usize, false)]).collect();
        crate::small_sort::sort_small(&mut marks, |a, b| a.cmp(b));
        let mut next = String::with_capacity(text.len() + marks.len());
        let mut done = 0;
        for (at, open) in marks {
            next.push_str(&text[done..at]);
            next.push(if open { '(' } else { ')' });
            done = at;
        }
        next.push_str(&text[done..]);
        text = next;
        changes = parser::old_parse(&text, FID)?.1;
    }
    Err(refused())
}

fn refused() -> Vec<Diagnostic> {
    vec![Diagnostic::error("F001", Span::new(FID, 0, 0), "لم يُنسَّق الملف لأن التنسيق كان سيغيّر معنى برنامجك، فبقي كما هو.")
        .with_help("هذا ليس خطأ في برنامجك. أبلغ المطوّرين وأرسل لهم الملف.")]
}

/// The symbol of a comparison (the short form) and its words (the prose form).
fn cmp_symbol(op: BinOp) -> &'static str {
    match op {
        BinOp::Eq => "==",
        BinOp::NotEq => "!=",
        BinOp::Lt => "<",
        BinOp::LtEq => "<=",
        BinOp::Gt => ">",
        _ => ">=",
    }
}

fn cmp_words(op: BinOp) -> String {
    match op {
        BinOp::Eq => w!(kw.equals).to_string(),
        BinOp::NotEq => format!("{} {}", w!(kw.no), w!(kw.equals)),
        BinOp::Lt => format!("{} {}", w!(cmp.smaller), w!(kw.from)),
        BinOp::LtEq => format!("{} {} {}", w!(kw.no), w!(kw.more), w!(kw.about)),
        BinOp::Gt => format!("{} {}", w!(cmp.greater), w!(kw.from)),
        _ => format!("{} {} {}", w!(kw.no), w!(kw.less), w!(kw.about)),
    }
}

/// May `x!` and `مضروب x` stand for each other here? Only where one token or one bracketed group is the whole operand and
/// nothing around it could take it apart: before it the start of a line, `=`, `(`, `قل`, `أرجع`, `إذا`, an operator or a
/// comparison; after it the end of the line, `)`, an operator or a comparison.
fn factorial_site(tokens: &[crate::token::Token], first: usize, after: usize) -> bool {
    use config::Kw;
    let op = |t: &Tok| matches!(t, Tok::Plus | Tok::Star | Tok::Slash | Tok::Percent | Tok::EqEq | Tok::NotEq | Tok::Lt | Tok::LtEq | Tok::Gt | Tok::GtEq);
    let before = match first.checked_sub(1).map(|j| &tokens[j].tok) {
        None => true,
        Some(t) => op(t) || matches!(t, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Assign | Tok::LParen | Tok::Kw(Kw::Say | Kw::Return | Kw::If | Kw::While)),
    };
    let behind = match tokens.get(after).map(|t| &t.tok) {
        None => true,
        Some(Tok::Ident(w)) => config::comparison_word(w).is_some(),
        Some(t) => op(t) || matches!(t, Tok::Newline | Tok::Dedent | Tok::Eof | Tok::RParen | Tok::Minus | Tok::Kw(Kw::No | Kw::Equals | Kw::Less | Kw::More)),
    };
    before && behind
}

fn is_operand(t: &Tok) -> bool {
    matches!(t, Tok::Int(_) | Tok::BigInt(_) | Tok::Ident(_))
}

/// Prose writes `مضروب ن` for `ن!`, the short form writes `ن!` for `مضروب ن`, at the same sites, so the two go back and forth.
fn factorial_edits(src: &str, tokens: &[crate::token::Token], style: Style, edits: &mut Vec<(usize, usize, String)>) {
    let fact = wn!(lib.math.factorial);
    for i in 0..tokens.len() {
        let (s, e) = (tokens[i].span.start as usize, tokens[i].span.end as usize);
        match (&tokens[i].tok, style) {
            (Tok::Bang, Style::Prose) if i > 0 => {
                let mut first = i - 1;
                if tokens[first].tok == Tok::RParen {
                    let mut depth = 0;
                    loop {
                        match tokens[first].tok {
                            Tok::RParen => depth += 1,
                            Tok::LParen => depth -= 1,
                            _ => {}
                        }
                        if depth == 0 || first == 0 {
                            break;
                        }
                        first -= 1;
                    }
                } else if !is_operand(&tokens[first].tok) {
                    continue;
                }
                if !factorial_site(tokens, first, i + 1) {
                    continue;
                }
                let at = tokens[first].span.start as usize;
                let gap = if src[..at].chars().next_back().map_or(false, |c| !c.is_whitespace() && c != '(') { " " } else { "" };
                edits.push((at, at, format!("{gap}{} ", w!(lib.math.factorial))));
                edits.push((s, e, String::new()));
            }
            (Tok::Ident(n), Style::Short) if n == fact => {
                let first = i + 1;
                let mut last = first;
                match tokens.get(first).map(|t| &t.tok) {
                    Some(Tok::LParen) => {
                        let mut depth = 0;
                        while last < tokens.len() {
                            match tokens[last].tok {
                                Tok::LParen => depth += 1,
                                Tok::RParen => depth -= 1,
                                _ => {}
                            }
                            if depth == 0 {
                                break;
                            }
                            last += 1;
                        }
                    }
                    Some(t) if is_operand(t) => {}
                    _ => continue,
                }
                if last >= tokens.len() || !factorial_site(tokens, i, last + 1) {
                    continue;
                }
                edits.push((s, tokens[first].span.start as usize, String::new()));
                let end = tokens[last].span.end as usize;
                edits.push((end, end, "!".to_string()));
            }
            _ => {}
        }
    }
}

/// `زد ع 1` (prose) and `ع += 1` (short) are one assignment. True when this statement was rewritten here.
#[allow(clippy::too_many_arguments)]
fn step_edits(
    src: &str,
    style: Style,
    st: &Stmt,
    target: &crate::ast::Expr,
    left: &crate::ast::Expr,
    right: &crate::ast::Expr,
    op: BinOp,
    bound: &std::collections::HashSet<String>,
    edits: &mut Vec<(usize, usize, String)>,
) -> bool {
    let Some((word, _)) = parser::step_words().into_iter().find(|(_, o)| *o == op) else { return false };
    let shown = parser::step_words().into_iter().position(|(_, o)| o == op).map(|k| [w!(ctx.add_to), w!(ctx.sub_from), w!(ctx.mul_by), w!(ctx.div_by)][k]).unwrap_or(word);
    let sym = ["+", "-", "*", "/"][parser::step_words().into_iter().position(|(_, o)| o == op).unwrap_or(0)];
    let (ws, ts, te) = (st.span.start as usize, target.span.start as usize, target.span.end as usize);
    let (rs, re) = (right.span.start as usize, right.span.end as usize);
    if !matches!(target.kind, ExprKind::Name(_)) || te > rs || re > src.len() || ws > ts {
        return false;
    }
    let written_step = parser::step_canon(&lexer::normalize_ident(src[ws..ts].trim())) == word;
    match style {
        Style::Short if written_step => {
            edits.push((ws, ts, String::new()));
            // `زد س` alone: the one it stands for was not written
            let one = if rs == re { "1" } else { "" };
            edits.push((te, rs, format!(" {sym}= {one}")));
            true
        }
        Style::Prose if !written_step && ws == ts && !bound.contains(&crate::value::fold_name(word)) => {
            // one operand token only, and the whole line is this assignment
            let simple = matches!(right.kind, ExprKind::Int(_) | ExprKind::BigInt(_) | ExprKind::Float(_) | ExprKind::Name(_) | ExprKind::Str(_))
                && !src[rs..re].starts_with('(');
            let alone = src[re..].split('\n').next().map_or(true, |rest| {
                let r = rest.trim_start();
                r.is_empty() || r.starts_with('#') || r.starts_with("--")
            });
            let starts = src[..ts].rsplit('\n').next().map_or(true, |head| head.trim().is_empty());
            if !(simple && alone && starts && crate::span::ignoring_spans(|| *left == *target)) {
                return false;
            }
            let mid: String = src[te..rs].chars().filter(|c| !c.is_whitespace()).map(|c| match c {
                '×' => '*',
                '÷' => '/',
                c => c,
            }).collect();
            let name: String = src[ts..te].chars().filter(|c| !c.is_whitespace()).collect();
            if mid != format!("{sym}=") && mid != format!("={name}{sym}") {
                return false;
            }
            edits.push((ts, rs, format!("{shown} {name} ")));
            true
        }
        _ => false,
    }
}

/// Is `s..e` inside one of the ranges (sorted by start, not overlapping)?
fn within(ranges: &[(usize, usize)], s: usize, e: usize) -> bool {
    let k = ranges.partition_point(|r| r.0 <= s);
    k > 0 && e <= ranges[k - 1].1
}

/// Is the whole text one bracketed group, `(...)`?
fn fully_wrapped(t: &str) -> bool {
    if !(t.starts_with('(') && t.ends_with(')')) {
        return false;
    }
    let mut depth = 0i32;
    for (i, c) in t.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 && i + 1 != t.len() {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

/// Every statement, inside the blocks too.
fn walk(stmts: &[Stmt], f: &mut dyn FnMut(&Stmt)) {
    for s in stmts {
        f(s);
        match &s.kind {
            StmtKind::If { branches, else_block } => {
                for (_, b) in branches {
                    walk(b, f);
                }
                if let Some(b) = else_block {
                    walk(b, f);
                }
            }
            StmtKind::While { body, .. } | StmtKind::For { body, .. } => walk(body, f),
            StmtKind::Fn(d) => walk(&d.body, f),
            StmtKind::Type(t) => t.methods.iter().for_each(|m| walk(&m.def.body, f)),
            StmtKind::Match { arms, .. } => arms.iter().for_each(|a| walk(&a.body, f)),
            StmtKind::Test { body, .. } => walk(body, f),
            _ => {}
        }
    }
}

fn format_inner(src: &str, style: Style, risky: bool) -> Result<String, Vec<Diagnostic>> {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let cleaned: String = src.chars().filter(|c| *c != '\r').collect();

    let (prog, info) = match parser::parse_for_format(&cleaned, FID) {
        Ok(x) => x,
        Err(d) => {
            // report against the text the caller has (it may contain CRs)
            return Err(if cleaned == src { d } else { parser::parse(src, FID).err().unwrap_or(d) });
        }
    };
    let mut cmps: Vec<(usize, usize, BinOp)> = if style == Style::Keep { vec![] } else { info.cmps.iter().filter(|(_, op)| *op != BinOp::In).map(|(sp, op)| (sp.start as usize, sp.end as usize, *op)).collect() };
    // the sites do not overlap: sorted by start, one binary search answers "is this range inside one of them"
    // nearly sorted already (parse order), so the small insertion sort is linear here
    crate::small_sort::sort_small(&mut cmps, |a, b| a.0.cmp(&b.0));
    let spans: Vec<(usize, usize)> = cmps.iter().map(|c| (c.0, c.1)).collect();
    let in_cmp = |s: usize, e: usize| within(&spans, s, e);
    // phrase edits of the plain formatter, except where a style rewrites the operator itself
    let phrase_edits: Vec<(Span, String)> = info.edits.into_iter().filter(|(sp, _)| !in_cmp(sp.start as usize, sp.end as usize)).collect();

    // 1. word edits: keyword spellings (token level) + comparison phrases (parser level)
    let tokens = lexer::lex(&cleaned, FID)?;
    let mut edits: Vec<(usize, usize, String)> =
        phrase_edits.iter().map(|(sp, t)| (sp.start as usize, sp.end as usize, t.clone())).collect();
    let mut phrases: Vec<(usize, usize)> = edits.iter().map(|e| (e.0, e.1)).collect();
    crate::small_sort::sort_small(&mut phrases, |a, b| a.0.cmp(&b.0));
    // the style's comparisons: short = symbols, prose = words (a phrase already written stays: the plain edits above unify it)
    for (s, e, op) in &cmps {
        let text = &cleaned[*s..*e];
        match style {
            Style::Short if text != cmp_symbol(*op) => edits.push((*s, *e, cmp_symbol(*op).to_string())),
            Style::Prose if matches!(text, "=" | "==" | "!=" | "<" | "<=" | ">" | ">=" | "≠" | "≤" | "≥") => {
                // `ع!=0` has no blanks around the sign: the words need them
                let pre = if cleaned[..*s].chars().next_back().map_or(false, |c| !c.is_whitespace()) { " " } else { "" };
                let post = if cleaned[*e..].chars().next().map_or(false, |c| !c.is_whitespace() && c != ')') { " " } else { "" };
                edits.push((*s, *e, format!("{pre}{}{post}", cmp_words(*op))));
            }
            _ => {}
        }
    }
    // the built-in names that have a prose spelling (`اسأل` / `جواب`), when nothing in the program could give them another meaning
    let (bound, opaque) = parser::bound_names(&tokens);
    let ask_pair = crate::words::PROSE_STYLE.iter().find(|(s, _)| *s == w!(fn.ask)).copied();
    let free = |w: &str| style != Style::Keep && risky && !opaque && !bound.contains(&crate::value::fold_name(w));
    if free(wn!(lib.math.factorial)) && free(&format!("ال{}", wn!(lib.math.factorial))) {
        factorial_edits(&cleaned, &tokens, style, &mut edits);
    }
    for (ti, t) in tokens.iter().enumerate() {
        // `*` and `/` are the canonical operators; `×` and `÷` stay accepted as input and are rewritten here
        if let Tok::Star | Tok::Slash = t.tok {
            let (s, e) = (t.span.start as usize, t.span.end as usize);
            match &cleaned[s..e] {
                "×" => edits.push((s, e, "*".to_string())),
                "÷" => edits.push((s, e, "/".to_string())),
                _ => {}
            }
            continue;
        }
        // the same for the one-character comparison signs (a Latin or Arabic keyboard has no key for them)
        if let Tok::LtEq | Tok::GtEq | Tok::NotEq = t.tok {
            let (s, e) = (t.span.start as usize, t.span.end as usize);
            if in_cmp(s, e) {
                continue;
            }
            let plain = match &cleaned[s..e] {
                "≤" => "<=",
                "≥" => ">=",
                "≠" => "!=",
                _ => continue,
            };
            edits.push((s, e, plain.to_string()));
            continue;
        }
        if let Tok::Ident(n) = &t.tok {
            if let (Some((short, prose)), true) = (ask_pair, risky && style != Style::Keep && !opaque) {
                let f = |w: &str| crate::value::fold_name(&lexer::normalize_ident(w));
                if !bound.contains(&f(short)) && !bound.contains(&f(prose)) {
                    let (s, e) = (t.span.start as usize, t.span.end as usize);
                    let (from, to) = if style == Style::Prose { (short, prose) } else { (prose, short) };
                    if crate::value::fold_name(n) == f(from) {
                        edits.push((s, e, to.to_string()));
                    }
                }
            }
            continue;
        }
        let Tok::Kw(_) = t.tok else { continue };
        let (s, e) = (t.span.start as usize, t.span.end as usize);
        if within(&phrases, s, e) || in_cmp(s, e) {
            continue;
        }
        let raw = &cleaned[s..e];
        let norm = lexer::normalize_ident(raw);
        let mut canon = config::canonical_spelling(&norm).to_string();
        match style {
            Style::Short => {
                let words = norm.split_whitespace().collect::<Vec<_>>().join(" ");
                if let Some((short, _)) = crate::words::PROSE_STYLE.iter().find(|(s, p)| *s != w!(fn.ask) && lexer::normalize_ident(p) == words) {
                    canon = short.to_string();
                }
            }
            Style::Prose => {
                if let Some((_, prose)) = crate::words::PROSE_STYLE.iter().find(|(s, _)| *s != w!(fn.ask) && *s == canon) {
                    let soft = crate::words::PROSE_KEYWORDS.iter().any(|(w, soft)| *soft && *w == lexer::normalize_ident(prose));
                    // the phrase `متى كان` is read as a keyword only at the start of a line or after `وإلا`: `قيمة إذا شرط وإلا قيمة` keeps `إذا`
                    let starts = ti == 0 || matches!(tokens[ti - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Kw(config::Kw::Else));
                    if (risky || !soft) && (starts || !prose.contains(' ')) {
                        canon = prose.to_string();
                    }
                }
            }
            Style::Keep => {}
        }
        if canon != raw {
            edits.push((s, e, canon));
        }
    }
    // `س += 1` and `س = س + 1`: the same assignment
    if style != Style::Keep && risky {
        walk(&prog.stmts, &mut |st| {
            // `اجعل س جواب "..."`: the prose form of a definition from the answer has no `=`
            if let (StmtKind::Bind { name, value, .. }, Some((short, prose)), false) = (&st.kind, ask_pair, opaque) {
                let f = |w: &str| crate::value::fold_name(&lexer::normalize_ident(w));
                let asks = matches!(&value.kind, ExprKind::Call { callee, .. } if matches!(&callee.kind, ExprKind::Name(n) if f(&n.name) == f(short)));
                let (ne, vs) = (name.span.end as usize, value.span.start as usize);
                // a name that opens its statement (`ب = ...` without a word, `و ب = ...`) keeps its `=`
                if asks && name.span.start != st.span.start && ne <= vs && !bound.contains(&f(short)) && !bound.contains(&f(prose)) {
                    match style {
                        Style::Prose if cleaned[ne..vs].trim() == "=" => edits.push((ne, vs, " ".to_string())),
                        Style::Short if cleaned[ne..vs].trim().is_empty() => edits.push((ne, vs, " = ".to_string())),
                        _ => {}
                    }
                }
            }
            let StmtKind::Assign { target, value, .. } = &st.kind else { return };
            let ExprKind::Binary { op, left, right } = &value.kind else { return };
            if step_edits(&cleaned, style, st, target, left, right, *op, &bound, &mut edits) {
                return;
            }
            let sym = match op {
                BinOp::Add => '+',
                BinOp::Sub => '-',
                BinOp::Mul => '*',
                BinOp::Div => '/',
                _ => return,
            };
            let (te, rs, re) = (target.span.end as usize, right.span.start as usize, right.span.end as usize);
            let (ts, ls, le) = (target.span.start as usize, left.span.start as usize, left.span.end as usize);
            if te > rs || re > cleaned.len() || le > cleaned.len() {
                return;
            }
            let mid = &cleaned[te..rs];
            match style {
                Style::Short if crate::span::ignoring_spans(|| **left == *target) => {
                    let squeezed: String = mid.chars().filter(|c| !c.is_whitespace()).map(|c| match c {
                        '×' => '*',
                        '÷' => '/',
                        c => c,
                    }).collect();
                    let tt: String = cleaned[ls..le].chars().filter(|c| !c.is_whitespace()).collect();
                    if squeezed == format!("={tt}{sym}") {
                        edits.push((te, rs, format!(" {sym}= ")));
                        // `س *= (ر)`: the brackets around the whole operand are not needed (and the prose form adds them)
                        if fully_wrapped(&cleaned[rs..re]) {
                            edits.push((rs, rs + 1, String::new()));
                            edits.push((re - 1, re, String::new()));
                        }
                    } else if squeezed == format!("={tt}{sym}(") && cleaned[re..].starts_with(')') {
                        // the prose form wrote the operand in brackets
                        edits.push((te, rs, format!(" {sym}= ")));
                        edits.push((re, re + 1, String::new()));
                    }
                }
                Style::Short if mid.trim() == format!("{sym}=") && fully_wrapped(&cleaned[rs..re]) => {
                    edits.push((rs, rs + 1, String::new()));
                    edits.push((re - 1, re, String::new()));
                }
                Style::Prose if mid.trim() == format!("{sym}=") => {
                    let tt = &cleaned[ts..te];
                    // the operand needs its brackets when it is looser than the operator (`س -= 1 + 2` is `س = س - (1 + 2)`)
                    let wrap = !fully_wrapped(&cleaned[rs..re]) && match &right.kind {
                        ExprKind::Binary { op: r, .. } => !matches!((sym, r), ('+' | '-', BinOp::Mul | BinOp::Div | BinOp::IntDiv | BinOp::Mod | BinOp::Pow) | ('*' | '/', BinOp::Pow)),
                        ExprKind::Unary { op: UnaryOp::Not, .. } | ExprKind::Lambda { .. } | ExprKind::Cond { .. } => true,
                        _ => false,
                    };
                    // only the text between the target and the operand changes: the operand itself keeps its own edits
                    edits.push((te, rs, if wrap { format!(" = {tt} {sym} (") } else { format!(" = {tt} {sym} ") }));
                    if wrap {
                        edits.push((re, re, ")".to_string()));
                    }
                }
                _ => {}
            }
        });
    }
    // a long file has tens of thousands of edits (a style rewrites most lines). The key is distinct: where, then an insertion
    // (empty range) before a replacement that starts at the same place, then the order they were found in
    let mut order: Vec<(usize, usize, usize)> = edits.iter().enumerate().map(|(i, e)| (e.0, e.1, i)).collect();
    crate::small_sort::sort_long(&mut order);
    let mut text = String::with_capacity(cleaned.len());
    let mut at = 0;
    for &(s, e, i) in &order {
        if s < at {
            continue; // overlapping edit (cannot happen); keep the first
        }
        text.push_str(&cleaned[at..s]);
        text.push_str(&edits[i].2);
        at = e;
    }
    text.push_str(&cleaned[at..]);

    // 2. layout
    let text = normalize_layout(&text)?;

    // 3. safety: same program
    match parser::parse_for_format(&text, FID).map(|x| x.0) {
        Ok(p2) if crate::span::ignoring_spans(|| p2 == prog) => Ok(text),
        _ => Err(refused()),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Line {
    Blank,
    Code,
    Comment,
    Cont,
}

/// Indentation, trailing spaces and blank lines (words are already canonical).
fn normalize_layout(text: &str) -> Result<String, Vec<Diagnostic>> {
    let tokens = lexer::lex(text, FID)?;

    // byte offsets where a logical line starts, and bracket depth per offset
    let mut starts = std::collections::HashSet::new();
    let mut at_start = true;
    let mut brackets: Vec<(usize, i32)> = vec![];
    for t in &tokens {
        match t.tok {
            Tok::Newline | Tok::Indent | Tok::Dedent => at_start = true,
            Tok::Eof => {}
            ref other => {
                if at_start {
                    starts.insert(t.span.start as usize);
                    at_start = false;
                }
                match other {
                    Tok::LParen | Tok::LBracket | Tok::LBrace => brackets.push((t.span.start as usize, 1)),
                    Tok::RParen | Tok::RBracket | Tok::RBrace => brackets.push((t.span.start as usize, -1)),
                    _ => {}
                }
            }
        }
    }

    // per physical line: class, leading width, content (without leading blanks)
    struct L<'a> {
        class: Line,
        width: usize,
        rest: &'a str,
    }
    let mut lines: Vec<L> = vec![];
    let mut offset = 0usize;
    let mut bdepth = 0i32;
    let mut bi = 0usize;
    for raw in text.split('\n') {
        let lead = raw.len() - raw.trim_start_matches(|c: char| c == ' ' || lexer_is_mark(c)).len();
        let width = raw[..lead].chars().filter(|c| *c == ' ').count();
        let rest = raw[lead..].trim_end_matches([' ', '\t']);
        let p = offset + lead;
        while bi < brackets.len() && brackets[bi].0 < p {
            bdepth += brackets[bi].1;
            bi += 1;
        }
        let class = if rest.is_empty() {
            Line::Blank
        } else if bdepth > 0 {
            Line::Cont
        } else if starts.contains(&p) {
            Line::Code
        } else if rest.starts_with('#') || rest.starts_with("--") {
            Line::Comment
        } else {
            Line::Cont
        };
        lines.push(L { class, width, rest });
        offset += raw.len() + 1;
    }

    let mut out: Vec<String> = vec![];
    let mut stack: Vec<usize> = vec![0];
    let mut delta: isize = 0;
    let mut prev_blank = true; // true at the start: drops leading blank lines
    for i in 0..lines.len() {
        let l = &lines[i];
        match l.class {
            Line::Blank => {
                if !prev_blank {
                    out.push(String::new());
                    prev_blank = true;
                }
            }
            Line::Code => {
                if l.width > *stack.last().unwrap() {
                    stack.push(l.width);
                } else {
                    while l.width < *stack.last().unwrap() && stack.len() > 1 {
                        stack.pop();
                    }
                }
                let depth = stack.len() - 1;
                delta = (depth * 4) as isize - l.width as isize;
                out.push(format!("{}{}", " ".repeat(depth * 4), l.rest));
                prev_blank = false;
            }
            Line::Comment => {
                // the next code line decides whether a comment belongs to a block that is about to open
                let next = lines[i + 1..].iter().find(|n| n.class == Line::Code).map(|n| n.width).unwrap_or(0);
                let top = *stack.last().unwrap();
                let inside = stack.iter().skip(1).filter(|w| **w <= l.width).count();
                let depth = if next > top && l.width >= next { stack.len() } else { inside };
                out.push(format!("{}{}", " ".repeat(depth * 4), l.rest));
                prev_blank = false;
            }
            Line::Cont => {
                let w = (l.width as isize + delta).max(0) as usize;
                out.push(format!("{}{}", " ".repeat(w), l.rest));
                prev_blank = false;
            }
        }
    }
    while out.last().map_or(false, |l| l.is_empty()) {
        out.pop();
    }
    if out.is_empty() {
        return Ok(String::new());
    }
    out.push(String::new());
    Ok(out.join("\n"))
}

/// Direction marks the lexer ignores at the start of a line.
fn lexer_is_mark(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{061C}')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(s: &str) -> String {
        format_source(s).unwrap_or_else(|e| panic!("{:?}", e.iter().map(|d| d.message.clone()).collect::<Vec<_>>()))
    }

    #[test]
    fn same_program_check_ignores_positions_only() {
        let a = parser::parse("اطبع 1
", FID).unwrap();
        let b = parser::parse("

اطبع  1
", FID).unwrap();
        let c = parser::parse("اطبع 2
", FID).unwrap();
        assert!(a != b, "different positions differ outside the check");
        assert!(crate::span::ignoring_spans(|| a == b));
        assert!(!crate::span::ignoring_spans(|| a == c), "a different program must still differ");
        assert!(a != b, "the flag is restored");
    }

    #[test]
    fn words_become_canonical() {
        assert_eq!(f("اذا س اكبر من 3\n    اطبع \"أ\"\n"), "إذا س أكبر من 3\n    اطبع \"أ\"\n");
        assert_eq!(f("وليكن س = 3\nفلتكن ق = 4\nليكن ع = 5\n"), format!("ليكن س = 3\n{} ق = 4\nليكن ع = 5\n", config::canonical_spelling("لتكن")));
        assert_eq!(f("استعمل رياضيات\n"), "استخدم رياضيات\n");
        assert_eq!(f("عرف ف س\n    ارجع س\n"), "عرّف ف س\n    أرجع س\n");
    }

    #[test]
    fn comparisons_become_canonical_but_agreement_stays() {
        assert_eq!(f("ليكن ب = س أكثر من 3\n"), "ليكن ب = س أكبر من 3\n");
        assert_eq!(f("ليكن ب = س اقل من 3\n"), "ليكن ب = س أصغر من 3\n");
        assert_eq!(f("ليكن ب = س أكبر من أو يساوي 3\n"), "ليكن ب = س لا يقل عن 3\n");
        assert_eq!(f("ليكن ب = س أكبر من أو تساوي 3\n"), "ليكن ب = س لا تقل عن 3\n");
        assert_eq!(f("ليكن ب = س ليس أقل من 3\n"), "ليكن ب = س لا يقل عن 3\n");
        assert_eq!(f("ليكن ب = س ليس أكثر من 3\n"), "ليكن ب = س لا يزيد عن 3\n");
        assert_eq!(f("ليكن ب = س أصغر من أو يساوي 3\n"), "ليكن ب = س لا يزيد عن 3\n");
        assert_eq!(f("ليكن ب = س لا تقل عن 3\n"), "ليكن ب = س لا تقل عن 3\n");
        assert_eq!(f("ليكن ب = س لا تساوي 3\n"), "ليكن ب = س لا تساوي 3\n");
        assert_eq!(f("ليكن ب = س تساوي 3\n"), "ليكن ب = س تساوي 3\n");
    }

    #[test]
    fn identifiers_named_like_comparison_words_are_untouched() {
        assert_eq!(f("ليكن اكبر = 3\nاطبع اكبر\n"), "ليكن اكبر = 3\nاطبع اكبر\n");
    }

    #[test]
    fn layout() {
        assert_eq!(f("ليكن س = 1   \n\n\n\nإذا س يساوي 1\n  اطبع س   \n  إذا صح\n     اطبع 2\n"),
            "ليكن س = 1\n\nإذا س يساوي 1\n    اطبع س\n    إذا صح\n        اطبع 2\n");
        assert_eq!(f("\n\nاطبع 1"), "اطبع 1\n");
        assert_eq!(f("اطبع 1\r\nاطبع 2\r\n"), "اطبع 1\nاطبع 2\n");
        assert_eq!(f(""), "");
    }

    #[test]
    fn comments_are_kept_and_aligned() {
        let src = "-- رأس\nإذا صح\n  -- داخل\n  اطبع 1  -- ذيل\n  -- آخر الكتلة\nاطبع 2\n";
        assert_eq!(f(src), "-- رأس\nإذا صح\n    -- داخل\n    اطبع 1  -- ذيل\n    -- آخر الكتلة\nاطبع 2\n");
    }

    #[test]
    fn times_and_divide_signs_become_star_and_slash() {
        assert_eq!(f("اطبع ٣ × ٤ ÷ 2\n"), "اطبع ٣ * ٤ / 2\n");
        assert_eq!(f("اطبع \"٣ × ٤ ÷ 2\" -- ×\n"), "اطبع \"٣ × ٤ ÷ 2\" -- ×\n"); // strings and comments are untouched
        assert_eq!(f("اطبع 7 // 2 * 3\n"), "اطبع 7 // 2 * 3\n");
        let once = f("ليكن س = 6 ÷ 3 × 2\n");
        assert_eq!(once, "ليكن س = 6 / 3 * 2\n");
        assert_eq!(f(&once), once);
    }

    #[test]
    fn punctuation_is_kept() {
        assert_eq!(f("اطبع 1 و 2\nاطبع 1، 2\n"), "اطبع 1 و 2\nاطبع 1، 2\n");
    }

    #[test]
    fn idempotent() {
        let src = "اذا س اكثر من 3\n  اطبع \"أ\"\nوالا اذا س ليس اقل من 0\n  اطبع 1\n";
        let once = f(src);
        assert_eq!(f(&once), once);
    }

    #[test]
    fn upgrade_adds_only_the_brackets_the_new_rule_needs() {
        let up = |s: &str| upgrade(s).unwrap_or_else(|e| panic!("{s:?}: {}", e[0].message));
        // the value of a preposition stops before arithmetic in 0.2
        assert_eq!(up("قل ف س مع ص + 1\n"), "قل ف س مع (ص + 1)\n");
        assert_eq!(up("قل ف 1 مع ص * 2 + 1 إلى -س^2\r\n"), "قل ف 1 مع (ص * 2 + 1) إلى (-س^2)\r\n");
        assert_eq!(up("\u{FEFF}قل ف 1 مع (أ) + (ب)  -- ملاحظة\n"), "\u{FEFF}قل ف 1 مع ((أ) + (ب))  -- ملاحظة\n");
        // an inner application takes its own preposition in 0.2: the old meaning keeps it outside
        assert_eq!(up("عرّف ف أ من ب = 0\n    أرجع أ\nقل ف قيمة \"أ\" من د\n"), "عرّف ف أ من ب = 0\n    أرجع أ\nقل ف (قيمة \"أ\") من د\n");
        // 0.1 could not run these (the outer head takes no such preposition): they are lines of 0.2 only
        for new in ["قل طول قيمة \"أ\" من د\n", "قل طول قيمة 1 من د\n", "قل قيمة \"ب\" من قيمة \"أ\" من د\n"] {
            assert_eq!(up(new), new);
        }
        assert_eq!(up("عرّف ف أ مع ب = 0\n    أرجع أ\nعرّف ج س مع ص = 0\n    أرجع س\nقل ف ج 1 مع 2\n"),
            "عرّف ف أ مع ب = 0\n    أرجع أ\nعرّف ج س مع ص = 0\n    أرجع س\nقل ف (ج 1) مع 2\n");
        assert_eq!(up("قل \"{ف ج 1 من 2}\"\n"), "قل \"{ف ج 1 من 2}\"\n");
        assert_eq!(up("قل \"{أضف قيمة 1 من د إلى ق}\"\n"), "قل \"{أضف قيمة 1 من د إلى ق}\"\n");
        // `من` and an imported module
        assert_eq!(up("استخدم رياضيات\nقل طول جذر 16 من رياضيات\n"), "استخدم رياضيات\nقل طول (جذر 16) من رياضيات\n");
        // a line 0.2 refuses: the error says how to upgrade it
        let src = "قل ف س مع ص + 1 إلى ع\n";
        let help = parser::parse(src, FID).unwrap_err()[0].help.clone().unwrap_or_default();
        assert!(help.contains("--ترقية"), "{help}");
        assert_eq!(up(src), "قل ف س مع (ص + 1) إلى ع\n");
        // the pipe keeps «عند الفشل» in the value of its step, as before
        assert_eq!(up("ليكن ن = 1 ثم ف مع 2 عند الفشل 0\n"), "ليكن ن = 1 ثم ف مع 2 عند الفشل 0\n");
        // pipe steps
        assert_eq!(up("ليكن ن = 1 ثم ف مع 2 + 3\n"), "ليكن ن = 1 ثم ف مع (2 + 3)\n");
        // untouched: the same reading under both rules
        for same in [
            "قل ف س مع ص\n",
            "قل ف س مع (ص + 1)\n",
            "قل ف س مع -1 يساوي 0\n",
            "قل عنصر 1 من ق\n",
            "قل ف (ج 1) مع 2\n",
            "لكل ك من 1 إلى طول ق + 1\n    قل ك\n",
            "ليكن قيمة = 3\nقل طول قيمة من د\n",
            "قل مطلق س مع 5، 2\n",
            // the closed argument and the last argument of a whole statement read the arithmetic as 0.1 did
            "عرّف ف أ مع ب إلى ج = 0\n    أرجع أ\nقل ف س مع ص + 1 إلى 5\n",
            "عرّف ف أ مع ب = 0\n    أرجع أ\nف س مع ص + 1\n",
            // a parameter of `عدّل` hides the function of the same name
            "عرّف رمّز أ مع ب
    أرجع أ
عدّل ف م مع رمز مع ن
    أرجع ف م مع رمز مع ن
",
        ] {
            assert_eq!(up(same), same);
        }
        // the warning of the same places
        let ws = crate::lint::warnings(&parser::parse("قل ف س مع ص + 1\n", FID).unwrap(), "قل ف س مع ص + 1\n");
        assert_eq!(ws.iter().map(|d| d.code).collect::<Vec<_>>(), ["R006"]);
    }

    #[test]
    fn bare_collections_and_header_colons_are_written_in_full() {
        // `قائمة` and `قاموس` alone are the empty ones; the formatter writes the word that says so
        assert_eq!(f("ليكن ق = قائمة\nليكن د = قاموس\nقل (قائمة)\n"), "ليكن ق = قائمة فارغة\nليكن د = قاموس فارغ\nاطبع (قائمة فارغة)\n");
        assert_eq!(f("ليكن م = قائمة قائمة و قائمة 1\n"), "ليكن م = قائمة قائمة فارغة و قائمة 1\n");
        assert_eq!(f("ليكن ق = قائمة فارغة\nليكن ك = قائمة\n    1\n"), "ليكن ق = قائمة فارغة\nليكن ك = قائمة\n    1\n");
        // a `:` at the end of a header is taken off (the same program)
        assert_eq!(f("إذا س أكبر من 3:\n    اطبع 1\nوإلا:\n    اطبع 2\n"), "إذا س أكبر من 3\n    اطبع 1\nوإلا\n    اطبع 2\n");
        assert_eq!(f("طالما س :\n    اطبع 1\n"), "طالما س\n    اطبع 1\n");
        assert_eq!(f("عرّف ف ن:\n    اطبع 1\n"), "عرّف ف ن\n    اطبع 1\n");
        // numbers written scientifically stay as written
        let sci = "اطبع 1.0e20\nاطبع 2.5e-3 + 1e6\n";
        assert_eq!(f(sci), sci);
        // the warning names the colon and gives the line without it
        let src = "إذا صح:\n    اطبع 1\n";
        let ws = crate::lint::warnings(&parser::parse(src, FID).unwrap(), src);
        assert_eq!(ws.iter().map(|d| d.code).collect::<Vec<_>>(), ["R007"]);
        assert_eq!(ws[0].suggestion.as_deref(), Some("إذا صح"));
    }

    #[test]
    fn parse_errors_are_returned() {
        assert!(format_source("إذا\n").is_err());
    }
}
