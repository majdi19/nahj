//! `ابنِ`: a program as ONE executable. The built file is a copy of this runtime with the program's source files appended;
//! at start the runtime looks for them at its own end. Layout: `[runtime][files][u64 length of files][MAGIC]`, where
//! `files` is a list of (u32 length, bytes) pairs: name, text. The first entry is the run options (name = the pieces
//! switched on), the second the main program. Names are relative to the main program's folder, with `/`.
//!
//! In a built program `استخدم` reads ONLY these files, never the disk around the executable (`find` and `read`, asked by
//! `interp::find_entry` and by the three places that read a module).
//! Removing the feature: delete this file, its hooks, and the `ابنِ` command of main.rs.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use crate::config;
use crate::lexer::{self, normalize_ident};
use crate::span::{FileId, SourceMap};
use crate::token::Tok;

const MAGIC: &[u8; 16] = b"\0NOON-PROGRAM-1\0";

pub struct Program {
    /// `هو,بعد,حي,تذكر`: the optional pieces the program was built with.
    pub options: String,
    /// (name, text); the first is the main program.
    pub files: Vec<(String, String)>,
}

static LOADED: OnceLock<Program> = OnceLock::new();

/// The program this process was built from, if it is a built program.
pub fn loaded() -> Option<&'static Program> {
    LOADED.get()
}

/// Look at the end of the running executable (16 bytes when it is the plain runtime). `Err`: a built program that is damaged.
pub fn load_own() -> Result<Option<&'static Program>, ()> {
    let Ok(mut f) = std::env::current_exe().and_then(File::open) else { return Ok(None) };
    let Ok(len) = f.seek(SeekFrom::End(0)) else { return Ok(None) };
    let mut tail = [0u8; 24];
    if len < 24 || f.seek(SeekFrom::End(-24)).is_err() || f.read_exact(&mut tail).is_err() || &tail[8..] != MAGIC {
        return Ok(None);
    }
    let n = u64::from_le_bytes(tail[..8].try_into().map_err(|_| ())?);
    if n > len - 24 {
        return Err(());
    }
    f.seek(SeekFrom::Start(len - 24 - n)).map_err(|_| ())?;
    let mut data = vec![0u8; n as usize];
    f.read_exact(&mut data).map_err(|_| ())?;
    let p = decode(&data).ok_or(())?;
    Ok(Some(LOADED.get_or_init(|| p)))
}

fn decode(mut d: &[u8]) -> Option<Program> {
    fn take(d: &mut &[u8]) -> Option<String> {
        let n = u32::from_le_bytes(d.get(..4)?.try_into().ok()?) as usize;
        let s = d.get(4..4 + n)?;
        *d = &d[4 + n..];
        String::from_utf8(s.to_vec()).ok()
    }
    let (options, _) = (take(&mut d)?, take(&mut d)?);
    let mut files = Vec::new();
    while !d.is_empty() {
        files.push((take(&mut d)?, take(&mut d)?));
    }
    (!files.is_empty()).then_some(Program { options, files })
}

fn encode(p: &Program) -> Vec<u8> {
    let mut data = Vec::new();
    let head = (p.options.clone(), String::new());
    for (a, b) in std::iter::once(&head).chain(p.files.iter()) {
        for s in [a, b] {
            data.extend_from_slice(&(s.len() as u32).to_le_bytes());
            data.extend_from_slice(s.as_bytes());
        }
    }
    let n = data.len() as u64;
    data.extend_from_slice(&n.to_le_bytes());
    data.extend_from_slice(MAGIC);
    data
}

/// The plain names along a relative path (`./a/b` = a, b).
fn parts(p: &Path) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::Normal(s) => out.push(s.to_string_lossy().into_owned()),
            _ => return None,
        }
    }
    Some(out)
}

/// `find_entry` of a built program: the folder or source file called `name` in `dir`, among the bundled files.
pub(crate) fn find(p: &Program, dir: &Path, name: &str, want_dir: bool) -> Option<PathBuf> {
    let want = normalize_ident(name);
    let at = parts(dir)?;
    for (key, _) in &p.files {
        let segs: Vec<&str> = key.split('/').collect();
        if segs.len() <= at.len() || segs.iter().zip(&at).any(|(a, b)| *a != b.as_str()) {
            continue;
        }
        let entry = Path::new(segs[at.len()]);
        let last = segs.len() == at.len() + 1;
        let stem = if want_dir {
            (!last).then(|| entry.as_os_str())
        } else {
            (last && entry.extension().is_some_and(config::is_source_ext)).then(|| entry.file_stem()).flatten()
        };
        if stem.is_some_and(|s| normalize_ident(&s.to_string_lossy()) == want) {
            return Some(dir.join(entry));
        }
    }
    None
}

/// The text of a module file: from the bundle in a built program, from the disk otherwise.
pub(crate) fn read(path: &Path) -> io::Result<String> {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = loaded() {
        let key = parts(path).map(|v| v.join("/"));
        return p.files.iter().find(|f| Some(&f.0) == key.as_ref()).map(|f| f.1.clone()).ok_or_else(|| io::ErrorKind::NotFound.into());
    }
    std::fs::read_to_string(path)
}

/// The names after `استخدم`, wherever the lines are written (one word each: the language has no dotted imports).
fn uses(text: &str) -> Vec<String> {
    let Ok(toks) = lexer::lex(text, FileId(0)) else { return Vec::new() };
    toks.windows(2)
        .filter_map(|w| match (&w[0].tok, &w[1].tok) {
            (Tok::Kw(config::Kw::Use), Tok::Ident(n)) => Some(n.clone()),
            _ => None,
        })
        .collect()
}

/// The source file `استخدم name` written in a file of `dir` loads, as the interpreter would find it. None: nothing on disk
/// (a built-in module, or a missing one, which the built program reports exactly as a run does).
fn resolve(dir: &Path, name: &str) -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "packs")]
    {
        use crate::packs::{locate, Found};
        Ok(match locate(dir, name) {
            Some(Found::File(f)) => Some(f),
            #[cfg(not(target_arch = "wasm32"))]
            Some(Found::Pack(f)) => {
                // the pack rules (size limit) are checked now, not by the person who receives the program
                crate::packs::open(Found::Pack(f.clone()), name, Default::default()).map_err(|d| d.message.clone())?;
                Some(f)
            }
            #[cfg(not(target_arch = "wasm32"))]
            Some(Found::Empty) => return Err(format!("لا يوجد في المجلد «{name}» الملف الذي يصف الحزمة. أنشئ ملف وصف الحزمة داخل هذا المجلد، أو تأكد أنك اخترت المجلد الصحيح.")),
            _ => None,
        })
    }
    #[cfg(not(feature = "packs"))]
    Ok(crate::interp::find_entry(dir, name, false))
}

/// The main program and every source file it imports, directly or not. `sm` receives each file, so that the caller can
/// show errors under their lines; a file that does not parse stops the build.
pub fn collect(main: &Path, sm: &mut SourceMap) -> Result<Vec<(String, String)>, Vec<crate::diag::Diagnostic>> {
    let fail = |m: String| vec![crate::diag::Diagnostic::error("X017", Default::default(), m)];
    let root = match main.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = main.file_name().ok_or_else(|| fail("الاسم الذي كتبته ليس اسم ملف صحيحًا. اكتب اسم الملف كاملًا كما هو بلا مسافات زائدة.".into()))?.to_string_lossy().into_owned();
    let mut files: Vec<(String, String)> = Vec::new();
    let mut todo = vec![(name, root.join(main.file_name().unwrap_or_default()))];
    while let Some((key, path)) = todo.pop() {
        if files.iter().any(|f| f.0 == key) {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|_| fail(format!("تعذّرت قراءة «{}» (يلزم ترميز UTF-8).", path.display())))?;
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string();
        let id = sm.add(key.clone(), text.clone());
        // the first file is the program; the others are modules
        let parse = if files.is_empty() { crate::parser::parse } else { crate::parser::parse_module };
        parse(&text, id)?;
        let dir = match path.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        for used in uses(&text) {
            let Some(file) = resolve(&dir, &used).map_err(fail)? else { continue };
            // inside the project: its place there; outside it (a pack beside the runtime): `حزم/NAME/file`
            let rel = match file.strip_prefix(&root).ok().and_then(parts) {
                Some(v) => v,
                None => {
                    let v: Vec<String> = file.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                    v[v.len().saturating_sub(3)..].to_vec()
                }
            };
            todo.push((rel.join("/"), file));
        }
        files.push((key, text));
    }
    Ok(files)
}

/// Write the executable: the runtime at `runtime` followed by the program.
pub fn write(runtime: &Path, out: &Path, program: &Program) -> io::Result<u64> {
    let mut data = std::fs::read(runtime)?;
    data.extend_from_slice(&encode(program));
    // through a temporary file, so that a failed write never leaves half a program under the real name
    let mut tmp = out.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, &data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    if let Err(e) = std::fs::rename(&tmp, out) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(data.len() as u64)
}
