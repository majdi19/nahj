//! File builtins (also reachable as module `ملفات`). Paths are relative to the main
//! program file's directory. Failures are returned as `فشل` with an Arabic message.

use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::rc::Rc;

use super::{bad_arg, sig};
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub static FILES_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.files.read), f: f_read },
    BuiltinFn { name: w!(lib.files.read_lines), f: f_read_lines },
    BuiltinFn { name: w!(lib.files.write), f: f_write },
    BuiltinFn { name: w!(lib.files.append), f: f_append },
    BuiltinFn { name: w!(lib.files.exists), f: f_exists },
    BuiltinFn { name: w!(lib.files.read_bytes), f: f_read_bytes },
    BuiltinFn { name: w!(lib.files.write_bytes), f: f_write_bytes },
];

fn path_arg(it: &Interp<'_>, fname: &str, v: &Value, span: Span) -> R<(String, PathBuf)> {
    match v {
        Value::Str(s) => {
            if s.trim().is_empty() || s.contains('\0') {
                return Err(it.x020(span, &format!("المسار الذي مرّرته إلى «{fname}» فارغ أو غير صالح.")).into());
            }
            Ok((s.to_string(), it.main_dir.join(&**s)))
        }
        other => Err(bad_arg(fname, span, other, "نص هو مسار الملف")),
    }
}

fn io_message(path: &str, e: &std::io::Error, writing: bool) -> String {
    match e.kind() {
        ErrorKind::NotFound => {
            if writing {
                format!("لم يُعثر على مجلد كتابة الملف «{path}»")
            } else {
                format!("الملف «{path}» غير موجود")
            }
        }
        ErrorKind::Unsupported => format!("الملفات غير متاحة بالمتصفح («{path}»)"),
        ErrorKind::PermissionDenied => format!("لا صلاحية للوصول إلى الملف «{path}»"),
        ErrorKind::InvalidData => format!("الملف «{path}» ليس نصًا صالحًا (يلزم ترميز UTF-8)"),
        _ => format!("تعذّرت {} الملف «{path}»", if writing { "كتابة" } else { "قراءة" }),
    }
}

/// The pre-check of the memory limit before a file is read whole.
fn room(full: &PathBuf, span: Span) -> R<()> {
    super::mem::reserve(std::fs::metadata(full).map_or(0, |m| m.len() as usize), span)
}

fn read_text(path: &str, full: &PathBuf) -> Result<String, String> {
    match std::fs::read(full) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(s) => Ok(s.strip_prefix('\u{FEFF}').map(|t| t.to_string()).unwrap_or(s)),
            Err(_) => Err(format!("الملف «{path}» ليس نصًا صالحًا (يلزم ترميز UTF-8)")),
        },
        Err(e) => Err(io_message(path, &e, false)),
    }
}

pub(super) fn f_read(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.files.read), &a, (1, 1), &[], span)?;
    let (p, full) = path_arg(it, w!(lib.files.read), &a.pos[0], span)?;
    room(&full, span)?;
    Ok(match read_text(&p, &full) {
        Ok(t) => it.wrap_success(Value::string(t)),
        Err(m) => it.make_failure(&m),
    })
}

/// The whole file as a `ط8` buffer.
fn f_read_bytes(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.files.read_bytes), &a, (1, 1), &[], span)?;
    let (p, full) = path_arg(it, w!(lib.files.read_bytes), &a.pos[0], span)?;
    room(&full, span)?;
    Ok(match std::fs::read(&full) {
        Ok(data) => it.wrap_success(Value::Buf(Rc::new(Buf { w: 0, data }))),
        Err(e) => it.make_failure(&io_message(&p, &e, false)),
    })
}

fn f_write_bytes(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let name = w!(lib.files.write_bytes);
    sig(name, &a, (1, 1), &[(wn!(kw.in), true)], span)?;
    super::mem::live(&a.pos[0], span)?;
    let data = match &a.pos[0] {
        Value::Buf(b) if b.w == 0 => b.clone(),
        other => return Err(bad_arg(name, span, other, "مخزن من نوع \"ط8\"")),
    };
    let pv = a.prep(wn!(kw.in)).cloned().unwrap_or(Value::Unit);
    let (p, full) = path_arg(it, name, &pv, span)?;
    Ok(match std::fs::write(&full, &data.data) {
        Ok(()) => it.wrap_success(Value::Unit),
        Err(e) => it.make_failure(&io_message(&p, &e, true)),
    })
}

fn f_read_lines(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.files.read_lines), &a, (1, 1), &[], span)?;
    let (p, full) = path_arg(it, w!(lib.files.read_lines), &a.pos[0], span)?;
    room(&full, span)?;
    Ok(match read_text(&p, &full) {
        Ok(t) => it.wrap_success(Value::list(t.lines().map(Value::str).collect())),
        Err(m) => it.make_failure(&m),
    })
}

fn text_and_path(it: &Interp<'_>, fname: &str, a: &Args, span: Span) -> R<(String, PathBuf, String)> {
    sig(fname, a, (1, 1), &[(wn!(kw.in), true)], span)?;
    let text = match &a.pos[0] {
        Value::Str(s) => s.to_string(),
        other => return Err(bad_arg(fname, span, other, w!(type.text))),
    };
    let pv = a.prep(wn!(kw.in)).cloned().unwrap_or(Value::Unit);
    let (p, full) = path_arg(it, fname, &pv, span)?;
    Ok((p, full, text))
}

fn f_write(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let (p, full, text) = text_and_path(it, w!(lib.files.write), &a, span)?;
    Ok(match std::fs::write(&full, text.as_bytes()) {
        Ok(()) => it.wrap_success(Value::Unit),
        Err(e) => it.make_failure(&io_message(&p, &e, true)),
    })
}

fn f_append(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    let (p, full, text) = text_and_path(it, w!(lib.files.append), &a, span)?;
    let r = std::fs::OpenOptions::new().create(true).append(true).open(&full).and_then(|mut f| f.write_all(text.as_bytes()));
    Ok(match r {
        Ok(()) => it.wrap_success(Value::Unit),
        Err(e) => it.make_failure(&io_message(&p, &e, true)),
    })
}

fn f_exists(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
    sig(w!(lib.files.exists), &a, (1, 1), &[], span)?;
    // `موجود` also asks a خيار/نتيجة whether it holds a value
    if let Value::Enum(e) = &a.pos[0] {
        if e.info.builtin {
            return Ok(Value::Bool(e.idx == 0));
        }
    }
    let (_, full) = path_arg(it, w!(lib.files.exists), &a.pos[0], span)?;
    Ok(Value::Bool(full.exists()))
}
