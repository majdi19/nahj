//! Language server for «نحو» (`.l0` files), speaking LSP over stdio.
//!
//! Features: diagnostics (lexer + parser, Arabic, UTF-16 ranges), hover over keywords /
//! builtins / names defined in the file (kind, definition line, `--- ` doc comment), completion (keywords, builtins, names in the file).
//! Build: `cargo build --release --features lsp --bin lang0-lsp`.

use std::collections::HashMap;
use std::error::Error;

use lang0::config::{self, Kw};
use lang0::diag::{Diagnostic as L0Diag, Severity};
use lang0::lexer::normalize_ident;
use lang0::span::FileId;
use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    PublishDiagnostics,
};
use lsp_types::request::{Completion, GotoDefinition, HoverRequest, Request as _};
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionOptions, CompletionParams, CompletionResponse,
    GotoDefinitionParams, OneOf,
    Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Hover, HoverContents,
    HoverParams, HoverProviderCapability, Location, MarkupContent, MarkupKind, NumberOrString,
    Position, PublishDiagnosticsParams, Range, ServerCapabilities, TextDocumentSyncCapability,
    TextDocumentSyncKind, Uri,
};

type Res<T> = Result<T, Box<dyn Error + Sync + Send>>;

// ---------------------------------------------------------------- positions (UTF-16)

/// Byte offset in `text` -> LSP position (line, UTF-16 code units).
fn pos_of(text: &str, offset: usize) -> Position {
    let mut off = offset.min(text.len());
    while !text.is_char_boundary(off) {
        off -= 1;
    }
    let before = &text[..off];
    let line = before.matches('\n').count();
    let line_start = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let character: usize = text[line_start..off].chars().map(char::len_utf16).sum();
    Position::new(line as u32, character as u32)
}

/// LSP position -> byte offset (clamped to the line / file).
fn offset_of(text: &str, pos: Position) -> usize {
    let mut line_start = 0usize;
    for _ in 0..pos.line {
        match text[line_start..].find('\n') {
            Some(i) => line_start += i + 1,
            None => return text.len(),
        }
    }
    let mut units = 0u32;
    for (i, c) in text[line_start..].char_indices() {
        if c == '\n' || units >= pos.character {
            return line_start + i;
        }
        units += c.len_utf16() as u32;
    }
    text.len()
}

fn range_of(text: &str, start: usize, end: usize) -> Range {
    // A zero-width span is invisible in the editor: widen it to the next char if there is one.
    let start = start.min(text.len());
    let mut end = end.max(start);
    if end == start {
        if let Some(c) = text[start..].chars().next().filter(|c| *c != '\n' && *c != '\r') {
            end = start + c.len_utf8();
        }
    }
    Range::new(pos_of(text, start), pos_of(text, end))
}

// ---------------------------------------------------------------- diagnostics

/// Lex + parse; map the Arabic diagnostics to LSP diagnostics.
fn diagnostics(uri: &Uri, text: &str) -> Vec<Diagnostic> {
    // The CLI strips a leading BOM; do the same but keep positions relative to the full text.
    let (src, base) = match text.strip_prefix('\u{FEFF}') {
        Some(rest) => (rest, '\u{FEFF}'.len_utf8()),
        None => (text, 0),
    };
    let diags = match lang0::parser::parse(src, FileId(0)) {
        Ok(prog) => lang0::lint::warnings(&prog, src),
        Err(d) => d,
    };
    diags.iter().map(|d| to_lsp(uri, text, base, d)).collect()
}

fn to_lsp(uri: &Uri, text: &str, base: usize, d: &L0Diag) -> Diagnostic {
    let mut message = d.message.clone();
    if let Some(h) = &d.help {
        message.push_str(&format!("\nشرح: {h}"));
    }
    if let Some(s) = &d.suggestion {
        message.push_str(&format!("\nمثال: {s}"));
    }
    let related: Vec<DiagnosticRelatedInformation> = d
        .labels
        .iter()
        .map(|(sp, note)| DiagnosticRelatedInformation {
            location: Location::new(
                uri.clone(),
                range_of(text, sp.start as usize + base, sp.end as usize + base),
            ),
            message: note.clone(),
        })
        .collect();
    Diagnostic {
        range: range_of(text, d.span.start as usize + base, d.span.end as usize + base),
        severity: Some(match d.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
        }),
        code: Some(NumberOrString::String(d.code.to_string())),
        source: Some(config::LANG_NAME_AR.to_string()),
        message,
        related_information: if related.is_empty() { None } else { Some(related) },
        ..Default::default()
    }
}

// ---------------------------------------------------------------- words, definitions

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
        || c == '_'
        || matches!(c as u32, 0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x0640)
}

/// All words with their byte start/end.
fn words(text: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices() {
        if is_word_char(c) {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            out.push((s, i));
        }
    }
    if let Some(s) = start {
        out.push((s, text.len()));
    }
    out
}

struct Def {
    name: String,
    what: &'static str,
    line: u32,
    start: usize,
    end: usize,
}

/// Names defined in the file, found by a forgiving text scan so it still works while
/// the file has syntax errors: the word after ليكن / ثابت / عرف / عدل / نوع / لكل.
fn definitions(text: &str) -> Vec<Def> {
    let mut defs: Vec<Def> = vec![];
    let ws = words(text);
    for pair in ws.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let what = match config::keyword(&normalize_ident(&text[a.0..a.1])) {
            Some(Kw::Let) => "متغيّر",
            Some(Kw::Const) => "ثابت",
            Some(Kw::Define) | Some(Kw::Modify) => "دالة",
            Some(Kw::Type) => "نوع",
            Some(Kw::For) => "متغيّر حلقة",
            _ => continue,
        };
        // A keyword inside a comment defines nothing.
        let before = text[..a.0].rsplit('\n').next().unwrap_or("");
        if code_of(before) != before.trim() {
            continue;
        }
        // The name must be on the same line as its keyword.
        if text[a.1..b.0].contains('\n') {
            continue;
        }
        let name = normalize_ident(&text[b.0..b.1]);
        if name.is_empty() || config::keyword(&name).is_some() || name.starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let line = pos_of(text, b.0).line;
        if !defs.iter().any(|d| d.name == name) {
            defs.push(Def { name, what, line, start: b.0, end: b.1 });
        }
    }
    defs
}

fn word_at(text: &str, pos: Position) -> Option<(usize, usize)> {
    let off = offset_of(text, pos);
    words(text).into_iter().find(|&(s, e)| s <= off && off <= e)
}

// ---------------------------------------------------------------- go to definition

/// The parameter `name` of the definition whose block holds byte `at`: a word after the function's name on its first line.
fn parameter(text: &str, at: usize, name: &str) -> Option<(usize, usize)> {
    let mut offset = 0;
    let mut open: Vec<(usize, usize, &str)> = vec![]; // (indent, line start, line)
    for line in text.split_inclusive('\n') {
        let body = line.trim_start();
        if !body.trim().is_empty() {
            let indent = line.len() - body.len();
            open.retain(|o| o.0 < indent);
            open.push((indent, offset, line));
        }
        offset += line.len();
        if offset > at {
            break;
        }
    }
    open.iter().rev().find_map(|&(_, start, line)| {
        let ws = words(line);
        let head = ws.first()?;
        if !matches!(config::keyword(&normalize_ident(&line[head.0..head.1])), Some(Kw::Define | Kw::Modify)) {
            return None;
        }
        ws.iter()
            .skip(2)
            .find(|w| normalize_ident(&line[w.0..w.1]) == name)
            .map(|w| (start + w.0, start + w.1))
    })
}

/// `file:` URI -> path (percent-decoded); `None` for any other scheme.
fn path_of(uri: &str) -> Option<std::path::PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let mut bytes = vec![];
    let mut i = 0;
    while i < rest.len() {
        let hex = rest.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (rest.as_bytes()[i], hex) {
            (b'%', Some(b)) => {
                bytes.push(b);
                i += 3;
            }
            (b, _) => {
                bytes.push(b);
                i += 1;
            }
        }
    }
    let p = String::from_utf8(bytes).ok()?;
    // "/E:/dir/file" -> "E:/dir/file"
    let p = match p.as_bytes() {
        [b'/', _, b':', ..] => p[1..].to_string(),
        _ => p,
    };
    Some(p.into())
}

fn uri_of(path: &std::path::Path) -> Option<Uri> {
    let mut s = String::from("file://");
    let p = path.to_string_lossy().replace('\\', "/");
    if !p.starts_with('/') {
        s.push('/');
    }
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s.parse().ok()
}

/// Where the name under the cursor is defined: a parameter of the surrounding definition, a name of this file,
/// or a name of a file next to it that this file imports.
fn definition(uri: &Uri, text: &str, pos: Position) -> Option<Location> {
    let (s, e) = word_at(text, pos)?;
    let name = normalize_ident(&text[s..e]);
    if config::keyword(&name).is_some() {
        return None;
    }
    if let Some((a, b)) = parameter(text, s, &name) {
        return Some(Location::new(uri.clone(), range_of(text, a, b)));
    }
    if let Some(d) = definitions(text).into_iter().find(|d| d.name == name) {
        return Some(Location::new(uri.clone(), range_of(text, d.start, d.end)));
    }
    let dir = path_of(uri.as_str())?.parent()?.to_path_buf();
    for line in text.lines() {
        let ws = words(line);
        let Some(head) = ws.first() else { continue };
        if config::keyword(&normalize_ident(&line[head.0..head.1])) != Some(Kw::Use) {
            continue;
        }
        for w in &ws[1..] {
            for ext in config::all_exts() {
                let file = dir.join(format!("{}.{ext}", &line[w.0..w.1]));
                let Ok(other) = std::fs::read_to_string(&file) else { continue };
                if let Some(d) = definitions(&other).into_iter().find(|d| d.name == name) {
                    return Some(Location::new(uri_of(&file)?, range_of(&other, d.start, d.end)));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------- hover

fn kw_help(kw: Kw) -> &'static str {
    match kw {
        Kw::Let => concat!("يعرّف متغيّرًا قابلًا للتغيير: «", lang0::w!(kw.let), " عمر = 18»."),
        Kw::Const => concat!("يعرّف ثابتًا لا يتغيّر بعد تعريفه: «", lang0::w!(kw.const), " باي = 3.14»."),
        Kw::Define => concat!("يعرّف دالة (أو دالة داخل نوع): «", lang0::wn!(kw.define), " مربع س» ثم سطور الجسم مزاحة."),
        Kw::Modify => "يعرّف دالة تعدّل أول معطى لها وتكتبه مكانه عند الاستدعاء.",
        Kw::Return => concat!("يُنهي الدالة ويُرجع قيمة: «", lang0::w!(kw.return), " س × 2»."),
        Kw::If => "يُنفّذ الكتلة المزاحة تحته إذا تحقق الشرط.",
        Kw::Else => concat!("الفرع البديل: «", lang0::w!(kw.else), " ", lang0::w!(kw.if), " شرط» لشرط آخر، و«", lang0::w!(kw.else), "» وحدها لباقي الحالات (وكذلك آخر حالة في «", lang0::w!(kw.match), "»)."),
        Kw::While => "يكرّر الكتلة ما دام الشرط صحيحًا.",
        Kw::Repeat => concat!("يكرّر الكتلة عددًا ثابتًا: «", lang0::w!(kw.repeat), " 3 ", lang0::w!(kw.times), "»."),
        Kw::Times => concat!("كلمة تأتي بعد العدد في «", lang0::w!(kw.repeat), " N ", lang0::w!(kw.times), "»."),
        Kw::For => concat!("حلقة على عناصر: «", lang0::w!(kw.for), " س ", lang0::w!(kw.in), " قائمة»، أو على مدى صاعد «", lang0::w!(kw.for), " س ", lang0::w!(kw.from), " 1 ", lang0::w!(kw.to), " 10»، أو نازل «", lang0::w!(kw.for), " س ", lang0::w!(kw.from), " 10 ", lang0::w!(kw.down), " ", lang0::w!(kw.to), " 1»."),
        Kw::In => concat!("يحدّد ما تمرّ عليه الحلقة في «", lang0::w!(kw.for), " س ", lang0::w!(kw.in), " ...»."),
        Kw::From => concat!("حرف جر: بداية المدى في «", lang0::w!(kw.from), " 1 ", lang0::w!(kw.to), " 10»، ومع «", lang0::w!(cmp.greater), " ", lang0::w!(kw.from), "» للمقارنة، ومعطى «", lang0::w!(fn.remove), " س ", lang0::w!(kw.from), " ق»."),
        Kw::To => concat!("حرف جر: نهاية المدى «", lang0::w!(kw.to), " 10»، أو وجهة المعطى مثل «", lang0::w!(fn.append), " س ", lang0::w!(kw.to), " ق»."),
        Kw::Down => concat!("كلمة محجوزة: تجعل المدى تنازليًا «", lang0::w!(kw.for), " س ", lang0::w!(kw.from), " 10 ", lang0::w!(kw.down), " ", lang0::w!(kw.to), " 1» (بدونها «", lang0::w!(kw.from), " 10 ", lang0::w!(kw.to), " 1» فارغة لأن «", lang0::w!(kw.to), "» تعدّ للأعلى فقط)."),
        Kw::With => concat!("حرف جر يقدّم معطى إضافيًا للدالة: «جمع 1 ", lang0::w!(kw.with), " 2»."),
        Kw::On => "حرف جر يقدّم معطى إضافيًا للدالة.",
        Kw::At => concat!("حرف جر؛ «", lang0::w!(kw.at), " ", lang0::w!(ctx.failure), "» تعطي قيمة بديلة إذا فشلت العملية."),
        Kw::About => concat!("حرف جر؛ يأتي في «", lang0::w!(kw.no), " ", lang0::w!(kw.less), " ", lang0::w!(kw.about), "» و«", lang0::w!(kw.no), " ", lang0::w!(kw.more), " ", lang0::w!(kw.about), "»."),
        Kw::Break => "يخرج من أقرب حلقة فورًا.",
        Kw::Continue => "يقفز إلى الدورة التالية من الحلقة.",
        Kw::Type => concat!("يعرّف نوعًا جديدًا: «", lang0::w!(kw.type), " طالب ", lang0::w!(kw.has), " اسم ", lang0::w!(kw.and), " علامة» أو تعدادًا «", lang0::w!(kw.type), " شكل ", lang0::w!(kw.either), " ...»."),
        Kw::Has => "يسرد حقول النوع عند تعريفه، ويعطي قيمها عند إنشاء قيمة منه.",
        Kw::Either => concat!("يعرّف تعدادًا: «", lang0::w!(kw.type), " لون ", lang0::w!(kw.either), " أحمر ", lang0::w!(kw.or), " أخضر»."),
        Kw::Or => "أو المنطقية، وتفصل أيضًا بين حالات التعداد.",
        Kw::And => concat!("«", lang0::w!(kw.and), "» المنطقية في الشروط، وتفصل بين العناصر في القوائم وبعد «", lang0::w!(kw.say), "» وبالحقول."),
        Kw::Not => concat!("ينفي الشرط: «", lang0::w!(kw.not), " س ", lang0::w!(kw.within), " ق»."),
        Kw::Match => concat!("يطابق قيمة مع حالات: «", lang0::w!(kw.match), " س» ثم «", lang0::w!(kw.case), " ...» تحتها."),
        Kw::Case => concat!("حالة واحدة داخل «", lang0::w!(kw.match), "»."),
        Kw::Use => concat!("يستورد وحدة: «", lang0::w!(kw.use), " ", lang0::w!(mod.math), "» أو ملفًا بامتداد l0."),
        Kw::True => "القيمة المنطقية الصحيحة.",
        Kw::False => "القيمة المنطقية الخاطئة.",
        Kw::Say => concat!("يطبع القيم مفصولة بمسافة وينزل سطرًا: «", lang0::w!(kw.say), " ‹مرحبا›»."),
        Kw::Try => "إذا فشلت العملية التي بعده يتوقف ويمرّر الفشل لمن استدعى الدالة.",
        Kw::Success => "يغلّف قيمة على أنها نتيجة ناجحة.",
        Kw::Fail => "يغلّف رسالة على أنها نتيجة فاشلة.",
        Kw::List => concat!("يبني قائمة: «", lang0::w!(kw.list), " 1 ", lang0::w!(kw.and), " 2 ", lang0::w!(kw.and), " 3» أو «", lang0::w!(kw.list), " ", lang0::w!(ctx.empty), "»."),
        Kw::Dict => concat!("يبني قاموسًا: «", lang0::w!(kw.dict), " ‹أ› ", lang0::w!(ctx.is), " 1 ", lang0::w!(kw.and), " ‹ب› ", lang0::w!(ctx.is), " 2»."),
        Kw::Gives => concat!("يبني دالة صغيرة: «رقم ", lang0::w!(kw.gives), " الرقم × 2»."),
        Kw::Within => concat!("يفحص الانتماء: «س ", lang0::w!(kw.within), " القائمة»."),
        Kw::Who => concat!("جملة وصل تصفّي قائمة: «العلامات ", lang0::w!(kw.who), " ", lang0::w!(kw.no), " ", lang0::wa!(kw.less), " ", lang0::w!(kw.about), " 80»."),
        Kw::No => concat!("للنفي: «", lang0::w!(kw.no), " ", lang0::w!(kw.equals), "»، «", lang0::w!(kw.no), " ", lang0::w!(kw.less), " ", lang0::w!(kw.about), "»، «", lang0::w!(kw.no), " ", lang0::w!(ctx.nothing), "»."),
        Kw::Equals => concat!("مقارنة المساواة: «س ", lang0::w!(kw.equals), " 3»."),
        Kw::Less => concat!("تأتي في «", lang0::w!(kw.no), " ", lang0::w!(kw.less), " ", lang0::w!(kw.about), "» (أكبر أو يساوي)."),
        Kw::More => concat!("تأتي في «", lang0::w!(kw.no), " ", lang0::w!(kw.more), " ", lang0::w!(kw.about), "» (أصغر أو يساوي)."),
        Kw::ThenReturn => concat!("فاء الجواب: «", lang0::w!(kw.if), " الشرط ", lang0::w!(kw.then_return), " قيمة» على سطر واحد."),
        Kw::ThenBreak => concat!("فاء الجواب: «", lang0::w!(kw.if), " الشرط ", lang0::w!(kw.then_break), "» على سطر واحد."),
        Kw::ThenContinue => concat!("فاء الجواب: «", lang0::w!(kw.if), " الشرط ", lang0::w!(kw.then_continue), "» على سطر واحد."),
        Kw::ThenSay => concat!("فاء الجواب: «", lang0::w!(kw.if), " الشرط ", lang0::w!(kw.then_say), " ...» على سطر واحد."),
        Kw::Await => "محجوزة للمستقبل، غير مستعملة الآن.",
        Kw::Unsafe => "محجوزة للمستقبل، غير مستعملة الآن.",
    }
}

/// The code of a line without its comment (a marker inside a string does not count), trimmed.
fn code_of(line: &str) -> &str {
    let mut in_str = false;
    let mut chars = line.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => in_str = !in_str,
            '\\' if in_str => {
                chars.next();
            }
            '#' if !in_str => return line[..i].trim(),
            '-' if !in_str && matches!(chars.peek(), Some((_, '-'))) => return line[..i].trim(),
            _ => {}
        }
    }
    line.trim()
}

/// First sentence of the `---` comment block right above line `line` (0-based), or empty.
fn doc_comment(text: &str, line: u32) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut block: Vec<&str> = lines
        .iter()
        .take(line as usize)
        .rev()
        .map_while(|l| l.trim_start_matches('\u{FEFF}').trim_start().strip_prefix("---"))
        .map(|l| l.trim_start_matches('-').trim())
        .filter(|l| !l.is_empty())
        .collect();
    block.reverse();
    let all = block.join(" ");
    let mut chars = all.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if matches!(c, '.' | '؟' | '!') && chars.peek().is_none_or(|(_, n)| n.is_whitespace()) {
            return all[..i + c.len_utf8()].to_string();
        }
    }
    all
}

/// Parameter names of a `عرّف` / `عدّل` line, without prepositions and default values.
fn parameters(line: &str) -> Vec<&str> {
    let code = code_of(line);
    let ws = words(code);
    let mut out = vec![];
    let mut in_default = false;
    for i in 2..ws.len() {
        let (a, b) = ws[i];
        let word = &code[a..b];
        in_default |= code[ws[i - 1].1..a].contains('=');
        match config::keyword(&normalize_ident(word)) {
            Some(Kw::With | Kw::On | Kw::To | Kw::From | Kw::At | Kw::About | Kw::In) => in_default = false,
            Some(_) => {}
            None if !in_default && !word.starts_with(|c: char| c.is_ascii_digit()) => out.push(word),
            None => {}
        }
    }
    out
}

/// The markdown card of a name: what it is, its definition line, and one line of meaning.
fn card(name: &str, kind: &str, line: &str, number: u32, meaning: &str) -> String {
    let mut md = format!("**{name}** ({kind}، السطر {number})\n\n```lang0\n{}\n```", code_of(line));
    if !meaning.is_empty() {
        md.push_str("\n\n");
        md.push_str(meaning);
    }
    md
}

/// Card of a parameter of the surrounding definition, or of a name defined in this file.
fn name_card(text: &str, at: usize, raw: &str, name: &str) -> Option<String> {
    let line_text = |n: u32| text.lines().nth(n as usize).unwrap_or("").trim_start_matches('\u{FEFF}');
    if let Some((a, _)) = parameter(text, at, name) {
        let n = pos_of(text, a).line;
        let head = line_text(n);
        let function = words(head).get(1).map_or("", |w| &head[w.0..w.1]);
        return Some(card(raw, "معامل", head, n + 1, &format!("معامل للدالة «{function}».")));
    }
    let d = definitions(text).into_iter().find(|d| d.name == name)?;
    let line = line_text(d.line);
    let mut meaning = doc_comment(text, d.line);
    if meaning.is_empty() && d.what == "دالة" {
        meaning = match parameters(line).split_last() {
            None => "لا تأخذ معاملات.".to_string(),
            Some((last, [])) => format!("تأخذ {last}."),
            Some((last, rest)) => format!("تأخذ {} و{last}.", rest.join("، ")),
        };
    }
    Some(card(raw, d.what, line, d.line + 1, &meaning))
}

fn hover(text: &str, pos: Position) -> Option<Hover> {
    let (s, e) = word_at(text, pos)?;
    let raw = &text[s..e];
    let name = normalize_ident(raw);
    let md = if let Some(kw) = config::keyword(&name) {
        format!("**{}** (كلمة محجوزة)\n\n{}", config::kw_spelling(kw), kw_help(kw))
    } else if let Some(md) = name_card(text, s, raw, &name) {
        md
    } else if lang0::stdlib::GLOBAL_FNS.iter().any(|b| normalize_ident(b.name) == name) {
        format!("**{raw}** (دالة مدمجة في اللغة)")
    } else if let Some(m) = lang0::pylib::registry().module(&name) {
        format!(
            "**{}** (مكتبة بايثون «{}»)

«{kw_use} {}» تتيح أسماء المكتبة بالعربية. تحتاج إلى نسخة الكمبيوتر الداعمة لبايثون.",
            m.main_name(),
            m.py_path,
            m.main_name(), kw_use = lang0::w!(kw.use))
    } else if let Some((m, e)) = lang0::pylib::registry().members_named(&name).into_iter().next() {
        format!("**{}** ({} من مكتبة {}، بايثون: `{}.{}`)", e.ar, e.kind.ar(), m.main_name(), m.py_path, e.py)
    } else {
        return None;
    };
    Some(Hover {
        contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: md }),
        range: Some(range_of(text, s, e)),
    })
}

// ---------------------------------------------------------------- completion

fn completions(text: &str) -> Vec<CompletionItem> {
    // a word of two rows (the print keyword and its two built-in names) is offered once: the first item wins
    let mut offered = std::collections::HashSet::new();
    let item = |label: &str, kind, detail: String| CompletionItem {
        label: label.to_string(),
        kind: Some(kind),
        detail: Some(detail),
        ..Default::default()
    };
    let mut out = vec![];
    for (kw, _) in config::KEYWORDS {
        if matches!(kw, Kw::Await | Kw::Unsafe) {
            continue;
        }
        out.push(item(config::kw_spelling(*kw), CompletionItemKind::KEYWORD, kw_help(*kw).to_string()));
    }
    for phrase in [concat!(lang0::w!(kw.no), " ", lang0::w!(kw.less), " ", lang0::w!(kw.about)), concat!(lang0::w!(kw.no), " ", lang0::w!(kw.more), " ", lang0::w!(kw.about)), concat!(lang0::w!(kw.no), " ", lang0::w!(kw.equals)), concat!(lang0::w!(cmp.greater), " ", lang0::w!(kw.from)), concat!(lang0::w!(cmp.smaller), " ", lang0::w!(kw.from)), concat!(lang0::w!(kw.no), " ", lang0::w!(ctx.nothing)), concat!(lang0::w!(kw.list), " ", lang0::w!(ctx.empty)), concat!(lang0::w!(kw.dict), " ", lang0::wa!(ctx.empty))] {
        out.push(item(phrase, CompletionItemKind::KEYWORD, "عبارة جاهزة".into()));
    }
    for b in lang0::stdlib::GLOBAL_FNS {
        out.push(item(b.name, CompletionItemKind::FUNCTION, "دالة مدمجة".into()));
    }
    for m in &lang0::pylib::registry().modules {
        for n in &m.names {
            out.push(item(n, CompletionItemKind::MODULE, format!("مكتبة بايثون «{}»", m.py_path)));
        }
        for e in &m.members {
            let kind = match e.kind {
                lang0::pylib::Kind::Const => CompletionItemKind::CONSTANT,
                lang0::pylib::Kind::Type => CompletionItemKind::CLASS,
                _ => CompletionItemKind::FUNCTION,
            };
            out.push(item(&e.ar, kind, format!("{} من {} ({}.{})", e.kind.ar(), m.main_name(), m.py_path, e.py)));
        }
    }
    for d in definitions(text) {
        let kind = match d.what {
            "دالة" => CompletionItemKind::FUNCTION,
            "نوع" => CompletionItemKind::CLASS,
            "ثابت" => CompletionItemKind::CONSTANT,
            _ => CompletionItemKind::VARIABLE,
        };
        out.push(item(&d.name, kind, format!("{} في هذا الملف (سطر {})", d.what, d.line + 1)));
    }
    out.retain(|c| offered.insert(c.label.clone()));
    out
}

// ---------------------------------------------------------------- main loop

fn publish(conn: &Connection, uri: &Uri, text: &str, version: Option<i32>) -> Res<()> {
    let params = PublishDiagnosticsParams::new(uri.clone(), diagnostics(uri, text), version);
    conn.sender.send(Message::Notification(Notification::new(PublishDiagnostics::METHOD.to_string(), params)))?;
    Ok(())
}

fn reply<T: serde::Serialize>(conn: &Connection, id: RequestId, result: T) -> Res<()> {
    conn.sender.send(Message::Response(Response::new_ok(id, result)))?;
    Ok(())
}

/// Decodes the params of a request; on a malformed shape answers `InvalidParams` and yields `None`
/// (the server keeps running; only a broken connection is an `Err`).
fn request_params<T: serde::de::DeserializeOwned>(conn: &Connection, id: &RequestId, params: serde_json::Value) -> Res<Option<T>> {
    match serde_json::from_value::<T>(params) {
        Ok(p) => Ok(Some(p)),
        Err(e) => {
            let msg = format!("معطيات الطلب غير صالحة: {e}");
            conn.sender.send(Message::Response(Response::new_err(id.clone(), lsp_server::ErrorCode::InvalidParams as i32, msg)))?;
            Ok(None)
        }
    }
}

/// Same for a notification: there is no one to answer, so the error is logged and the server goes on.
fn notification_params<T: serde::de::DeserializeOwned>(method: &str, params: serde_json::Value) -> Option<T> {
    match serde_json::from_value::<T>(params) {
        Ok(p) => Some(p),
        Err(e) => {
            eprintln!("lang0-lsp: معطيات الإشعار «{method}» غير صالحة: {e}");
            None
        }
    }
}

fn handle_request(conn: &Connection, docs: &HashMap<String, String>, req: Request) -> Res<()> {
    match req.method.as_str() {
        HoverRequest::METHOD => {
            let Some(p) = request_params::<HoverParams>(conn, &req.id, req.params)? else { return Ok(()) };
            let tdp = p.text_document_position_params;
            let h = docs.get(tdp.text_document.uri.as_str()).and_then(|t| hover(t, tdp.position));
            reply(conn, req.id, h)
        }
        GotoDefinition::METHOD => {
            let Some(p) = request_params::<GotoDefinitionParams>(conn, &req.id, req.params)? else { return Ok(()) };
            let tdp = p.text_document_position_params;
            let found = docs
                .get(tdp.text_document.uri.as_str())
                .and_then(|t| definition(&tdp.text_document.uri, t, tdp.position));
            reply(conn, req.id, found)
        }
        Completion::METHOD => {
            let Some(p) = request_params::<CompletionParams>(conn, &req.id, req.params)? else { return Ok(()) };
            let t = docs
                .get(p.text_document_position.text_document.uri.as_str())
                .map(String::as_str)
                .unwrap_or("");
            reply(conn, req.id, CompletionResponse::Array(completions(t)))
        }
        _ => {
            let resp = Response::new_err(req.id, lsp_server::ErrorCode::MethodNotFound as i32, "هذا الطلب غير مدعوم في محرر نهج حاليًا. جرّب أمرًا آخر في المحرر، أو أبلغ عن الطلب إن كنت تحتاجه.".into());
            conn.sender.send(Message::Response(resp))?;
            Ok(())
        }
    }
}

fn handle_notification(conn: &Connection, docs: &mut HashMap<String, String>, n: Notification) -> Res<()> {
    match n.method.as_str() {
        DidOpenTextDocument::METHOD => {
            let Some(p) = notification_params::<lsp_types::DidOpenTextDocumentParams>(&n.method, n.params) else { return Ok(()) };
            let d = p.text_document;
            docs.insert(d.uri.as_str().to_string(), d.text.clone());
            publish(conn, &d.uri, &d.text, Some(d.version))?;
        }
        DidChangeTextDocument::METHOD => {
            let Some(p) = notification_params::<lsp_types::DidChangeTextDocumentParams>(&n.method, n.params) else { return Ok(()) };
            // Full sync: the last change carries the whole text.
            if let Some(change) = p.content_changes.into_iter().last() {
                docs.insert(p.text_document.uri.as_str().to_string(), change.text.clone());
                publish(conn, &p.text_document.uri, &change.text, Some(p.text_document.version))?;
            }
        }
        DidCloseTextDocument::METHOD => {
            let Some(p) = notification_params::<lsp_types::DidCloseTextDocumentParams>(&n.method, n.params) else { return Ok(()) };
            docs.remove(p.text_document.uri.as_str());
            let clear = PublishDiagnosticsParams::new(p.text_document.uri, vec![], None);
            conn.sender.send(Message::Notification(Notification::new(PublishDiagnostics::METHOD.to_string(), clear)))?;
        }
        _ => {}
    }
    Ok(())
}

fn main() -> Res<()> {
    let (conn, io) = Connection::stdio();
    let caps = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
        hover_provider: Some(HoverProviderCapability::Simple(true)),
        completion_provider: Some(CompletionOptions::default()),
        definition_provider: Some(OneOf::Left(true)),
        ..Default::default()
    };
    let (id, _params) = conn.initialize_start()?;
    conn.initialize_finish(
        id,
        serde_json::json!({
            "capabilities": caps,
            "serverInfo": { "name": "lang0-lsp", "version": config::VERSION },
        }),
    )?;

    let mut docs: HashMap<String, String> = HashMap::new();
    for msg in &conn.receiver {
        match msg {
            Message::Request(req) => {
                if conn.handle_shutdown(&req)? {
                    break;
                }
                handle_request(&conn, &docs, req)?;
            }
            Message::Notification(n) => handle_notification(&conn, &mut docs, n)?,
            Message::Response(_) => {}
        }
    }
    drop(conn);
    io.join()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_positions_arabic_and_astral() {
        // The emoji is 2 UTF-16 units (4 bytes in UTF-8); Arabic letters are 1 unit (2 bytes).
        let t = "اطبع 😀 س\nمرحبا";
        let off = t.find('س').unwrap();
        assert_eq!(pos_of(t, off), Position::new(0, 8)); // ا ط ب ع ' ' 😀(2) ' ' = 8
        assert_eq!(offset_of(t, Position::new(0, 8)), off);
        let off2 = t.find("حبا").unwrap();
        assert_eq!(pos_of(t, off2), Position::new(1, 2));
        assert_eq!(offset_of(t, Position::new(1, 2)), off2);
    }

    #[test]
    fn completion_offers_each_word_once() {
        let labels: Vec<String> = completions("").into_iter().map(|c| c.label).collect();
        let unique: std::collections::HashSet<&String> = labels.iter().collect();
        assert_eq!(labels.len(), unique.len());
        assert!(labels.iter().any(|l| l == lang0::w!(kw.say)));
    }

    #[test]
    fn definitions_found() {
        let d = definitions("ليكن عمر = 3\nعرّف مربع س\n    أرجع س\nلكل ن في قائمة 1\n    اطبع ن\n");
        let names: Vec<_> = d.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["عمر", "مربع", "ن"]);
    }

    #[test]
    fn python_library_names_in_hover_and_completion() {
        let h = hover("استخدم رياضيات", Position::new(0, 8)).unwrap();
        let HoverContents::Markup(m) = h.contents else { panic!() };
        assert!(m.value.contains("math"), "{}", m.value);
        let h = hover("اطبع باي", Position::new(0, 6)).unwrap();
        let HoverContents::Markup(m) = h.contents else { panic!() };
        assert!(m.value.contains("pi"), "{}", m.value);
        let labels: Vec<String> = completions("").into_iter().map(|c| c.label).collect();
        assert!(labels.contains(&"رياضيات".to_string()) && labels.contains(&"جذرصحيح".to_string()));
    }

    fn hover_text(text: &str, line: u32, character: u32) -> String {
        let h = hover(text, Position::new(line, character)).unwrap();
        let HoverContents::Markup(m) = h.contents else { panic!() };
        m.value
    }

    #[test]
    fn hover_shows_doc_comment_signature_and_parameters() {
        let t = "--- تعيد مربع العدد. وهذا تفصيل.\nعرّف تربيع ن مع زيادة = 0\n    أرجع ن * ن + زيادة\nعرّف جمع أ مع ب = لا شيء  -- عادي\n    أرجع أ\n--- العمر\n--- بالسنوات\nليكن العمر = 20\nاطبع تربيع العمر\nاطبع جمع 1 مع 2";
        let f = hover_text(t, 8, 6);
        assert!(f.contains("(دالة، السطر 2)") && f.contains("عرّف تربيع ن مع زيادة = 0") && f.ends_with("تعيد مربع العدد."), "{f}");
        let v = hover_text(t, 8, 12);
        assert!(v.contains("(متغيّر، السطر 8)") && v.ends_with("العمر بالسنوات"), "{v}");
        let g = hover_text(t, 9, 6);
        assert!(g.ends_with("تأخذ أ وب.") && !g.contains("عادي"), "{g}");
        let p = hover_text(t, 2, 9);
        assert!(p.contains("(معامل، السطر 2)") && p.ends_with("معامل للدالة «تربيع»."), "{p}");
        let in_comment = definitions("--- يعيد نوع العدد\nليكن س = 1");
        assert_eq!(in_comment.len(), 1);
    }

    #[test]
    fn hover_keyword() {
        let h = hover("ليكن س = 1", Position::new(0, 2)).unwrap();
        let HoverContents::Markup(m) = h.contents else { panic!() };
        assert!(m.value.contains("ليكن") && m.value.contains("متغيّرًا"));
    }
}
