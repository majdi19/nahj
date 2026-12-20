//! Friendly Arabic diagnostics for runtime errors X001-X020.

use super::fixes;
use super::types::type_to_string;
use super::*;

/// the x64 window library (`استخدم نافذة`) that the interpreter does not have
const WINDOW_LIB: &str = "نافذة";
const WINDOW_HELP: &str = "«نافذة» مكتبة لبرامج النوافذ، ولا يشغّلها المفسّر. تُشغَّل برامج النوافذ بزر التشغيل في محرر مِداد.";

pub fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Up to two names from `cands` that look like `name` (a likely typo).
pub fn closest(name: &str, cands: &[String]) -> Vec<String> {
    let a: Vec<char> = name.chars().collect();
    let limit = if a.len() <= 3 { 1 } else { 2 };
    let mut scored: Vec<(usize, &String)> = cands
        .iter()
        .filter(|c| c.as_str() != name)
        .filter_map(|c| {
            let b: Vec<char> = c.chars().collect();
            let d = edit_distance(&a, &b);
            if d <= limit && d < a.len().max(1) {
                Some((d, c))
            } else {
                None
            }
        })
        .collect();
    crate::small_sort::sort_small(&mut scored, |x, y| x.0.cmp(&y.0).then(x.1.cmp(y.1)));
    scored.dedup_by(|x, y| x.1 == y.1);
    scored.into_iter().take(2).map(|(_, c)| c.clone()).collect()
}

fn op_sym(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::IntDiv => "//",
        BinOp::Mod => "%",
        BinOp::Pow => "^",
        BinOp::Eq => "==",
        BinOp::NotEq => "!=",
        BinOp::Lt => "<",
        BinOp::LtEq => "<=",
        BinOp::Gt => ">",
        BinOp::GtEq => ">=",
        BinOp::And => w!(kw.and),
        BinOp::Or => w!(kw.or),
        BinOp::In => w!(kw.in),
    }
}

pub(crate) fn short(v: &Value) -> String {
    let s = display_quoted(v);
    if s.chars().count() > 40 {
        let t: String = s.chars().take(40).collect();
        format!("{t}…")
    } else {
        s
    }
}

/// A big integer where only an ordinary integer fits the place (a repeat count, a loop bound, a digit count, a pin): X002, with
/// the place named. NOT X004: that code keeps one meaning, «the result is over the size limit» (page 01).
pub fn small_int_diag(span: Span, what: &str, v: &Value) -> Diagnostic {
    let max = crate::config::digits("9223372036854775807", crate::config::DEFAULT_DIGITS);
    Diagnostic::error("X002", span, format!("يجب أن يكون {what} عددًا صحيحًا بين -{max} و {max}، والقيمة هنا {}.", short(v)))
        .with_help("لا يقبل هذا الموضع عددًا أكبر، مهما كان حجم الأعداد المسموح به في باقي البرنامج.")
}

/// A big integer used as a position: no list or text has that many places, so it is simply out of range (X005).
pub fn big_position_diag(span: Span, v: &Value) -> Diagnostic {
    Diagnostic::error("X005", span, format!("الموقع {} خارج حدود القائمة أو النص. لا توجد قائمة بهذا العدد من المواقع.", short(v)))
        .with_help("المواقع أعداد صحيحة تبدأ من 1.")
}

/// X004: a result bigger than allowed (integers over the size limit, or a conversion beyond the float range).
pub fn overflow_diag(span: Span) -> Diagnostic {
    let style = crate::config::DEFAULT_DIGITS;
    let d = |s: &str| crate::config::digits(s, style);
    Diagnostic::error(
        "X004",
        span,
        format!(
            "الناتج أكبر من الحد المسموح. حد الصحيح مليون بت (نحو {} ألف خانة)، وحد العشري نحو {} × {}.",
            d("301"),
            d("1.8"),
            d("10^308")
        ),
    )
    .with_help(format!("صغّر الأعداد، أو استعمل العشري (مثلًا {}) إن كان التقريب مقبولًا.", d("10.0")))
}

/// The line (from 1) before byte `at` where `name` is defined inside an indented block that has ended before `at`.
fn closed_block_definition(text: &str, at: usize, name: &str) -> Option<usize> {
    let code = |l: &str| !l.trim().is_empty() && !l.trim_start().starts_with('#') && !l.trim_start().starts_with("--");
    let indent = |l: &str| l.chars().take_while(|c| *c == ' ').count();
    let lines: Vec<&str> = text.split('\n').collect();
    let last = text.get(..at)?.matches('\n').count();
    // the least indentation of the lines between a candidate and the line of the error
    let mut least = usize::MAX;
    for i in (0..=last.min(lines.len().saturating_sub(1))).rev() {
        let line = lines[i].trim_end_matches('\r');
        if !code(line) {
            continue;
        }
        let depth = indent(line);
        if i < last && depth > least && defines(line, name) {
            return Some(i + 1);
        }
        least = least.min(depth);
    }
    None
}

/// Does the line define or assign `name`: `NAME =`, `ليكن NAME =`, a list `أ و NAME =`?
fn defines(line: &str, name: &str) -> bool {
    let Some((left, right)) = line.split_once('=') else { return false };
    if right.starts_with('=') {
        return false;
    }
    let words: Vec<String> = left.split_whitespace().map(crate::lexer::normalize_ident).collect();
    let mut words = words.as_slice();
    let kw = |w: &String| crate::config::keyword(w);
    if words.first().map_or(false, |w| matches!(kw(w), Some(crate::config::Kw::Let | crate::config::Kw::Const))) {
        words = &words[1..];
    }
    words.len() % 2 == 1
        && words.iter().enumerate().all(|(i, w)| if i % 2 == 1 { kw(w) == Some(crate::config::Kw::And) } else { kw(w).is_none() })
        && words.iter().step_by(2).any(|w| w == name)
}

impl<'a> Interp<'a> {
    pub fn snip(&self, span: Span) -> String {
        let text = &self.sm.get(span.file).text;
        let s = text.get(span.start as usize..span.end as usize).unwrap_or("");
        s.trim().to_string()
    }

    /// The source line where `span` is the value of a preposition (`جمع 1 مع 2`): without the whole clause (`None`), or with another
    /// preposition in place of the one written before the value.
    fn line_with_clause(&self, span: Span, prep: Option<&str>) -> Option<String> {
        let text = &self.sm.get(span.file).text;
        let (s, e) = (span.start as usize, span.end as usize);
        if s > e || e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
            return None;
        }
        let ls = text[..s].rfind('\n').map_or(0, |i| i + 1);
        let le = text[e..].find('\n').map_or(text.len(), |i| e + i);
        let before = text[ls..s].trim_end();
        let (head, _written) = before.rsplit_once(' ')?;
        let value = &text[s..e];
        let line = match prep {
            Some(p) => format!("{head} {p} {value}{}", &text[e..le]),
            None => format!("{head}{}", &text[e..le]),
        };
        Some(line.trim().to_string())
    }

    /// The source line holding `span` with the spanned text replaced.
    fn fix_line(&self, span: Span, replacement: &str) -> Option<String> {
        let text = &self.sm.get(span.file).text;
        let (s, e) = (span.start as usize, span.end as usize);
        if s > e || e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
            return None;
        }
        let ls = text[..s].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let le = text[e..].find('\n').map(|i| e + i).unwrap_or(text.len());
        let line = format!("{}{}{}", &text[ls..s], replacement, &text[e..le]);
        Some(line.trim().to_string())
    }

    fn visible_names(&self) -> Vec<String> {
        let f = self.frame();
        let mut v: Vec<String> = f.vars.iter().map(|x| x.name.clone()).collect();
        v.extend(f.captures.iter().map(|x| x.name.clone()));
        v.extend(f.globals.borrow().keys().cloned());
        v.extend(self.variants.keys().cloned());
        v.extend(self.builtins.names());
        v.extend(self.native_modules.keys().cloned());
        v.extend(self.py_visible_names());
        crate::small_sort::sort_small(&mut v, |a, b| a.cmp(b));
        v.dedup();
        v
    }

    /// `أعد 5` at the start of a line (the word is undefined): the same line with `أرجع`.
    fn return_word_fix(&self, span: Span, name: &str) -> Option<String> {
        if name != crate::lexer::normalize_ident("أعد") && name != "أعد" {
            return None;
        }
        let text = &self.sm.get(span.file).text;
        let at = (span.start as usize).min(text.len());
        let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let le = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let rest = text.get(ls..le)?.trim().strip_prefix("أعد")?;
        (rest.is_empty() || rest.starts_with(' ')).then(|| format!("{} {}", w!(kw.return), rest.trim()).trim().to_string())
    }

    /// The last touch on an error that leaves the run: a wrong-argument error of a built-in word (`bad_arg`, which knows no source)
    /// gets the fix with the writer's own line in its first line, where the span says what was written.
    pub(crate) fn sharpen(&self, mut d: Diagnostic) -> Diagnostic {
        if d.code == "X008" && d.suggestion.is_none() {
            return self.sharpen_call_shape(d);
        }
        if d.code != "X002" || d.suggestion.is_some() {
            return d;
        }
        let Some(rest) = d.message.strip_prefix('«') else { return d };
        let Some((fname, rest)) = rest.split_once("» تتطلب ") else { return d };
        let Some((want, ty)) = rest.split_once("، والقيمة هنا من نوع ") else { return d };
        let (ty, snippet) = (ty.trim_end_matches('.').to_string(), self.snip(d.span));
        let fix = if fname == "عند الفشل" {
            // the value cannot fail: the line without the clause
            fixes::last_top_level(&snippet, &[" عند الفشل "]).map(|(at, _)| (snippet[..at].trim().to_string(), "بلا هذه العبارة، فالقيمة ليست نتيجة"))
        } else if fname == w!(fn.item) && ty == w!(type.dict) {
            snippet.strip_prefix(concat!(w!(fn.item), " ")).map(|r| (format!("{} {r}", w!(fn.value)), concat!("«", w!(fn.value), "» هي التي تقرأ من قاموس")))
        } else {
            None
        };
        if let Some((replacement, why)) = fix.filter(|(r, _)| !r.is_empty()) {
            d.message = format!("«{fname}» تتطلب {want}، والقيمة هنا من نوع {ty}؛ اكتب: {replacement} ({why})");
            if let Some(line) = self.fix_line(d.span, &replacement) {
                d.suggestion = Some(line);
            }
        }
        d
    }

    /// `sig` (the shape of a call to a built-in word) knows no source: the usage it prints in the explanation goes up to the first
    /// line, and where the line can be mended with the writer's own words, the mended line.
    fn sharpen_call_shape(&self, mut d: Diagnostic) -> Diagnostic {
        let Some(usage) = d.help.clone().and_then(|h| h.strip_prefix("الصيغة: ").map(str::to_string)) else { return d };
        let snippet = self.snip(d.span);
        let msg = d.message.trim_end_matches('.').to_string();
        let rest = msg.strip_prefix('«').and_then(|r| r.split_once('»'));
        let (Some((fname, tail)), true) = (rest, !snippet.is_empty()) else { return d };
        let tail = tail.trim();
        // `F لا تقبل «P»` where F takes no preposition at all: the call without the clause
        if let Some(prep) = tail.strip_prefix("لا تقبل «").and_then(|t| t.split_once('»')).map(|(p, _)| p.to_string()) {
            let bare = usage.trim() == format!("{fname} قيمة") || usage.trim() == fname;
            let cut = fixes::last_top_level(&snippet, &[&format!(" {prep} ")]).map(|(at, _)| snippet[..at].trim().to_string());
            if let (true, Some(call)) = (bare, cut) {
                d.message = format!("{msg}؛ اكتب: {call}");
                if let Some(line) = self.fix_line(d.span, &call) {
                    d.suggestion = Some(line);
                }
                return d;
            }
        }
        // `F تتطلب «P» أيضًا`: the call and the word, with the blank to fill
        if let Some(prep) = tail.strip_prefix("تتطلب «").and_then(|t| t.split_once('»')).map(|(p, _)| p.to_string()) {
            d.message = format!("{msg}؛ اكتب: {snippet} {prep} …");
            if let Some(line) = self.fix_line(d.span, &format!("{snippet} {prep} …")) {
                d.suggestion = Some(line);
            }
            return d;
        }
        d.message = format!("{msg}؛ الصيغة: {usage}");
        d
    }

    pub fn x001(&self, name: &str, span: Span, assign: bool) -> Diagnostic {
        let names = self.visible_names();
        let mut d;
        let mut help: Vec<String> = Vec::new();
        let mut suggestion = None;
        // the fix that goes into the first line, when the engine knows it
        let mut promote: Option<String> = None;
        if self.variant_ambiguous(name) {
            d = Diagnostic::error("X001", span, format!("الاسم «{name}» موجود في أكثر من تعداد، ولا يمكن تحديد المقصود."));
            help.push(format!("اكتب اسم التعداد قبله مثل تعدادك.{name}"));
        } else {
            // `ضع 2 في ع` / `ع += 1` on a name nobody defined: the line that defines it
            let declare = self.declaration_line(span, name);
            d = if assign || declare.is_some() {
                Diagnostic::error("X001", span, format!("لم تعرّف «{name}» قبل إسناد قيمة إليه."))
            } else {
                Diagnostic::error("X001", span, format!("الاسم «{name}» غير معرّف."))
            };
            // `print("x")`, `let x = 5`: the English word is the name itself, or starts its line
            let text = &self.sm.get(span.file).text;
            let english = if assign { None } else { crate::config::english_hint(name, text) }
                .or_else(|| crate::config::english_line_hint(text, span.start as usize));
            let has_english = english.is_some();
            help.extend(english);
            let stripped = name.strip_prefix("ال").filter(|r| !r.is_empty()).unwrap_or(name);
            let mut close = closest(name, &names);
            if close.is_empty() {
                let plain: Vec<String> = names.iter().map(|n| n.strip_prefix("ال").filter(|r| !r.is_empty()).unwrap_or(n).to_string()).collect();
                close = closest(stripped, &plain);
            }
            if let Some(c) = close.first().filter(|_| !has_english) {
                help.push(format!(
                    "هل تقصد {}؟",
                    close.iter().map(|c| format!("«{c}»")).collect::<Vec<_>>().join(" أو ")
                ));
                suggestion = self.fix_line(span, c);
            }
            // `وعمر` = «و» stuck to the next word
            let mut chars = name.chars();
            if chars.next() == Some('و') {
                let rest: String = chars.collect();
                if !rest.is_empty() && names.iter().any(|n| *n == rest) {
                    help.push(format!(
                        "افصل الحرف «{kw_and}» (AND) بمسافات عن الكلمة التي تليه، هكذا «{kw_and} {rest}».", kw_and = w!(kw.and)));
                    suggestion = self.fix_line(span, &format!("{} {rest}", w!(kw.and)));
                    promote = Some(format!("اكتب: {} {rest}", w!(kw.and)));
                }
            }
            // `لكل ي في مدى(ن)`: Nahj counts with `من ... إلى`
            if matches!(name, "مدى" | "range") {
                let (line, fix) = self.range_loop(span);
                // the bridge of `range` already says how to count; it stays as it is
                if !has_english {
                    help.clear();
                    help.push(format!("لا توجد دالة «{name}» في نهج. للعدّ اكتب: {fix}"));
                }
                suggestion = line.or(Some(fix.clone()));
                promote = Some(format!("اكتب: {fix}"));
            }
            if let Some(line) = closed_block_definition(text, span.start as usize, name) {
                help = vec![format!(
                    "عرف «{name}» في السطر {line} داخل كتلة مزاحة، وهو ينتهي بانتهائها. عرفه قبل الكتلة (مثلا: {name} = 0) ثم غير قيمته داخلها."
                )];
                suggestion = Some(format!("{name} = 0"));
                promote = Some(format!("اكتب: {name} = 0 قبل الكتلة التي في السطر {line}"));
            } else if let Some(fix) = self.return_word_fix(span, name) {
                help = vec![format!("قصدك «{}»؟ اكتب: {fix}", w!(kw.return))];
                promote = Some(format!("اكتب: {fix}"));
                suggestion = Some(fix);
            } else if name == "انتهى" && self.fix_line(span, name).as_deref() == Some(name) {
                // a word used to close a block
                help = vec!["لا تُغلق الكتلة بكلمة، بل تنتهي برجوع الإزاحة. احذف هذا السطر.".into()];
                suggestion = None;
            } else if let Some(line) = declare.filter(|_| !has_english) {
                help.push(format!("لتعريف متغير جديد اكتب: {line}"));
                promote = Some(format!("اكتب: {line}"));
                suggestion = Some(line);
            } else if assign && !has_english {
                help.push(format!("عرّف المتغير أولًا بـ«{kw}» هكذا {kw} {name} = ...", kw = w!(kw.let)));
            } else if help.is_empty() {
                help.push(concat!("ربما لم تعرّف الاسم أو أخطأت في كتابته. عرّفه بـ«", w!(kw.let), "» قبل استعماله.").into());
                // no name is close to it, so it is not a slip of spelling: it was never given a value before this line
                // (a call `foo(...)` wants a function, not a value, so it keeps the plain message)
                if !text[(span.end as usize).min(text.len())..].starts_with('(') {
                    promote = Some(format!("اكتب قبل هذا السطر: {} {name} = ...", w!(kw.let)));
                }
            }
        }
        if let Some(fix) = promote {
            d.message = format!("{}؛ {fix}", d.message.trim_end_matches('.'));
        }
        d = d.with_help(help.join(" "));
        if let Some(s) = suggestion {
            d = d.with_suggestion(s);
        }
        d
    }

    /// `لكل ي في مدى(ن)` at `span`: the whole line written with `من ... إلى` (when the line is such a loop), and the loop header
    /// the writer's names would make (`لكل ي من 1 إلى ن`).
    #[cold]
    fn range_loop(&self, span: Span) -> (Option<String>, String) {
        let generic = format!("{} ي {} 1 {} ن", w!(kw.for), w!(kw.from), w!(kw.to));
        let text = &self.sm.get(span.file).text;
        let at = (span.start as usize).min(text.len());
        let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let le = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let line = text[ls..le].trim();
        let Some(rest) = line.strip_prefix(concat!(w!(kw.for), " ")) else { return (None, generic) };
        let Some((var, rest)) = rest.split_once(' ') else { return (None, generic) };
        let Some(rest) = rest.trim_start().strip_prefix(w!(kw.in)).map(str::trim_start) else { return (None, generic) };
        let Some(open) = rest.find('(') else { return (None, generic) };
        let Some(inner) = rest[open + 1..].strip_suffix(')') else { return (None, generic) };
        let mut depth = 0i32;
        let mut parts: Vec<&str> = vec![];
        let mut from = 0;
        for (i, c) in inner.char_indices() {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                '،' | ',' if depth == 0 => {
                    parts.push(inner[from..i].trim());
                    from = i + c.len_utf8();
                }
                _ => {}
            }
        }
        parts.push(inner[from..].trim());
        let header = match parts.as_slice() {
            [n] if !n.is_empty() => format!("{} {var} {} 1 {} {n}", w!(kw.for), w!(kw.from), w!(kw.to)),
            [a, b] if !a.is_empty() && !b.is_empty() => format!("{} {var} {} {a} {} {b} - 1", w!(kw.for), w!(kw.from), w!(kw.to)),
            _ => return (None, generic),
        };
        (Some(header.clone()), header)
    }

    /// The line that defines `name` when the line at `span` writes a value into it (`ضع 2 في ع`, `ع = 2`, `ع += 1`):
    /// `ليكن ع = 2`, with the writer's own value.
    fn declaration_line(&self, span: Span, name: &str) -> Option<String> {
        let text = &self.sm.get(span.file).text;
        let at = (span.start as usize).min(text.len());
        let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let le = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let line = text.get(ls..le)?.trim();
        let let_ = w!(kw.let);
        let put = concat!(w!(fn.put), " ");
        if let Some(rest) = line.strip_prefix(put) {
            // `ضع VALUE في NAME`
            let value = rest.strip_suffix(name)?.trim_end().strip_suffix(w!(kw.in))?.trim();
            return (!value.is_empty() && !value.contains(name)).then(|| format!("{let_} {name} = {value}"));
        }
        let rest = line.strip_prefix(name)?.trim_start();
        if let Some(value) = rest.strip_prefix('=').filter(|v| !v.starts_with('=')) {
            let value = value.trim();
            return (!value.is_empty() && !value.contains(name)).then(|| format!("{let_} {name} = {value}"));
        }
        // `ع += 1`: the first value is up to the writer
        ["+=", "-=", "*=", "/=", "%="].iter().any(|op| rest.starts_with(op)).then(|| format!("{let_} {name} = 0"))
    }

    /// `ضع 5 في علامة طالب` where the place is not a plain variable and holds no list, dictionary or buffer (`ضع 5 في ع` on a
    /// plain variable is `ع = 5`, decision 12): the line that changes its value, with the writer's own names.
    #[cold]
    pub fn x008_put_plain(&self, span: Span) -> Diagnostic {
        let text = &self.sm.get(span.file).text;
        let at = (span.start as usize).min(text.len());
        let ls = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let le = text[at..].find('\n').map_or(text.len(), |i| at + i);
        let line = text.get(ls..le).map_or("", str::trim);
        let parts = line.strip_prefix(concat!(w!(fn.put), " ")).and_then(|r| r.rsplit_once(concat!(" ", w!(kw.in), " ")));
        // the fix is in the header line (the first line is the one that gets read)
        let (msg, help, fix) = match parts.filter(|(v, p)| !v.trim().is_empty() && !p.trim().is_empty() && !p.contains(concat!(" ", w!(kw.at), " "))) {
            Some((v, p)) => {
                let fix = format!("{} = {}", p.trim(), v.trim());
                (
                    format!("لتغيير قيمة «{}» اكتب: {fix} («{}» بلا «{}» تغيّر متغيرًا عاديًا فقط)", p.trim(), w!(fn.put), w!(kw.at)),
                    format!("«{}» بلا «{}» تغيّر متغيرًا عاديًا، و«{}» ليس متغيرًا عاديًا ولا قائمة ولا قاموسًا. لتغيير قيمته اكتب: {fix}. ولوضع قيمة في قائمة أو قاموس اكتب «{}».", w!(fn.put), w!(kw.at), p.trim(), w!(kw.at)),
                    Some(fix),
                )
            }
            None => (
                format!("لتغيير قيمة هذا المكان اكتب: مكان = قيمة («{}» بلا «{}» تغيّر متغيرًا عاديًا فقط)", w!(fn.put), w!(kw.at)),
                format!("«{}» بلا «{}» تغيّر متغيرًا عاديًا، وهذا المكان ليس متغيرًا عاديًا ولا قائمة ولا قاموسًا. لتغيير قيمته اكتب: مكان = قيمة. ولوضع قيمة في قائمة أو قاموس اكتب «{}».", w!(fn.put), w!(kw.at), w!(kw.at)),
                None,
            ),
        };
        let mut d = Diagnostic::error("X008", span, msg).with_help(help);
        if let Some(fix) = fix {
            d = d.with_suggestion(fix);
        }
        d
    }

    pub fn x001_type(&self, name: &str, span: Span) -> Diagnostic {
        Diagnostic::error("X001", span, format!("النوع «{name}» المكتوب في التعريف غير معرّف."))
            .with_help(concat!("الأنواع الجاهزة: ", w!(type.int), "، ", w!(type.float), "، ", w!(type.text), "، ", w!(type.bool), "، ", w!(type.list), "، ", w!(type.dict), "، ", w!(type.result), "، ", w!(type.option), "، ", w!(type.any), ". أو نوع عرّفته بـ«", w!(kw.type), "»."))
    }

    pub fn x002_binary(&self, op: BinOp, a: &Value, b: &Value, span: Span, ls: Span, rs: Span) -> Diagnostic {
        let (ta, tb) = (a.type_name(), b.type_name());
        let sym = op_sym(op);
        match op {
            BinOp::Add if matches!(a, Value::Str(_)) != matches!(b, Value::Str(_)) => {
                let (l, r) = (self.snip(ls), self.snip(rs));
                let (msg, help_fix, sugg);
                if matches!(a, Value::Str(_)) {
                    msg = format!("لا يمكنك جمع نص مع {tb}.");
                    let interp = if l.len() >= 2 && l.starts_with('"') && l.ends_with('"') && !l.contains('{') {
                        Some(format!("{}{{{}}}\"", &l[..l.len() - 1], r))
                    } else {
                        None
                    };
                    help_fix = match &interp {
                        Some(i) => format!("حوّل القيمة إلى نص بـ {l} + نص {r}، أو أدرجها في النص هكذا {i}"),
                        None => format!("حوّل القيمة إلى نص بـ {l} + نص {r}"),
                    };
                    sugg = interp.unwrap_or_else(|| format!("{l} + نص {r}"));
                } else {
                    msg = format!("لا يمكنك جمع {ta} مع نص.");
                    help_fix = format!("حوّل القيمة إلى نص بـ نص {l} + {r}");
                    sugg = format!("نص {l} + {r}");
                }
                let help = format!("تجمع «+» نصين أو عددين فقط. {help_fix}");
                let line = self.fix_line(span, &sugg);
                let msg = format!("{}؛ اكتب: {sugg}", msg.trim_end_matches('.'));
                let mut d = Diagnostic::error("X002", span, msg).with_help(help);
                if let Some(line) = line {
                    d = d.with_suggestion(line);
                }
                d
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::IntDiv | BinOp::Mod | BinOp::Pow
                if matches!(a, Value::Enum(e) if e.info.builtin) && self.wrapped_operation(span, ls, rs).is_some() =>
            {
                let (word, fix) = self.wrapped_operation(span, ls, rs).unwrap_or_default();
                let mut d = Diagnostic::error(
                    "X002",
                    span,
                    format!("لا يمكنك استعمال «{sym}» بين {ta} و{tb}: «{word}» تأخذ ما يليها مباشرة؛ اكتب: {fix}"),
                )
                .with_help(format!("«{word} ...» نفسها نتيجة، فلا تُجرى عليها العمليات الحسابية. ضع العملية كلها داخل أقواس بعد «{word}»."));
                if let Some(line) = self.fix_line(span, &fix) {
                    d = d.with_suggestion(line);
                }
                d
            }
            BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq if self.answer_beside_number(a, b, ls, rs).is_some() => {
                self.x002_answer(self.answer_beside_number(a, b, ls, rs).unwrap_or_default(), span)
            }
            BinOp::Lt | BinOp::LtEq | BinOp::Gt | BinOp::GtEq => Diagnostic::error(
                "X002",
                span,
                format!("لا يمكنك مقارنة {ta} مع {tb} بـ«{sym}»."),
            )
            .with_help("تقارن < و > عددين أو نصين أو قائمتين. حوّل القيمتين إلى النوع نفسه قبل المقارنة."),
            BinOp::In => Diagnostic::error("X002", span, format!("لا يمكنك فحص «{sym}» بين {ta} و{tb}."))
                .with_help(concat!("«س ", w!(kw.in), " ك» تتحقق من وجود س في قائمة أو نص أو قاموس (مفتاح).")),
            _ => {
                let mut d = Diagnostic::error("X002", span, format!("لا يمكنك استعمال «{sym}» بين {ta} و{tb}."));
                let numeric_only = !matches!(op, BinOp::Mul);
                d = d.with_help(if numeric_only || !(matches!(a, Value::Str(_)) || matches!(b, Value::Str(_))) {
                    concat!("تعمل العمليات الحسابية على الأعداد (صحيح وعشري). إن كان النص يحتوي على عدد، فحوّله بـ ", w!(fn.float), "(...) أو ", w!(fn.int), "(...).")
                } else {
                    "تضرب «*» عددين أو تكرر نصًا بعدد صحيح (مثلًا \"أ\" * ٣)."
                });
                d
            }
        }
    }

    /// `نجاح س // ص` is `(نجاح س) // ص`: the word that wraps (`نجاح`) and the line the writer meant, `نجاح (س // ص)`.
    #[cold]
    fn wrapped_operation(&self, span: Span, ls: Span, rs: Span) -> Option<(String, String)> {
        let (whole, left, right) = (self.snip(span), self.snip(ls), self.snip(rs));
        let (word, rest) = left.split_once(' ')?;
        let rest = rest.trim();
        let between = whole.strip_prefix(left.as_str())?.strip_suffix(right.as_str())?.trim();
        (!rest.is_empty() && !right.is_empty() && !between.is_empty() && fixes::plain_name(word)).then(|| (word.to_string(), format!("{word} ({rest} {between} {right})")))
    }

    /// A comparison of a text the user typed at `اسأل` with a number: (the answer, the number as shown).
    fn answer_beside_number(&self, a: &Value, b: &Value, ls: Span, rs: Span) -> Option<(String, String)> {
        let (text, number, at) = match (a, b) {
            (Value::Str(s), n @ (Value::Int(_) | Value::Big(_) | Value::Float(_))) => (s, n, ls),
            (n @ (Value::Int(_) | Value::Big(_) | Value::Float(_)), Value::Str(s)) => (s, n, rs),
            _ => return None,
        };
        // a text written in the program is not an answer, even when an answer had the same letters
        (self.is_answer(text) && !self.snip(at).starts_with('"')).then(|| (text.to_string(), display(number)))
    }

    fn x002_answer(&self, (answer, number): (String, String), span: Span) -> Diagnostic {
        let shown: String = if answer.chars().count() > 40 { answer.chars().take(40).chain(['…']).collect() } else { answer.clone() };
        let (what, fix) = if answer.trim().is_empty() {
            ("الجواب فارغ".to_string(), "أعد التشغيل واكتب عددًا.")
        } else if crate::stdlib::extra_leading_zero(&answer) {
            (format!("الجواب «{shown}» نص لأنه يبدأ بصفر"), "أعد التشغيل واكتب العدد دون الصفر في أوله.")
        } else {
            (format!("الجواب «{shown}» ليس عددًا"), "أعد التشغيل واكتب عددًا مثل 20.")
        };
        Diagnostic::error("X002", span, format!("{what}، فلا يمكن مقارنته بـ{number}."))
            .with_help(format!("{fix} ولتكرار السؤال حتى إدخال عدد، اكتب «{fn_ask_number}» بدل «{fn_ask}».", fn_ask_number = w!(fn.ask_number), fn_ask = w!(fn.ask)))
    }

    pub fn x002_unary(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("لا يمكنك وضع إشارة السالب قبل قيمة نوعها {}.", v.type_name()))
            .with_help("تُستعمل إشارة السالب مع الأعداد فقط.")
    }

    pub fn x002_key(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("المفتاح «{}» من نوع {}، ولا يصلح للقاموس.", short(v), v.type_name()))
            .with_help("يجب أن تكون مفاتيح القاموس من نوع صحيح أو نص أو منطقي.")
    }

    pub fn x002_index_target(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("لا يمكن استعمال [ ] مع قيمة نوعها {}.", v.type_name()))
            .with_help(concat!("استعمل «", w!(fn.item), "» لقراءة عنصر من قائمة أو نص، و«", w!(fn.value), "» لقراءة قيمة من قاموس."))
    }

    pub fn x002_index_kind(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("موقع العنصر يجب أن يكون عددًا صحيحًا، وهو هنا {}.", v.type_name()))
            .with_help(concat!("حوّل العدد إلى صحيح بكلمة «", w!(fn.int), "»، وتذكر أن المواقع تبدأ من 1."))
    }

    pub fn x002_str_assign(&self, span: Span) -> Diagnostic {
        Diagnostic::error("X002", span, "لا يمكنك تغيير حروف النص فرادى.")
            .with_help(concat!("النصوص ثابتة. أنشئ نصًا جديدًا باستعمال ", w!(fn.replace), "(...) أو الدمج بـ +."))
    }

    pub fn x002_iterate(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("لا يمكنك المرور بـ«{kw_for}» على قيمة نوعها {}.", v.type_name(), kw_for = w!(kw.for)))
            .with_help(concat!("«", w!(kw.for), "» تمرّ على قائمة أو نص أو قاموس أو مدى(...)."))
    }

    pub fn x002_range(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("هذه الكلمة تحتاج أعدادًا صحيحة، لكن القيمة هنا من نوع {}.", v.type_name()))
            .with_help(concat!("حوّل العدد العشري إلى صحيح بكلمة «", w!(fn.int), "» قبل استعماله."))
    }

    pub fn x002_try(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("تعمل «{kw_try}» على نتيجة أو خيار، والقيمة هنا {}.", v.type_name(), kw_try = w!(kw.try)))
            .with_help(concat!("«", w!(kw.try), "» تعمل على ما يمكن أن يفشل، مثل ", w!(kw.try), " ", w!(lib.files.read), " \"ملف.txt\""))
    }

    pub fn x003(&self, span: Span) -> Diagnostic {
        let snippet = self.snip(span);
        // the divisor as the writer wrote it: what follows the last division sign outside brackets
        let word = concat!(" ", w!(ctx.div), " ");
        let ops = ["//", "/", "%", word];
        let divisor = fixes::last_top_level(&snippet, &ops).map(|(at, op)| snippet[at + op.len()..].trim().to_string()).filter(|d| !d.is_empty());
        let guard = |d: &str| format!("{} {} != 0", w!(kw.if), fixes::unparen(d));
        let literal_zero = |d: &str| fixes::replace_number(d, 0, "1").is_some() && fixes::unparen(d).chars().all(|c| matches!(c, '0' | '٠' | '۰'));
        let (msg, help) = match divisor.as_deref() {
            Some(d) if literal_zero(d) => (
                format!("لا يمكنك القسمة على صفر: المقسوم عليه في «{snippet}» هو 0 نفسه؛ اكتب عددًا غير صفر مكان 0"),
                concat!("المقسوم عليه صفر. افحصه قبل القسمة هكذا ", w!(kw.if), " ب != 0 ", w!(kw.then_say), " أ / ب").to_string(),
            ),
            Some(d) => (
                format!("لا يمكنك القسمة على صفر: «{}» يساوي 0 هنا؛ اكتب قبل القسمة: {}", fixes::unparen(d), guard(d)),
                concat!("المقسوم عليه صفر. افحصه قبل القسمة هكذا ", w!(kw.if), " ب != 0 ", w!(kw.then_say), " أ / ب").to_string(),
            ),
            None => ("لا يمكنك القسمة على صفر.".to_string(), concat!("المقسوم عليه صفر. افحصه قبل القسمة هكذا ", w!(kw.if), " ب != 0 ", w!(kw.then_say), " أ / ب").to_string()),
        };
        Diagnostic::error("X003", span, msg).with_help(help)
    }

    pub fn x004(&self, span: Span) -> Diagnostic {
        overflow_diag(span)
    }

    /// `جزء من س من أ إلى ب` with a range that does not fit the sequence of `len` items: the message says what is wrong in the
    /// first line, with the ready fix (the writer's own line with the numbers put right when they are written as numbers).
    pub fn x005_slice(&self, span: Span, lo: i64, hi: i64, len: usize, what: &str) -> Diagnostic {
        let n = len as i64;
        let head = format!("المدى {} {} {} {} خارج حدود {what} (عدد العناصر {})", w!(kw.from), fmt_int(lo), w!(kw.to), fmt_int(hi), fmt_int(n));
        // the range to write instead: both ends inside 1..=len, in order (an end before the start was written the wrong way round)
        let swapped = lo > hi + 1 && lo >= 1 && hi >= 0;
        let (a, b) = if swapped { (hi.max(1), lo) } else { (lo, hi) };
        let (a, b) = (a.clamp(1, n + 1), b.clamp(0, n));
        let (a, b) = if b < a - 1 { (a.min(b + 1), b) } else { (a, b) };
        let snippet = self.snip(span);
        let sp = format!(" {} ", w!(kw.from));
        let to = format!(" {} ", w!(kw.to));
        // `جزء من س` / `من أ` / `ب` of the writer's line
        let parts = fixes::last_top_level(&snippet, &[to.as_str()]).and_then(|(at, _)| {
            let (left, end) = (&snippet[..at], snippet[at + to.len()..].trim());
            fixes::last_top_level(left, &[sp.as_str()]).map(|(k, _)| (left[..k].trim().to_string(), left[k + sp.len()..].trim().to_string(), end.to_string()))
        });
        let mut fix = snippet.clone();
        let mut done = !swapped;
        for (old, new) in [(lo, a), (hi, b)].into_iter().filter(|_| !swapped) {
            if old != new {
                match fixes::replace_number(&fix, old.unsigned_abs(), &fmt_int(new)).filter(|_| old >= 0) {
                    Some(f) => fix = f,
                    None => done = false,
                }
            }
        }
        if !done || !snippet.starts_with(w!(fn.slice)) {
            fix = match (&parts, swapped) {
                (Some((head, start, end)), true) => format!("{head}{sp}{end}{to}{start}"),
                (Some((head, _, _)), false) => format!("{head}{sp}{}{to}{}", fmt_int(a), fmt_int(b)),
                (None, _) => format!("{} {} س {} {} {} {}", w!(fn.slice), w!(kw.from), w!(kw.from), fmt_int(a), w!(kw.to), fmt_int(b)),
            };
        }
        let (why, help) = if len == 0 {
            (format!("{what} فارغة، فلا مواقع فيها؛ المدى الفارغ هو من 1 إلى 0"), format!("لا مواقع في {what} لعدم وجود عناصر. افحص عدد عناصرها قبل أن تقطع منها."))
        } else if lo < 0 || hi < 0 {
            ("لا عدّ من الآخر بالسالب".to_string(), format!("لا عدّ من الآخر بالسالب، فالمواقع من 1 إلى {}.", fmt_int(n)))
        } else if lo == 0 {
            ("القوائم تبدأ من 1".to_string(), format!("العد بنهج من 1، والمدى شامل الطرفين: من 1 إلى {}.", fmt_int(n)))
        } else if lo > hi + 1 {
            ("بداية المدى بعد نهايته".to_string(), "اكتب البداية أولًا ثم النهاية، والمدى شامل الطرفين.".to_string())
        } else {
            (format!("آخر موقع هو {}", fmt_int(n)), format!("تبدأ المواقع من 1، وآخر موقع صالح هو {}.", fmt_int(n)))
        };
        let mut d = Diagnostic::error("X005", span, format!("{head}: {why}؛ اكتب: {fix}")).with_help(help);
        if let Some(line) = self.fix_line(span, &fix) {
            d = d.with_suggestion(line);
        }
        d
    }

    pub fn x005(&self, span: Span, i: i64, len: usize, what: &str) -> Diagnostic {
        let head = format!("الموقع {} خارج حدود {what} (عدد العناصر {})", fmt_int(i), fmt_int(len as i64));
        let found = self.indexed_name_found(span);
        let (name, brackets) = found.clone().unwrap_or_else(|| ("س".into(), self.snip(span).contains('[')));
        let last = if brackets { format!("{name}[{} {name}]", w!(fn.len)) } else { format!("{} ({} {name}) {} {name}", w!(fn.item), w!(fn.len), w!(kw.from)) };
        let snippet = self.snip(span);
        // the writer's own expression with the position put right, when it is written as a number
        let literal = |to: u64| fixes::replace_number(&snippet, i.unsigned_abs(), &fmt_int(to as i64));
        // a whole new reading is only offered where the span IS the reading (`عنصر ي من ق`, `ق[ي]`), not a statement around it
        let reading = snippet.starts_with(w!(fn.item)) || (brackets && found.is_some());
        let (msg, help, fix) = if len == 0 {
            let guard = found.as_ref().map(|_| format!("{} ({} {name}) > 0", w!(kw.if), w!(fn.len)));
            (
                format!("{head}: {what} فارغة، فلا موقع فيها{}", guard.map_or(String::new(), |g| format!("؛ اكتب قبل القراءة: {g}"))),
                format!("لا مواقع في {what} لعدم وجود عناصر. افحص عدد عناصرها قبل أن تقرأ منها."),
                None,
            )
        } else if i == 0 {
            // the decision on counting (نهج 0.2): from 1, no position 0, no wrap-around from the end
            let fix = literal(1).or_else(|| reading.then(|| if brackets { format!("{name}[1]") } else { format!("{} 1 {} {name}", w!(fn.item), w!(kw.from)) }));
            let tail = fix.as_ref().map_or(String::new(), |f| format!("؛ اكتب: {f}"));
            let first_d = if brackets { format!("{name}[1]") } else { format!("{} 1 {} {name}", w!(fn.item), w!(kw.from)) };
            let help = format!("العد بنهج من 1: الأول {first_d}، والآخر {last}.");
            (format!("{head}: القوائم تبدأ من 1{tail}"), help, fix)
        } else if i < 0 {
            let k = i.unsigned_abs();
            let at = if k == 1 { format!("{} {name}", w!(fn.len)) } else { format!("{} {name} - {}", w!(fn.len), fmt_int(k as i64 - 1)) };
            let fix = reading.then(|| if brackets { format!("{name}[{at}]") } else { format!("{} ({at}) {} {name}", w!(fn.item), w!(kw.from)) });
            let tail = fix.as_ref().map_or(String::new(), |f| format!("؛ اكتب: {f}"));
            (format!("{head}: لا عدّ من الآخر بالسالب{tail}"), format!("لا عدّ من الآخر بالسالب، فالمواقع من 1 إلى عدد العناصر. للآخر اكتب {last}."), fix)
        } else {
            let fix = literal(len as u64).or_else(|| reading.then(|| last.clone()));
            let tail = match &fix {
                Some(f) => format!("آخر موقع هو {}؛ اكتب: {f}", fmt_int(len as i64)),
                None => format!("المواقع من 1 إلى {}", fmt_int(len as i64)),
            };
            (format!("{head}: {tail}"), format!("تبدأ المواقع من {}، وآخر موقع صالح هو {}.", fmt_int(1), fmt_int(len as i64)), fix)
        };
        let mut d = Diagnostic::error("X005", span, msg).with_help(help);
        if let Some(line) = fix.and_then(|f| self.fix_line(span, &f)) {
            d = d.with_suggestion(line);
        }
        d
    }

    /// The name of the list in the expression at `span` (`س[ي]`, `عنصر ي من س`) and whether it is written with brackets;
    /// `None` when the text does not say.
    fn indexed_name_found(&self, span: Span) -> Option<(String, bool)> {
        let text = &self.sm.get(span.file).text;
        let t = text.get(span.start as usize..span.end as usize)?;
        let ident = |n: &str| !n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_');
        if let Some(i) = t.find('[') {
            let head = &t[..i];
            if ident(head) {
                return Some((head.to_string(), true));
            }
        }
        if let Some(i) = t.rfind(concat!(" ", w!(kw.from), " ")) {
            let tail = t[i..].trim_start_matches(' ').trim_start_matches(w!(kw.from)).trim();
            if ident(tail) {
                return Some((tail.to_string(), false));
            }
        }
        None
    }

    pub fn x006(&self, span: Span, key: &Value) -> Diagnostic {
        let generic = concat!("تحقّق من وجود المفتاح أولًا هكذا ", w!(fn.contains), " ق ", w!(kw.on), " م");
        let head = format!("لا يوجد مفتاح {} في القاموس", short(key));
        let snippet = self.snip(span);
        // the key as the writer wrote it: between the word and the last «من» (`قيمة "ب" من د`), or inside the brackets (`د["ب"]`)
        let written = snippet
            .strip_prefix(concat!(w!(fn.value), " "))
            .or_else(|| snippet.strip_prefix(concat!(w!(fn.remove), " ")))
            .and_then(|r| r.rfind(concat!(" ", w!(kw.from), " ")).map(|i| r[..i].trim().to_string()))
            .or_else(|| snippet.split_once('[').and_then(|(_, r)| r.strip_suffix(']')).map(|k| k.trim().to_string()))
            .filter(|k| !k.is_empty());
        match (self.indexed_name_found(span), written) {
            (Some((name, _)), Some(k)) => {
                let guard = format!("{} {} {name} {} {k}", w!(kw.if), w!(fn.contains), w!(kw.on));
                Diagnostic::error("X006", span, format!("{head}؛ اكتب قبل هذا السطر: {guard}"))
                    .with_help(format!("«{name}» ليس فيه المفتاح {k}. تحقّق من وجوده أولًا ثم اقرأ قيمته، أو أضفه إلى القاموس قبل القراءة."))
            }
            _ => Diagnostic::error("X006", span, head).with_help(generic),
        }
    }

    pub fn x007(&self, span: Span, name: &str) -> Diagnostic {
        Diagnostic::error("X007", span, format!("لا يمكنك تغيير «{name}» لأنها ثابتة."))
            .with_help(format!("«{kw_const}» لا تتغيّر بعد التعريف. لتغييرها عرّفها بـ«{kw_let}» بدل «{kw_const}» هكذا {kw_let} {name} = ...", kw_const = w!(kw.const), kw_let = w!(kw.let)))
    }

    pub fn x007_outer(&self, name: &str, span: Span) -> Diagnostic {
        Diagnostic::error("X007", span, format!("لا يمكن تغيير «{name}» داخل الدالة لأنه معرّف خارجها."))
            .with_help(format!(
                "تستعمل الدالة نسخًا من القيم. أرجع القيمة الجديدة بـ«{kw_return}» وخزّنها خارج الدالة، أو اكتب الدالة بـ«{kw_modify}» لتعديل المتغير الذي تمرّره إليها ({name}).", kw_return = w!(kw.return), kw_modify = w!(kw.modify)))
    }

    pub fn x007_target(&self, span: Span) -> Diagnostic {
        Diagnostic::error("X007", span, "لا يمكنك وضع قيمة في هذا المكان.")
            .with_help("اكتب في الجهة اليسرى اسم متغير، أو حقلًا مثل «علامة الطالب»، أو عنصرًا مثل ق[1].")
    }

    pub fn x008_msg(&self, span: Span, msg: &str, help: &str) -> Diagnostic {
        Diagnostic::error("X008", span, msg).with_help(help)
    }

    pub fn x008_count(&self, span: Span, fname: &str, params: Vec<&str>, _given: usize) -> Diagnostic {
        let n = params.len();
        let (msg, help) = if n == 0 {
            // a function without parameters is called with empty brackets
            let fix = format!("{fname}()");
            (format!("مرّرت وسائط زائدة إلى «{fname}»، وهي تقبل {} فقط؛ اكتب: {fix}", fmt_int(n as i64)), "لا تقبل هذه الدالة وسائط. اكتبها بأقواس فارغة.".to_string())
        } else {
            (
                format!("مرّرت وسائط زائدة إلى «{fname}»، وهي تقبل {} فقط: {}", fmt_int(n as i64), params.join("، ")),
                format!("الوسائط المطلوبة: {}", params.join("، ")),
            )
        };
        let mut d = Diagnostic::error("X008", span, msg).with_help(help);
        if n == 0 {
            if let Some(line) = self.fix_line(span, &format!("{fname}()")) {
                d = d.with_suggestion(line);
            }
        }
        d
    }

    pub fn x008_prep(&self, span: Span, fname: &str, prep: &str, preps: Vec<&str>) -> Diagnostic {
        let help = if preps.is_empty() {
            "لا تقبل هذه الدالة سوى القيمة الأولى دون حرف جر.".to_string()
        } else {
            format!("حروف الجر المقبولة: {}.", preps.join("، "))
        };
        // without the clause when the function takes no preposition; with the one it takes in its place when it takes one
        let fixed = if preps.is_empty() {
            self.line_with_clause(span, None)
        } else if preps.len() == 1 && preps[0] != prep {
            self.line_with_clause(span, Some(preps[0]))
        } else {
            None
        };
        let msg = match (&fixed, preps.as_slice()) {
            (Some(line), _) => format!("«{fname}» لا تقبل «{prep}»؛ اكتب: {line}"),
            (None, []) => format!("«{fname}» لا تقبل «{prep}»."),
            (None, _) if preps.contains(&prep) => format!("«{fname}» لا تقبل «{prep}» أكثر من مرة؛ اكتب «{prep}» مرة واحدة فقط."),
            (None, _) => format!("«{fname}» لا تقبل «{prep}»؛ المقبول: {}", preps.join("، ")),
        };
        let mut d = Diagnostic::error("X008", span, msg).with_help(help);
        if let Some(line) = fixed {
            d = d.with_suggestion(line);
        }
        d
    }

    pub fn x008_unknown_named(&self, span: Span, fname: &str, name: &str, params: Vec<&str>) -> Diagnostic {
        let cands: Vec<String> = params.iter().map(|s| s.to_string()).collect();
        let mut help = format!("الأسماء الموجودة: {}.", if params.is_empty() { "لا توجد".to_string() } else { params.join("، ") });
        if let Some(c) = closest(name, &cands).first() {
            help = format!("هل تقصد «{c}»؟ {help}");
        }
        Diagnostic::error("X008", span, format!("«{fname}» لا تحتوي على اسم «{name}».")).with_help(help)
    }

    pub fn x008_missing(&self, span: Span, fname: &str, pname: &str, params: Vec<&str>) -> Diagnostic {
        let mut help = format!("مرّر قيمة أو عيّن قيمة افتراضية في التعريف ({pname} = ...). القيم المطلوبة: {}", params.join("، "));
        if pname.starts_with(w!(kw.with)) {
            let line = self.line_of(span);
            if self.comma_among_items(line) {
                help.push_str(&format!(
                    " داخل «{say}» تفصل الفاصلة بين ما يُطبع. لتمرير أكثر من وسيط إلى «{fname}» ضع الوسطاء بين قوسين: {fname}(أ، ب)",
                    say = w!(kw.say)
                ));
            } else if line.contains(&format!("{fname} (")) && line.contains(&format!(" {} ", w!(kw.with))) {
                help.push_str(&format!(
                    " ما بين القوسين بعد المسافة وسيط واحد. لتمرير وسيطين اكتب «{fname}(أ، ب)» أو «{fname} أ {with} ب» بلا قوسين.",
                    with = w!(kw.with)
                ));
            }
        }
        let call = self.snip(span);
        let fix = call.starts_with(fname).then(|| format!("{call} {pname}"));
        let msg = match &fix {
            Some(f) => format!("الوسيط «{pname}» مفقود عند استدعاء «{fname}»؛ اكتب: {f} (وضع قيمته مكان الاسم)"),
            None => format!("الوسيط «{pname}» مفقود عند استدعاء «{fname}»."),
        };
        let mut d = Diagnostic::error("X008", span, msg).with_help(help);
        if let Some(line) = fix.and_then(|f| self.fix_line(span, &f)) {
            d = d.with_suggestion(line);
        }
        d
    }

    /// The source line that holds the start of `span`.
    fn line_of(&self, span: Span) -> &str {
        let text = &self.sm.get(span.file).text;
        let Some(before) = text.get(..span.start as usize) else { return "" };
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        text[start..].lines().next().unwrap_or("").trim_start()
    }

    /// Is this a `قل` line that has a comma? There the comma separates the printed items, not the arguments of a call.
    #[cold]
    fn comma_among_items(&self, line: &str) -> bool {
        let first = line.split_whitespace().next().unwrap_or("");
        matches!(crate::config::keyword(&crate::lexer::normalize_ident(first)), Some(crate::config::Kw::Say)) && line.contains(['،', ','])
    }

    pub fn x008_variant(&self, span: Span, info: &EnumInfo, idx: usize, given: usize) -> Diagnostic {
        let v = &info.variants[idx];
        Diagnostic::error(
            "X008",
            span,
            format!("تتطلب الحالة «{}» {} من القيم، وقد مرّرت {}.", v.name, fmt_int(v.fields.len() as i64), fmt_int(given as i64)),
        )
        .with_help("اكتب عدد القيم الوارد في تعريف الحالة، دون أسماء.")
    }

    pub fn x009(&self, span: Span, v: &Value) -> Diagnostic {
        let src = self.snip(span);
        // `إذا ح في "aeiou"`: «في» after a value is a preposition of a call, and membership is written `ضمن`
        if let Some(line) = self.membership_line(span) {
            return Diagnostic::error("X009", span, format!("لا يمكنك استدعاء «{src}» كدالة (نوعها {}).", v.type_name()))
                .with_help(format!("«{}» ليست للعضوية في نهج. للعضوية اكتب: {line}", w!(kw.in)))
                .with_suggestion(line);
        }
        // `اطبع اسم "زوجي"`: two things to print are joined by «و»; the name is a variable, not a function
        if fixes::plain_name(&src) {
            let line = self.line_of(span);
            let first = line.split_whitespace().next().unwrap_or("");
            let after = line.get(first.len()..).unwrap_or("").trim_start();
            let prints = matches!(crate::config::keyword(&crate::lexer::normalize_ident(first)), Some(crate::config::Kw::Say));
            let rest = after.strip_prefix(src.as_str()).filter(|r| r.starts_with(' ') && !r.trim().is_empty());
            if let (true, Some(_), Some(fixed)) = (prints, rest, self.fix_line(span, &format!("{src} {}", w!(kw.and)))) {
                return Diagnostic::error("X009", span, format!("لا يمكنك استدعاء «{src}» كدالة (نوعها {})؛ لطباعة قيمتين افصل بينهما بـ«{}»: اكتب: {fixed}", v.type_name(), w!(kw.and)))
                    .with_help(format!("«{src}» متغير وليس دالة، والقيمة بعده تُطبع معه. اكتب «{}» بين القيمتين.", w!(kw.and)))
                    .with_suggestion(fixed);
            }
        }
        Diagnostic::error("X009", span, format!("لا يمكنك استدعاء «{src}» كدالة (نوعها {}).", v.type_name()))
            .with_help(
                self.paren_arguments(span, &src)
                    .or_else(|| self.step_word_taken(span, &src))
                    .unwrap_or_else(|| "تستدعي الأقواس () الدوال فقط. تحقّق من الاسم ومن عدم وجود أقواس زائدة.".to_string()),
            )
    }

    /// The line at `span` with the `في` stuck after the value there (`إذا ح في ق`) written `ضمن` (`إذا ح ضمن ق`).
    #[cold]
    fn membership_line(&self, span: Span) -> Option<String> {
        let text = &self.sm.get(span.file).text;
        let (s, e) = (span.start as usize, span.end as usize);
        let ls = text.get(..s)?.rfind('\n').map_or(0, |i| i + 1);
        let le = text.get(e..)?.find('\n').map_or(text.len(), |i| e + i);
        let after = text.get(e..le)?;
        let rest = after.trim_start().strip_prefix(w!(kw.in))?;
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let line = format!("{} {}{rest}", text.get(ls..e)?, w!(kw.within));
        Some(line.trim().to_string())
    }

    /// `ناند (أ مع ب)` is `ناند` of the call `أ مع ب` (as `مطلق (جمع 1 مع 2)` must stay): when `أ` turns out not to be a
    /// function, say how the two arguments of the outer name are written.
    #[cold]
    fn paren_arguments(&self, span: Span, name: &str) -> Option<String> {
        let text = &self.sm.get(span.file).text;
        let before = text.get(..span.start as usize)?.trim_end().strip_suffix('(')?.trim_end();
        let in_name = |c: char| c.is_alphanumeric() || c == '_' || crate::lexer::is_ignorable_in_ident(c);
        let outer = &before[before.trim_end_matches(in_name).len()..];
        if outer.is_empty() || crate::config::keyword(&crate::lexer::normalize_ident(outer)).is_some() {
            return None;
        }
        let rest = text.get(span.end as usize..)?.lines().next()?.trim_start();
        let (second, _) = rest.strip_prefix(w!(kw.with))?.strip_prefix(' ')?.split_once(')')?;
        let second = second.trim();
        Some(format!(
            "قُرئ ما بين القوسين استدعاءً لـ«{name}». اكتب «{outer}({name}، {second})» أو «{outer} {name} {with} {second}» بلا قوسين.",
            with = w!(kw.with)
        ))
    }

    /// `زد ع 1` in a program that uses `زد` as a name of its own is a call of that name, not the step: say so.
    #[cold]
    fn step_word_taken(&self, span: Span, target: &str) -> Option<String> {
        let before = self.sm.get(span.file).text.get(..span.start as usize)?;
        let word = before.rsplit('\n').next()?.trim();
        let k = crate::parser::step_words().iter().position(|(w, _)| *w == crate::lexer::normalize_ident(word))?;
        let sym = ["+=", "-=", "*=", "/="][k];
        Some(format!("«{word}» اسم في برنامجك، ففُسّر السطر على أنه استدعاء للاسم. اكتب «{target} {sym} ...»، أو غيّر الاسم «{word}»."))
    }

    pub fn x010_field(&self, span: Span, obj: &Value, name: &Ident) -> Diagnostic {
        let n = &name.name;
        let mut cands: Vec<String> = Vec::new();
        if let Value::Struct(sv) = obj {
            cands.extend(sv.ty.fields.iter().map(|f| f.name.clone()));
            cands.extend(sv.ty.methods.keys().cloned());
        } else if let Value::Enum(ev) = obj {
            cands.extend(ev.info.variants[ev.idx].fields.iter().map(|f| f.name.clone()));
        }
        let t = obj.type_name();
        let mut help = String::new();
        if let Some(c) = closest(n, &cands).first() {
            help.push_str(&format!("هل تقصد «{c}»؟ "));
        }
        if !cands.is_empty() {
            crate::small_sort::sort_small(&mut cands, |a, b| a.cmp(b));
            help.push_str(&format!("الموجود في «{t}»: {}.", cands.join("، ")));
        } else {
            help.push_str("لا حقول أو دوال لهذه القيمة.");
        }
        Diagnostic::error("X010", span, format!("لا يوجد في «{t}» حقل أو دالة باسم «{n}»."))
            .with_help(help)
    }

    pub fn x010_module(&self, span: Span, m: &ModuleVal, name: &Ident) -> Diagnostic {
        let mut cands: Vec<String> = m.members.keys().cloned().collect();
        crate::small_sort::sort_small(&mut cands, |a, b| a.cmp(b));
        let mut help = String::new();
        if let Some(c) = closest(&name.name, &cands).first() {
            help.push_str(&format!("هل تقصد «{c}»؟ "));
        }
        help.push_str(&format!("الموجود في الوحدة: {}.", cands.join("، ")));
        Diagnostic::error("X010", span, format!("الوحدة «{}» لا تحتوي على «{}».", m.name, name.name)).with_help(help)
    }

    pub fn x010_variant(&self, span: Span, info: &EnumInfo, name: &Ident) -> Diagnostic {
        let cands: Vec<String> = info.variants.iter().map(|v| v.name.clone()).collect();
        let mut help = String::new();
        if let Some(c) = closest(&name.name, &cands).first() {
            help.push_str(&format!("هل تقصد «{c}»؟ "));
        }
        help.push_str(&format!("الحالات الموجودة: {}.", cands.join("، ")));
        Diagnostic::error("X010", span, format!("التعداد «{}» لا يحتوي على حالة باسم «{}».", info.name, name.name)).with_help(help)
    }

    pub fn x011(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X011", span, format!("لا توجد حالة في «طابق» تطابق القيمة {}.", short(v)))
            .with_help("أضف حالة أخيرة «غير_ذلك:» لتطابق أي قيمة أخرى.")
    }

    pub fn x012(&self, span: Span, v: &Value) -> Diagnostic {
        let msg = match v {
            Value::Enum(e) if e.info.name == RESULT_TYPE && !e.payload.is_empty() => {
                format!("توقّف البرنامج بسبب فشل العملية: {}", display(&e.payload[0]))
            }
            _ => concat!("توقّف البرنامج لأن القيمة كانت ", w!(kw.no), " ", w!(ctx.nothing), " (أي لا توجد قيمة).").to_string(),
        };
        Diagnostic::error("X012", span, msg).with_help(
            concat!("«", w!(kw.try), "» خارج الدوال توقف البرنامج عند الفشل. للتعامل معه استعمل «", w!(kw.match), "»، أو «", w!(kw.at), " ", w!(ctx.failure), "» لقيمة بديلة، أو ضع الشفرة داخل دالة لكي تمرّر «", w!(kw.try), "» الفشل إلى المستدعي."),
        )
    }

    pub fn x013(&self, span: Span, what: &str, v: &Value, ty: &TypeExpr) -> Diagnostic {
        let want = type_to_string(ty);
        let mut d = Diagnostic::error(
            "X013",
            span,
            format!("{what}: القيمة {} من نوع «{}» لكن المطلوب نوع «{want}».", short(v), v.type_name()),
        );
        let hint = match (v, ty.name.name.as_str()) {
            (Value::Int(_) | Value::Big(_) | Value::Float(_), w!(type.text)) => concat!("حوّل العدد إلى نص بـ ", w!(fn.text), "(...)."),
            (Value::Str(_), w!(type.int)) => concat!("حوّل النص إلى عدد بـ ", w!(fn.int), "(...)؟ (تعيد نتيجة)."),
            (Value::Str(_), w!(type.float)) => concat!("حوّل النص إلى عدد بـ ", w!(fn.float), "(...)؟ (تعيد نتيجة)."),
            (Value::Float(_), w!(type.int)) => concat!("حوّل العشري بـ ", w!(fn.int), "(...) (يحذف الجزء الكسري) أو ", w!(fn.round), "(...)."),
            _ => "غيّر القيمة لتناسب النوع، أو عدّل النوع المكتوب.",
        };
        d = d.with_help(hint);
        d
    }

    pub fn x014(&self, span: Span, name: &str, method: Option<&str>, is_recv: bool) -> Diagnostic {
        if is_recv {
            return Diagnostic::error("X014", span, format!("لا يمكنك تغيير «{name}» داخل دالة عادية."))
                .with_help(concat!("الدالة العادية (", w!(kw.define), ") لا تغيّر القيمة التي تتلقّاها. اكتبها بـ«", w!(kw.modify), "» بدل «", w!(kw.define), "» لتتمكّن من تغيير حقولها."));
        }
        let msg = match method {
            Some(m) => format!("تغيّر «{m}» قيمة «{name}»، لكن «{name}» ثابتة."),
            None => format!("لا يمكنك تغيير جزء من «{name}» لأنها ثابتة."),
        };
        Diagnostic::error("X014", span, msg)
            .with_help(format!("عرّف «{name}» بـ«{kw_let}» بدل «{kw_const}»: {kw_let} {name} = ...", kw_let = w!(kw.let), kw_const = w!(kw.const)))
    }

    pub fn x014_not_place(&self, span: Span, fname: &str) -> Diagnostic {
        if fname.is_empty() {
            return Diagnostic::error("X014", span, concat!("لا يمكنك تعديل عنصر داخل عنصر مباشرةً: خذ الصف، وعدّله، ثم أعده بـ«", w!(fn.put), "»."))
                .with_help(concat!("مثلًا: ", w!(kw.let), " صف = ", w!(fn.item), " 2 ", w!(kw.from), " ج، ثم ", w!(fn.put), " 30 ", w!(kw.in), " صف ", w!(kw.at), " 1، ثم ", w!(fn.put), " صف ", w!(kw.in), " ج ", w!(kw.at), " 2"));
        }
        Diagnostic::error("X014", span, format!("تعدّل «{fname}» القيمة، لذا مرّر اسم متغير بدلًا من قيمة جاهزة."))
            .with_help(concat!("خزّن القيمة في متغير أولًا هكذا ", w!(kw.let), " س = ... ثم استدعِ الدالة مع س."))
    }

    pub fn x015(&self, span: Span) -> Diagnostic {
        Diagnostic::error(
            "X015",
            span,
            format!("تجاوزت الدالة حد الاستدعاء الذاتي ({} مرة)، فتوقّف البرنامج.", fmt_int(MAX_DEPTH as i64)),
        )
        .with_help(concat!("قد لا يكون للتكرار شرط توقّف. تحقّق من وجود حالة توقفه (مثل ", w!(kw.if), " ن == ٠: ", w!(kw.return), " ١) ومن أن كل استدعاء يقرّبه منها."))
    }

    pub fn x016(&self, span: Span) -> Diagnostic {
        Diagnostic::error("X016", span, "انتهى الإدخال قبل ورود جواب.")
            .with_help("طرح البرنامج سؤالًا ولم يتلقَّ جوابًا. شغّله وأدخل الجواب، أو جهّز ملف إدخال.")
    }

    pub fn x017(&self, span: Span, name: &str, looked: &str) -> Diagnostic {
        let libs = crate::pylib::registry().modules.iter().map(|m| m.main_name().to_string()).collect::<Vec<_>>().join("، ");
        // the web core has no files and no packs: say that instead of where to put one
        #[cfg(all(target_arch = "wasm32", not(feature = "packs")))]
        let help = {
            let _ = (name, looked);
            format!(
                "الوحدات الجاهزة: {mod_files}، {mod_math}، ومكتبات بايثون ({libs}). لا يقرأ المتصفح الملفات أو الحزم. شغّل وحداتك وحزمك بنهج على جهازك.",
                mod_files = w!(mod.files), mod_math = w!(mod.math))
        };
        #[cfg(not(all(target_arch = "wasm32", not(feature = "packs"))))]
        let help = format!(
            "الوحدات الجاهزة: {mod_files}، {mod_math}، ومكتبات بايثون ({libs}). ضع ملف وحدتك «{name}.{}» بجوار الملف الذي يستعملها ({looked}).",
            crate::config::FILE_EXT, mod_files = w!(mod.files), mod_math = w!(mod.math));
        #[cfg(feature = "packs")]
        let help = help + &format!(" وإن كانت حزمة، فضعها في مجلد «{}/{name}/».", crate::config::PACK_DIR);
        // the window library belongs to the x64 compiler, not to the interpreter: say where such a program runs
        let help = if name == WINDOW_LIB { format!("{WINDOW_HELP} {help}") } else { help };
        Diagnostic::error("X017", span, format!("لم يُعثر على الوحدة «{name}».")).with_help(help)
    }

    pub fn x018(&self, span: Span, v: &Value) -> Diagnostic {
        let src = self.snip(span);
        let fix = match v {
            Value::Int(_) | Value::Big(_) | Value::Float(_) => format!("{src} {kw_no} {kw_equals} 0", kw_no = w!(kw.no), kw_equals = w!(kw.equals)),
            Value::Str(_) => format!("{src} {kw_no} {kw_equals} \"\"", kw_no = w!(kw.no), kw_equals = w!(kw.equals)),
            Value::List(_) | Value::Dict(_) => format!("عدد {src} {cmp_greater} {kw_from} 0", cmp_greater = w!(cmp.greater), kw_from = w!(kw.from)),
            _ => format!("{src} يساوي ..."),
        };
        let mut d = Diagnostic::error(
            "X018",
            span,
            format!("يجب أن يكون الشرط {kw_true} أو خطأ، والقيمة هنا {} (نوعها {}).", short(v), v.type_name(), kw_true = w!(kw.true)),
        )
        .with_help(format!("لا يُقبل مكان صح/خطأ من القيم الأخرى إلا 1 (صح) و0 (خطأ). اكتب مقارنة واضحة مثل {fix}"));
        d.message = format!("{}؛ اكتب مقارنة: {fix}", d.message.trim_end_matches('.'));
        if let Some(line) = self.fix_line(span, &fix) {
            d = d.with_suggestion(line);
        }
        d
    }

    pub fn x019_loop(&self, span: Span, kw: &str) -> Diagnostic {
        Diagnostic::error("X019", span, format!("يجب أن تكون «{kw}» داخل حلقة ({kw_for} أو {kw_while}).", kw_for = w!(kw.for), kw_while = w!(kw.while)))
            .with_help(concat!("استعمل «", w!(kw.break), "» و«", w!(kw.continue), "» داخل الحلقات فقط."))
    }

    pub fn x019_return(&self, span: Span) -> Diagnostic {
        Diagnostic::error("X019", span, concat!("«", w!(kw.return), "» يجب أن تكون داخل دالة."))
            .with_help("لا عودة من خارج الدوال. لإيقاف البرنامج، اتركه ينتهي.")
    }

    /// Text of the source code covered by `span`, one line, trimmed.
    fn clause_text(&self, span: Span) -> String {
        let t = &self.sm.get(span.file).text;
        let s = t.get(span.start as usize..span.end as usize).unwrap_or("");
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// ` عند: ن = -1، النتيجة = -1`: the values at the moment a contract failed (a long one is only marked).
    fn contract_values(vals: &[(&str, &Value)]) -> String {
        let mut out = String::new();
        for (name, v) in vals {
            let text = crate::value::display_quoted(v);
            out += if out.is_empty() { " عند: " } else { "، " };
            out += name;
            out += " = ";
            out += if text.len() > 80 { "…" } else { &text };
        }
        out
    }

    /// A precondition (`يشترط`) was false when the function was called.
    pub fn x021(&self, fn_name: &str, clause: Span, call: Span, vals: &[(&str, &Value)]) -> Diagnostic {
        Diagnostic::error(
            "X021",
            call,
            format!("استُدعيت الدالة «{fn_name}» دون تحقق شرطها المسبق «{}»{}.", self.clause_text(clause), Self::contract_values(vals)),
        )
        .with_label(clause, concat!("هنا الشرط المكتوب بـ«", w!(ctx.requires), "»"))
        .with_help("الشرط المسبق مسؤولية المستدعي. عدّل القيم التي تمرّرها، أو غيّر الشرط.")
    }

    /// A postcondition (`يضمن`) was false when the function returned.
    pub fn x022(&self, fn_name: &str, clause: Span, call: Span, vals: &[(&str, &Value)]) -> Diagnostic {
        Diagnostic::error(
            "X022",
            call,
            format!("عادت الدالة «{fn_name}» دون تحقق ضمانها «{}»{}.", self.clause_text(clause), Self::contract_values(vals)),
        )
        .with_label(clause, concat!("هنا الضمان المكتوب بـ«", w!(ctx.ensures), "»"))
        .with_help("لم يحقق جسم الدالة الضمان. أصلح الجسم أو عدّل الضمان.")
    }

    pub fn x020(&self, span: Span, msg: &str) -> Diagnostic {
        Diagnostic::error("X020", span, msg).with_help("تحقّق من المسار الذي كتبته (نص غير فارغ).")
    }
}

impl Interp<'_> {
    pub(crate) fn x_required(&self, span: Span, ty: &str, method: &str) -> Diagnostic {
        Diagnostic::error("X009", span, format!("لا يمكنك إنشاء «{ty}» لأن الدالة «{method}» فيه بلا جسم."))
            .with_help("أنشئ نوعًا آخر مبنيًا عليه ولديه جسم لهذه الدالة، أو اكتب جسمها.")
    }
}
