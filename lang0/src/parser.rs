//! Parser: tokens -> AST for the "نحو" syntax (see `SYNTAX.md`). OWNER: parser lane.
//! Contract: see `ast.rs`, `token.rs`, and ARCHITECTURE.md.
//!
//! Layout of this module:
//! - `parser.rs` (this file): API, token cursor, error helpers, error recovery,
//!   and one small function per statement form (`parse_if`, `parse_for`, ...).
//! - `parser/expr.rs`: expressions, application rule, relative clauses, literals,
//!   patterns, string interpolation.
//! - `parser/tests.rs`: unit tests.
//!
//! # Desugaring table (the interpreter lane implements these runtime names)
//!
//! Synthetic names start with `%` so they can never clash with user names.
//!
//! | source | AST |
//! |---|---|
//! | `قل a و b` (or `اطبع`) | `Expr(Call(Name "قل", [a, b]))` (positional); `قل` alone = `Call(Name "قل", [])` |
//! | `f x` / `علامة الطالب` (application) | `Call(Name f, [x])` (x positional, `Arg.name = None`) |
//! | `f x مع y إلى z` (prepositional args) | `Call(Name f, [x, Arg{name: "مع", y}, Arg{name: "إلى", z}])`; the prep word is the canonical spelling (`إلى` even if written `الى`). `عشوائي من 1 إلى 10`: no first arg, just the prep args |
//! | `اسم صاحب الكتاب` | `Call(اسم, [Call(صاحب, [الكتاب])])` (right-nested; preps attach to the outermost head) |
//! | `طالب له اسم "x" و علامة 3` | `Call(Name طالب, [Arg{name: "اسم", ..}, Arg{name: "علامة", ..}])` (all args named); variant `دائرة لها نق 2` likewise; plain variant = `Name` |
//! | `لا شيء` | `Name "لا_شيء"` |
//! | `نجاح x` / `فشل x` | `Call(Name "نجاح"/"فشل", [x])` |
//! | `حاول x` | `ExprKind::Try(x)` |
//! | `X عند الفشل Y` | `Call(Name "%عند_الفشل", [X, Y])` |
//! | `L التي PRED` (relative clause) | `Call(Name "%صفي", [L, Lambda{params: ["%ع"], body}])`; PRED = comparator + rhs gives `body = Binary{op, Name "%ع", rhs}`; PRED = NAME gives `body = Call(Name NAME, [Name "%ع"])` |
//! | `س ضمن ق` | `Binary{In, س, ق}` |
//! | `a لا يقل عن b` / `لا تقل عن` | `Binary{GtEq}`; `لا يزيد عن` = `LtEq`; `يساوي` = `Eq`; `لا يساوي` = `NotEq`; `أكبر من` = `Gt`; `أصغر من` = `Lt` |
//! | `إذا c <simple statement>` (also after `وإلا إذا c`, `وإلا`, `طالما c`; `فأرجع` `فتوقف` `فتابع` `فاطبع` too) | the same node with a one-statement block |
//! | `a أكثر من b` / `أكبر من أو يساوي` / `ليس أقل من` ... | the same `Binary` ops (see SYNTAX.md "Variants") |
//! | `قائمة a و b` / `قائمة فارغة` / vertical form | `ExprKind::List` |
//! | `قاموس k هو v و ...` / `قاموس فارغ` / vertical form | `ExprKind::Dict` |
//! | `رقم يعطي e` | `Lambda{params: [رقم], body: e}` |
//! | `كرر N مرات` + block | `For{var: "%_", iter: Call(Name "%مدى_شامل", [1, N]), body}` |
//! | `لكل س من A إلى B` + block | `For{var: س, iter: Call(Name "%مدى_شامل", [A, B]), body}` (inclusive; descending when A > B) |
//! | `لكل س في X` + block | `For{var: س, iter: X, body}` |
//! | `PLACE = e` | `Assign{target, op: Set, value}`; target = `Name` or `Call(Name field, [place])` chain (`علامة الطالب`) |
//! | `a إذا c وإلا b` (in a value position, right-associative) | `Cond{cond: c, then: a, other: b}` |
//! | `v ثم f مع x ثم g` (lowest precedence, left-associative; also `ثم قل` and `ثم التي ...`) | `Call(g, [Call(f, [v, Arg{مع, x}])])` (the step's span is the call's span) |
//! | `PLACE += e` (`-=` `*=` `/=` `%=`) | the same `Assign` with `value = Binary{Add, PLACE, e}` (`e` is one operand: `س -= 1 + 2` is `س = س - (1 + 2)`) |
//! | `f a، b` (not in an item list) / `f(a، b)` | the same `Call` as `f a مع b`; in `قل` items, lists and fields a comma still separates items |
//! | `ليكن س = e` | `Bind{mutable: true}`; `ثابت س = e` gives `mutable: false`; `ty` always None |
//! | `ليكن أ = x و ب = y` | two `Bind`s; the second one's span starts at its name (`multi.rs`: P044 when it is already visible) |
//! | `ليكن أ و ب = e` / `أ و ب = e` | `Bind`/`Assign أ = e` then `ب = أ` (`e` runs once) |
//! | `عرّف f x مع y = d` + block (also `عرّف f(x، y = d)`) | `FnDef{mutating: false, params: [Param{prep: None, x}, Param{prep: Some("مع"), y, default: d}]}`; the first param is optional |
//! | `عدّل f x ...` | same with `mutating: true` (also for methods; a method's receiver is implicit) |
//! | `نوع T له a و b` + method block | `Type(TypeDef{fields, methods})`, fields untyped (`Field.ty = None`) |
//! | `نوع T إما A أو B له x و y` | `Enum(EnumDef{variants})`, variant payloads are named `Field`s |
//! | `حسب e` + `حالة P` blocks + `وإلا` block | `Match`; the `وإلا` block is an arm with `Pattern::Wildcard` |
//! | patterns | number/string/`صح`/`خطأ` -> literal; `VARIANT` -> `Name`; `VARIANT x` / `نجاح x` / `فشل x` / `بعض x` -> `Ctor{path: [VARIANT], args: [Name x]}`; `لا شيء` -> `Name "لا_شيء"`; `_` -> `Wildcard` |
//! | `استخدم M` | `Use{path: [M]}` |
//! | `انتظر N` (statement only) | `Expr(Call(Name "انتظر", [N]))`: delay in milliseconds (Arduino); elsewhere `انتظر` stays reserved (P015) |
//! | `كل لحظة` + block | `For{var: "%لحظة", iter: Call(Name "%كل_لحظة", []), body}`: Arduino `loop()`; the simulator runs it N times (default 3, `LANG0_LOOP_N` / `--لحظات`) |
//!
//! # Error codes (all messages are Arabic, with help and, when obvious, a suggestion)
//!
//! | code | meaning |
//! |------|---------|
//! | P001 | unexpected token: expected X but found Y |
//! | P002 | a `:` was written where "نحو" has none (headers end the line) |
//! | P003 | `=` used where a comparison was meant (or `==` where `=` was meant) |
//! | P004 | parenthesis not closed (points at the opener) or closed with the wrong kind |
//! | P005 | unexpected indent |
//! | P006 | expected an indented block after a header |
//! | P007 | `وإلا` without a matching `إذا` |
//! | P008 | (retired) |
//! | P009 | invalid assignment target |
//! | P010 | chained comparison `أ أصغر من ب أصغر من ج` |
//! | P011 | (retired) |
//! | P012 | empty `{}` inside a string |
//! | P013 | string with `{...}` where a plain string is required (pattern) |
//! | P014 | reserved word used where a name is expected |
//! | P015 | reserved-for-the-future word (`انتظر`, `غير_آمن`) |
//! | P016 | (retired) |
//! | P017 | (retired) |
//! | P018 | nesting too deep / expression chain too long |
//! | P019 | (retired) |
//! | P020 | (retired) `+=` / `-=` / `*=` / `/=` / `%=` now exist: `س += 1` is `س = س + 1` |
//! | P021 | old-style symbol (`,` outside item lists, glued `.` field access, `[ ]` `{ }` `؟`) where "نحو" uses words (`و`, `قائمة`, `قاموس`, `حاول`) |
//! | P022 | `و` glued to the next word (`والاسم`) |
//! | P023 | a name starting with `ال` used as if it were a function |
//! | P024 | a keyword of the old syntax (`دالة`, `متغير`, `طابق`, `تعداد`) used as a statement |
//! | P025 | a verification clause (`يشترط` `يضمن` `ثابت الحلقة` `ينقص`) in the wrong place |
//! | P026 | فاء الجواب (`فأرجع` `فتوقف` `فتابع` `فقل`) outside an `إذا` line |
//! | P027 | `وإذا` / `فإذا`: «إذا ولا وإلا إذا؟» |
//! | P028 | bare `إلا` (meant `وإلا`) |
//! | P030 | the conditional expression `قيمة إذا شرط` without its `وإلا قيمة` |
//! | P032 | a permanent definition (`هو`, switch) that certainly needs itself |
//! | P033 | `هو` inside a block or a function |
//! | P037 | `بعد` (switch) without a changing operation on a place |
//! | P038 | the name of a permanent definition is taken |
//! | P039 | (retired: a new name close to a visible one is the warning R004 of `lint.rs`) |
//! | P042 | several names without `=` and a value (`ليكن أ و ب`) |
//! | P043 | several values after the `=` of several names (`ليكن أ و ب = 1، 2`) |
//! | P044 | `و NAME =` with a name already visible, or a name written twice on the line |
//! | P045 | a number written in words with its parts out of order (`math_words.rs`) |
//! | P046 | a module that defines a number word as a name (`math_words.rs`; elsewhere it is the warning R005) |
//! | P031 | a step of the pipe `ثم` with a positional argument (only prepositional ones follow the function name) |
//! | P029 | the prose `إذا` (`متى كان`) with nothing after it: the two names used to be a call |
//! | P041 | a malformed law or example (`قانون` `مثال`): an unknown width, no `يضمن`, a line that is not a clause |

mod implicit;
mod multi;
mod math_words;
pub(crate) use math_words::{resolve_equals, taken as number_names};
pub(crate) use implicit::near_names;
#[cfg(feature = "words")]
pub(crate) use multi::in_target_list;
mod inherit;
mod nahw;

use crate::ast::*;
use crate::config::{self, Kw};
use crate::diag::Diagnostic;
use crate::lexer;
use crate::span::{FileId, Span};
use crate::token::{StrPiece, Tok, Token};

mod expr;
#[cfg(test)]
mod tests;

const MAX_DEPTH: u32 = 64;
const MAX_CHAIN: usize = 1000;

/// Synthetic names produced by desugaring (documented above).
pub const SAY_FN: &str = wn!(fn.say);
/// The field name of `دالة اسم`: the node is `Field(Name اسم, FN_VALUE)`, and no engine calls the name.
pub const FN_VALUE: &str = "%دالة";
/// `بـ` of `زد س بـ 5` (the lexer drops the stretching stroke).
const BY_LETTER: &str = "ب";
pub const RANGE_FN: &str = "%مدى_شامل";
/// `Some(false)` for the ascending range function, `Some(true)` for the descending one, `None` for anything else.
pub fn range_direction(name: &str) -> Option<bool> {
    if name == RANGE_FN {
        Some(false)
    } else if name == RANGE_DOWN_FN {
        Some(true)
    } else {
        None
    }
}
/// `لكل س من أ نزولا إلى ب`: the descending range (a, a-1, ..., b; empty when a < b). `RANGE_FN` is the ascending one.
pub const RANGE_DOWN_FN: &str = "%مدى_نازل";
pub const FILTER_FN: &str = "%صفي";
/// `ن!`: the factorial, a hidden built-in (it is `مضروب` of `رياضيات`, with the same errors).
pub const FACTORIAL_FN: &str = "%مضروب";
/// What a word that no definition of the program's answers (in either article spelling) still means.
pub(crate) fn late_builtin(name: &str) -> Option<&'static str> {
    if name == wn!(lib.math.factorial) {
        return Some(FACTORIAL_FN);
    }
    None
}
pub const FALLBACK_FN: &str = "%عند_الفشل";
pub const REPEAT_VAR: &str = "%_";
pub const FILTER_PARAM: &str = "%ع";
pub const NONE_NAME: &str = w!(variant.none);
/// `انتظر N` statement (delay in milliseconds) and `كل لحظة` block (Arduino `loop()`).
pub const WAIT_FN: &str = wn!(lib.arduino.wait);
pub const EVERY_MOMENT_FN: &str = "%كل_لحظة";
pub const MOMENT_VAR: &str = "%لحظة";
const EVERY_WORD: &str = w!(ctx.every);
const MOMENT_WORD: &str = w!(ctx.moment);

/// Lex + parse a whole file.
pub fn parse(src: &str, file: FileId) -> Result<Program, Vec<Diagnostic>> {
    let prog = lexer::lex(src, file).and_then(|tokens| parse_with(tokens, file, Some(src))).map_err(|ds| english_hints(ds, src))?;
    let found = valueless_names(&prog.stmts);
    if found.is_empty() {
        Ok(prog)
    } else {
        Err(found)
    }
}

/// `parse` for an imported file: it may not take a number word as a name (P046).
pub fn parse_module(src: &str, file: FileId) -> Result<Program, Vec<Diagnostic>> {
    let errors = math_words::module_errors(src, file);
    if errors.is_empty() {
        parse(src, file)
    } else {
        Err(errors)
    }
}

/// P040: the bare name of a function that has no parameters AND gives nothing back, given to a function. (Keeping the result
/// in a variable is left alone: `ليكن ف = بلا_قيمة` is how a program gets the empty value, as نهج بنهج does.)
/// The name calls it, so what arrives is nothing: surely `دالة اسم` was meant.
fn valueless_names(stmts: &[Stmt]) -> Vec<Diagnostic> {
    fn walk<'a>(stmts: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
        for s in stmts {
            f(s);
            match &s.kind {
                StmtKind::If { branches, else_block } => {
                    branches.iter().for_each(|b| walk(&b.1, f));
                    if let Some(b) = else_block {
                        walk(b, f);
                    }
                }
                StmtKind::While { body, .. } | StmtKind::For { body, .. } | StmtKind::Test { body, .. } => walk(body, f),
                StmtKind::Fn(d) => walk(&d.body, f),
                StmtKind::Match { arms, .. } => arms.iter().for_each(|a| walk(&a.body, f)),
                _ => {}
            }
        }
    }
    let mut empty: Vec<&str> = vec![];
    let mut functions: Vec<&str> = vec![];
    let mut taken: Vec<&str> = vec![];
    for s in stmts {
        let StmtKind::Fn(d) = &s.kind else { continue };
        functions.push(&d.name.name);
        let mut returns = false;
        walk(&d.body, &mut |s| returns |= matches!(s.kind, StmtKind::Return(Some(_))));
        if d.params.is_empty() && !returns {
            empty.push(&d.name.name);
        }
    }
    if empty.is_empty() {
        return vec![];
    }
    // a name that also means something else somewhere is left alone
    walk(stmts, &mut |s| match &s.kind {
        StmtKind::Bind { name, .. } => taken.push(&name.name),
        StmtKind::For { var, .. } => taken.push(&var.name),
        StmtKind::Fn(d) => taken.extend(d.params.iter().map(|p| p.name.name.as_str())),
        _ => {}
    });
    empty.retain(|n| !taken.contains(n));
    let mut out = vec![];
    let mut check = |e: &Expr| {
        let ExprKind::Name(n) = &e.kind else { return };
        if empty.contains(&n.name.as_str()) {
            let word = w!(hint.function);
            out.push(
                Diagnostic::error("P040", e.span, format!("«{}» وحدها تستدعي الدالة، وهي لا تعيد قيمة.", n.name))
                    .with_help(format!("إذا أردت الدالة نفسها (لتمريرها أو حفظها) فاكتب «{word} {}».", n.name))
                    .with_suggestion(format!("{word} {}", n.name)),
            );
        }
    };
    walk(stmts, &mut |s| match &s.kind {
        StmtKind::Expr(e) => {
            if let ExprKind::Call { callee, args } = &e.kind {
                if matches!(&callee.kind, ExprKind::Name(h) if functions.contains(&h.name.as_str()) || h.name == wn!(fn.map)) {
                    args.iter().for_each(|a| check(&a.value));
                }
            }
        }
        _ => {}
    });
    out
}

/// Errors of a line that starts with an English keyword (`if x:`, `def f(x):`) first say how it is written in Nahj, once per line.
fn english_hints(mut ds: Vec<Diagnostic>, src: &str) -> Vec<Diagnostic> {
    let mut seen: Vec<usize> = vec![];
    for d in &mut ds {
        let at = (d.span.start as usize).min(src.len());
        let line = src.as_bytes()[..at].iter().filter(|b| **b == b'\n').count();
        if seen.contains(&line) {
            continue;
        }
        if let Some(hint) = config::english_line_hint(src, at).or_else(|| config::english_mid_hint(src, at)) {
            seen.push(line);
            // the hint IS the explanation: the old one talks about Nahj's own forms, and its correction would be the English line again
            d.help = Some(hint);
            d.suggestion = None;
        }
    }
    ds
}

/// Lex + parse, also returning the formatter edits the parser found (comparison phrases whose
/// written form differs from the canonical one). Used by `fmt`.
pub fn parse_with_edits(src: &str, file: FileId) -> Result<(Program, Vec<(Span, String)>), Vec<Diagnostic>> {
    let tokens = lexer::lex(src, file)?;
    let mut p = Parser::for_program(tokens, file, Some(src));
    let mut stmts = p.parse_program();
    if p.errors.is_empty() {
        inherit::expand(&mut stmts)?;
        define_implicit(&mut stmts)?;
        Ok((Program { stmts }, p.edits))
    } else {
        Err(p.errors)
    }
}

/// The definitions written without «ليكن» (parser/implicit.rs); the typo guard's errors, if any.
fn define_implicit(stmts: &mut [Stmt]) -> Result<(), Vec<Diagnostic>> {
    let errors = implicit::resolve(stmts, Vec::new());
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// The same for one line of an interactive session, which has the names of the lines before it.
pub fn define_in_session(prog: &mut Program, known: Vec<String>) -> Vec<Diagnostic> {
    implicit::resolve(&mut prog.stmts, known)
}

/// What the formatter's styles need from the parser: the comparison operators as written.
#[cfg(feature = "fmt")]
pub struct FormatInfo {
    pub edits: Vec<(Span, String)>,
    pub cmps: Vec<(Span, BinOp)>,
}

/// `parse_with_edits` with the comparison sites too (used by `fmt`).
#[cfg(feature = "fmt")]
pub fn parse_for_format(src: &str, file: FileId) -> Result<(Program, FormatInfo), Vec<Diagnostic>> {
    let tokens = lexer::lex(src, file)?;
    let mut p = Parser::for_program(tokens, file, Some(src));
    let mut stmts = p.parse_program();
    if p.errors.is_empty() {
        define_implicit(&mut stmts)?;
        Ok((Program { stmts }, FormatInfo { edits: p.edits, cmps: p.cmp_sites }))
    } else {
        Err(p.errors)
    }
}

/// One line of the interactive session: like `parse`, but it is a piece of a program, so no name is read as another spelling.
pub fn parse_line(src: &str, file: FileId, known: &[String]) -> Result<Program, Vec<Diagnostic>> {
    let mut tokens = lexer::lex(src, file)?;
    // a name the session already has wins over an operator word, as a name of the program does
    let (math, errors) = math_words::front(&mut tokens, known);
    let mut p = Parser::new(tokens, file, Some(src));
    (p.math, p.errors) = (math, errors);
    let stmts = p.parse_program();
    if p.errors.is_empty() {
        Ok(Program { stmts })
    } else {
        Err(p.errors)
    }
}

/// Parse a token stream (ending in Eof).
pub fn parse_tokens(tokens: Vec<Token>, file: FileId) -> Result<Program, Vec<Diagnostic>> {
    parse_with(tokens, file, None)
}

fn parse_with(tokens: Vec<Token>, file: FileId, src: Option<&str>) -> Result<Program, Vec<Diagnostic>> {
    let mut p = Parser::for_program(tokens, file, src);
    let mut stmts = p.parse_program();
    if p.errors.is_empty() {
        inherit::expand(&mut stmts)?;
        define_implicit(&mut stmts)?;
        Ok(Program { stmts })
    } else {
        Err(p.errors)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClauseKind {
    Requires,
    Ensures,
    Invariant,
    Decreases,
}

#[derive(Default)]
struct Spec {
    requires: Vec<Expr>,
    ensures: Vec<Expr>,
    invariants: Vec<Expr>,
    decreases: Option<Expr>,
}

impl Spec {
    fn loop_spec(self) -> LoopSpec {
        LoopSpec { invariants: self.invariants, decreases: self.decreases }
    }
}

/// Marker: the diagnostic was already pushed; unwind to the nearest recovery point.
struct Abort;
type PResult<T> = Result<T, Abort>;

/// Expression-context flags.
#[derive(Clone, Copy, Default)]
struct Ctx {
    /// `و` separates items (اطبع items, constructor fields, list/dict items) instead of meaning AND.
    item: bool,
    /// Prepositional arguments are not collected here (they belong to an outer head).
    no_preps: bool,
    /// Directly inside the parentheses of a call: every comma separates that call's arguments (`ف(ج 1، 2)`).
    listed: bool,
}

struct Parser<'s> {
    toks: Vec<Token>,
    /// Functions that take a first argument, by folded name (for `مطلق -3`); see `known_functions`.
    fns: std::rc::Rc<std::collections::HashSet<String>>,
    /// Names a definition binds for itself, with the definition's byte range; see `known_functions`.
    shadowed: std::rc::Rc<Vec<(String, u32, u32)>>,
    pos: usize,
    file: FileId,
    src: Option<&'s str>,
    errors: Vec<Diagnostic>,
    /// `عرّف` / `عدّل` names that start with the article: they may not be called by name (see `article_call`).
    article_defs: std::rc::Rc<Vec<Ident>>,
    /// Span of the last consumed non-layout token.
    last: Span,
    depth: u32,
    /// Currently open parentheses (char, span of the opener).
    brackets: Vec<(char, Span)>,
    ctx: Ctx,
    /// Token index right after a vertical literal's closing Dedent (acts as a line end).
    block_end_pos: Option<usize>,
    /// Formatter edits found while parsing: (span of a comparison phrase, its canonical text).
    edits: Vec<(Span, String)>,
    /// True only while the condition of `إذا` / `وإلا إذا` / `طالما` is parsed: a single `=` there is a comparison.
    in_cond: bool,
    /// The grammar pieces that are live in this program (all off by default) and what they remember: see `nahw.rs`.
    live: nahw::Live,
    /// Statements written inside another one (the methods of an enum), added at the end of the program.
    extra: Vec<Stmt>,
    /// The statements after the first of a line that is several (`ليكن أ و ب = 0`, see `multi.rs`): they go right after it.
    pending: Vec<Stmt>,
    bound: std::collections::HashSet<String>,
    modifiers: std::collections::HashSet<String>,
    block_depth: usize,
    live_defs: Vec<(Ident, Expr)>,
    after: Vec<(u32, Stmt)>,
    /// The names read as other words (see `aliases_of`): the text parts `{...}` follow the program.
    aliases: Vec<(String, String)>,
    /// `x!` is read as `مضروب x`, the same tree as the prose style: only in a whole program that gives the word no meaning of
    /// its own (otherwise, and in a line of the session, it is the hidden built-in, which nothing can change).
    bang_is_word: bool,
    /// Functions and loops around the cursor: `أرجع` outside a function is reported here, before anything runs.
    fn_depth: u32,
    loop_depth: u32,
    /// The program uses `دالة` as a name of its own.
    fn_word_taken: bool,
    /// Which of the step words (`زد` ...) the program uses as a name of its own.
    steps_off: [bool; 4],
    /// The program uses `ثم` as a name of its own: no pipe anywhere in it.
    pipe_off: bool,
    /// Every comparison operator found while parsing (its span as written and which operator): for the formatter's styles.
    cmp_sites: Vec<(Span, BinOp)>,
    /// The words that may stand for operators and numbers (`parser/math_words.rs`).
    math: math_words::Math,
}

// ---------------------------------------------------------------------------
// Token descriptions (Arabic) and small helpers
// ---------------------------------------------------------------------------

fn tok_symbol(t: &Tok) -> Option<&'static str> {
    Some(match t {
        Tok::LParen => "(",
        Tok::RParen => ")",
        Tok::LBracket => "[",
        Tok::RBracket => "]",
        Tok::LBrace => "{",
        Tok::RBrace => "}",
        Tok::Colon => ":",
        Tok::Dot => ".",
        Tok::Question => "؟",
        Tok::Bang => "!",
        Tok::Assign => "=",
        Tok::PlusAssign => "+=",
        Tok::MinusAssign => "-=",
        Tok::StarAssign => "*=",
        Tok::SlashAssign => "/=",
        Tok::PercentAssign => "%=",
        Tok::Plus => "+",
        Tok::Minus => "-",
        Tok::Star => "*",
        Tok::Slash => "/",
        Tok::SlashSlash => "//",
        Tok::Percent => "%",
        Tok::Caret => "^",
        Tok::EqEq => "==",
        Tok::NotEq => "!=",
        Tok::Lt => "<",
        Tok::LtEq => "<=",
        Tok::Gt => ">",
        Tok::GtEq => ">=",
        _ => return None,
    })
}

/// Arabic words for a token, for error messages.
fn describe(t: &Tok) -> String {
    match t {
        Tok::Ident(n) => format!("الاسم «{n}»"),
        Tok::Kw(k) => format!("كلمة «{}»", config::kw_spelling(*k)),
        Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) => "رقم".to_string(),
        Tok::Str(_) => w!(type.text).to_string(),
        Tok::Comma => "فاصلة".to_string(),
        Tok::Newline => "نهاية السطر".to_string(),
        Tok::Indent => "مسافة بادئة جديدة".to_string(),
        Tok::Dedent => "نهاية الكتلة المزاحة".to_string(),
        Tok::Eof => "نهاية الملف".to_string(),
        Tok::LParen | Tok::LBracket | Tok::LBrace | Tok::RParen | Tok::RBracket | Tok::RBrace => {
            format!("قوس «{}»", tok_symbol(t).unwrap_or("?"))
        }
        other => format!("علامة «{}»", tok_symbol(other).unwrap_or("?")),
    }
}

fn kw_name(k: Kw) -> &'static str {
    config::kw_spelling(k)
}

/// Prepositions that introduce extra arguments.
fn is_prep(k: Kw) -> bool {
    matches!(k, Kw::From | Kw::To | Kw::With | Kw::On | Kw::In | Kw::At | Kw::About)
}

/// A name starting with the article `ال` is a reference, never an application head.
fn has_article(name: &str) -> bool {
    name.starts_with("ال") && name.chars().count() > 2
}

fn ident_at(name: &str, span: Span) -> Ident {
    Ident { name: name.to_string(), span }
}

fn name_expr(name: &str, span: Span) -> Expr {
    Expr { kind: ExprKind::Name(ident_at(name, span)), span }
}

fn call_expr(name: &str, name_span: Span, args: Vec<Expr>) -> Expr {
    let span = args.iter().fold(name_span, |s, a| s.to(a.span));
    let args = args.into_iter().map(|value| Arg { name: None, value }).collect();
    Expr { kind: ExprKind::Call { callee: Box::new(name_expr(name, name_span)), args }, span }
}

/// The function names of the file that start with the article.
fn article_defs(toks: &[Token]) -> Vec<Ident> {
    toks.windows(2)
        .filter_map(|w| match (&w[0].tok, &w[1].tok) {
            (Tok::Kw(Kw::Define | Kw::Modify), Tok::Ident(n)) if has_article(n) => Some(ident_at(n, w[1].span)),
            _ => None,
        })
        .collect()
}

/// The names that are certainly functions taking an argument: the built-ins plus `عرّف NAME PARAM...`, minus every name the
/// file also binds as something else (variable, parameter, loop variable, lambda parameter). A name bound outside any `عرّف`
/// loses the `NAME -3` call form in the whole file: it stays a subtraction. A name bound inside a definition (its parameters
/// and locals) loses it inside that definition only: the second list, as (name, first byte, last byte).
fn known_functions(toks: &[Token]) -> (std::collections::HashSet<String>, Vec<(String, u32, u32)>) {
    let fold = |n: &str| crate::value::fold_name(n);
    let mut fns: std::collections::HashSet<String> = crate::stdlib::GLOBAL_NAMES.iter().map(|n| fold(n)).collect();
    let ident = |i: usize| match toks.get(i).map(|t| &t.tok) {
        Some(Tok::Ident(n)) => Some(fold(n)),
        _ => None,
    };
    // (name, index of the token that binds it)
    let mut bound: Vec<(String, usize)> = vec![];
    // outermost definitions: (first token, last token)
    let mut regions: Vec<(usize, usize)> = vec![];
    for i in 0..toks.len() {
        match &toks[i].tok {
            Tok::Kw(Kw::Define) => {
                // the first parameter may be inside parentheses: `عرّف ف(أ، ب)`
                let paren = matches!(toks.get(i + 2).map(|t| &t.tok), Some(Tok::LParen));
                if let (Some(f), Some(_)) = (ident(i + 1), ident(i + 2 + paren as usize)) {
                    fns.insert(f);
                }
                let mut j = i + 2;
                while j < toks.len() && !matches!(toks[j].tok, Tok::Newline | Tok::Eof) {
                    bound.extend(ident(j).map(|n| (n, j)));
                    j += 1;
                }
                if regions.last().map_or(true, |r| i > r.1) {
                    let mut depth = 0usize;
                    while j + 1 < toks.len() {
                        match toks[j + 1].tok {
                            Tok::Indent => depth += 1,
                            Tok::Dedent => depth = depth.saturating_sub(1),
                            Tok::Newline => {}
                            _ if depth == 0 => break,
                            _ => {}
                        }
                        j += 1;
                    }
                    // layout tokens may carry the position of the next line: end at the last real token
                    let mut last = j.min(toks.len() - 1);
                    while last > i && matches!(toks[last].tok, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Eof) {
                        last -= 1;
                    }
                    regions.push((i, last));
                }
            }
            Tok::Kw(Kw::Let | Kw::Const | Kw::For) => bound.extend(ident(i + 1).map(|n| (n, i + 1))),
            // `ليكن أ و ب = 0` / `أ و ب = 0`: the names before the last one (the last is the one before `=`)
            Tok::Kw(Kw::And) if multi::in_target_list(toks, i) => bound.extend(ident(i - 1).map(|n| (n, i - 1))),
            Tok::Kw(Kw::Gives) if i > 0 => bound.extend(ident(i - 1).map(|n| (n, i - 1))),
            Tok::Assign if i > 0 => bound.extend(ident(i - 1).map(|n| (n, i - 1))),
            _ => {}
        }
    }
    let mut shadowed = vec![];
    for (name, at) in bound {
        match regions.iter().find(|r| r.0 <= at && at <= r.1) {
            Some(r) => shadowed.push((name, toks[r.0].span.start, toks[r.1].span.end)),
            None => {
                fns.remove(&name);
            }
        }
    }
    (fns, shadowed)
}

/// The names a program may give a meaning to, folded (conservative: more than the real scopes, wherever the name could be
/// bound), and whether an import hides more names (a file, a Python library). Used to decide when another spelling of a built-in
/// name is the built-in for sure.
pub(crate) fn bound_names(toks: &[Token]) -> (std::collections::HashSet<String>, bool) {
    let fold = |n: &str| crate::value::fold_name(n);
    let name = |i: usize| match toks.get(i).map(|t| &t.tok) {
        Some(Tok::Ident(n)) => Some(fold(n)),
        _ => None,
    };
    let (mut b, mut opaque) = (std::collections::HashSet::new(), false);
    for i in 0..toks.len() {
        match &toks[i].tok {
            Tok::Kw(Kw::Define | Kw::Modify | Kw::Type | Kw::Case) => {
                let mut j = i + 1;
                while j < toks.len() && !matches!(toks[j].tok, Tok::Newline | Tok::Eof) {
                    b.extend(name(j));
                    j += 1;
                }
            }
            Tok::Kw(Kw::Has | Kw::Either) => {
                let mut j = i + 1;
                while j < toks.len() && matches!(&toks[j].tok, Tok::Ident(_) | Tok::Newline | Tok::Indent | Tok::Comma | Tok::Kw(Kw::And | Kw::Or | Kw::Has)) {
                    b.extend(name(j));
                    j += 1;
                }
            }
            Tok::Kw(Kw::Let | Kw::Const | Kw::For) => b.extend(name(i + 1)),
            Tok::Kw(Kw::And) if multi::in_target_list(toks, i) => b.extend(name(i - 1)),
            Tok::Kw(Kw::Gives) if i > 0 => b.extend(name(i - 1)),
            Tok::Assign if i > 0 => b.extend(name(i - 1)),
            Tok::Kw(Kw::Use) => {
                if let Some(Tok::Ident(n)) = toks.get(i + 1).map(|t| &t.tok) {
                    let native = [w!(mod.files), w!(mod.math), w!(mod.net), w!(mod.bits), w!(mod.memory), w!(mod.danger), w!(mod.server), w!(mod.hash), w!(mod.term), w!(mod.db)];
                    if !native.iter().any(|m| fold(m) == fold(n)) {
                        opaque = true;
                    }
                }
            }
            _ => {}
        }
    }
    (b, opaque)
}

/// What a whole program reads as another word: the other spellings of built-in names it does not own (`جواب` of `اسأل`, so the
/// two spellings are the same program).
pub(crate) fn aliases_of(toks: &[Token]) -> Vec<(String, String)> {
    let fold = |n: &str| crate::value::fold_name(n);
    let (bound, opaque) = bound_names(toks);
    if opaque {
        return vec![];
    }
    let v: Vec<(String, String)> = crate::words::BUILTIN_ALIASES
        .iter()
        .filter(|(_, _, own)| *own)
        .map(|(a, w, _)| (a.to_string(), lexer::normalize_ident(w)))
        .filter(|(a, w)| !bound.contains(&fold(a)) && !bound.contains(&fold(w)))
        .collect();
    v
}

fn apply_aliases(toks: &mut [Token], aliases: &[(String, String)]) {
    for t in toks.iter_mut() {
        if let Tok::Ident(n) = &mut t.tok {
            if let Some((_, w)) = aliases.iter().find(|(a, _)| a == n) {
                *n = w.clone();
            }
        }
    }
}

/// The table word of a step word written in another accepted way (`أنقص`).
pub(crate) fn step_canon(w: &str) -> &str {
    if matches!(w, wp!(ctx.sub_from)) {
        wn!(ctx.sub_from)
    } else {
        w
    }
}

/// `زد س 1` and its three sisters: the words, and the operator each stands for.
pub(crate) fn step_words() -> [(&'static str, BinOp); 4] {
    [(wn!(ctx.add_to), BinOp::Add), (wn!(ctx.sub_from), BinOp::Sub), (wn!(ctx.mul_by), BinOp::Mul), (wn!(ctx.div_by), BinOp::Div)]
}

impl<'s> Parser<'s> {
    /// A whole program: another spelling of a built-in name is read as the built-in when the program surely does not own it.
    /// A text part `{...}` and a line of the session see only a piece of the program, so they use `new` and leave names as they
    /// are (the engines know the other spellings, and a name of the user's wins there).
    fn for_program(mut toks: Vec<Token>, file: FileId, src: Option<&'s str>) -> Self {
        let (math, errors) = math_words::front(&mut toks, &[]);
        let aliases = aliases_of(&toks);
        apply_aliases(&mut toks, &aliases);
        let bound = bound_names(&toks).0;
        let has = |w: &str| bound.contains(&crate::value::fold_name(w));
        let owns_word = |w: &str| has(w) || has(&format!("ال{w}"));
        let mut steps_off = step_words().map(|(w, _)| owns_word(w));
        steps_off[1] |= bound.iter().any(|b| matches!(b.as_str(), wpf!(ctx.sub_from)));
        let fn_word_taken = bound.iter().any(|b| matches!(b.as_str(), wpf!(hint.function)));
        let pipe_off = lexer::then_is_a_name(&toks);
        let mut p = Parser::new(toks, file, src);
        (p.math, p.errors) = (math, errors);
        p.pipe_off = pipe_off;
        p.aliases = aliases;
        p.steps_off = steps_off;
        p.fn_word_taken = fn_word_taken;
        let (bound_here, opaque) = bound_names(&p.toks);
        let fact = wn!(lib.math.factorial);
        let owns = [fact.to_string(), format!("ال{fact}")].iter().any(|w| bound_here.contains(&crate::value::fold_name(w)));
        p.bang_is_word = !opaque && !owns;
        let on = if cfg!(nahw) { config::nahw() } else { Default::default() };
        if on != Default::default() {
            let (bound, opaque) = bound_names(&p.toks);
            // A bare `=` never creates a name, and in a condition it asks "equal?" (`إذا أولهما = ثانيهما`): it does not make a
            // piece's word the program's own.
            let without_assign: Vec<Token> = p.toks.iter().filter(|t| t.tok != Tok::Assign).cloned().collect();
            p.live = nahw::live(on, &bound_names(&without_assign).0, opaque);
            p.modifiers = p.toks.windows(2).filter(|w| matches!(w[0].tok, Tok::Kw(Kw::Modify))).filter_map(|w| match &w[1].tok {
                Tok::Ident(n) => Some(n.clone()),
                _ => None,
            }).collect();
            p.bound = bound;
        }
        p
    }

    fn new(mut toks: Vec<Token>, file: FileId, src: Option<&'s str>) -> Self {
        if !matches!(toks.last().map(|t| &t.tok), Some(Tok::Eof)) {
            let end = toks.last().map(|t| t.span.end).unwrap_or(0);
            toks.push(Token { tok: Tok::Eof, span: Span { file, start: end, end } });
        }
        let first = toks[0].span;
        let (fns, shadowed) = known_functions(&toks);
        let (fns, shadowed) = (std::rc::Rc::new(fns), std::rc::Rc::new(shadowed));
        let article_defs = std::rc::Rc::new(article_defs(&toks));
        Parser {
            article_defs,
            toks,
            fns,
            shadowed,
            pos: 0,
            file,
            src,
            errors: vec![],
            last: Span { file, start: first.start, end: first.start },
            depth: 0,
            brackets: vec![],
            ctx: Ctx::default(),
            block_end_pos: None,
            edits: vec![],
            in_cond: false,
            pipe_off: false,
            live: Default::default(),
            extra: Vec::new(),
            pending: Vec::new(),
            bound: Default::default(),
            modifiers: Default::default(),
            block_depth: 0,
            live_defs: vec![],
            after: vec![],
            aliases: vec![],
            fn_depth: 0,
            loop_depth: 0,
            fn_word_taken: false,
            steps_off: [false; 4],
            bang_is_word: false,
            cmp_sites: vec![],
            math: Default::default(),
        }
    }

    // ----- cursor ---------------------------------------------------------

    fn tok(&self, n: usize) -> &Token {
        let i = (self.pos + n).min(self.toks.len() - 1);
        &self.toks[i]
    }
    fn peek(&self) -> &Tok {
        &self.tok(0).tok
    }
    fn peek_at(&self, n: usize) -> &Tok {
        &self.tok(n).tok
    }
    fn cur_span(&self) -> Span {
        self.tok(0).span
    }
    fn at(&self, t: &Tok) -> bool {
        self.peek() == t
    }
    fn at_kw(&self, k: Kw) -> bool {
        matches!(self.peek(), Tok::Kw(x) if *x == k)
    }
    /// Item separator: `و`, or the comma `،` / `,` as an exact synonym (item contexts only).
    fn at_item_sep(&self) -> bool {
        self.at_kw(Kw::And) || self.at(&Tok::Comma)
    }
    fn kw_at(&self, n: usize, k: Kw) -> bool {
        matches!(self.peek_at(n), Tok::Kw(x) if *x == k)
    }
    fn ident_is(&self, n: usize, word: &str) -> bool {
        matches!(self.peek_at(n), Tok::Ident(x) if x == word)
    }
    fn at_end_of_stmt(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Dedent)
    }
    fn bump(&mut self) -> Token {
        let t = self.tok(0).clone();
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        if !matches!(t.tok, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Eof) {
            self.last = t.span;
        }
        t
    }

    /// Run `f` one nesting level deeper (guards against stack overflow).
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        if self.depth >= MAX_DEPTH {
            return Err(self.too_deep());
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    fn with_ctx<T>(&mut self, ctx: Ctx, f: impl FnOnce(&mut Self) -> PResult<T>) -> PResult<T> {
        let old = std::mem::replace(&mut self.ctx, ctx);
        let r = f(self);
        self.ctx = old;
        r
    }

    #[cold]
    #[inline(never)]
    fn too_deep(&mut self) -> Abort {
        let sp = self.cur_span();
        self.error(
            Diagnostic::error("P018", sp, "الكود متداخل أكثر من اللازم.")
                .with_help("قسّم التعبير الطويل على أسطر، وضع كل جزء في متغير باسمه."),
        )
    }

    fn chain_guard(&mut self, n: usize) -> PResult<()> {
        if n > MAX_CHAIN {
            return Err(self.too_long());
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn too_long(&mut self) -> Abort {
        let sp = self.cur_span();
        self.error(
            Diagnostic::error("P018", sp, "التعبير طويل أكثر من اللازم.")
                .with_help("قسّم هذا التعبير على أسطر، وضع كل جزء في متغير."),
        )
    }

    // ----- source text helpers (only when parsing from text) ----------------

    fn line_start(&self, off: u32) -> Option<usize> {
        let s = self.src?;
        let before = s.get(..off as usize)?;
        Some(before.rfind('\n').map(|i| i + 1).unwrap_or(0))
    }
    fn line_end(&self, off: u32) -> Option<usize> {
        let s = self.src?;
        let rest = s.get(off as usize..)?;
        Some(off as usize + rest.find('\n').unwrap_or(rest.len()))
    }
    /// Text of the line from its start up to `end`, trimmed.
    fn line_until(&self, end: u32) -> Option<String> {
        let s = self.src?;
        let a = self.line_start(end)?;
        Some(s.get(a..end as usize)?.trim().to_string())
    }
    /// Whole line containing `off`, trimmed.
    fn whole_line(&self, off: u32) -> Option<String> {
        let s = self.src?;
        let a = self.line_start(off)?;
        let b = self.line_end(off)?;
        Some(s.get(a..b)?.trim().to_string())
    }
    fn text_of(&self, sp: Span) -> Option<&'s str> {
        self.src?.get(sp.start as usize..sp.end as usize)
    }
    /// Number of leading spaces of the line containing `off` (0 without source).
    fn line_indent(&self, off: u32) -> usize {
        let Some(s) = self.src else { return 0 };
        let Some(ls) = self.line_start(off) else { return 0 };
        s.get(ls..).map_or(0, |t| t.chars().take_while(|c| *c == ' ').count())
    }
    fn line_break_between(&self, a_end: u32, b_start: u32) -> bool {
        match self.src.and_then(|s| s.get(a_end as usize..b_start as usize)) {
            Some(mid) => mid.contains('\n'),
            None => false,
        }
    }

    // ----- errors -----------------------------------------------------------

    fn error(&mut self, d: Diagnostic) -> Abort {
        let d = if d.code == "P001" { self.article_call(d) } else { d };
        // several calls of one function name its definition once
        if d.code != "P023" || !self.errors.iter().any(|e| e.code == d.code && e.span == d.span) {
            self.errors.push(d);
        }
        Abort
    }

    /// A call written with a name that starts with `ال` fails right after the name, as "expected the end of the line": say
    /// why instead. A function of this file is reported at its definition, an imported one at the call.
    #[cold]
    #[inline(never)]
    fn article_call(&self, d: Diagnostic) -> Diagnostic {
        let real = |t: &Token| !matches!(t.tok, Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Eof);
        let Some(i) = self.toks.iter().position(|t| t.span.start == d.span.start && real(t)) else { return d };
        let argument = match &self.toks[i].tok {
            Tok::Ident(n) => n != wn!(ctx.is),
            Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::LParen => true,
            Tok::Kw(k) => is_prep(*k) || matches!(k, Kw::True | Kw::False | Kw::List | Kw::Dict | Kw::Success | Kw::Fail | Kw::Try),
            _ => false,
        };
        if i == 0 || !argument {
            return d;
        }
        let Tok::Ident(name) = &self.toks[i - 1].tok else { return d };
        let binder = i > 1 && matches!(self.toks[i - 2].tok, Tok::Kw(Kw::Let | Kw::Const | Kw::Define | Kw::Modify | Kw::Type | Kw::For | Kw::Use));
        if binder || !has_article(name) {
            return d;
        }
        if let Some(at_def) = self.article_def_called(name, self.toks[i - 1].span) {
            return at_def;
        }
        // an imported function: only when the file imports something and gives the name no meaning of its own
        let (bound, opaque) = bound_names(&self.toks);
        if !opaque || nahw::owns(&bound, name) {
            return d;
        }
        let bare = name.strip_prefix("ال").unwrap_or(name);
        Diagnostic::error("P023", d.span, format!("تبدأ «{name}» بـ «ال»، فتشير إلى اسم معرّف ولا تُستدعى كدالة."))
            .with_help(format!("إن كانت دالة من وحدة، فسمّها «{bare}» في ملف الوحدة وفي مواضع استدعائها."))
    }

    /// The call at `call` of a function this file defines under a name with the article: the error, at the definition.
    #[cold]
    #[inline(never)]
    fn article_def_called(&self, name: &str, call: Span) -> Option<Diagnostic> {
        let wanted = crate::value::fold_name(name);
        let def = self.article_defs.iter().find(|d| crate::value::fold_name(&d.name) == wanted)?;
        let line = self.src.and_then(|s| s.get(..call.start as usize)).map_or(0, |s| s.matches(char::from(10)).count() + 1);
        let bare = def.name.strip_prefix("ال").unwrap_or(&def.name);
        Some(
            Diagnostic::error("P023", def.span, format!("لا يمكن استدعاء الدالة «{}» لأن اسمها يبدأ بـ «ال».", def.name))
                .with_help(format!("الاسم الذي يبدأ بـ «ال» يشير إلى اسم معرّف ولا يُستدعى (استدعيتها في السطر {line}). سمّها «{bare}» هنا وفي مواضع استدعائها.")),
        )
    }

    /// "Expected X but found Y", with teaching for symbols of the old syntax.
    #[cold]
    #[inline(never)]
    fn unexpected_span(&mut self, expected: &str, sp: Span) -> Abort {
        let found = self.peek().clone();
        let d = match &found {
            Tok::Colon => Diagnostic::error("P002", sp, "لا حاجة إلى النقطتين «:» في هذه الصياغة.")
                .with_help(concat!("العنوان (", w!(kw.if), "، ", w!(kw.while), "، ", w!(kw.for), "، ", w!(kw.define), "، ", w!(kw.type), "، ", w!(kw.match), "...) ينتهي دون نقطتين، ويبدأ الجسم في السطر التالي بإزاحة أربع مسافات.")),
            Tok::Comma => Diagnostic::error("P021", sp, "لا تُستعمل الفاصلة في هذه الصياغة.")
                .with_help(concat!("افصل بين العناصر بكلمة «", w!(kw.and), "»: ", w!(kw.say), " \"أ\" ", w!(kw.and), " \"ب\"، أو ", w!(kw.list), " 1 ", w!(kw.and), " 2 ", w!(kw.and), " 3.")),
            Tok::Dot => Diagnostic::error("P021", sp, "لا تُستعمل النقطة للوصول إلى الحقول في هذه الصياغة.")
                .with_help("اكتب اسم الحقل قبل الكائن دون نقطة، مثل علامة الطالب بدل الطالب.علامة. وللوحدات استخدم اسم الدالة مباشرة."),
            Tok::LBracket | Tok::RBracket => Diagnostic::error("P021", sp, "لا تُستعمل الأقواس المربعة في هذه الصياغة.")
                .with_help(concat!("للقوائم اكتب ", w!(kw.list), " 1 ", w!(kw.and), " 2 ", w!(kw.and), " 3. ولعنصر بموقع معين اكتب ", w!(fn.item), " 2 ", w!(kw.from), " القائمة."))
                .with_suggestion(concat!(w!(kw.list), " 1 ", w!(kw.and), " 2 ", w!(kw.and), " 3")),
            Tok::LBrace | Tok::RBrace => Diagnostic::error("P021", sp, "لا تُستعمل الأقواس المعقوفة في هذه الصياغة.")
                .with_help(concat!("للقواميس اكتب ", w!(kw.dict), " \"أ\" ", w!(ctx.is), " 1 ", w!(kw.and), " \"ب\" ", w!(ctx.is), " 2."))
                .with_suggestion(concat!(w!(kw.dict), " \"أ\" ", w!(ctx.is), " 1 ", w!(kw.and), " \"ب\" ", w!(ctx.is), " 2")),
            Tok::Question => Diagnostic::error("P021", sp, "لا تُستعمل علامة «؟» في هذه الصياغة.")
                .with_help(concat!("لتمرير الفشل إلى المستدعي اكتب «", w!(kw.try), "» قبل التعبير: ", w!(kw.let), " س = ", w!(kw.try), " ", w!(lib.files.read), " \"ملف.txt\".")),
            Tok::PlusAssign | Tok::MinusAssign | Tok::StarAssign | Tok::SlashAssign | Tok::PercentAssign => {
                Diagnostic::error("P020", sp, "اكتب العمليات المختصرة (+= -= *= /= %=) في سطر مستقل.")
                    .with_help(concat!("تزيد س += 1 قيمة س بمقدار 1. اكتبها في سطر مستقل بعد اسم المتغير (أو الحقل)، دون تعبير أو كلمة مثل «", w!(kw.say), "»."))
            }
            Tok::Ident(n) if n.starts_with('و') && n.chars().count() > 3 && n[2..].starts_with("ال") => {
                let rest = &n['و'.len_utf8()..];
                let mut d = Diagnostic::error("P022", sp, format!("«{n}» متصلة. افصل الواو عن الكلمة."))
                    .with_help(concat!("كلمة «", w!(kw.and), "» تفصل بين العناصر وتليها مسافة، مثل ", w!(kw.say), " \"أ\" ", w!(kw.and), " الاسم. تُقرأ كلمة واحدة دون مسافة."));
                if let Some(line) = self.whole_line(sp.start) {
                    d = d.with_suggestion(line.replacen(n.as_str(), &format!("{} {rest}", w!(kw.and)), 1));
                }
                d
            }
            _ => {
                let d = Diagnostic::error("P001", sp, format!("كان المتوقع {expected}، والموجود {}.", describe(&found)));
                match &found {
                    Tok::Newline | Tok::Eof | Tok::Dedent => d.with_help("السطر غير مكتمل. إن أردت متابعة قيمة طويلة في السطر التالي، فضعها كاملة بين قوسين ( )."),
                    Tok::Indent => d.with_help(concat!("توجد مسافة بادئة هنا. لا تبدأ الإزاحة إلا بعد سطر عنوان (", w!(kw.if), "، ", w!(kw.while), "، ", w!(kw.define), "...).")),
                    // `ضع ن * 1000 في م`: a sum given to a function needs its brackets
                    Tok::Kw(k) if expected.starts_with("نهاية السطر") && is_prep(*k) => {
                        d.with_help(format!("إذا سبق «{0}» تعبير حسابي، فضعه بين قوسين مثل {fn_put} (ن * 1000) {kw_in} م {kw_at} 1، {fn_append} (2 + 3) {kw_to} ق.", kw_name(*k), fn_put = w!(fn.put), kw_in = w!(kw.in), kw_at = w!(kw.at), fn_append = w!(fn.append), kw_to = w!(kw.to)))
                    }
                    Tok::Kw(k) => d.with_help(format!("«{}» كلمة محجوزة لاستعمال خاص. لا تصلح هنا.", kw_name(*k))),
                    _ => d.with_help("راجع ما كتبت قبل هذا الموضع، فقد يكون فيه نقص أو زيادة."),
                }
            }
        };
        self.error(d)
    }

    fn unexpected(&mut self, expected: &str) -> Abort {
        let sp = self.cur_span();
        self.unexpected_span(expected, sp)
    }

    #[cold]
    #[inline(never)]
    fn reserved_as_name(&mut self, k: Kw) -> Abort {
        let sp = self.cur_span();
        // the word as the program wrote it (`اجعل` is the prose spelling of `ليكن`)
        let written = self.text_of(sp).map(|t| t.to_string());
        let name = written.as_deref().unwrap_or_else(|| kw_name(k));
        let d = if matches!(k, Kw::Await | Kw::Unsafe) {
            Diagnostic::error("P015", sp, format!("«{name}» كلمة محجوزة لميزات مستقبلية. لا تصلح هنا."))
                .with_help("هذه الكلمة محجوزة للمستقبل. استعمل اسمًا آخر في هذه النسخة.")
        } else {
            Diagnostic::error("P014", sp, format!("«{name}» كلمة محجوزة ولا تصلح اسمًا."))
                .with_help(format!(
                    "لـ«{name}» معنى خاص في اللغة. اختر اسمًا آخر، أو أضف كلمة إليه (مثلًا {name}_جديد)."
                ))
        };
        self.error(d)
    }

    fn expect_ident(&mut self, what: &str) -> PResult<Ident> {
        match self.peek().clone() {
            Tok::Ident(name) => {
                let t = self.bump();
                Ok(Ident { name, span: t.span })
            }
            Tok::Kw(k) => Err(self.reserved_as_name(k)),
            _ => Err(self.unexpected(what)),
        }
    }

    /// Error for a parenthesis that does not close properly.
    #[cold]
    #[inline(never)]
    fn bracket_err(&mut self, closer: &Tok) -> Abort {
        let found = self.peek().clone();
        let fspan = self.cur_span();
        let Some(&(open, ospan)) = self.brackets.last() else {
            return self.unexpected("قيمة");
        };
        let want = ')';
        let other_closer = matches!(found, Tok::RParen | Tok::RBracket | Tok::RBrace) && &found != closer;
        if other_closer {
            let got = tok_symbol(&found).unwrap_or("?");
            let d = Diagnostic::error("P004", fspan, format!("أُغلق القوس «{open}» بـ«{got}» بدل «{want}»."))
                .with_label(ospan, format!("هنا فُتح القوس «{open}»"))
                .with_help("أغلق القوس «(» بـ«)». لا توجد أقواس أخرى في هذه الصياغة.");
            return self.error(d);
        }
        let stmt_kw = matches!(
            found,
            Tok::Kw(
                Kw::Let | Kw::Const | Kw::Define | Kw::Modify | Kw::If | Kw::While | Kw::Repeat | Kw::For
                    | Kw::Return | Kw::Break | Kw::Continue | Kw::Type | Kw::Match | Kw::Case | Kw::Use
                    | Kw::Say | Kw::Else
            )
        );
        let unclosed = matches!(found, Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Indent)
            || stmt_kw
            || (self.line_break_between(self.last.end, fspan.start)
                && self.line_indent(fspan.start) <= self.line_indent(ospan.start));
        if unclosed {
            let mut d = Diagnostic::error("P004", ospan, format!("القوس «{open}» غير مغلق."))
                .with_label(fspan, format!("لم تظهر «{want}» حتى هذا الموضع"))
                .with_help(format!(
                    "أغلق كل قوس «{open}» بـ«{want}». ما بين الأقواس يُقرأ سطرًا واحدًا، فيلتحق به ما يليه إن لم يُغلق."
                ));
            if let Some(line) = self.line_until(self.last.end) {
                d = d.with_suggestion(format!("{line}{want}"));
            }
            return self.error(d);
        }
        self.unexpected("«)» لإغلاق القوس")
    }

    // ----- recovery ---------------------------------------------------------

    /// Skip a whole indented block; the cursor is on its `Indent`.
    fn skip_block(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek() {
                Tok::Eof => break,
                Tok::Indent => depth += 1,
                Tok::Dedent => {
                    depth -= 1;
                    if depth <= 0 {
                        self.bump();
                        break;
                    }
                }
                _ => {}
            }
            self.bump();
        }
    }

    /// Skip to the end of the current line, and the indented block after it, if any.
    fn skip_line_and_block(&mut self) {
        loop {
            match self.peek() {
                Tok::Eof | Tok::Dedent => return,
                Tok::Newline => {
                    self.bump();
                    break;
                }
                Tok::Indent => {
                    self.skip_block();
                    return;
                }
                _ => {
                    self.bump();
                }
            }
        }
        if self.at(&Tok::Indent) {
            self.skip_block();
        }
    }

    /// Recover after an error: skip to the next statement boundary at the same level.
    /// `chain`: the failed statement was an `إذا`, so its trailing `وإلا` parts go too.
    fn sync(&mut self, chain: bool) {
        self.brackets.clear();
        self.ctx = Ctx::default();
        self.skip_line_and_block();
        if chain {
            while self.at_kw(Kw::Else) {
                self.skip_line_and_block();
            }
        }
    }

    #[cold]
    #[inline(never)]
    fn unexpected_indent(&mut self) {
        let sp = self.cur_span();
        let text = self.src.and_then(|s| {
            let e = self.line_end(sp.end)?;
            Some(s.get(sp.end as usize..e)?.trim().to_string())
        });
        let mut d = Diagnostic::error("P005", sp, "المسافة البادئة زائدة هنا.")
            .with_help(concat!("تبدأ الإزاحة بعد سطر عنوان فقط (مثل ", w!(kw.if), " أو ", w!(kw.define), " أو ", w!(kw.match), ") لتحديد الجسم. إن لم يكن السطر جزءًا من جسم، فاحذف المسافات الزائدة."));
        if let Some(t) = text {
            if !t.is_empty() {
                d = d.with_suggestion(t);
            }
        }
        self.errors.push(d);
        self.skip_block();
    }

    // ----- program / blocks -------------------------------------------------

    fn parse_program(&mut self) -> Vec<Stmt> {
        let mut stmts: Vec<Stmt> = vec![];
        loop {
            match self.peek() {
                Tok::Eof => break,
                Tok::Newline | Tok::Dedent => {
                    self.bump();
                    continue;
                }
                Tok::Indent => {
                    self.unexpected_indent();
                    continue;
                }
                _ => {}
            }
            let before = self.pos;
            let chain = matches!(self.peek(), Tok::Kw(Kw::If | Kw::Else));
            match self.parse_stmt() {
                Ok(s) => {
                    stmts.push(s);
                    stmts.append(&mut self.pending);
                }
                Err(Abort) => {
                    self.sync(chain);
                    if self.pos == before {
                        self.bump();
                    }
                }
            }
        }
        stmts.append(&mut self.extra);
        if cfg!(nahw) && !self.after.is_empty() {
            nahw::insert_after(&mut stmts, &mut self.after);
        }
        if cfg!(nahw) && !self.live_defs.is_empty() {
            self.live_cycles();
        }
        stmts
    }

    /// `NEWLINE INDENT item+ DEDENT`, calling `item` for each entry, with per-item recovery.
    /// A missing indented block is reported (P006) and yields an empty list.
    fn parse_indented<T>(
        &mut self,
        mut item: impl FnMut(&mut Self) -> PResult<T>,
    ) -> PResult<Vec<T>> {
        let mut items = vec![];
        // the loop itself is not generic (compiled once); only the item push is per type
        self.block_depth += 1;
        let r = self.nested(|p| p.parse_indented_loop(&mut |p: &mut Self| item(p).map(|t| items.push(t))));
        self.block_depth -= 1;
        r?;
        Ok(items)
    }

    /// The first word of the line that ends at token `at`, as written (`إذا`, `وإلا إذا`), and that line's indentation.
    fn header_word(&self, at: usize) -> (String, usize) {
        let mut i = at;
        while i > 0 && !matches!(self.toks[i - 1].tok, Tok::Newline | Tok::Indent | Tok::Dedent) {
            i -= 1;
        }
        let Some(src) = self.src else { return (String::new(), 0) };
        let first = self.toks[i].span;
        let mut end = first.end;
        if matches!(self.toks[i].tok, Tok::Kw(Kw::Else)) {
            if let Some(t) = self.toks.get(i + 1).filter(|t| matches!(t.tok, Tok::Kw(Kw::If))) {
                end = t.span.end;
            }
        }
        let start = first.start as usize;
        let line = src[..start].rfind('\n').map_or(0, |n| n + 1);
        (src.get(start..end as usize).unwrap_or("").to_string(), src[line..start].chars().filter(|c| *c == ' ').count())
    }

    /// P006: the header `word` has no indented line under it.
    fn missing_body(&self, word: &str, indent: usize, header_end: Span) -> Diagnostic {
        // the next line is there, on the header's level: that line is the one to push in
        let next = self.cur_span();
        let stands_alone = matches!(
            self.peek(),
            Tok::Eof | Tok::Newline | Tok::Dedent | Tok::Kw(Kw::Else | Kw::Case)
        );
        match self.whole_line(next.start).filter(|_| !stands_alone) {
            Some(line) => Diagnostic::error("P006", next, format!("يجب أن يبدأ السطر التابع لـ«{word}» بأربع مسافات."))
                .with_help(format!("تحدد المسافات ما يتبع «{word}». ضع المؤشر في أول السطر واضغط Tab."))
                .with_suggestion(format!("{}{}", " ".repeat(indent + 4), line.trim())),
            None => Diagnostic::error("P006", header_end, format!("ينقص سطر تابع بعد سطر «{word}»."))
                .with_help(format!("اكتب تحت «{word}» سطرًا يبدأ بأربع مسافات (أو Tab).")),
        }
    }

    fn parse_indented_loop(&mut self, item: &mut dyn FnMut(&mut Self) -> PResult<()>) -> PResult<()> {
        let header_end = self.last;
        let header_at = self.pos;
        if self.at(&Tok::Newline) {
            self.bump();
        } else if !self.at_end_of_stmt() {
            return Err(self.unexpected("نهاية السطر (يبدأ ما يتبعه في سطر جديد بأربع مسافات)"));
        }
        if !self.at(&Tok::Indent) {
            let (word, indent) = self.header_word(header_at);
            let d = self.missing_body(&word, indent, header_end);
            self.errors.push(d);
            return Ok(());
        }
        self.bump(); // Indent
        loop {
            match self.peek() {
                Tok::Eof => break,
                Tok::Dedent => {
                    self.bump();
                    break;
                }
                Tok::Newline => {
                    self.bump();
                    continue;
                }
                Tok::Indent => {
                    self.unexpected_indent();
                    continue;
                }
                _ => {}
            }
            let before = self.pos;
            let chain = matches!(self.peek(), Tok::Kw(Kw::If | Kw::Else));
            match item(self) {
                Ok(()) => {}
                Err(Abort) => {
                    self.sync(chain);
                    if self.pos == before && !matches!(self.peek(), Tok::Dedent | Tok::Eof) {
                        self.bump();
                    }
                }
            }
        }
        Ok(())
    }

    // ----- verification clauses (`يشترط` / `يضمن` / `ثابت الحلقة` / `ينقص`) ---------

    /// Does a contract clause start here? Contextual words: `ينقص = 3` stays an assignment.
    fn clause_here(&self) -> Option<ClauseKind> {
        let after_word = |n: usize| !matches!(self.peek_at(n), Tok::Assign | Tok::Newline | Tok::Eof | Tok::Dedent);
        match self.peek() {
            Tok::Ident(w) if after_word(1) => match w.as_str() {
                wp!(ctx.requires) => Some(ClauseKind::Requires),
                wp!(ctx.ensures) => Some(ClauseKind::Ensures),
                wp!(ctx.decreases) => Some(ClauseKind::Decreases),
                _ => None,
            },
            Tok::Kw(Kw::Const) if self.ident_is(1, wn!(ctx.loop)) && after_word(2) => Some(ClauseKind::Invariant),
            _ => None,
        }
    }

    // ----- laws and examples (`قانون` / `مثال`: for `تحقق` only, a normal run skips them) ---------

    /// `قانون ف` or `قانون ف على ط32`, then the block. Contextual: elsewhere `قانون` stays an ordinary name.
    fn law_here(&self) -> bool {
        matches!(self.peek_at(1), Tok::Ident(_))
            && match self.peek_at(2) {
                Tok::Newline => self.peek_at(3) == &Tok::Indent,
                Tok::Colon => true,
                Tok::Kw(Kw::On) => matches!(self.peek_at(3), Tok::Ident(_)),
                _ => false,
            }
    }

    /// `مثال <تعبير> = <قيمة>`: a name first, and a `=` on the line outside any bracket.
    fn example_here(&self) -> bool {
        if !matches!(self.peek_at(1), Tok::Ident(_) | Tok::Int(_) | Tok::LParen) {
            return false;
        }
        let mut depth = 0i32;
        for n in 2.. {
            match self.peek_at(n) {
                Tok::LParen | Tok::LBracket | Tok::LBrace => depth += 1,
                Tok::RParen | Tok::RBracket | Tok::RBrace => depth -= 1,
                Tok::Assign if depth == 0 => return true,
                Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Indent => return false,
                _ => {}
            }
        }
        false
    }

    fn parse_width(&mut self) -> PResult<Width> {
        let id = self.expect_ident("عرض الأعداد (مثل ط32)")?;
        match crate::stdlib::mem::width_code(&id.name) {
            Some(c) => Ok(Width { bits: 8u32 << (c & 3), signed: c >= 4, span: id.span }),
            None => {
                let all: Vec<String> = (0..8).map(crate::stdlib::mem::width_name).collect();
                Err(self.error(
                    Diagnostic::error("P041", id.span, format!("«{}» ليس اسم عرض معروفًا.", id.name))
                        .with_help(format!("الأعراض: {} (الحرف الأول: بلا إشارة {} / بإشارة {}).", all.join(" "), config::WIDTH_LETTERS[0], config::WIDTH_LETTERS[1])),
                ))
            }
        }
    }

    fn parse_law(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let func = self.expect_ident("اسم الدالة التي يخصها القانون")?;
        let width = if self.at_kw(Kw::On) {
            self.bump();
            Some(self.parse_width()?)
        } else {
            None
        };
        self.expect_block_start()?;
        let items = self.parse_indented(|p| match p.clause_here() {
            Some(k @ (ClauseKind::Requires | ClauseKind::Ensures)) => Ok((k, p.parse_clause(k)?)),
            _ => Err(p.unexpected(concat!("«", w!(ctx.requires), "» أو «", w!(ctx.ensures), "» (لا يقبل القانون غيرهما)"))),
        })?;
        let (mut requires, mut ensures) = (vec![], vec![]);
        for (k, e) in items {
            if k == ClauseKind::Requires { requires.push(e) } else { ensures.push(e) }
        }
        let span = self.finish(start);
        if ensures.is_empty() {
            return Err(self.error(Diagnostic::error("P041", span, concat!("يحتاج القانون إلى «", w!(ctx.ensures), "» واحد على الأقل.")).with_help(concat!("مثلًا: «", w!(ctx.ensures), " ", w!(ctx.result), " أكبر من 0»."))));
        }
        Ok(Stmt { kind: StmtKind::Law(LawDef { func, width, requires, ensures, span }), span })
    }

    fn parse_example(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let call = self.parse_expr()?;
        if !self.at(&Tok::Assign) {
            return Err(self.unexpected("«=» وبعدها القيمة المتوقعة"));
        }
        self.bump();
        let expected = self.parse_expr()?;
        let span = self.finish(start);
        Ok(Stmt { kind: StmtKind::Example(ExampleDef { call, expected, span }), span })
    }

    fn clause_misplaced_diag(sp: Span) -> Diagnostic {
        Diagnostic::error("P025", sp, "شرط التحقق في غير موضعه.").with_help(
            concat!("تأتي أسطر «", w!(ctx.requires), "» و«", w!(ctx.ensures), "» مباشرة بعد سطر «", w!(kw.define), "»، وأسطر «", w!(kw.const), " ", w!(ctx.loop), "» و«", w!(ctx.decreases), "» مباشرة بعد سطر «", w!(kw.while), "» أو «", w!(kw.for), "»، وقبل أي أمر عادي في الجسم."),
        )
    }

    #[cold]
    #[inline(never)]
    fn misplaced_clause(&mut self) -> Abort {
        let sp = self.cur_span();
        self.error(Self::clause_misplaced_diag(sp))
    }

    fn parse_clause(&mut self, kind: ClauseKind) -> PResult<Expr> {
        self.bump();
        if kind == ClauseKind::Invariant {
            self.bump();
        }
        let e = self.parse_expr()?;
        self.end_stmt()?;
        Ok(e)
    }

    /// Indented body whose first lines may be verification clauses: `يشترط`/`يضمن` in a function
    /// (`is_fn`), `ثابت الحلقة`/`ينقص` in a loop.
    fn parse_spec_block(&mut self, is_fn: bool) -> PResult<(Spec, Block)> {
        self.expect_block_start()?;
        enum Item {
            Clause(ClauseKind, Expr, Span),
            Stmt(Stmt, Vec<Stmt>),
        }
        let items = self.parse_indented(|p| {
            if let Some(k) = p.clause_here() {
                let sp = p.cur_span();
                let e = p.parse_clause(k)?;
                Ok(Item::Clause(k, e, sp))
            } else {
                let s = p.parse_stmt()?;
                Ok(Item::Stmt(s, std::mem::take(&mut p.pending)))
            }
        })?;
        let mut spec = Spec::default();
        let mut body = vec![];
        for it in items {
            match it {
                Item::Clause(k, e, sp) => {
                    let fits = match k {
                        ClauseKind::Requires | ClauseKind::Ensures => is_fn,
                        ClauseKind::Invariant | ClauseKind::Decreases => !is_fn,
                    };
                    if !fits || !body.is_empty() {
                        self.errors.push(Self::clause_misplaced_diag(sp));
                        continue;
                    }
                    match k {
                        ClauseKind::Requires => spec.requires.push(e),
                        ClauseKind::Ensures => spec.ensures.push(e),
                        ClauseKind::Invariant => spec.invariants.push(e),
                        ClauseKind::Decreases => {
                            if spec.decreases.is_some() {
                                self.errors.push(Diagnostic::error("P025", sp, concat!("«", w!(ctx.decreases), "» مرة واحدة فقط لكل حلقة.")));
                            }
                            spec.decreases = Some(e);
                        }
                    }
                }
                Item::Stmt(s, mut more) => {
                    body.push(s);
                    body.append(&mut more);
                }
            }
        }
        Ok((spec, body))
    }

    /// End of a header line: reports a leftover `:` (soft) or `=` (hard), then the block follows.
    fn expect_block_start(&mut self) -> PResult<()> {
        if self.at(&Tok::Colon) {
            let sp = self.cur_span();
            let mut d = Diagnostic::error("P002", sp, "لا حاجة إلى النقطتين «:» في آخر العنوان.")
                .with_help(concat!("في هذه الصياغة، العنوان (", w!(kw.if), "، ", w!(kw.else), "، ", w!(kw.while), "، ", w!(kw.repeat), "، ", w!(kw.for), "، ", w!(kw.define), "، ", w!(kw.type), "، ", w!(kw.match), "، ", w!(kw.case), ") ينتهي دون نقطتين، ويبدأ الجسم في السطر التالي بإزاحة أربع مسافات."));
            if let Some(line) = self.line_until(self.last.end) {
                d = d.with_suggestion(line);
            }
            self.errors.push(d);
            self.bump();
            return Ok(());
        }
        if self.at(&Tok::Assign) {
            return Err(self.assign_for_eq());
        }
        Ok(())
    }

    fn parse_block(&mut self) -> PResult<Block> {
        self.expect_block_start()?;
        let mut body = vec![];
        self.parse_indented(|p| {
            let s = p.parse_stmt()?;
            body.push(s);
            body.append(&mut p.pending);
            Ok(())
        })?;
        Ok(body)
    }

    /// Statement terminator: a newline (or end of block / file).
    fn end_stmt(&mut self) -> PResult<()> {
        if self.block_end_pos == Some(self.pos) {
            return Ok(());
        }
        match self.peek() {
            Tok::Newline => {
                self.bump();
                Ok(())
            }
            Tok::Eof | Tok::Dedent => Ok(()),
            Tok::Assign => Err(self.chained_assign()),
            _ => Err(self.unexpected("نهاية السطر")),
        }
    }

    #[cold]
    #[inline(never)]
    fn chained_assign(&mut self) -> Abort {
        let sp = self.cur_span();
        self.error(
            Diagnostic::error("P001", sp, "كان المتوقع نهاية السطر، والموجود علامة «=».")
                .with_help("الإسناد المتسلسل (أ = ب = 3) غير مدعوم. اكتب كل إسناد في سطر مستقل."),
        )
    }

    /// `=` found where a condition ended: the user probably meant a comparison.
    #[cold]
    #[inline(never)]
    fn assign_for_eq(&mut self) -> Abort {
        let sp = self.cur_span();
        let mut d = Diagnostic::error("P003", sp, concat!("استعملت «=» في الشرط. اكتب المقارنة بـ«", w!(kw.equals), "»."))
            .with_help(concat!("تُسند «=» قيمة إلى متغير. ولفحص «هل القيمتان متساويتان؟» اكتب «", w!(kw.equals), "» (أو ==). تستعمل الشروط المقارنة."));
        if let (Some(ls), Some(le)) = (self.line_start(sp.start), self.line_end(sp.start)) {
            if let Some(line) = self.src.and_then(|s| s.get(ls..le)) {
                let a = sp.start as usize - ls;
                let b = sp.end as usize - ls;
                if let (Some(pre), Some(post)) = (line.get(..a), line.get(b..)) {
                    d = d.with_suggestion(format!("{pre}يساوي{post}").trim().to_string());
                }
            }
        }
        self.error(d)
    }

    fn finish(&self, start: Span) -> Span {
        start.to(self.last)
    }

    // ----- statements ---------------------------------------------------------

    /// `زد س 1` / `زد س بـ 1`: a step word, a name, one operand, end of line; `زد س` and `انقص س` alone mean one. Any other shape
    /// is an ordinary line, and so is every line of a program that gives the word a meaning of its own.
    fn step_here(&self, w: &str) -> Option<BinOp> {
        let w = step_canon(w);
        let (k, (_, op)) = step_words().into_iter().enumerate().find(|(_, (s, _))| *s == w)?;
        let operand = |n: usize| matches!(self.peek_at(n), Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_) | Tok::Str(_) | Tok::Ident(_));
        let ends = |n: usize| matches!(self.peek_at(n), Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Kw(Kw::Else));
        // the operand: one token, or a negative number
        let number = |n: usize| matches!(self.peek_at(n), Tok::Int(_) | Tok::BigInt(_) | Tok::Float(_));
        let value = |n: usize| (operand(n) && ends(n + 1)) || (matches!(self.peek_at(n), Tok::Minus) && number(n + 1) && ends(n + 2));
        let shape = (ends(2) && matches!(op, BinOp::Add | BinOp::Sub)) || value(2) || (self.ident_is(2, BY_LETTER) && value(3));
        (!self.steps_off[k] && matches!(self.peek_at(1), Tok::Ident(_)) && shape).then_some(op)
    }

    #[inline(never)]
    fn parse_step_word(&mut self) -> Stmt {
        let word = self.bump();
        let op = step_words().into_iter().find(|(s, _)| matches!(&word.tok, Tok::Ident(w) if step_canon(w) == *s)).map(|(_, op)| op).unwrap_or(BinOp::Add);
        let t = self.bump();
        let name = match &t.tok {
            Tok::Ident(n) => n.clone(),
            _ => String::new(),
        };
        let target = Expr { kind: ExprKind::Name(Ident { name, span: t.span }), span: t.span };
        // the shape was checked by `step_here`: nothing (one), or one operand token, maybe after `بـ`
        if self.ident_is(0, BY_LETTER) && !matches!(self.peek_at(1), Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Kw(Kw::Else)) {
            self.bump();
        }
        let rhs = if self.at_end_of_inline() {
            // an empty span: the formatter knows the 1 was not written
            Expr { kind: ExprKind::Int(1), span: Span { start: t.span.end, ..t.span } }
        } else {
            match self.parse_expr() {
                Ok(e) => e,
                Err(Abort) => target.clone(),
            }
        };
        let span = t.span.to(rhs.span);
        let value = Expr { kind: ExprKind::Binary { op, left: Box::new(target.clone()), right: Box::new(rhs) }, span };
        Stmt { kind: StmtKind::Assign { target, op: AssignOp::Set, value }, span: word.span.to(span) }
    }

    fn parse_stmt(&mut self) -> PResult<Stmt> {
        self.block_end_pos = None;
        self.pending.clear();
        let t = self.peek().clone();
        match t {
            Tok::Kw(Kw::If) => self.parse_if(),
            Tok::Kw(Kw::While) => self.parse_while(),
            Tok::Kw(Kw::Repeat) => self.parse_repeat(),
            Tok::Kw(Kw::For) => self.parse_for(),
            Tok::Kw(Kw::Match) => self.parse_match(),
            Tok::Kw(Kw::Define) => self.parse_fn_stmt(false),
            Tok::Kw(Kw::Modify) => self.parse_fn_stmt(true),
            Tok::Kw(Kw::Type) => self.parse_type_def(),
            Tok::Kw(Kw::Else) => Err(self.dangling_else()),
            Tok::Kw(Kw::Case) => Err(self.case_outside_match()),
            Tok::Kw(Kw::Await) => {
                let s = self.parse_wait()?;
                self.end_stmt()?;
                Ok(s)
            }
            Tok::Kw(k @ Kw::Unsafe) => Err(self.reserved_as_name(k)),
            Tok::Kw(Kw::ThenReturn | Kw::ThenBreak | Kw::ThenContinue | Kw::ThenSay) => Err(self.then_outside_if()),
            Tok::Ident(w) if config::WAW_FA_IF.contains(&w.as_str()) => Err(self.waw_fa_if(&w)),
            Tok::Ident(w) if config::BARE_ELSE.contains(&w.as_str()) => Err(self.bare_else(&w)),
            Tok::Ident(w) if w == EVERY_WORD && self.ident_is(1, MOMENT_WORD) && self.is_every_moment_header() => {
                self.parse_every_moment()
            }
            Tok::Ident(w) if self.step_here(&w).is_some() => {
                let st = self.parse_step_word();
                self.end_stmt()?;
                Ok(st)
            }
            Tok::Ident(_) if cfg!(nahw) && self.live.hua && self.ident_is(1, wn!(ctx.is)) => {
                let st = self.parse_hua()?;
                self.end_stmt()?;
                Ok(st)
            }
            Tok::Ident(w) if self.block_depth == 0 && w.as_str() == wn!(ctx.law) && self.law_here() => self.parse_law(),
            Tok::Ident(w) if self.block_depth == 0 && w.as_str() == wn!(ctx.example) && self.example_here() => {
                let st = self.parse_example()?;
                self.end_stmt()?;
                Ok(st)
            }
            _ if self.clause_here().is_some() => Err(self.misplaced_clause()),
            _ => {
                let s = self.parse_simple()?;
                self.end_stmt()?;
                Ok(s)
            }
        }
    }

    /// Statements that fit on one line (no trailing newline consumed).
    fn parse_simple(&mut self) -> PResult<Stmt> {
        let t = self.peek().clone();
        match t {
            Tok::Kw(Kw::Let) => self.parse_bind(true),
            Tok::Kw(Kw::Const) => self.parse_bind(false),
            Tok::Kw(Kw::Say) => self.parse_say(),
            Tok::Kw(Kw::Use) => self.parse_use(),
            Tok::Kw(Kw::Break) => {
                let sp = self.bump().span;
                Ok(Stmt { kind: StmtKind::Break, span: sp })
            }
            Tok::Kw(Kw::Continue) => {
                let sp = self.bump().span;
                Ok(Stmt { kind: StmtKind::Continue, span: sp })
            }
            Tok::Kw(Kw::Return) => self.parse_return(),
            _ => self.parse_expr_or_assign(),
        }
    }

    #[cold]
    #[inline(never)]
    fn dangling_else(&mut self) -> Abort {
        let sp = self.cur_span();
        let d = Diagnostic::error("P007", sp, concat!("«", w!(kw.else), "» بدون «", w!(kw.if), "» قبلها."))
            .with_help(concat!("«", w!(kw.else), "» تأتي مباشرة بعد كتلة ", w!(kw.if), " (بالمسافة البادئة نفسها). قد يفصل بينهما سطر أو تختلف المسافة. (وفي ", w!(kw.match), " تأتي «", w!(kw.else), "» كحالة أخيرة.)"));
        self.error(d)
    }

    #[cold]
    #[inline(never)]
    fn case_outside_match(&mut self) -> Abort {
        let sp = self.cur_span();
        let d = Diagnostic::error("P001", sp, concat!("«", w!(kw.case), "» تُكتب فقط داخل «", w!(kw.match), "»."))
            .with_help(concat!("أزِح كل حالة تحت سطر «", w!(kw.match), " القيمة»: ", w!(kw.match), " س ثم ", w!(kw.case), " 1 ثم الجسم."));
        self.error(d)
    }

    // `انتظر 500` (statement only; Arduino delay in ms)
    fn parse_wait(&mut self) -> PResult<Stmt> {
        let kw = self.bump().span;
        if self.at_end_of_stmt() {
            return Err(self.unexpected(concat!("مدة الانتظار بالملّي ثانية بعد «", w!(lib.arduino.wait), "»")));
        }
        let ms = self.parse_expr()?;
        let span = self.finish(kw);
        Ok(Stmt { kind: StmtKind::Expr(call_expr(WAIT_FN, kw, vec![ms])), span })
    }

    /// `كل لحظة` alone on its line (a header; contextual words, not keywords).
    fn is_every_moment_header(&self) -> bool {
        matches!(self.peek_at(2), Tok::Newline | Tok::Colon)
    }

    // `كل لحظة` + block: desugars to a loop over `%كل_لحظة` (see the table above).
    fn parse_every_moment(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        self.bump();
        self.loop_depth += 1;
        let body = self.parse_block();
        self.loop_depth -= 1;
        let body = body?;
        let iter = call_expr(EVERY_MOMENT_FN, start, vec![]);
        let var = ident_at(MOMENT_VAR, start);
        Ok(Stmt { span: self.finish(start), kind: StmtKind::For { var, iter, body, spec: LoopSpec::default() } })
    }

    // `ليكن س = قيمة` / `ثابت ط = قيمة`, and for `ليكن` the forms of several names (`multi.rs`)
    fn parse_bind(&mut self, mutable: bool) -> PResult<Stmt> {
        let start = self.bump().span;
        let kw = if mutable { w!(kw.let) } else { w!(kw.const) };
        let name = self.expect_ident("اسم المتغير")?;
        if self.at(&Tok::EqEq) {
            return Err(self.eq_for_assign(kw, &name));
        }
        if mutable && self.at_kw(Kw::And) {
            return self.parse_shared(start, name);
        }
        // the prose form: `اجعل العمر جواب "..."` (the `=` may go when the word is the prose one and a value follows)
        let prose = mutable && self.text_of(start).map_or(false, |t| config::is_prose_word(&lexer::normalize_ident(t)));
        if prose && !self.at(&Tok::Assign) && self.at_question() {
            let value = self.parse_let_value()?;
            let first = Stmt { span: self.finish(start), kind: StmtKind::Bind { mutable, name: name.clone(), ty: None, value } };
            return self.parse_more_lets(first, vec![name.name]);
        }
        if !self.at(&Tok::Assign) {
            return Err(self.missing_assign(kw, &name));
        }
        self.bump();
        if cfg!(nahw) && self.after_here() {
            return self.parse_after(start, mutable, name);
        }
        let value = if mutable { self.parse_let_value()? } else { self.parse_expr()? };
        let first = Stmt { span: self.finish(start), kind: StmtKind::Bind { mutable, name: name.clone(), ty: None, value } };
        if mutable {
            self.parse_more_lets(first, vec![name.name])
        } else {
            Ok(first)
        }
    }

    #[cold]
    #[inline(never)]
    fn eq_for_assign(&mut self, kw: &str, name: &Ident) -> Abort {
        let sp = self.cur_span();
        self.error(
            Diagnostic::error("P003", sp, "اكتب «=» (تعريف) بدل «==» (مقارنة).")
                .with_help(format!("اكتب تعريف المتغير هكذا {kw} الاسم = القيمة."))
                .with_suggestion(format!("{kw} {} = قيمة", name.name)),
        )
    }

    #[cold]
    #[inline(never)]
    fn missing_assign(&mut self, kw: &str, name: &Ident) -> Abort {
        let sp = if self.at_end_of_stmt() { self.last } else { self.cur_span() };
        let found = self.peek().clone();
        self.error(
            Diagnostic::error("P001", sp, format!("كان المتوقع «=» بعد اسم المتغير، والموجود {}.", describe(&found)))
                .with_help(format!("أعطِ المتغير قيمة عند تعريفه هكذا {kw} {} = القيمة.", name.name))
                .with_suggestion(format!("{kw} {} = 0", name.name)),
        )
    }

    // `اطبع a و b`
    fn parse_say(&mut self) -> PResult<Stmt> {
        let kw = self.bump().span;
        let mut args = vec![];
        if !self.at_end_of_stmt() {
            loop {
                let item = self.parse_item()?;
                args.push(Arg { name: None, value: item });
                self.chain_guard(args.len())?;
                if self.at_item_sep() {
                    self.bump();
                    continue;
                }
                break;
            }
        }
        if self.pipe_at(0) {
            return Err(self.say_pipe());
        }
        let span = self.finish(kw);
        let call = Expr {
            kind: ExprKind::Call { callee: Box::new(name_expr(SAY_FN, kw)), args },
            span,
        };
        Ok(Stmt { kind: StmtKind::Expr(call), span })
    }

    // `استخدم ملفات`
    fn parse_use(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let path = vec![self.expect_ident("اسم الوحدة")?];
        Ok(Stmt { span: self.finish(start), kind: StmtKind::Use { path } })
    }

    // `أرجع [تعبير]`
    fn parse_return(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        if self.fn_depth == 0 {
            self.return_outside(start);
        }
        let value = if self.at_end_of_inline() { None } else { Some(self.parse_expr()?) };
        Ok(Stmt { span: self.finish(start), kind: StmtKind::Return(value) })
    }

    /// Is the next word the question (`اسأل`, or its other spelling)?
    fn at_question(&self) -> bool {
        let ask = lexer::normalize_ident(w!(fn.ask));
        matches!(self.peek(), Tok::Ident(n) if *n == ask || crate::words::BUILTIN_ALIASES.iter().any(|(a, w, _)| a == n && *w == w!(fn.ask)))
    }

    // `تعبير` or `مكان = تعبير`
    fn parse_expr_or_assign(&mut self) -> PResult<Stmt> {
        self.check_old_statement_word()?;
        if multi::is_target_list(&self.toks, self.pos) {
            return self.parse_target_list();
        }
        let target = self.parse_expr()?;
        let compound = match self.peek() {
            Tok::PlusAssign => Some(BinOp::Add),
            Tok::MinusAssign => Some(BinOp::Sub),
            Tok::StarAssign => Some(BinOp::Mul),
            Tok::SlashAssign => Some(BinOp::Div),
            Tok::PercentAssign => Some(BinOp::Mod),
            _ => None,
        };
        if let Some(op) = compound {
            // `س += e` is `س = س + (e)`: the target is a plain name or a chain of fields, with no call in it that could
            // have an effect, so reading it twice is the same as evaluating it once
            if !is_place(&target) {
                return Err(self.bad_target(&target));
            }
            self.bump();
            let rhs = self.parse_expr()?;
            let left = target.clone();
            let bin = Expr { span: left.span.to(rhs.span), kind: ExprKind::Binary { op, left: Box::new(left), right: Box::new(rhs) } };
            let span = target.span.to(bin.span);
            return Ok(Stmt { kind: StmtKind::Assign { target, op: AssignOp::Set, value: bin }, span });
        }
        if !self.at(&Tok::Assign) {
            if let ExprKind::Name(n) = &target.kind {
                if has_article(&n.name) && self.atom_start_at(0) {
                    return Err(self.article_head(&target));
                }
            }
            let span = target.span;
            return Ok(Stmt { kind: StmtKind::Expr(target), span });
        }
        if !is_place(&target) {
            return Err(self.bad_target(&target));
        }
        self.bump();
        let value = self.parse_expr()?;
        let span = target.span.to(value.span);
        Ok(Stmt { kind: StmtKind::Assign { target, op: AssignOp::Set, value }, span })
    }

    #[cold]
    #[inline(never)]
    fn bad_target(&mut self, target: &Expr) -> Abort {
        self.error(
            Diagnostic::error("P009", target.span, "الطرف قبل «=» لا يقبل إسناد قيمة إليه.")
                .with_help("أسند القيمة إلى متغير (عمر = 5) أو حقل (علامة الطالب = 5). لا يمكن الإسناد إلى نتيجة حساب أو عدد."),
        )
    }

    #[cold]
    #[inline(never)]
    fn article_head(&mut self, target: &Expr) -> Abort {
        let name = match &target.kind {
            ExprKind::Name(n) => n.name.clone(),
            _ => String::new(),
        };
        if let Some(d) = self.article_def_called(&name, target.span) {
            return self.error(d);
        }
        let sp = self.cur_span();
        self.error(
            Diagnostic::error("P023", sp, format!("تبدأ «{name}» بـ «ال»، فتشير إلى اسم معرّف ولا تُستدعى كدالة."))
                .with_help(concat!("الاسم الذي يبدأ بـ «ال» يشير إلى متغير أو حقل موجود. لاستدعاء دالة استخدم اسمها دون «ال» مثل ", w!(fn.ask), " \"سؤال\" وليس الاسأل \"سؤال\".")),
        )
    }

    /// `دالة س` / `متغير س` ... : statement words of the previous syntax.
    fn check_old_statement_word(&mut self) -> PResult<()> {
        let Tok::Ident(w) = self.peek().clone() else { return Ok(()) };
        if !matches!(self.peek_at(1), Tok::Ident(_)) {
            return Ok(());
        }
        let new = match w.as_str() {
            wp!(hint.function) => w!(kw.define),
            wp!(hint.variable) => w!(kw.let),
            wp!(hint.matches) => w!(kw.match),
            wp!(hint.enum) => concat!(w!(kw.type), " ... ", w!(kw.either), " ... ", w!(kw.or)),
            wp!(hint.test) | wp!(hint.public) => return Ok(()),
            _ => return Ok(()),
        };
        let sp = self.cur_span();
        Err(self.error(
            Diagnostic::error("P024", sp, format!("«{w}» من الصياغة القديمة. استعمل «{new}» هنا."))
                .with_help(format!("في الصياغة الجديدة استبدل «{w}» بـ«{new}» دون أقواس أو نقطتين. راجع أمثلة الصياغة.")),
        ))
    }

    // `إذا شرط` / `وإلا إذا شرط` / `وإلا`
    fn parse_if(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let mut branches = vec![];
        let mut else_block = None;
        if self.at_end_of_stmt() && self.text_of(start).map_or(false, |t| t.contains(' ')) {
            return Err(self.phrase_alone(start));
        }
        let cond = self.parse_cond()?;
        let body = self.parse_if_body()?;
        branches.push((cond, body));
        while self.at_kw(Kw::Else) {
            self.bump();
            if self.at_kw(Kw::If) {
                self.bump();
                let cond = self.parse_cond()?;
                let body = self.parse_if_body()?;
                branches.push((cond, body));
            } else {
                else_block = Some(self.parse_if_body()?);
                break;
            }
        }
        Ok(Stmt { span: self.finish(start), kind: StmtKind::If { branches, else_block } })
    }

    /// The body of an `إذا` branch: an indented block, or "فاء الجواب" on the same line
    /// (`إذا شرط فأرجع x` / `فتوقف` / `فتابع` / `فاطبع ...`): a one-statement block.
    /// `متى كان` alone on a line: the pair of names the program used to call a function is the prose `إذا` now.
    #[cold]
    #[inline(never)]
    fn phrase_alone(&mut self, start: Span) -> Abort {
        let d = Diagnostic::error("P029", start, format!("أصبحت «{}» كلمة الشرط المسرودة (مثل «{}»).", self.text_of(start).unwrap_or(""), w!(kw.if)))
            .with_help("إذا أردت استدعاء «متى» مع «كان»، فاكتب متى (كان) أو غيّر اسم الدالة.");
        self.error(d)
    }

    /// A condition: like any expression, but a single `=` means equality (`إذا س = 3`).
    fn parse_cond(&mut self) -> PResult<Expr> {
        let old = std::mem::replace(&mut self.in_cond, true);
        let r = self.parse_expr();
        self.in_cond = old;
        r
    }

    fn parse_if_body(&mut self) -> PResult<Block> {
        if matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Indent | Tok::Colon | Tok::Assign) {
            self.parse_block()
        } else {
            self.parse_inline()
        }
    }

    /// The end of a statement that may sit before `وإلا` on its line.
    fn at_end_of_inline(&self) -> bool {
        self.at_end_of_stmt() || self.at_kw(Kw::Else)
    }

    /// One simple statement on the line of its `إذا` / `وإلا` / `طالما`, with or without "فاء الجواب".
    fn parse_inline(&mut self) -> PResult<Block> {
        let stmt = match self.peek().clone() {
            Tok::Kw(Kw::ThenReturn | Kw::Return) => self.parse_return()?,
            Tok::Kw(Kw::ThenSay | Kw::Say) => self.parse_say()?,
            Tok::Kw(Kw::ThenBreak | Kw::Break) => Stmt { kind: StmtKind::Break, span: self.bump().span },
            Tok::Kw(Kw::ThenContinue | Kw::Continue) => Stmt { kind: StmtKind::Continue, span: self.bump().span },
            Tok::Kw(Kw::Await) => self.parse_wait()?,
            Tok::Kw(Kw::If | Kw::While | Kw::Repeat | Kw::For | Kw::Match | Kw::Define | Kw::Modify | Kw::Type | Kw::Let | Kw::Const | Kw::Use) => {
                return Err(self.not_inline(self.cur_span()));
            }
            Tok::Ident(w) if self.step_here(&w).is_some() => self.parse_step_word(),
            _ => {
                if let Some(at) = math_words::target_equals(&self.toks, self.pos) {
                    math_words::assign(&mut self.toks, at);
                }
                let s = self.parse_expr_or_assign()?;
                // a value that does nothing is a slip (`إذا ع أكبر من 3 4`), not a body
                if matches!(&s.kind, StmtKind::Expr(e) if !matches!(e.kind, ExprKind::Call { .. } | ExprKind::Name(_))) {
                    return Err(self.not_inline(s.span));
                }
                s
            }
        };
        if !self.at_kw(Kw::Else) {
            self.end_stmt()?;
        }
        let mut body = vec![stmt];
        body.append(&mut self.pending);
        Ok(body)
    }

    #[cold]
    #[inline(never)]
    fn not_inline(&mut self, sp: Span) -> Abort {
        self.error(
            Diagnostic::error("P001", sp, "لا يُكتب في سطر الشرط إلا أمر بسيط واحد. هذا الأمر غير مسموح فيه.")
                .with_help(concat!("الأمر البسيط: ", w!(kw.say), "، إسناد، ", w!(kw.break), "، ", w!(kw.continue), "، ", w!(kw.return), "، أو استدعاء. اكتب غير ذلك في سطر جديد مزاح أربع مسافات.")),
        )
    }

    /// `أرجع` outside every function: found before the program runs, and in a loop the word meant is probably `توقف`.
    #[cold]
    #[inline(never)]
    fn return_outside(&mut self, sp: Span) {
        let d = if self.loop_depth > 0 {
            Diagnostic::error("X019", sp, concat!("«", w!(kw.return), "» يجب أن تكون داخل دالة. هل تقصد «", w!(kw.break), "»؟"))
                .with_help(concat!("«", w!(kw.break), "» تخرج من الحلقة، و«", w!(kw.return), "» تعيد قيمة من دالة."))
                .with_suggestion(w!(kw.break))
        } else {
            Diagnostic::error("X019", sp, concat!("«", w!(kw.return), "» يجب أن تكون داخل دالة."))
                .with_help(concat!("لا توجد دالة للعودة منها. احذف السطر، أو ضعه داخل «", w!(kw.define), "»."))
        };
        self.errors.push(d);
    }

    #[cold]
    #[inline(never)]
    fn then_outside_if(&mut self) -> Abort {
        let sp = self.cur_span();
        let w = self.text_of(sp).unwrap_or(w!(kw.then_return)).to_string();
        self.error(
            Diagnostic::error("P026", sp, format!("تأتي «{w}» بعد شرط «{kw_if}» في السطر نفسه فقط.", kw_if = w!(kw.if)))
                .with_help(concat!("تختصر فاء الجواب كتلة من سطر واحد مثل «", w!(kw.if), " الباقي ", w!(kw.equals), " 0 ", w!(kw.then_return), " ", w!(kw.true), "». الكلمات الأربع المسموح بها: ", w!(kw.then_return), "، ", w!(kw.then_break), "، ", w!(kw.then_continue), "، ", w!(kw.then_say), "."))
                .with_suggestion(concat!(w!(kw.if), " الشرط ", w!(kw.then_return), " القيمة")),
        )
    }

    #[cold]
    #[inline(never)]
    fn waw_fa_if(&mut self, w: &str) -> Abort {
        let sp = self.cur_span();
        let w = self.text_of(sp).unwrap_or(w).to_string();
        self.error(
            Diagnostic::error("P027", sp, format!("«{w}» ليست كلمة في هذه الصياغة. «{kw_if} أم {kw_else} {kw_if}؟»", kw_if = w!(kw.if), kw_else = w!(kw.else)))
                .with_help(concat!("لشرط جديد اكتب «", w!(kw.if), "». ولشرط بديل عند عدم تحقق السابق اكتب «", w!(kw.else), " ", w!(kw.if), "» بالإزاحة نفسها لـ«", w!(kw.if), "» الأولى.")),
        )
    }

    #[cold]
    #[inline(never)]
    fn bare_else(&mut self, w: &str) -> Abort {
        let sp = self.cur_span();
        let w = self.text_of(sp).unwrap_or(w).to_string();
        self.error(
            Diagnostic::error("P028", sp, format!("«{w}» وحدها ليست كلمة في هذه الصياغة."))
                .with_help(concat!("هل تقصد «", w!(kw.else), "» (الفرع البديل لـ«", w!(kw.if), "»)؟ اكتبها في سطر مستقل بإزاحة «", w!(kw.if), "»، وبعدها كتلة مزاحة."))
                .with_suggestion(w!(kw.else)),
        )
    }

    // `طالما شرط`
    fn parse_while(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let cond = self.parse_cond()?;
        self.loop_depth += 1;
        let parsed = if matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Dedent | Tok::Indent | Tok::Colon | Tok::Assign) {
            self.parse_spec_block(false).map(|(spec, body)| (spec.loop_spec(), body))
        } else {
            self.parse_inline().map(|body| (LoopSpec::default(), body))
        };
        self.loop_depth -= 1;
        let (spec, body) = parsed?;
        Ok(Stmt { span: self.finish(start), kind: StmtKind::While { cond, body, spec } })
    }

    // `كرر N مرات`
    fn parse_repeat(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let n = self.parse_additive()?;
        if !self.at_kw(Kw::Times) {
            return Err(self.unexpected(concat!("كلمة «", w!(kw.times), "» بعد عدد التكرار")));
        }
        self.bump();
        self.loop_depth += 1;
        let body = self.parse_block();
        self.loop_depth -= 1;
        let body = body?;
        let one = Expr { kind: ExprKind::Int(1), span: start };
        let iter = call_expr(RANGE_FN, start, vec![one, n]);
        let var = ident_at(REPEAT_VAR, start);
        Ok(Stmt { span: self.finish(start), kind: StmtKind::For { var, iter, body, spec: LoopSpec::default() } })
    }

    // `لكل س في X` / `لكل س من A إلى B` / `لكل س من A نزولا إلى B`
    fn parse_for(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let var = self.expect_ident(concat!("اسم متغير الحلقة بعد «", w!(kw.for), "»"))?;
        let iter = if self.at_kw(Kw::In) {
            self.bump();
            self.parse_expr()?
        } else if self.at_kw(Kw::From) {
            let from_sp = self.bump().span;
            let a = self.with_ctx(Ctx { no_preps: true, ..Ctx::default() }, |p| p.parse_additive())?;
            let down = self.at_kw(Kw::Down);
            if down {
                self.bump();
            }
            if !self.at_kw(Kw::To) {
                return Err(self.unexpected(concat!("كلمة «", w!(kw.to), "» بعد بداية المدى")));
            }
            self.bump();
            let b = self.parse_additive()?;
            call_expr(if down { RANGE_DOWN_FN } else { RANGE_FN }, from_sp, vec![a, b])
        } else {
            return Err(self.for_without_in(&var));
        };
        self.loop_depth += 1;
        let parsed = self.parse_spec_block(false);
        self.loop_depth -= 1;
        let (spec, body) = parsed?;
        let spec = spec.loop_spec();
        Ok(Stmt { span: self.finish(start), kind: StmtKind::For { var, iter, body, spec } })
    }

    #[cold]
    #[inline(never)]
    fn for_without_in(&mut self, var: &Ident) -> Abort {
        let found = self.peek().clone();
        let sp = self.cur_span();
        self.error(
            Diagnostic::error("P001", sp, format!("كان المتوقع كلمة «{kw_in}» أو «{kw_from}» بعد اسم المتغير، والموجود {}.", describe(&found), kw_in = w!(kw.in), kw_from = w!(kw.from)))
                .with_help(concat!("حلقة ", w!(kw.for), " تُكتب هكذا ", w!(kw.for), " عنصر ", w!(kw.in), " القائمة، أو ", w!(kw.for), " رقم ", w!(kw.from), " 1 ", w!(kw.to), " 10."))
                .with_suggestion(format!("{kw_for} {} {kw_in} القائمة", var.name, kw_for = w!(kw.for), kw_in = w!(kw.in))),
        )
    }

    // `حسب تعبير` + `حالة نمط` blocks + `وإلا` block
    fn parse_match(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let scrutinee = self.parse_expr()?;
        self.expect_block_start()?;
        let arms = self.parse_indented(|p| p.parse_arm())?;
        Ok(Stmt { span: self.finish(start), kind: StmtKind::Match { scrutinee, arms } })
    }

    // `حالة نمط` block, or `وإلا` block
    fn parse_arm(&mut self) -> PResult<MatchArm> {
        if self.at_kw(Kw::Else) {
            let start = self.bump().span;
            let body = self.parse_block()?;
            return Ok(MatchArm { pattern: Pattern::Wildcard(start), body, span: self.finish(start) });
        }
        if !self.at_kw(Kw::Case) {
            return Err(self.unexpected(concat!("«", w!(kw.case), "» (أو «", w!(kw.else), "» للحالة الأخيرة)")));
        }
        let start = self.bump().span;
        let pattern = self.parse_pattern()?;
        let body = self.parse_block()?;
        Ok(MatchArm { pattern, body, span: self.finish(start) })
    }

    // `عرّف` / `عدّل` statement
    fn parse_fn_stmt(&mut self, mutating: bool) -> PResult<Stmt> {
        let def = self.parse_fn_def(mutating)?;
        Ok(Stmt { span: def.span, kind: StmtKind::Fn(def) })
    }

    // `عرّف اسم [معامل] (حرف_جر معامل [= افتراضي])*` + block; cursor on `عرّف`/`عدّل`
    fn parse_fn_def(&mut self, mutating: bool) -> PResult<FnDef> {
        self.parse_fn_def_in(mutating, false)
    }

    /// `bodiless`: a method may stop at its header (a required method, with an empty body).
    fn parse_fn_def_in(&mut self, mutating: bool, bodiless: bool) -> PResult<FnDef> {
        let start = self.bump().span;
        let name = self.expect_ident("اسم الدالة")?;
        let mut params = vec![];
        // `عرّف ف(أ، ب)` is `عرّف ف أ مع ب`
        let paren = self.at(&Tok::LParen);
        if paren {
            let open = self.bump().span;
            self.brackets.push(('(', open));
        }
        if paren || matches!(self.peek(), Tok::Ident(_)) {
            let pname = self.expect_ident("اسم المعامل")?;
            params.push(Param { prep: None, name: pname, ty: None, default: None });
        }
        loop {
            let (k, after) = match self.peek() {
                Tok::Kw(k) if is_prep(*k) => (*k, "اسم المعامل بعد حرف الجر"),
                Tok::Comma if !params.is_empty() => (Kw::With, "اسم المعامل بعد الفاصلة"),
                _ => break,
            };
            self.bump();
            let pname = self.expect_ident(after)?;
            let default = if self.at(&Tok::Assign) {
                self.bump();
                Some(self.with_ctx(Ctx { no_preps: true, ..Ctx::default() }, |p| p.parse_additive())?)
            } else {
                None
            };
            params.push(Param { prep: Some(kw_name(k).to_string()), name: pname, ty: None, default });
            self.chain_guard(params.len())?;
        }
        // `عرّف جمع أ و ب`: `و` separates values elsewhere, not parameters
        if self.at_kw(Kw::And) {
            let sp = self.cur_span();
            return Err(self.error(
                Diagnostic::error("P001", sp, concat!("«", w!(kw.and), "» لا تفصل معاملات الدالة."))
                    .with_help(concat!("افصلها بحرف جر كما في ", w!(kw.define), " جمع أ مع ب على ج، أو بالفاصلة: ", w!(kw.define), " جمع(أ، ب)")),
            ));
        }
        if paren {
            self.expect_close(Tok::RParen)?;
        }
        // a loop around the definition is not a loop around its body
        let loops = std::mem::take(&mut self.loop_depth);
        self.fn_depth += 1;
        let parsed = if bodiless && self.at(&Tok::Newline) && self.peek_at(1) != &Tok::Indent {
            self.end_stmt().map(|()| Default::default())
        } else {
            self.parse_spec_block(true)
        };
        self.fn_depth -= 1;
        self.loop_depth = loops;
        let (spec, body) = parsed?;
        Ok(FnDef {
            public: false,
            mutating,
            name,
            params,
            ret: None,
            body,
            requires: spec.requires,
            ensures: spec.ensures,
            span: self.finish(start),
        })
    }

    // `نوع T له a و b` / `نوع T إما A أو B له x`
    fn parse_type_def(&mut self) -> PResult<Stmt> {
        let start = self.bump().span;
        let name = self.expect_ident("اسم النوع")?;
        let mut parents = vec![];
        if self.ident_is(0, wn!(ctx.like)) {
            self.bump();
            loop {
                parents.push(self.expect_ident("اسم النوع")?);
                self.chain_guard(parents.len())?;
                if !self.at_item_sep() {
                    break;
                }
                self.bump();
            }
        }
        let recv = format!("ال{}", name.name);
        let block = self.at(&Tok::Newline) && self.peek_at(1) == &Tok::Indent;
        if self.at_kw(Kw::Has) || !parents.is_empty() || block {
            let mut fields = vec![];
            if self.at_kw(Kw::Has) {
                self.bump();
                fields = self.parse_field_list()?;
            }
            let mut methods = vec![];
            if self.at(&Tok::Newline) && self.peek_at(1) == &Tok::Indent {
                methods = self.parse_indented(|p| p.parse_method(&recv))?;
            } else {
                self.end_stmt()?;
            }
            let def = TypeDef { public: false, name, fields, methods, parents, of_enum: false };
            return Ok(Stmt { span: self.finish(start), kind: StmtKind::Type(def) });
        }
        if self.at_kw(Kw::Either) {
            self.bump();
            let mut methods = vec![];
            let variants = if self.at(&Tok::Newline) {
                self.parse_indented(|p| {
                    if matches!(p.peek(), Tok::Kw(Kw::Define | Kw::Modify)) {
                        methods.push(p.parse_method(&recv)?);
                        return Ok(None);
                    }
                    let v = p.parse_variant()?;
                    p.end_stmt()?;
                    Ok(Some(v))
                })?
                .into_iter()
                .flatten()
                .collect()
            } else {
                let mut vs = vec![self.parse_variant()?];
                while self.at_kw(Kw::Or) {
                    self.bump();
                    vs.push(self.parse_variant()?);
                    self.chain_guard(vs.len())?;
                }
                if self.at(&Tok::Newline) && self.peek_at(1) == &Tok::Indent {
                    methods = self.parse_indented(|p| p.parse_method(&recv))?;
                } else {
                    self.end_stmt()?;
                }
                vs
            };
            if !methods.is_empty() {
                let def = TypeDef { public: false, name: name.clone(), fields: vec![], methods, parents: vec![], of_enum: true };
                self.extra.push(Stmt { span: self.finish(start), kind: StmtKind::Type(def) });
            }
            let def = EnumDef { public: false, name, variants };
            return Ok(Stmt { span: self.finish(start), kind: StmtKind::Enum(def) });
        }
        Err(self.unexpected(concat!("«", w!(kw.has), "» (حقول) أو «", w!(kw.either), "» (حالات) بعد اسم النوع")))
    }

    // `a و b و c` (field names)
    fn parse_field_list(&mut self) -> PResult<Vec<Field>> {
        let mut fields = vec![];
        loop {
            let name = self.expect_ident("اسم حقل")?;
            fields.push(Field { name, ty: None, default: None });
            self.chain_guard(fields.len())?;
            if self.at_item_sep() {
                self.bump();
                continue;
            }
            break;
        }
        Ok(fields)
    }

    // `اسم [له حقل و حقل]`
    fn parse_variant(&mut self) -> PResult<Variant> {
        let name = self.expect_ident("اسم حالة")?;
        let fields = if self.at_kw(Kw::Has) {
            self.bump();
            self.parse_field_list()?
        } else {
            vec![]
        };
        Ok(Variant { name, fields })
    }

    // method inside a type: `عرّف ...` / `عدّل ...`
    fn parse_method(&mut self, recv: &str) -> PResult<Method> {
        let recv = recv.to_string();
        match self.peek() {
            Tok::Kw(Kw::Define) => Ok(Method { mutating: false, recv, def: self.parse_fn_def_in(false, true)? }),
            Tok::Kw(Kw::Modify) => Ok(Method { mutating: true, recv, def: self.parse_fn_def_in(true, true)? }),
            _ => Err(self.unexpected(concat!("«", w!(kw.define), "» أو «", w!(kw.modify), "» (دوال النوع)"))),
        }
    }

    /// Close a parenthesized expression.
    fn expect_close(&mut self, closer: Tok) -> PResult<Span> {
        if self.at(&closer) {
            let sp = self.bump().span;
            self.brackets.pop();
            Ok(sp)
        } else {
            Err(self.bracket_err(&closer))
        }
    }

    /// A string token that must have no `{...}` parts (patterns).
    fn plain_string(&mut self, pieces: &[StrPiece], sp: Span, what: &str) -> PResult<String> {
        let mut out = String::new();
        for p in pieces {
            match p {
                StrPiece::Text(t) => out.push_str(t),
                StrPiece::Code(..) => {
                    return Err(self.error(
                        Diagnostic::error("P013", sp, format!("يجب أن يكون {what} نصًا عاديًا دون «{{ }}»."))
                            .with_help("يُقارن النص هنا حرفيًا، فلا يمكنك إدراج قيم فيه. لكتابة قوس حرفي اكتب «{{»."),
                    ));
                }
            }
        }
        Ok(out)
    }
}

/// `س` or `علامة الطالب` (a name, or a field applied to a place).
fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Name(_) => true,
        ExprKind::Call { callee, args } => {
            matches!(callee.kind, ExprKind::Name(_))
                && args.len() == 1
                && args[0].name.is_none()
                && is_place(&args[0].value)
        }
        _ => false,
    }
}
