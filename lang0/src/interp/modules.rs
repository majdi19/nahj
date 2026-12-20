//! `استخدم`: built-in modules (ملفات, رياضيات) and `NAME.nahj` (or `NAME.نهج`, or the old `.noon`, `.نون`, `.l0`) files next to the importing file.

use std::path::{Path, PathBuf};

use super::*;
use crate::config;
use crate::parser;

pub(crate) fn find_entry(dir: &Path, name: &str, want_dir: bool) -> Option<PathBuf> {
    // a built program (`ابنِ`) looks only in its own files
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(p) = crate::bundle::loaded() {
        return crate::bundle::find(p, dir, name, want_dir);
    }
    let want = normalize_ident(name);
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    // by name, so `.l0`, `.nahj`, `.noon`, `.نهج`, `.نون` in that order when one name has several
    crate::small_sort::sort_small(&mut entries, |a, b| a.cmp(b));
    for p in entries {
        if want_dir {
            if !p.is_dir() {
                continue;
            }
            let n = p.file_name()?.to_string_lossy().to_string();
            if normalize_ident(&n) == want {
                return Some(p);
            }
        } else {
            if !p.extension().is_some_and(config::is_source_ext) {
                continue;
            }
            let stem = p.file_stem()?.to_string_lossy().to_string();
            if normalize_ident(&stem) == want {
                return Some(p);
            }
        }
    }
    None
}

impl<'a> Interp<'a> {
    /// `استخدم M` also brings the module's names into scope.
    fn bind_members(&mut self, m: &Value) {
        if let Value::Module(mv) = m {
            let mut items: Vec<(String, Value)> = mv.members.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            crate::small_sort::sort_small(&mut items, |a, b| a.0.cmp(&b.0));
            for (k, v) in items {
                self.bind(&k, v, false);
            }
        }
    }

    /// `استخدم M`: the module's names, then its own name.
    #[cfg(not(feature = "packs"))]
    fn bind_module(&mut self, m: Value, name: &str, _full_name: &str, _pack: bool, _span: Span) -> R<()> {
        self.bind_members(&m);
        self.bind(name, m, false);
        Ok(())
    }

    /// The same; at the top level of a file, a name that a pack and another module both bring is an error (`packs::Imports`).
    #[cfg(feature = "packs")]
    fn bind_module(&mut self, m: Value, name: &str, full_name: &str, pack: bool, span: Span) -> R<()> {
        if self.frames.last().is_some_and(|f| !f.is_fn && f.marks.is_empty()) {
            let mut items: Vec<(String, Value)> = match &m {
                Value::Module(mv) => mv.members.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                _ => Vec::new(),
            };
            crate::small_sort::sort_small(&mut items, |a, b| a.0.cmp(&b.0));
            items.push((name.to_string(), m.clone()));
            for (k, v) in &items {
                self.imported.take(span.file, k, full_name, pack, v, span).map_err(Ctl::Err)?;
            }
        }
        self.bind_members(&m);
        self.bind(name, m, false);
        Ok(())
    }

    pub(super) fn exec_use(&mut self, path: &[Ident], span: Span) -> R<()> {
        let Some(last) = path.last() else { return Ok(()) };
        let full_name: String = path.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(".");
        if path.len() == 1 {
            let fname = crate::value::fold_name(&last.name);
            let found = self
                .native_modules
                .get(&last.name)
                .cloned()
                .or_else(|| self.native_modules.iter().find(|(k, _)| crate::value::fold_name(k) == fname).map(|(_, v)| v.clone()));
            // an Arabic name of a Python library (pylib); a built-in نهج module of that name stays too,
            // and a `NAME.l0` file next to the program wins over the library
            if let Some(pm) = crate::pylib::registry().module(&last.name) {
                let importing = self.sm.get(span.file).name.clone();
                let dir = match Path::new(&importing).parent() {
                    Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
                    _ => PathBuf::from("."),
                };
                #[cfg(not(feature = "packs"))]
                let absent = find_entry(&dir, &last.name, false).is_none();
                // a pack of that name wins over the library, like a file
                #[cfg(feature = "packs")]
                let absent = crate::packs::locate(&dir, &last.name).is_none();
                if found.is_some() || absent {
                    self.use_pylib(pm, found.is_some(), span)?;
                    if let Some(m) = found {
                        self.bind_module(m, &last.name, &full_name, false, span)?;
                    }
                    return Ok(());
                }
            }
            if let Some(m) = found {
                return self.bind_module(m, &last.name, &full_name, false, span);
            }
        }
        let importing = self.sm.get(span.file).name.clone();
        let mut dir = match Path::new(&importing).parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        for seg in &path[..path.len() - 1] {
            match find_entry(&dir, &seg.name, true) {
                Some(d) => dir = d,
                None => return Err(self.x017(span, &full_name, &dir.display().to_string()).into()),
            }
        }
        #[cfg(not(feature = "packs"))]
        let (key, file) = {
            let Some(file) = find_entry(&dir, &last.name, false) else {
                return Err(self.x017(span, &full_name, &dir.display().to_string()).into());
            };
            (std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone()), file)
        };
        // a one-word name may be a file or a pack
        #[cfg(feature = "packs")]
        let (key, src) = {
            let hit = if path.len() == 1 {
                crate::packs::locate(&dir, &last.name)
            } else {
                find_entry(&dir, &last.name, false).map(crate::packs::Found::File)
            };
            let Some(hit) = hit else {
                return Err(self.x017(span, &full_name, &dir.display().to_string()).into());
            };
            let mut src = crate::packs::open(hit, &full_name, span).map_err(Ctl::Err)?;
            (std::mem::take(&mut src.key), src)
        };
        #[cfg(not(feature = "packs"))]
        let pack = false;
        #[cfg(feature = "packs")]
        let pack = src.is_pack;
        // a file named like what it imports (`عشوائي.nahj` with `استخدم عشوائي`) would load itself: say so, and run nothing twice
        #[cfg(not(target_arch = "wasm32"))]
        if std::fs::canonicalize(&importing).is_ok_and(|me| me == key) {
            let (kw, n, ext) = (w!(kw.use), &full_name, config::FILE_EXT);
            return Err(Diagnostic::error("X017", span, format!("يستورد «{kw} {n}» هذا الملف نفسه، لأن الملف يحمل الاسم «{n}»."))
                .with_help(format!("كيف تصلحه: غيّر اسم ملفك (مثلًا إلى «برنامج_{n}.{ext}») ليصل «{kw} {n}» إلى المكتبة أو الوحدة المقصودة."))
                .into());
        }
        if let Some(m) = self.modules.get(&key.to_string_lossy()).cloned() {
            return self.bind_module(m, &last.name, &full_name, pack, span);
        }
        if self.loading.contains(&key) {
            return Err(Diagnostic::error("X017", span, format!("الملف «{full_name}» يستخدم ملفًا يستخدمه هو بدوره، فيدور الاستيراد في دورة بلا نهاية."))
                .with_help(concat!("انقل ما يشترك فيه الملفان إلى ملف ثالث، واكتب «", w!(kw.use), "» له في كليهما."))
                .into());
        }
        #[cfg(not(feature = "packs"))]
        let text = match crate::bundle::read(&file) {
            Ok(t) => t,
            Err(_) => {
                return Err(Diagnostic::error("X017", span, format!("تعذّرت قراءة ملف الوحدة «{full_name}»."))
                    .with_help("تحقّق من وجود الملف وترميزه بـ UTF-8.")
                    .into())
            }
        };
        #[cfg(not(feature = "packs"))]
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_string();
        #[cfg(not(feature = "packs"))]
        let label = file.display().to_string();
        #[cfg(feature = "packs")]
        let (text, label) = (src.text, src.label);
        let fid = self.sm.add(label, text.clone());
        let prog = match parser::parse_module(&text, fid) {
            Ok(p) => Rc::new(p),
            Err(mut ds) => {
                let first = if ds.is_empty() {
                    Diagnostic::error("X017", span, format!("في ملف الوحدة «{full_name}» خطأ يمنع تشغيله."))
                } else {
                    ds.remove(0)
                };
                #[cfg(feature = "packs")]
                if src.is_pack {
                    return Err(crate::packs::inside_pack(first, &last.name, span).into());
                }
                return Err(first.into());
            }
        };
        self.programs.push(prog.clone());
        self.check_stack(span)?;
        let globals = new_globals();
        self.frames.push(Frame::new(globals.clone(), false, Rc::new(Vec::new())));
        self.loading.push(key.clone());
        let r = self.exec_body(&prog.stmts);
        self.loading.pop();
        self.frames.pop();
        match r {
            Ok(()) | Err(Ctl::Ret(_)) => {}
            Err(e) => return Err(e),
        }
        // the names of `استخدم خطر` stay inside the file that wrote the line (page 09)
        let members = globals.borrow().iter().filter(|(_, b)| !stdlib::arduino::is_danger(&b.value)).map(|(k, b)| (k.clone(), b.value.clone())).collect();
        let m = Value::Module(Rc::new(ModuleVal { name: last.name.clone(), members }));
        self.modules.insert(key.to_string_lossy().into_owned(), m.clone());
        self.bind_module(m, &last.name, &full_name, pack, span)
    }
}
