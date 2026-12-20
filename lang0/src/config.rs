//! Branding and keyword table. EVERYTHING swappable lives here:
//! the language name, the file extension, the keyword spellings and aliases,
//! and how numbers are printed. Changing the name later = editing this file only.

/// Arabic display name (placeholder until Majdi picks a name).
pub const LANG_NAME_AR: &str = "نهج";
/// Latin name of the DEVELOPMENT binary/crate (stays `lang0`; the shipped compiler is `nahj.exe`).
pub const LANG_NAME_LATIN: &str = "lang0";
/// The Latin spelling of the language's NAME as a brand: what users see (`nahj.exe`, package names, `NAHJ_*` env vars).
/// Identifiers, folders and the older `NAHJ_*` env vars (still read) keep the earlier spelling `nahj`: see `قرارات/اسم-اللغة.md`.
pub const LANG_BRAND_LATIN: &str = "nahj";
/// Source file extension, without the dot.
pub const FILE_EXT: &str = "nahj";
/// The oldest extension: files that have it still open, run and import (nothing writes it any more).
pub const LEGACY_EXT: &str = "l0";
/// The Arabic spelling of the extension, so a file can be named without a Latin letter (opens, runs and imports; nothing writes it).
pub const ARABIC_EXT: &str = "نهج";
/// The folder that holds packs: `حزم/NAME/NAME.nahj` or `NAME.noon` (see `packs`).
pub const PACK_DIR: &str = "حزم";
/// The same folder with an ASCII name, for a package that may hold no non-ASCII path (the Store): `packs/names.txt` maps
/// each pack name to an ASCII folder (`ترتيب=sorting`), and the pack is `packs/sorting/sorting.nahj`. Tried after `PACK_DIR`.
pub const PACK_DIR_ASCII: &str = "packs";
/// The index file inside `PACK_DIR_ASCII`: one `name=folder` per line.
pub const PACK_INDEX_ASCII: &str = "names.txt";
/// The name diagnostics show for a program that has no file (browser, REPL, editor buffer).
pub const PROGRAM_FILE: &str = "برنامج.nahj";

/// Extensions of EARLIER names of the language (set by `scripts/rename_lang.py`): files that have one still open, run and import.
pub const OLD_EXTS: &[&str] = &["noon", "نون"];

/// Every extension that opens, runs and imports: the current ones first, then the earlier names', then `.l0`.
pub fn all_exts() -> impl Iterator<Item = &'static str> {
    [FILE_EXT, ARABIC_EXT].into_iter().chain(OLD_EXTS.iter().copied()).chain([LEGACY_EXT])
}

/// Is this extension one of the language's (the current one or an old one)?
pub fn is_source_ext(ext: &std::ffi::OsStr) -> bool {
    let e = ext.to_string_lossy().to_lowercase();
    all_exts().any(|x| x == e)
}
/// Width names of page 09 (`لف ق إلى "ط8"`, `احجز 4 من "ص16"`): the unsigned letter, the signed letter; then 8, 16, 32 or 64.
pub const WIDTH_LETTERS: [char; 2] = ['ط', 'ص'];
/// Version shown by the CLI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The opt-in fast path flag (`lang0 --سريع ملف.nahj`) and its ASCII twin: infer types, emit Rust, `rustc -O`, run; fall back to the engine.
pub const FAST_FLAGS: &[&str] = &["--سريع", "--fast"];
/// With the fast path: say on stderr why a program did not take it.
pub const FAST_EXPLAIN_FLAGS: &[&str] = &["--اشرح", "--explain"];
/// One line on stderr when `--سريع` was given and the program ran on the engine instead.
pub const FAST_FELL_BACK: &str = "ملاحظة: لم يتوفر المسار السريع لهذا البرنامج فشُغّل بالمحرك العادي (أضف --اشرح لمعرفة السبب).";
/// The same when this build has no fast path.
pub const FAST_MISSING: &str = "ملاحظة: هذه النسخة بلا المسار السريع فشُغّل البرنامج بالمحرك العادي.";
/// The prefix of the reason lines of `--اشرح`.
pub const FAST_REASON: &str = "المسار السريع: ";

/// How numbers are printed by `اطبع` / string conversion and in diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DigitStyle {
    /// ٠١٢٣٤٥٦٧٨٩ with `٫` as decimal separator.
    Arabic,
    /// 0123456789 with `.` as decimal separator.
    Western,
}

/// Default digit style (open question for Majdi; swappable).
pub const DEFAULT_DIGITS: DigitStyle = DigitStyle::Western;

/// Keywords. The parser only ever sees `Kw`, never the Arabic spelling,
/// so spellings can change freely.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kw {
    Let,      // ليكن   (defines a mutable variable)
    Const,    // ثابت   (defines a constant)
    Define,   // عرف    (عرّف: function / method)
    Modify,   // عدل    (عدّل: in-out function / mutating method)
    Return,   // أرجع
    If,       // إذا
    Else,     // وإلا   ("وإلا إذا" = else-if; also the default arm of حسب)
    While,    // طالما
    Repeat,   // كرر
    Times,    // مرات / مرة
    For,      // لكل
    In,       // في     (loop: `لكل س في ق`; preposition)
    From,     // من     (preposition; `لكل س من أ إلى ب`; comparator `أكبر من`)
    To,       // إلى    (preposition)
    Down,     // نزولا / نزولًا  (`لكل س من 10 نزولا إلى 1`: the descending range; a reserved word)
    With,     // مع     (preposition)
    On,       // على    (preposition)
    At,       // عند    (preposition; `عند الفشل`)
    About,    // عن     (preposition; `لا يقل عن`)
    Break,    // توقف
    Continue, // تابع
    Type,     // نوع
    Has,      // له / لها  (fields of a struct / constructor)
    Either,   // إما / اما (enum)
    Or,       // أو
    And,      // و
    Not,      // ليس
    Match,    // حسب
    Case,     // حالة
    Use,      // استخدم
    True,     // صح
    False,    // خطأ
    Say,      // قل / اطبع
    Try,      // حاول
    Success,  // نجاح
    Fail,     // فشل
    List,     // قائمة
    Dict,     // قاموس
    Gives,    // يعطي   (lambda)
    Within,   // ضمن    (membership)
    Who,      // التي / الذي / الذين / اللواتي / اللتي (relative clause)
    No,       // لا     (`لا يقل عن`, `لا شيء`)
    Equals,   // يساوي / تساوي
    Less,     // يقل / تقل
    More,     // يزيد / تزيد
    ThenReturn,   // فأرجع  (فاء الجواب: `إذا شرط فأرجع x` on one line)
    ThenBreak,    // فتوقف
    ThenContinue, // فتابع
    ThenSay,      // فقل
    Await,    // انتظر  (reserved, unused)
    Unsafe,   // غير_آمن (reserved, unused)
}

/// The tables below come from `كلمات.txt` (see `words`). Canonical spelling first, then the other accepted spellings, all in
/// *normalized* form (see `lexer::normalize_ident`): no harakat, no tatweel. Note that `ى` is NOT folded to `ي`, so `إلى`
/// and `على` keep their final alef maksura.
/// - `LINE_START_LET`: `ليكن` / `لتكن` with a prefixed و/ف; the keyword ONLY as the first word of a line (an explicit list on
///   purpose: no generic stripping of و/ف, since words like فشل، في، فارغة، وعد، ولد must stay intact).
/// - `WAW_FA_IF`, `BARE_ELSE`: NOT keywords, but a statement that starts with them gets a friendly error.
/// - `CANONICAL_SPELLING`: what the formatter writes for a normalized spelling (synonyms, hamza variants, the prefixed `ليكن`).
///   Agreement forms (لتكن، تقل، تساوي، لها، مرة...) are NOT listed: they are grammar, so the formatter keeps them as written.
/// - `comparison_word`: the first word of `أكبر من` etc.
pub use crate::words::{comparison_word, BARE_ELSE, CANONICAL_SPELLING, KEYWORDS, LINE_START_LET, LINE_START_WHILE, WAW_FA_IF};

/// Canonical text for a keyword written as `normalized` (identity when already canonical).
pub fn canonical_spelling(normalized: &str) -> &str {
    CANONICAL_SPELLING.iter().find(|(from, _)| *from == normalized).map(|(_, to)| *to).unwrap_or(normalized)
}

/// Is this normalized word one of the prose style's own words (`اجعل`)? The prose form of a definition may leave out the `=`.
pub fn is_prose_word(normalized: &str) -> bool {
    crate::words::PROSE_KEYWORDS.iter().any(|(w, _)| *w == normalized)
}

/// Look up a keyword by its *normalized* spelling.
pub fn keyword(normalized: &str) -> Option<Kw> {
    KEYWORDS
        .iter()
        .find(|(_, spellings)| spellings.contains(&normalized))
        .map(|(kw, _)| *kw)
}

/// Canonical Arabic spelling of a keyword (for error messages).
pub fn kw_spelling(kw: Kw) -> &'static str {
    KEYWORDS
        .iter()
        .find(|(k, _)| *k == kw)
        .map(|(_, s)| s[0])
        .unwrap_or("?")
}

/// Render a non-negative integer string's ASCII digits in the given style.
pub fn digits(s: &str, style: DigitStyle) -> String {
    match style {
        DigitStyle::Western => s.to_string(),
        DigitStyle::Arabic => s
            .chars()
            .map(|c| match c {
                '0'..='9' => char::from_u32('٠' as u32 + (c as u32 - '0' as u32)).unwrap(),
                '.' => '٫',
                other => other,
            })
            .collect(),
    }
}

/// The Nahj word for an English keyword a beginner may type, and a small correct example: (word, example). Used by error messages
/// only (`english_hint`): an English word stays an ordinary name in the language.
fn english_word(word: &str) -> Option<(&'static str, &'static str)> {
    ENGLISH.iter().find(|e| e.0 == word).map(|e| (e.1, e.2))
}

/// (English word, the Nahj word, example). All constants: a `match` arm of `format!` per word was 3 KB of the wasm.
static ENGLISH: &[(&str, &str, &str)] = {
    macro_rules! cond {
        ($e:literal, $($w:expr),+) => {
            ($e, concat!($($w),+), concat!($($w),+, " 5 > 3"))
        };
    }
    macro_rules! from {
        ($e:literal, $w:expr) => {
            ($e, $w, concat!(w!(kw.for), " رقم ", w!(kw.from), " 1 ", w!(kw.to), " 3"))
        };
    }
    macro_rules! alone {
        ($e:literal, $w:expr) => {
            ($e, $w, $w)
        };
    }
    macro_rules! then {
        ($e:literal, $w:expr, $($x:expr),+) => {
            ($e, $w, concat!($($x),+))
        };
    }
    &[
        then!("print", w!(kw.say), w!(kw.say), " \"مرحبا\""),
        then!("input", w!(fn.ask), w!(kw.let), " اسم = ", w!(fn.ask), " \"ما اسمك؟ \""),
        cond!("if", w!(kw.if)),
        cond!("elif", w!(kw.else), " ", w!(kw.if)),
        alone!("else", w!(kw.else)),
        from!("for", w!(kw.for)),
        from!("range", w!(kw.from)),
        then!("while", w!(kw.while), w!(kw.while), " عدد < 10"),
        then!("def", w!(kw.define), w!(kw.define), " مربع عدد"),
        then!("function", w!(kw.define), w!(kw.define), " مربع عدد"),
        then!("return", w!(kw.return), w!(kw.return), " 5"),
        alone!("break", w!(kw.break)),
        alone!("continue", w!(kw.continue)),
        then!("let", w!(kw.let), w!(kw.let), " عمر = 20"),
        then!("var", w!(kw.let), w!(kw.let), " عمر = 20"),
        then!("const", w!(kw.const), w!(kw.const), " عمر = 20"),
        then!("import", w!(kw.use), w!(kw.use), " ", w!(mod.math)),
        then!("class", w!(kw.type), w!(kw.type), " طالب ", w!(kw.has), " اسم"),
        then!("try", w!(kw.try), w!(kw.let), " نص = ", w!(kw.try), " ", w!(lib.files.read), " \"ملف\""),
        then!("switch", w!(kw.match), w!(kw.match), " عدد"),
        then!("true", w!(kw.true), w!(kw.let), " جاهز = ", w!(kw.true)),
        then!("false", w!(kw.false), w!(kw.let), " جاهز = ", w!(kw.false)),
        then!("and", w!(kw.and), w!(kw.if), " 5 > 3 ", w!(kw.and), " 2 > 1"),
        then!("or", w!(kw.or), w!(kw.if), " 5 > 3 ", w!(kw.or), " 2 > 1"),
        then!("not", w!(kw.not), w!(kw.if), " ", w!(kw.not), " ", w!(kw.false)),
        then!("none", concat!(w!(kw.no), " ", w!(ctx.nothing)), w!(kw.let), " نتيجة = ", w!(kw.no), " ", w!(ctx.nothing)),
        then!("len", w!(fn.len), w!(kw.say), " ", w!(fn.len), " \"نهج\""),
    ]
};

/// The help line for an English keyword in an error, unless the program `src` names something so itself.
pub fn english_hint(name: &str, src: &str) -> Option<String> {
    let (word, example) = english_word(&name.to_ascii_lowercase())?;
    let names_it = src.lines().any(|l| {
        // only what the line defines: `ليكن س = input(...)` uses the word, and `لكل س في range` too
        let l = l.split('=').next().unwrap_or("");
        let mut words = l.split(|c: char| !(c.is_alphanumeric() || c == '_' || crate::lexer::is_ignorable_in_ident(c))).filter(|w| !w.is_empty());
        match words.next().and_then(|w| keyword(&crate::lexer::normalize_ident(w))) {
            Some(Kw::Let | Kw::Const | Kw::Define | Kw::Modify | Kw::Type) => words.any(|w| w == name),
            Some(Kw::For) => words.next() == Some(name),
            _ => false,
        }
    });
    (!names_it).then(|| format!("«{name}» تُكتب في نهج «{word}»، مثال: {example}"))
}

/// `english_hint` for the first word of the source line that holds byte `at`.
pub fn english_line_hint(src: &str, at: usize) -> Option<String> {
    let at = at.min(src.len());
    let start = src.as_bytes()[..at].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let line = src.get(start..)?.lines().next()?.trim_start();
    let end = line.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(line.len());
    english_hint(&line[..end], src)
}

/// `english_hint` for an English operator or value further along that line (`إذا س > 0 and س < 5`), outside text and comments.
pub fn english_mid_hint(src: &str, at: usize) -> Option<String> {
    let at = at.min(src.len());
    let start = src.as_bytes()[..at].iter().rposition(|b| *b == b'\n').map_or(0, |i| i + 1);
    let line = src.get(start..)?.lines().next()?;
    for part in line.split('"').step_by(2) {
        let code = part.split('#').next().unwrap_or("");
        let code = code.split("--").next().unwrap_or("");
        let hint = code
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| matches!(*w, "and" | "or" | "not" | "True" | "False" | "None"))
            .find_map(|w| english_hint(w, src));
        if hint.is_some() || code.len() < part.len() {
            return hint;
        }
    }
    None
}

/// The optional grammar-as-meaning pieces (`parser/nahw.rs`, `قرارات/قطع.md`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Nahw {
    /// `المجموع هو ...`: a permanent definition.
    pub huwa: bool,
    /// `ليكن ك = بعد أضف 5 إلى ق`: a changed copy.
    pub baad: bool,
    /// Aggregates over a list go on from what they last saw (`live.rs`).
    pub hayy: bool,
}

/// The one table: every piece is off until Majdi decides.
pub const NAHW_DEFAULT: Nahw = Nahw { huwa: false, baad: false, hayy: false };

static NAHW_RUN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
thread_local! {
    static NAHW_HERE: std::cell::Cell<Option<Nahw>> = const { std::cell::Cell::new(None) };
}

impl Nahw {
    fn bits(self) -> u8 {
        self.huwa as u8 | (self.baad as u8) << 1 | (self.hayy as u8) << 2
    }
}

/// The switches of this run: what this thread set for itself, else the run's (the command line), else the table.
pub fn nahw() -> Nahw {
    NAHW_HERE.with(|c| c.get()).unwrap_or_else(|| {
        let b = NAHW_RUN.load(std::sync::atomic::Ordering::Relaxed) | NAHW_DEFAULT.bits();
        Nahw { huwa: b & 1 != 0, baad: b & 2 != 0, hayy: b & 4 != 0 }
    })
}

/// For every thread of the run (the command line: imported files are parsed where they are imported).
pub fn set_nahw_for_run(n: Nahw) {
    NAHW_RUN.store(n.bits(), std::sync::atomic::Ordering::Relaxed);
}

/// For this thread only (tests); `None` goes back to the run's.
pub fn set_nahw_here(n: Option<Nahw>) {
    NAHW_HERE.with(|c| c.set(n));
}
