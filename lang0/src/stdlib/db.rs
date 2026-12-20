//! `استخدم قاعدة_بيانات`: a small store in ONE JSON file: values by key, and tables of records. Native builds only.
//!
//! The store is its file: «افتح_قاعدة "ملف.json"» makes it when missing and answers the path as the handle that the other
//! functions take after `في` / `من` (so there is nothing to close). Every call reads the whole file and every change writes
//! the whole file again, to a temporary file next to it that then replaces it (a crash leaves the old file or the new one,
//! never half of one). Limits, on purpose: data of some thousands of records (the file is read and written whole every
//! time), one program at a time (no locking: two programs writing together lose a change), and only what JSON holds:
//! text, numbers, صح/خطأ, lists and dictionaries with text keys (a number used as a key comes back as text; a function or
//! a type of the program is refused). Answers are «نتيجة»: «فشل» with the reason, e.g. a key that is not there.
//!
//! Layout of the file: {"قيم": {key: value}, "جداول": {table: [record, ...]}}. Not in the browser (X030).

use super::sig;
use crate::interp::{Interp, R};
use crate::span::Span;
use crate::value::*;

pub const MODULE: &str = w!(mod.db);

pub static DB_FNS: &[BuiltinFn] = &[
    BuiltinFn { name: w!(lib.db.open), f: f_open },
    BuiltinFn { name: w!(lib.db.put), f: f_put },
    BuiltinFn { name: w!(lib.db.get), f: f_get },
    BuiltinFn { name: w!(lib.db.delete), f: f_delete },
    BuiltinFn { name: w!(lib.db.keys), f: f_keys },
    BuiltinFn { name: w!(lib.db.insert), f: f_insert },
    BuiltinFn { name: w!(lib.db.query), f: f_query },
    BuiltinFn { name: w!(lib.db.remove_rows), f: f_remove_rows },
];

#[cfg(target_arch = "wasm32")]
fn unavailable(name: &str, span: Span) -> R<Value> {
    Err(crate::diag::Diagnostic::error("X030", span, format!("مكتبة «{MODULE}» مش متاحة بالمتصفح: «{name}» بتحفظ بملف على الجهاز، والمتصفح ما بيسمح."))
        .with_help("شغّل البرنامج بنهج على الكمبيوتر.")
        .into())
}

macro_rules! entry {
    ($f:ident, $name:expr, $shape:expr, $body:expr) => {
        fn $f(it: &mut Interp<'_>, a: Args, span: Span) -> R<Value> {
            #[cfg(target_arch = "wasm32")]
            {
                let _ = it;
                sig($name, &a, $shape.0, $shape.1, span)?;
                return unavailable($name, span);
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                sig($name, &a, $shape.0, $shape.1, span)?;
                native::run(it, &a, span, $name, $body)
            }
        }
    };
}

const KW_IN: &str = wn!(kw.in);
const KW_FROM: &str = wn!(kw.from);
const KW_WITH: &str = wn!(kw.with);
const KW_TO: &str = wn!(kw.to);

entry!(f_open, w!(lib.db.open), ((1, 1), &[] as &[(&str, bool)]), native::Op::Open);
entry!(f_put, w!(lib.db.put), ((1, 1), &[(KW_WITH, true), (KW_IN, true)]), native::Op::Put);
entry!(f_get, w!(lib.db.get), ((1, 1), &[(KW_FROM, true)]), native::Op::Get);
entry!(f_delete, w!(lib.db.delete), ((1, 1), &[(KW_FROM, true)]), native::Op::Delete);
entry!(f_keys, w!(lib.db.keys), ((1, 1), &[] as &[(&str, bool)]), native::Op::Keys);
entry!(f_insert, w!(lib.db.insert), ((1, 1), &[(KW_TO, true), (KW_IN, true)]), native::Op::Insert);
entry!(f_query, w!(lib.db.query), ((1, 1), &[(KW_WITH, false), (KW_IN, true)]), native::Op::Query);
entry!(f_remove_rows, w!(lib.db.remove_rows), ((1, 1), &[(KW_WITH, true), (KW_IN, true)]), native::Op::RemoveRows);

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use crate::interp::{Interp, R};
    use crate::seq::Dict;
    use crate::span::Span;
    use crate::stdlib::{bad_arg, mem, nlib};
    use crate::value::*;

    const K_VALUES: &str = "قيم";
    const K_TABLES: &str = "جداول";
    /// A store file bigger than this is refused (the whole file is read each time).
    const LIMIT: u64 = 64 * 1024 * 1024;

    #[derive(Clone, Copy)]
    pub(super) enum Op {
        Open,
        Put,
        Get,
        Delete,
        Keys,
        Insert,
        Query,
        RemoveRows,
    }

    /// What the file holds.
    struct Root {
        values: Dict,
        tables: Dict,
    }

    fn key(s: &str) -> Key {
        Key::Str(Text::from(s))
    }

    fn arg_text<'a>(fname: &str, v: &'a Value, what: &str, span: Span) -> R<&'a str> {
        match v {
            Value::Str(s) if !s.is_empty() => Ok(&**s),
            other => Err(bad_arg(fname, span, other, what)),
        }
    }

    fn io_note(e: &std::io::Error) -> &'static str {
        match e.kind() {
            std::io::ErrorKind::PermissionDenied => "لا تملك صلاحية الوصول إلى هذا الملف",
            std::io::ErrorKind::NotFound => "المجلد غير موجود. أنشئ المجلد أو صحّح مساره",
            _ => "حدث خطأ في نظام الملفات",
        }
    }

    fn load(it: &Interp<'_>, path: &Path, shown: &str) -> Result<Root, String> {
        let meta = match std::fs::metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Root { values: Dict::default(), tables: Dict::default() }),
            Err(e) => return Err(format!("تعذّرت قراءة القاعدة «{shown}»: {}", io_note(&e))),
        };
        if meta.len() > LIMIT {
            return Err(format!("القاعدة «{shown}» أكبر من المسموح ({} م.ب)", LIMIT >> 20));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("تعذّرت قراءة القاعدة «{shown}»: {}", io_note(&e)))?;
        let text = String::from_utf8(bytes).map_err(|_| format!("الملف «{shown}» ليس قاعدة بيانات نهج، لأن محتواه ليس نصًا مكتوبًا بشكل صحيح. اختر ملف قاعدة أنشأه نهج، أو أنشئ قاعدة جديدة."))?;
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
        if text.trim().is_empty() {
            return Ok(Root { values: Dict::default(), tables: Dict::default() });
        }
        let bad = || format!("«{shown}» ليست قاعدة بيانات صالحة في نهج. اكتب قاموسًا فيه مفتاحان هما «{K_VALUES}» و«{K_TABLES}».");
        let Value::Dict(top) = nlib::from_json(it.make_none(), text)? else { return Err(bad()) };
        let part = |k: &str| match top.get(&key(k)) {
            None => Ok(Dict::default()),
            Some(Value::Dict(d)) => Ok((**d).clone()),
            Some(_) => Err(bad()),
        };
        let (values, tables) = (part(K_VALUES)?, part(K_TABLES)?);
        if tables.iter().any(|(_, t)| !matches!(t, Value::List(l) if l.iter().all(|r| matches!(r, Value::Dict(_))))) {
            return Err(bad());
        }
        Ok(Root { values, tables })
    }

    /// Writes next to the file and renames over it: the old file stays whole until the new one is complete.
    fn save(path: &Path, shown: &str, root: Root) -> Result<(), String> {
        let mut top = Dict::default();
        top.insert(key(K_VALUES), Value::Dict(Rc::new(root.values)));
        top.insert(key(K_TABLES), Value::Dict(Rc::new(root.tables)));
        let json = nlib::to_json_pretty(&Value::Dict(Rc::new(top)))?;
        let name = path.file_name().map_or_else(|| "قاعدة".to_string(), |n| n.to_string_lossy().into_owned());
        let tmp = path.with_file_name(format!("{name}.{}.tmp", std::process::id()));
        let written = std::fs::File::create(&tmp).and_then(|mut f| {
            std::io::Write::write_all(&mut f, json.as_bytes())?;
            f.sync_all()
        });
        let r = written.and_then(|()| std::fs::rename(&tmp, path));
        if let Err(e) = r {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("تعذّرت كتابة القاعدة «{shown}»: {}", io_note(&e)));
        }
        Ok(())
    }

    /// `{}` keys must be text, and a record is a dictionary: the one check that every stored value passes.
    fn storable(v: &Value) -> Result<(), String> {
        nlib::to_json(v).map(|_| ())
    }

    fn matches_all(rec: &Value, cond: &Dict) -> bool {
        let Value::Dict(r) = rec else { return false };
        cond.iter().all(|(k, v)| r.get(k).is_some_and(|x| x == v))
    }

    fn conditions<'a>(fname: &str, v: Option<&'a Value>, span: Span) -> R<Option<&'a Dict>> {
        match v {
            None => Ok(None),
            Some(Value::Dict(d)) => Ok(Some(&**d)),
            Some(other) => Err(bad_arg(fname, span, other, "قاموس شروط")),
        }
    }

    pub(super) fn run(it: &mut Interp<'_>, a: &Args, span: Span, fname: &str, op: Op) -> R<Value> {
        // which argument names the store: the positional one of `افتح_قاعدة` / `مفاتيح_القاعدة`, `في` / `من` for the others
        let handle = match op {
            Op::Open | Op::Keys => &a.pos[0],
            Op::Get | Op::Delete => a.prep(wn!(kw.from)).unwrap_or(&Value::Unit),
            _ => a.prep(wn!(kw.in)).unwrap_or(&Value::Unit),
        };
        let shown = arg_text(fname, handle, "نص هو مسار قاعدة البيانات", span)?.to_string();
        if shown.contains('\0') {
            return Err(it.x020(span, &format!("المسار الذي أعطيته لـ«{fname}» غير صالح. تأكد من كتابة المسار نصًا صحيحًا يشير إلى ملف أو مجلد موجود.")).into());
        }
        let path: PathBuf = it.main_dir.join(&shown);
        // the other arguments, checked before the file is touched (a wrong kind of value is an error of the program, not a «فشل»)
        let text_key = |v: &Value| arg_text(fname, v, w!(type.text), span).map(str::to_string);
        // حد الذاكرة يُفحص بحجم الملف قبل قراءته كاملًا (مثل بقية قراءات الملفات)
        mem::reserve(std::fs::metadata(&path).map_or(0, |m| m.len().min(LIMIT) as usize), span)?;
        let outcome: Result<Value, String> = (|| -> R<Result<Value, String>> {
            match op {
                Op::Open => {
                    let root = match load(it, &path, &shown) {
                        Ok(r) => r,
                        Err(m) => return Ok(Err(m)),
                    };
                    // a missing file is made now, so the handle always names a real store
                    if !path.exists() {
                        if let Err(m) = save(&path, &shown, root) {
                            return Ok(Err(m));
                        }
                    }
                    Ok(Ok(Value::string(shown.clone())))
                }
                Op::Put => {
                    let k = text_key(&a.pos[0])?;
                    let v = a.prep(wn!(kw.with)).cloned().unwrap_or(Value::Unit);
                    if let Err(m) = storable(&v) {
                        return Ok(Err(m));
                    }
                    Ok(load(it, &path, &shown).and_then(|mut root| {
                        root.values.insert(key(&k), v);
                        save(&path, &shown, root).map(|()| Value::Unit)
                    }))
                }
                Op::Get => {
                    let k = text_key(&a.pos[0])?;
                    Ok(load(it, &path, &shown).and_then(|root| root.values.get(&key(&k)).cloned().ok_or_else(|| format!("المفتاح «{k}» مش موجود بالقاعدة «{shown}»"))))
                }
                Op::Delete => {
                    let k = text_key(&a.pos[0])?;
                    Ok(load(it, &path, &shown).and_then(|mut root| {
                        let had = root.values.shift_remove(&key(&k)).is_some();
                        if had {
                            save(&path, &shown, root)?;
                        }
                        Ok(Value::Bool(had))
                    }))
                }
                Op::Keys => Ok(load(it, &path, &shown).map(|root| Value::list(root.values.keys().map(Key::to_value).collect()))),
                Op::Insert => {
                    let table = arg_text(fname, a.prep(wn!(kw.to)).unwrap_or(&Value::Unit), "اسم جدول مكتوب نصًا بين علامتي اقتباس", span)?.to_string();
                    let Value::Dict(rec) = &a.pos[0] else { return Err(bad_arg(fname, span, &a.pos[0], "سجل (قاموس)")) };
                    if let Err(m) = storable(&a.pos[0]) {
                        return Ok(Err(m));
                    }
                    let rec = Value::Dict(rec.clone());
                    Ok(load(it, &path, &shown).and_then(|mut root| {
                        let k = key(&table);
                        let mut rows: Vec<Value> = match root.tables.get(&k) {
                            Some(Value::List(l)) => l.iter().cloned().collect(),
                            _ => Vec::new(),
                        };
                        rows.push(rec);
                        let n = rows.len();
                        root.tables.insert(k, Value::list(rows));
                        save(&path, &shown, root).map(|()| Value::Int(n as i64))
                    }))
                }
                Op::Query | Op::RemoveRows => {
                    let table = arg_text(fname, &a.pos[0], "اسم جدول مكتوب نصًا بين علامتي اقتباس", span)?.to_string();
                    let cond = conditions(fname, a.prep(wn!(kw.with)), span)?;
                    let remove = matches!(op, Op::RemoveRows);
                    Ok(load(it, &path, &shown).and_then(|mut root| {
                        let k = key(&table);
                        let rows: Vec<Value> = match root.tables.get(&k) {
                            Some(Value::List(l)) => l.iter().cloned().collect(),
                            _ => Vec::new(),
                        };
                        let hit = |r: &Value| cond.is_none_or(|c| matches_all(r, c));
                        if !remove {
                            return Ok(Value::list(rows.into_iter().filter(|r| hit(r)).collect()));
                        }
                        let (gone, kept): (Vec<Value>, Vec<Value>) = rows.into_iter().partition(|r| hit(r));
                        if !gone.is_empty() {
                            root.tables.insert(k, Value::list(kept));
                            save(&path, &shown, root)?;
                        }
                        Ok(Value::Int(gone.len() as i64))
                    }))
                }
            }
        })()?;
        Ok(match outcome {
            Ok(v) => {
                let _ = mem::reserve(0, span);
                it.wrap_success(v)
            }
            Err(m) => it.make_failure(&m),
        })
    }
}
