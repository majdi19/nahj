//! Native file helpers of `os` (نظام / تشغيل) and `pathlib` (مسارات). Paths are plain texts.
//! os: working folder, list a folder, exists / is file / is folder / join / basename / dirname /
//! splitext / absolute / size, environment variable, separators.
//! pathlib (functions that take a path text): exists, is_file, is_dir, read_text, joinpath, iterdir,
//! resolve, cwd. Not native: everything that changes the disk (remove, rename, mkdir, write_text),
//! processes (system), `walk`, `stat`, the `Path` classes. Files can be written with نهج's `ملفات`.

use std::path::{Component, Path, PathBuf};

use super::*;

pub static OS_TABLE: &[(&str, Item)] = &[
    ("getcwd", Item::F(getcwd)),
    ("listdir", Item::F(listdir)),
    ("getenv", Item::F(getenv)),
    ("path.exists", Item::F(exists)),
    ("path.isfile", Item::F(isfile)),
    ("path.isdir", Item::F(isdir)),
    ("path.join", Item::F(join)),
    ("path.basename", Item::F(basename)),
    ("path.dirname", Item::F(dirname)),
    ("path.splitext", Item::F(splitext)),
    ("path.abspath", Item::F(abspath)),
    ("path.getsize", Item::F(getsize)),
    ("sep", Item::K(|| Value::str(std::path::MAIN_SEPARATOR_STR))),
    ("linesep", Item::K(|| Value::str(if cfg!(windows) { "\r\n" } else { "\n" }))),
    ("curdir", Item::K(|| Value::str("."))),
    ("pardir", Item::K(|| Value::str(".."))),
    ("devnull", Item::K(|| Value::str(if cfg!(windows) { "nul" } else { "/dev/null" }))),
    ("name", Item::K(|| Value::str(if cfg!(windows) { "nt" } else { "posix" }))),
];

pub static PATHLIB_TABLE: &[(&str, Item)] = &[
    ("Path.exists", Item::F(exists)),
    ("Path.is_file", Item::F(isfile)),
    ("Path.is_dir", Item::F(isdir)),
    ("Path.read_text", Item::F(read_text)),
    ("Path.joinpath", Item::F(join)),
    ("Path.iterdir", Item::F(iterdir)),
    ("Path.resolve", Item::F(abspath)),
    ("Path.cwd", Item::F(getcwd)),
];

fn io_err(e: std::io::Error, p: &str) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("لم يُعثر على «{p}»"),
        std::io::ErrorKind::PermissionDenied => format!("لا صلاحية للوصول إلى «{p}»"),
        std::io::ErrorKind::InvalidData => format!("«{p}» ليس نصًا بترميز UTF-8"),
        std::io::ErrorKind::Unsupported => "هذه الميزة غير متاحة عند تشغيل البرنامج في المتصفح".to_string(),
        _ => format!("لم يستطع البرنامج الوصول إلى «{p}». السبب: {e}"),
    }
}

fn path_arg(a: &[Value]) -> Result<&str, String> {
    arity(a, 1, 1)?;
    text(&a[0])
}

fn getcwd(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 0)?;
    std::env::current_dir().map(|p| Value::string(p.display().to_string())).map_err(|e| io_err(e, "."))
}

fn names_of(p: &str) -> Result<Value, String> {
    let rd = std::fs::read_dir(if p.is_empty() { "." } else { p }).map_err(|e| io_err(e, p))?;
    let mut out = Vec::new();
    for e in rd {
        let e = e.map_err(|e| io_err(e, p))?;
        out.push(Value::string(e.file_name().to_string_lossy().to_string()));
    }
    Ok(Value::list(out))
}

fn listdir(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 0, 1)?;
    names_of(a.first().map(text).transpose()?.unwrap_or("."))
}

fn iterdir(_: &mut Interp<'_>, a: &[Value]) -> Res {
    names_of(path_arg(a)?)
}

fn getenv(it: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, 2)?;
    match std::env::var(text(&a[0])?) {
        Ok(v) => Ok(Value::string(v)),
        Err(_) => Ok(a.get(1).cloned().unwrap_or_else(|| it.make_none())),
    }
}

fn exists(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::Bool(Path::new(path_arg(a)?).exists()))
}

fn isfile(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::Bool(Path::new(path_arg(a)?).is_file()))
}

fn isdir(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::Bool(Path::new(path_arg(a)?).is_dir()))
}

fn read_text(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let p = path_arg(a)?;
    std::fs::read_to_string(p).map(Value::string).map_err(|e| io_err(e, p))
}

fn getsize(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let p = path_arg(a)?;
    let n = std::fs::metadata(p).map_err(|e| io_err(e, p))?.len();
    i64::try_from(n).map(Value::Int).map_err(|_| overflow())
}

fn join(_: &mut Interp<'_>, a: &[Value]) -> Res {
    arity(a, 1, usize::MAX)?;
    let mut p = PathBuf::from(text(&a[0])?);
    for x in &a[1..] {
        p.push(text(x)?);
    }
    Ok(Value::string(p.display().to_string()))
}

fn is_sep(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// (head, tail) split at the last separator, like `os.path.split`.
fn split(p: &str) -> (&str, &str) {
    let cut = p.rfind(is_sep).map_or(0, |i| i + 1);
    (&p[..cut], &p[cut..])
}

fn basename(_: &mut Interp<'_>, a: &[Value]) -> Res {
    Ok(Value::str(split(path_arg(a)?).1))
}

fn dirname(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let head = split(path_arg(a)?).0;
    let trimmed = head.trim_end_matches(is_sep);
    Ok(Value::str(if trimmed.is_empty() { head } else { trimmed }))
}

fn splitext(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let p = path_arg(a)?;
    let (head, tail) = split(p);
    let dot = tail.rfind('.').filter(|&i| tail[..i].chars().any(|c| c != '.'));
    let cut = head.len() + dot.unwrap_or(tail.len());
    Ok(Value::list(vec![Value::str(&p[..cut]), Value::str(&p[cut..])]))
}

fn abspath(_: &mut Interp<'_>, a: &[Value]) -> Res {
    let p = path_arg(a)?;
    let full = if Path::new(p).is_absolute() {
        PathBuf::from(p)
    } else {
        std::env::current_dir().map_err(|e| io_err(e, "."))?.join(p)
    };
    let mut out = PathBuf::new();
    for c in full.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !matches!(out.components().next_back(), Some(Component::RootDir | Component::Prefix(_)) | None) {
                    out.pop();
                }
            }
            c => out.push(c.as_os_str()),
        }
    }
    Ok(Value::string(out.display().to_string()))
}
