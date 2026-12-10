//! Friendly Arabic diagnostics for runtime errors X001-X020.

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

    /// Is the word just before `span` «من»?
    fn follows_from(&self, span: Span) -> bool {
        let text = &self.sm.get(span.file).text;
        text.get(..span.start as usize).and_then(|t| t.split_whitespace().next_back()) == Some(w!(kw.from))
    }

    /// No example in the wasm of published pages (size).
    #[cfg(feature = "lawha")]
    fn parenthesize_items(&self, _: Span) -> Option<String> {
        None
    }

    /// The line of `span` with every `عنصر I من N` between « + » put in parentheses. `None` unless every part is that,
    /// a single word or a text (the first may start with anything else): no example is better than a wrong one.
    #[cfg(not(feature = "lawha"))]
    fn parenthesize_items(&self, span: Span) -> Option<String> {
        let text = &self.sm.get(span.file).text;
        let at = span.start as usize;
        let start = text.get(..at)?.rfind('\n').map_or(0, |i| i + 1);
        let line = text.get(start..)?.lines().next()?.trim();
        if line.contains(['(', '[', '#']) {
            return None;
        }
        let mut out = Vec::new();
        for (i, part) in line.split(" + ").enumerate() {
            let w: Vec<&str> = part.split(' ').collect();
            let n = w.len();
            if n >= 4 && w[n - 4] == w!(fn.item) && w[n - 2] == w!(kw.from) && (i == 0 || n == 4) {
                let head: String = w[..n - 4].iter().flat_map(|x| [x, " "]).collect();
                out.push(format!("{head}({})", w[n - 4..].join(" ")));
            } else if !w.contains(&w!(kw.from)) && (i == 0 || n == 1 || (part.len() > 1 && part.starts_with('"') && part.find('"') == Some(0) && part[1..].find('"') == Some(part.len() - 2))) {
                out.push(part.to_string());
            } else {
                return None;
            }
        }
        Some(out.join(" + "))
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

    pub fn x001(&self, name: &str, span: Span, assign: bool) -> Diagnostic {
        let names = self.visible_names();
        let mut d;
        let mut help: Vec<String> = Vec::new();
        let mut suggestion = None;
        if self.variant_ambiguous(name) {
            d = Diagnostic::error("X001", span, format!("الاسم «{name}» موجود في أكثر من تعداد، ولا يمكن تحديد المقصود."));
            help.push(format!("اكتب اسم التعداد قبله مثل تعدادك.{name}"));
        } else {
            d = if assign {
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
                }
            }
            if let Some(line) = closed_block_definition(text, span.start as usize, name) {
                help = vec![format!(
                    "عرف «{name}» في السطر {line} داخل كتلة مزاحة، وهو ينتهي بانتهائها. عرفه قبل الكتلة (مثلا: {name} = 0) ثم غير قيمته داخلها."
                )];
                suggestion = Some(format!("{name} = 0"));
            } else if name == "انتهى" && self.fix_line(span, name).as_deref() == Some(name) {
                // a word used to close a block
                help = vec!["لا تُغلق الكتلة بكلمة، بل تنتهي برجوع الإزاحة. احذف هذا السطر.".into()];
                suggestion = None;
            } else if assign && !has_english {
                help.push(format!("عرّف المتغير أولًا بـ«{kw}» هكذا {kw} {name} = ...", kw = w!(kw.let)));
            } else if help.is_empty() {
                help.push(concat!("ربما لم تعرّف الاسم أو أخطأت في كتابته. عرّفه بـ«", w!(kw.let), "» قبل استعماله.").into());
            }
        }
        d = d.with_help(help.join(" "));
        if let Some(s) = suggestion {
            d = d.with_suggestion(s);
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
                let mut help = format!("تجمع «+» نصين أو عددين فقط. {help_fix}");
                let mut line = self.fix_line(span, &sugg);
                // «من» takes everything after it, so the «+» ran inside its operand: `عنصر 1 من أسماء + "|"`
                if matches!(a, Value::List(_) | Value::Dict(_)) && self.follows_from(ls) {
                    help = concat!("تأخذ «", w!(kw.from), "» كل ما بعدها، فدخلت «+» ضمنه. ضع ما قبل «+» بين قوسين.").into();
                    line = self.parenthesize_items(ls);
                }
                let mut d = Diagnostic::error("X002", span, msg).with_help(help);
                if let Some(line) = line {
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
        Diagnostic::error("X002", span, format!("لا يمكنك استعمال [ ] مع قيمة نوعها {}.", v.type_name()))
            .with_help("تُستعمل الأقواس المربعة مع القوائم والنصوص والقواميس فقط.")
    }

    pub fn x002_index_kind(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("يجب أن يكون موقع العنصر عددًا صحيحًا، وهو هنا {}.", v.type_name()))
            .with_help(concat!("المواقع أعداد صحيحة تبدأ من ٠، مثل ق[٠]. حوّل العدد العشري بـ ", w!(fn.int), "(...)."))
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
        Diagnostic::error("X002", span, format!("تتطلب «مدى» أعدادًا صحيحة، والقيمة هنا {}.", v.type_name()))
            .with_help(concat!("اكتب مدى(١٠) أو مدى(١، ١٠) أو مدى(٠، ١٠، ٢). حوّل العدد العشري بـ ", w!(fn.int), "(...)."))
    }

    pub fn x002_try(&self, span: Span, v: &Value) -> Diagnostic {
        Diagnostic::error("X002", span, format!("تعمل «{kw_try}» على نتيجة أو خيار، والقيمة هنا {}.", v.type_name(), kw_try = w!(kw.try)))
            .with_help(concat!("«", w!(kw.try), "» تعمل على ما يمكن أن يفشل، مثل ", w!(kw.try), " ", w!(lib.files.read), " \"ملف.txt\""))
    }

    pub fn x003(&self, span: Span) -> Diagnostic {
        Diagnostic::error("X003", span, "لا يمكنك القسمة على صفر.")
            .with_help(concat!("المقسوم عليه صفر. افحصه قبل القسمة هكذا ", w!(kw.if), " ب != 0 ", w!(kw.then_say), " أ / ب"))
    }

    pub fn x004(&self, span: Span) -> Diagnostic {
        overflow_diag(span)
    }

    pub fn x005(&self, span: Span, i: i64, len: usize, what: &str) -> Diagnostic {
        let d = Diagnostic::error("X005", span, format!("الموقع {} خارج حدود {what} (عدد العناصر {}).", fmt_int(i), fmt_int(len as i64)));
        if len == 0 {
            d.with_help(format!("لا مواقع في {what} لعدم وجود عناصر."))
        } else {
            d.with_help(format!(
                "تبدأ المواقع من {}، وآخر موقع صالح هو {}.",
                fmt_int(1),
                fmt_int(len as i64)
            ))
        }
    }

    pub fn x006(&self, span: Span, key: &Value) -> Diagnostic {
        Diagnostic::error("X006", span, format!("لا يوجد مفتاح {} في القاموس.", short(key)))
            .with_help(concat!("تحقّق من وجود المفتاح أولًا هكذا ", w!(fn.contains), " ق ", w!(kw.on), " م"))
    }

    pub fn x007(&self, span: Span, name: &str) -> Diagnostic {
        Diagnostic::error("X007", span, format!("لا يمكنك تغيير «{name}» لأنها ثابتة."))
            .with_help(format!("«{kw_const}» لا تتغيّر بعد التعريف. لتغييرها عرّفها بـ«{kw_let}» بدل «{kw_const}» هكذا {kw_let} {name} = ...", kw_const = w!(kw.const), kw_let = w!(kw.let)))
    }

    pub fn x007_outer(&self, name: &str, span: Span) -> Diagnostic {
        Diagnostic::error("X007", span, format!("لا يمكنك تغيير «{name}» داخل الدالة لأنها معرّفة خارجها."))
            .with_help(format!(
                "تستعمل الدالة نسخًا من القيم. أرجع القيمة الجديدة بـ«{kw_return}» وخزّنها خارج الدالة، أو اكتب الدالة بـ«{kw_modify}» لتعديل المتغير الذي تمرّره إليها ({name}).", kw_return = w!(kw.return), kw_modify = w!(kw.modify)))
    }

    pub fn x007_target(&self, span: Span) -> Diagnostic {
        Diagnostic::error("X007", span, "لا يمكنك إسناد قيمة هنا.")
            .with_help("يجب أن يكون الهدف اسم متغير أو جزءًا منه مثل ق[٠] أو ط.الاسم.")
    }

    pub fn x008_msg(&self, span: Span, msg: &str, help: &str) -> Diagnostic {
        Diagnostic::error("X008", span, msg).with_help(help)
    }

    pub fn x008_count(&self, span: Span, fname: &str, params: Vec<&str>, _given: usize) -> Diagnostic {
        let n = params.len();
        Diagnostic::error("X008", span, format!("مرّرت وسائط زائدة إلى «{fname}»، وهي تقبل {} فقط.", fmt_int(n as i64)))
            .with_help(if n == 0 {
                "لا تقبل هذه الدالة وسائط. اكتبها بأقواس فارغة.".to_string()
            } else {
                format!("الوسائط المطلوبة: {}", params.join("، "))
            })
    }

    pub fn x008_prep(&self, span: Span, fname: &str, prep: &str, preps: Vec<&str>) -> Diagnostic {
        let help = if preps.is_empty() {
            "لا تقبل هذه الدالة سوى القيمة الأولى دون حرف جر.".to_string()
        } else {
            format!("حروف الجر المقبولة: {}.", preps.join("، "))
        };
        Diagnostic::error("X008", span, format!("«{fname}» لا تقبل «{prep}».")).with_help(help)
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
        Diagnostic::error("X008", span, format!("الوسيط «{pname}» مفقود عند استدعاء «{fname}»."))
            .with_help(help)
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
        Diagnostic::error("X009", span, format!("لا يمكنك استدعاء «{src}» كدالة (نوعها {}).", v.type_name()))
            .with_help(
                self.paren_arguments(span, &src)
                    .or_else(|| self.step_word_taken(span, &src))
                    .unwrap_or_else(|| "تستدعي الأقواس () الدوال فقط. تحقّق من الاسم ومن عدم وجود أقواس زائدة.".to_string()),
            )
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
            format!("{what}: القيمة {} من نوع «{}» والمطلوب «{want}».", short(v), v.type_name()),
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
            .with_help("هذا النوع للأنواع التي «مثله». أنشئ واحدًا منها، أو اكتب جسم الدالة.")
    }
}
