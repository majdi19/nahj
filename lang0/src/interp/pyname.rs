//! Arabic names for Python libraries at run time: `استخدم رياضيات` then `جذر 16 من رياضيات`,
//! `باي`, `انحراف العلامات من إحصاء`. Data and lookup: `crate::pylib`; Python side: `stdlib/python.rs`
//! (feature `python`). Without the feature the same program gets a clear Arabic message (X023).

use super::errors::closest;
use super::*;
use crate::pylib::{self, Entry, PyModule};

/// A library the program imported with `استخدم`.
pub struct UsedPy {
    pub module: &'static PyModule,
    /// The module has native (pure Rust) names in `stdlib::nlib`; they win over Python.
    pub native: bool,
    /// The Python module: imported at `استخدم` for libraries without native names, and on the first
    /// use of a name the native table lacks otherwise (so native-only programs never start Python).
    #[cfg(feature = "python")]
    pub obj: std::cell::RefCell<Option<Rc<pyo3::Py<pyo3::PyAny>>>>,
}

#[cfg(feature = "python")]
impl UsedPy {
    pub fn object(&self) -> Result<Rc<pyo3::Py<pyo3::PyAny>>, String> {
        if let Some(o) = self.obj.borrow().as_ref() {
            return Ok(o.clone());
        }
        let o = crate::stdlib::python::import_module(&self.module.py_path)?;
        *self.obj.borrow_mut() = Some(o.clone());
        Ok(o)
    }
}

impl<'a> Interp<'a> {
    // ------------------------------------------------------------ diagnostics

    /// X023: this library needs the desktop build with Python (browser / default build), or, on the desktop,
    /// the optional Python component (`lang0-python.exe` beside `lang0.exe`) and an installed Python.
    pub fn x023_desktop_only(&self, span: Span, lib: &str) -> Diagnostic {
        let (msg, help) = match crate::stdlib::bridge_hint() {
            1 => (
                format!("المكتبة «{lib}» من مكتبات بايثون. مجلد «python» المرفق بنهج مفقود. ضعه بجوار lang0.exe."),
                concat!("فك ملف نهج المضغوط كله من جديد (أو أعد التثبيت)، أو استعمل دوال نهج الجاهزة (مثل ", w!(mod.math), ": ", w!(fn.sqrt), "، ", w!(lib.math.sin), "، ", w!(lib.math.cos), "، ", w!(lib.math.ln), ")."),
            ),
            2 => (
                format!("المكتبة «{lib}» من مكتبات بايثون. تعذّر تشغيل المكوّن بسبب نقص ملفات بايثون 3.14."),
                concat!("فك ملف نهج المضغوط كله من جديد (أو أعد التثبيت)، أو ثبّت بايثون 3.14 من https://www.python.org/downloads/windows/، أو استعمل دوال نهج الجاهزة (مثل ", w!(mod.math), ": ", w!(fn.sqrt), "، ", w!(lib.math.sin), "، ", w!(lib.math.cos), "، ", w!(lib.math.ln), ")."),
            ),
            _ => (
                format!("المكتبة «{lib}» من مكتبات بايثون. تحتاج إلى نسخة نهج الداعمة لبايثون على الكمبيوتر، وهي غير متاحة في المتصفح."),
                concat!("شغّل البرنامج بنسخة الكمبيوتر (cargo run --features python)، أو استعمل دوال نهج الجاهزة بالمتصفح (مثل ", w!(mod.math), ": ", w!(fn.sqrt), "، ", w!(lib.math.sin), "، ", w!(lib.math.cos), "، ", w!(lib.math.ln), ")."),
            ),
        };
        Diagnostic::error("X023", span, msg).with_help(help)
    }

    /// X023 for a library that has native names but not this one (and Python is not built in).
    pub fn x023_missing_native(&self, span: Span, lib: &str, name: &str) -> Diagnostic {
        let (need, help) = match crate::stdlib::bridge_hint() {
            1 => ("وتحتاج إلى مجلد «python» المرفق بنهج", "تعمل بقية أسماء المكتبة دون بايثون. أعد فك نهج أو تثبيته، أو جرّب اسمًا آخر من المكتبة نفسها."),
            2 => ("ومكوّن بايثون موجود وملفاته ناقصة", "تعمل بقية أسماء المكتبة دون بايثون. أعد فك نهج أو تثبيته، أو جرّب اسمًا آخر من المكتبة نفسها."),
            _ => ("وتحتاج إلى نسخة نهج الداعمة لبايثون على الكمبيوتر", "تعمل بقية أسماء المكتبة دون بايثون حتى في المتصفح. جرّب اسمًا آخر من المكتبة نفسها."),
        };
        Diagnostic::error("X023", span, format!("«{name}» من «{lib}» غير متاحة في نهج وحده، {need}.")).with_help(help)
    }

    /// X026: a native library function rejected its arguments.
    pub fn x026_native(&self, span: Span, name: &str, lib: &str, msg: &str) -> Diagnostic {
        // a result (or a conversion) beyond the allowed size is X004, like in the core language
        if msg == crate::stdlib::nlib::OVERFLOW_MSG {
            return crate::interp::overflow_diag(span);
        }
        Diagnostic::error("X026", span, format!("«{name}» من «{lib}»: {}.", msg.trim_end_matches('.')))
            .with_help(format!("افحص القيم التي مرّرتها إلى «{name}»."))
    }

    /// X024: Python raised an error (or could not be loaded).
    pub fn x024_python(&self, span: Span, what: &str, msg: &str, escape: &str) -> Diagnostic {
        Diagnostic::error("X024", span, format!("أعاد بايثون خطأً في {what}: {msg}"))
            .with_help(format!("لمعالجة الخطأ دون إيقاف البرنامج، استدعِ الدالة بالصيغة الطويلة {escape} (تعيد {kw_success} أو {kw_fail}).", kw_success = w!(kw.success), kw_fail = w!(kw.fail)))
    }

    /// X025: the Arabic name is not in the library's file.
    pub fn x025_unknown_member(&self, span: Span, module: &PyModule, name: &str) -> Diagnostic {
        let lib = module.main_name();
        let mut help = String::new();
        let close = closest(name, &module.member_names());
        if !close.is_empty() {
            help.push_str(&format!("هل تقصد {}؟ ", close.iter().map(|c| format!("«{c}»")).collect::<Vec<_>>().join(" أو ")));
        }
        help.push_str(&format!(
            "إذا عرفت اسم الدالة في بايثون فاكتب {lib_python_call} \"اسمها\" {kw_from} {lib} {kw_with} ... (مثلًا {lib_python_call} \"isqrt\" {kw_from} {lib} {kw_with} 17).", lib_python_call = w!(lib.python.call), kw_from = w!(kw.from), kw_with = w!(kw.with)));
        Diagnostic::error("X025", span, format!("لا يوجد في المكتبة «{lib}» الاسم العربي «{name}».")).with_help(help)
    }

    /// X025: `من M` names a library the program never imported.
    pub fn x025_not_used(&self, span: Span, lib: &str) -> Diagnostic {
        Diagnostic::error("X025", span, format!("لم تستورد المكتبة «{lib}» في البرنامج."))
            .with_help(format!("اكتب في أول البرنامج {kw_use} {lib}", kw_use = w!(kw.use)))
    }

    // ------------------------------------------------------------ importing

    /// `استخدم NAME` for a name of the registry. `native` = a built-in نهج module of the same name
    /// exists (it stays and is bound by the caller). Without Python that is fine; otherwise X023.
    pub(crate) fn use_pylib(&mut self, m: &'static PyModule, native: bool, span: Span) -> R<()> {
        if self.py_used.iter().any(|u| std::ptr::eq(u.module, m)) {
            return Ok(());
        }
        // pure Rust names: no Python needed (or started) for `استخدم`
        if crate::stdlib::nlib::has_module(&m.py_path) {
            if !native {
                for n in &m.names {
                    // never hide a built-in of the same name (`عشوائي من ١ إلى ٦`)
                    if self.builtins.get(n).is_none() {
                        let v = Value::Module(Rc::new(ModuleVal { name: n.clone(), members: crate::smap::SMap::new() }));
                        self.bind(n, v, false);
                    }
                }
            }
            self.py_used.push(UsedPy {
                module: m,
                native: true,
                #[cfg(feature = "python")]
                obj: std::cell::RefCell::new(None),
            });
            return Ok(());
        }
        #[cfg(feature = "python")]
        {
            let obj = crate::stdlib::python::import_module(&m.py_path).map_err(|e| {
                Ctl::from(
                    Diagnostic::error(
                        "X024",
                        span,
                        format!("تعذّر تحميل مكتبة بايثون «{}» (اسمها في بايثون {}): {e}", m.main_name(), m.py_path),
                    )
                    .with_help(format!("تحقّق من تثبيت المكتبة بالأمر pip install {}", m.py_path)),
                )
            })?;
            if !native {
                for n in &m.names {
                    self.bind(n, Value::Python(obj.clone()), false);
                }
            }
            self.py_used.push(UsedPy { module: m, native: false, obj: std::cell::RefCell::new(Some(obj)) });
            Ok(())
        }
        #[cfg(not(feature = "python"))]
        {
            if !native {
                return Err(self.x023_desktop_only(span, m.main_name()).into());
            }
            self.py_used.push(UsedPy { module: m, native: false });
            Ok(())
        }
    }

    // ------------------------------------------------------------ lookup

    /// First imported library (in import order) that has `name`.
    fn py_find_member(&self, name: &str) -> Option<(usize, &'static Entry)> {
        self.py_used.iter().enumerate().find_map(|(i, u)| u.module.member(name).map(|e| (i, e)))
    }

    /// Member names of the imported libraries (for «قصدك؟»).
    pub(super) fn py_visible_names(&self) -> Vec<String> {
        self.py_used.iter().flat_map(|u| u.module.member_names()).collect()
    }

    /// A call `f ... من M` where M is an imported library (or a not-imported one that has `f`).
    /// Returns (index of the `من` argument, library index) when it is the explicit qualified form.
    fn py_explicit(&self, head: &Ident, args: &[Arg]) -> R<Option<(usize, usize)>> {
        let Some(ai) = args.iter().position(|a| a.name.as_ref().map_or(false, |n| n.name == wn!(kw.from))) else {
            return Ok(None);
        };
        let ExprKind::Name(m) = &args[ai].value.kind else { return Ok(None) };
        let head_known = self.lookup(&head.name).is_some();
        let m_free = self.lookup(&m.name).map_or(true, |v| matches!(v, Value::Module(_)));
        Ok(self.py_explicit_with(head, &m.name, args[ai].value.span, head_known, m_free)?.map(|ui| (ai, ui)))
    }

    /// The decision of `py_explicit` once the two name lookups are known (`head_known`: the head names something;
    /// `m_free`: the library name names nothing or a module). One implementation for the tree interpreter and the VM.
    pub(crate) fn py_explicit_with(&self, head: &Ident, m: &str, m_span: Span, head_known: bool, m_free: bool) -> R<Option<usize>> {
        if let Some(ui) = self.py_used.iter().position(|u| u.module.has_name(m)) {
            let module = self.py_used[ui].module;
            if module.member(&head.name).is_some() {
                return Ok(Some(ui));
            }
            // not a member: a user function that takes `من` wins; otherwise tell what the library has
            if !head_known {
                return Err(self.x025_unknown_member(head.span, module, &head.name).into());
            }
            return Ok(None);
        }
        if m_free {
            if let Some(module) = pylib::registry().module(m) {
                if module.member(&head.name).is_some() {
                    return Err(self.x025_not_used(m_span, module.main_name()).into());
                }
            }
        }
        Ok(None)
    }

    /// Explicit form: `جذر 16 من رياضيات`. Returns None when the call is not of that form.
    pub(super) fn py_try_explicit(&mut self, head: &Ident, args: &[Arg], span: Span) -> R<Option<Value>> {
        if args.is_empty() {
            return Ok(None);
        }
        let Some((ai, ui)) = self.py_explicit(head, args)? else { return Ok(None) };
        let mut ev: Vec<CallArg> = Vec::new();
        for (i, a) in args.iter().enumerate() {
            if i == ai {
                continue;
            }
            let v = self.eval(&a.value)?;
            ev.push(CallArg { name: a.name.as_ref().map(|n| n.name.clone()), value: v, span: a.value.span });
        }
        let entry = self.py_used[ui].module.member(&head.name).expect("checked");
        self.py_call(ui, entry, ev, span).map(Some)
    }

    /// Bare form after user names and built-ins failed: `متوسط العلامات`.
    pub(crate) fn py_try_bare(&mut self, head: &Ident, ev: Vec<CallArg>, span: Span) -> R<Result<Value, Vec<CallArg>>> {
        match self.py_find_member(&head.name) {
            Some((ui, entry)) => self.py_call(ui, entry, ev, span).map(Ok),
            None => Ok(Err(ev)),
        }
    }

    /// A bare name (`باي`): constants are read, functions are called without arguments.
    pub(crate) fn py_bare_name(&mut self, name: &str, span: Span) -> R<Option<Value>> {
        match self.py_find_member(name) {
            Some((ui, entry)) => self.py_call(ui, entry, Vec::new(), span).map(Some),
            None => Ok(None),
        }
    }

    /// Reads a constant / calls a function or type of the imported library `ui`.
    pub(crate) fn py_call(&mut self, ui: usize, entry: &'static Entry, ev: Vec<CallArg>, span: Span) -> R<Value> {
        let lib = self.py_used[ui].module.main_name().to_string();
        let mut args: Vec<Value> = Vec::new();
        for a in ev {
            match a.name.as_deref() {
                None | Some(wn!(kw.with)) => args.push(a.value),
                Some(n) => return Err(self.x008_prep(a.span, &entry.ar, n, vec![w!(kw.with), w!(kw.from)]).into()),
            }
        }
        // native (pure Rust) names first, even when Python is available
        if self.py_used[ui].native {
            if let Some(item) = crate::stdlib::nlib::lookup(&self.py_used[ui].module.py_path, &entry.py) {
                return match item {
                    crate::stdlib::nlib::Item::K(k) => {
                        if !args.is_empty() {
                            return Err(self
                                .x008_msg(span, &format!("«{}» ثابت لا يقبل قيمًا.", entry.ar), concat!("اكتب اسمه وحده مثل ", w!(kw.say), " ", w!(lib.math.pi)))
                                .into());
                        }
                        Ok(k())
                    }
                    crate::stdlib::nlib::Item::F(f) => f(self, &args).map_err(|m| self.x026_native(span, &entry.ar, &lib, &m).into()),
                };
            }
        }
        #[cfg(not(feature = "python"))]
        {
            let _ = args;
            Err(if self.py_used[ui].native { self.x023_missing_native(span, &lib, &entry.ar) } else { self.x023_desktop_only(span, &lib) }.into())
        }
        #[cfg(feature = "python")]
        {
            use crate::pylib::Kind;
            use crate::stdlib::python as py;
            let what = format!("«{}» من «{lib}»", entry.ar);
            let obj = self.py_used[ui].object().map_err(|e| {
                Ctl::from(Diagnostic::error("X024", span, format!("تعذّر تحميل مكتبة بايثون «{lib}»: {e}")).with_help(format!(
                    "تحقّق من تثبيت بايثون (pip install {}). تعمل الأسماء المدمجة في نهج دونه.",
                    self.py_used[ui].module.py_path
                )))
            })?;
            if entry.kind == Kind::Const {
                if !args.is_empty() {
                    return Err(self
                        .x008_msg(span, &format!("«{}» ثابت لا يقبل قيمًا.", entry.ar), concat!("اكتب اسمه وحده مثل ", w!(kw.say), " ", w!(lib.math.pi)))
                        .into());
                }
                let escape = format!("{lib_python_attr} \"{}\" {kw_from} {lib}", entry.py, lib_python_attr = w!(lib.python.attr), kw_from = w!(kw.from));
                return py::read_member(self, &obj, &entry.py).map_err(|m| self.x024_python(span, &what, &m, &escape).into());
            }
            let escape = format!("{lib_python_call} \"{}\" {kw_from} {lib} {kw_with} ...", entry.py, lib_python_call = w!(lib.python.call), kw_from = w!(kw.from), kw_with = w!(kw.with));
            py::call_member(self, &obj, &entry.py, &args).map_err(|m| self.x024_python(span, &what, &m, &escape).into())
        }
    }
}
