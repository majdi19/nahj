//! Packs (`قرارات/حزم-مواصفة.md`, hook H1): where `استخدم NAME` finds a source file, and what two imports may share.
//! The tree interpreter and the VM compiler both ask `locate` / `open`; nothing else knows about packs.
//!
//! Order: `NAME.nahj` next to the importing file, then `حزم/NAME/NAME.nahj` there, then the same folder beside the
//! executable, then the packs the host gave (`add`, the web). A name is only ever matched against directory entries
//! (never joined into a path), so no name can leave the pack folder.
//! A package that may hold no non-ASCII path (the Store) ships `packs/names.txt` + `packs/<folder>/<folder>.nahj` instead of
//! `حزم/NAME/NAME.nahj`: the Arabic folder is tried first, then that one (`in_ascii_pack_folder`).
//! Removing the feature: delete this file and its three callers (interp/modules.rs, vm/compiler.rs, wasm.rs).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::config::{self, PACK_DIR, PACK_DIR_ASCII, PACK_INDEX_ASCII};
use crate::diag::Diagnostic;
use crate::interp::find_entry;
use crate::span::{FileId, Span};
use crate::value::Value;

/// The largest pack. A file of the user's own next to the program has no limit.
pub const MAX_PACK_BYTES: usize = 48 * 1024;

/// Packs given by the host (name, source). The web has no files.
static MEMORY: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

pub(crate) enum Found {
    /// the user's own file next to the program
    File(PathBuf),
    /// a file inside a pack folder
    #[cfg(not(target_arch = "wasm32"))]
    Pack(PathBuf),
    Memory(String, String),
    /// the pack folder is there and its source file is not
    #[cfg(not(target_arch = "wasm32"))]
    Empty,
}

/// A source ready to parse. `key` identifies the module (one load per key, and cycle detection).
pub(crate) struct Source {
    pub key: PathBuf,
    pub label: String,
    pub text: String,
    pub is_pack: bool,
}

/// One word: no separator, no drive letter, no `..`.
fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.chars().any(|c| matches!(c, '/' | '\\' | '.' | ':' | '\0') || c.is_whitespace())
}

/// Give (or replace) a pack kept in memory; false when the name is not a single word.
pub fn add(name: &str, text: &str) -> bool {
    let name = crate::lexer::normalize_ident(name);
    if !valid_name(&name) {
        return false;
    }
    if let Ok(mut m) = MEMORY.lock() {
        m.retain(|p| p.0 != name);
        m.push((name, text.to_string()));
    }
    true
}

/// The names a program imports with one word (`استخدم NAME`), in order, without running it.
pub fn used_names(src: &str) -> Vec<String> {
    use crate::token::Tok;
    let Ok(toks) = crate::lexer::lex(src, crate::span::FileId(0)) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for w in toks.windows(2) {
        if let (Tok::Kw(config::Kw::Use), Tok::Ident(name)) = (&w[0].tok, &w[1].tok) {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn in_pack_folder(root: &Path, name: &str) -> Option<Found> {
    in_arabic_pack_folder(root, name).or_else(|| in_ascii_pack_folder(root, name))
}

#[cfg(not(target_arch = "wasm32"))]
fn in_arabic_pack_folder(root: &Path, name: &str) -> Option<Found> {
    let pack = find_entry(&find_entry(root, PACK_DIR, true)?, name, true)?;
    Some(match find_entry(&pack, name, false) {
        Some(file) => Found::Pack(file),
        None => Found::Empty,
    })
}

/// The all-ASCII layout (`packs/names.txt`, `packs/<folder>/<folder>.nahj`). The folder name comes from the index file and is
/// checked to be letters, digits, `_` or `-`, so a name still cannot leave the pack folder.
#[cfg(not(target_arch = "wasm32"))]
fn in_ascii_pack_folder(root: &Path, name: &str) -> Option<Found> {
    if crate::bundle::loaded().is_some() {
        return None;
    }
    let dir = root.join(PACK_DIR_ASCII);
    let index = std::fs::read_to_string(dir.join(PACK_INDEX_ASCII)).ok()?;
    let want = crate::lexer::normalize_ident(name);
    let folder = index
        .lines()
        .filter_map(|l| l.split_once('='))
        .find(|(n, _)| crate::lexer::normalize_ident(n.trim().trim_start_matches('\u{feff}')) == want)
        .map(|(_, f)| f.trim())?;
    if folder.is_empty() || !folder.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
        return None;
    }
    let pack = dir.join(folder);
    if !pack.is_dir() {
        return None;
    }
    let file = pack.join(format!("{folder}.{}", config::FILE_EXT));
    Some(if file.is_file() { Found::Pack(file) } else { Found::Empty })
}

/// The pack folders: beside the importing file, the folder a pack sits in (for its dependencies), and beside the executable.
#[cfg(not(target_arch = "wasm32"))]
fn in_folders(dir: &Path, name: &str) -> Option<Found> {
    if let Some(f) = in_pack_folder(dir, name) {
        return Some(f);
    }
    let want = crate::lexer::normalize_ident(PACK_DIR);
    let root = dir.parent().filter(|p| p.file_name().is_some_and(|n| crate::lexer::normalize_ident(&n.to_string_lossy()) == want || n.to_string_lossy() == PACK_DIR_ASCII));
    if let Some(f) = root.and_then(|p| in_pack_folder(p.parent()?, name)) {
        return Some(f);
    }
    // a built program carries the packs it needs under its own folder
    if crate::bundle::loaded().is_some() {
        return in_pack_folder(Path::new("."), name);
    }
    in_pack_folder(&program_dir(&std::env::current_exe().ok()?)?, name)
}

/// The folder of the shipped Python component, inside the program folder (defined at the crate root for the default build).
pub use crate::PYTHON_DIR;

/// Where the program's own files (packs) are: the executable's folder, or the one above it for the Python component,
/// which sits in `python\` beside its runtime.
#[cfg(not(target_arch = "wasm32"))]
fn program_dir(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let component = exe.file_stem().is_some_and(|n| n.eq_ignore_ascii_case("lang0-python")) && dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(PYTHON_DIR));
    if component { dir.parent() } else { Some(dir) }.map(Path::to_path_buf)
}

/// Where `استخدم name` written in a file of `dir` would load from.
pub(crate) fn locate(dir: &Path, name: &str) -> Option<Found> {
    if !valid_name(name) {
        return None;
    }
    if let Some(file) = find_entry(dir, name, false) {
        return Some(Found::File(file));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(f) = in_folders(dir, name) {
        return Some(f);
    }
    let want = crate::lexer::normalize_ident(name);
    let m = MEMORY.lock().ok()?;
    m.iter().find(|p| p.0 == want).map(|p| Found::Memory(p.0.clone(), p.1.clone()))
}

fn broken(span: Span, name: &str, what: &str, help: &str) -> Box<Diagnostic> {
    Box::new(Diagnostic::error("X017", span, format!("{what} «{name}».")).with_help(help.to_string()))
}

fn too_big(span: Span, name: &str, bytes: u64) -> Box<Diagnostic> {
    Box::new(
        Diagnostic::error("X017", span, format!("الحزمة «{name}» أكبر من المسموح: {bytes} بايت، والحد {MAX_PACK_BYTES}."))
            .with_help("أعد تنزيل الحزمة من مصدرها، أو قسّمها إلى حزم أصغر إن كانت لك."),
    )
}

/// Read what `locate` found.
pub(crate) fn open(found: Found, name: &str, span: Span) -> Result<Source, Box<Diagnostic>> {
    let (key, label, text, is_pack) = match found {
        Found::File(file) => from_file(file, false, name, span)?,
        #[cfg(not(target_arch = "wasm32"))]
        Found::Pack(file) => from_file(file, true, name, span)?,
        Found::Memory(pack, text) => {
            if text.len() > MAX_PACK_BYTES {
                return Err(too_big(span, name, text.len() as u64));
            }
            let label = format!("{PACK_DIR}/{pack}.{}", config::FILE_EXT);
            (PathBuf::from(&label), label, text, true)
        }
        #[cfg(not(target_arch = "wasm32"))]
        Found::Empty => {
            return Err(broken(span, name, "مجلد الحزمة موجود وملفها مفقود:", "يجب أن يضم المجلد ملفًا باسم الحزمة. أعد تثبيتها."));
        }
    };
    let text = match text.strip_prefix('\u{FEFF}') {
        Some(t) => t.to_string(),
        None => text,
    };
    Ok(Source { key, label, text, is_pack })
}

fn from_file(file: PathBuf, is_pack: bool, name: &str, span: Span) -> Result<(PathBuf, String, String, bool), Box<Diagnostic>> {
    #[cfg(not(target_arch = "wasm32"))]
    if is_pack {
        let bytes = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        if bytes > MAX_PACK_BYTES as u64 {
            return Err(too_big(span, name, bytes));
        }
    }
    let text = crate::bundle::read(&file)
        .map_err(|_| broken(span, name, "تعذّرت قراءة ملف الوحدة", "تحقّق من وجود الملف وترميزه بـ UTF-8."))?;
    Ok((std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone()), file.display().to_string(), text, is_pack))
}

/// A syntax error inside a pack: say whose it is and where it was imported.
pub(crate) fn inside_pack(d: Diagnostic, name: &str, span: Span) -> Diagnostic {
    d.with_label(span, format!("الخطأ في الحزمة «{name}» التي استوردتها هنا. أعد تثبيتها أو احذفها."))
}

/// What each file's `استخدم` lines have brought in so far: (the importing file, name, module, value, from a pack).
#[derive(Default)]
pub(crate) struct Imports(Vec<(FileId, String, String, Value, bool)>);

impl Imports {
    /// Record `name` from `module`. `Err` when another module already brought a different thing of that name to this file
    /// and one of the two is a pack; between the user's own files and built-in modules the last one wins, as without packs.
    /// Names that start with `_` are the module's own business and never clash.
    pub(crate) fn take(&mut self, file: FileId, name: &str, module: &str, pack: bool, value: &Value, span: Span) -> Result<(), Box<Diagnostic>> {
        if name.starts_with('_') {
            return Ok(());
        }
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == file && e.1 == name) {
            let same = e.2 == module || crate::value::values_eq(&e.3, value);
            if !same && (pack || e.4) {
                return Err(Box::new(
                    Diagnostic::error("X017", span, format!("الاسم «{name}» موجود في وحدتين هما «{}» و«{module}».", e.2))
                        .with_help("إحدى الوحدتين حزمة، ولا يجري الاختيار تلقائيًا. استورد إحداهما فقط، أو غيّر الاسم في وحدتك."),
                ));
            }
            // the same thing again keeps the pack mark; a different thing replaces it
            e.4 = pack || (same && e.4);
            e.2 = module.to_string();
            e.3 = value.clone();
            return Ok(());
        }
        self.0.push((file, name.to_string(), module.to_string(), value.clone(), pack));
        Ok(())
    }
}
