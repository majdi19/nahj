//! Arabic name layer for Python libraries (always compiled; needs no Python).
//!
//! Every `pylib/*.txt` file maps one Python module to Arabic names (format: `pylib/README.md`).
//! The files are embedded at build time (`build.rs` generates the include list). This module
//! parses and validates them with Arabic error messages, and answers lookups by normalized
//! Arabic name. Running the Python side lives in `stdlib/python.rs` (feature `python`).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::config;
use crate::lexer::normalize_ident;
use crate::value::fold_name;

include!(concat!(env!("OUT_DIR"), "/pylib_files.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Module,
    Func,
    Const,
    Type,
}

impl Kind {
    fn parse(w: &str) -> Option<Kind> {
        match w {
            "وحدة" => Some(Kind::Module),
            "دالة" => Some(Kind::Func),
            "ثابت" => Some(Kind::Const),
            "نوع" => Some(Kind::Type),
            _ => None,
        }
    }
    pub fn ar(self) -> &'static str {
        match self {
            Kind::Module => "وحدة",
            Kind::Func => "دالة",
            Kind::Const => "ثابت",
            Kind::Type => "نوع",
        }
    }
    pub fn callable(self) -> bool {
        matches!(self, Kind::Func | Kind::Type)
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub kind: Kind,
    /// Arabic name, normalized (`normalize_ident`).
    pub ar: String,
    /// Python attribute (dotted path allowed, e.g. `linalg.det`).
    pub py: String,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct PyModule {
    /// File name inside `pylib/` (for messages).
    pub file: String,
    /// Python import path (`math`, `numpy`).
    pub py_path: String,
    /// Arabic module names (first one is the main name), normalized.
    pub names: Vec<String>,
    pub members: Vec<Entry>,
    index: HashMap<String, usize>,
}

impl PyModule {
    /// The main Arabic name (`رياضيات`).
    pub fn main_name(&self) -> &str {
        &self.names[0]
    }

    pub fn has_name(&self, name: &str) -> bool {
        let n = fold_name(&normalize_ident(name));
        self.names.iter().any(|x| fold_name(x) == n)
    }

    /// Member by Arabic name (exact, spelling-folded, then with/without the article «ال»).
    pub fn member(&self, name: &str) -> Option<&Entry> {
        let n = normalize_ident(name);
        let mut tries = vec![n.clone()];
        if let Some(rest) = n.strip_prefix("ال").filter(|r| !r.is_empty()) {
            tries.push(rest.to_string());
        } else {
            tries.push(format!("ال{n}"));
        }
        tries.iter().find_map(|t| self.index.get(&fold_name(t)).map(|&i| &self.members[i]))
    }

    /// Arabic names of every member (for «قصدك؟», completion).
    pub fn member_names(&self) -> Vec<String> {
        self.members.iter().map(|m| m.ar.clone()).collect()
    }
}

pub struct Registry {
    pub modules: Vec<PyModule>,
    /// Validation problems of the embedded files (empty when every file is fine).
    pub errors: Vec<String>,
    by_name: HashMap<String, usize>,
}

impl Registry {
    pub fn module(&self, name: &str) -> Option<&PyModule> {
        let n = fold_name(&normalize_ident(name));
        self.by_name.get(&n).map(|&i| &self.modules[i])
    }

    /// Every module that has a member called `name`.
    pub fn members_named(&self, name: &str) -> Vec<(&PyModule, &Entry)> {
        self.modules.iter().filter_map(|m| m.member(name).map(|e| (m, e))).collect()
    }
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// The registry of all embedded files (parsed once). Files that fail validation are left out;
/// their problems are in `Registry::errors`.
pub fn registry() -> &'static Registry {
    REGISTRY.get_or_init(|| build_registry(PYLIB_FILES))
}

pub fn build_registry(files: &[(&str, &str)]) -> Registry {
    let mut modules: Vec<PyModule> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    for (file, text) in files {
        match parse_file(file, text) {
            Ok(m) => {
                let mut clash = false;
                for n in &m.names {
                    if let Some(&i) = by_name.get(&fold_name(n)) {
                        errors.push(format!("{file}: اسم الوحدة «{n}» مستعمل سابقًا في الملف {}.", modules[i].file));
                        clash = true;
                    }
                }
                if clash {
                    continue;
                }
                for n in &m.names {
                    by_name.insert(fold_name(n), modules.len());
                }
                modules.push(m);
            }
            Err(mut e) => errors.append(&mut e),
        }
    }
    Registry { modules, errors, by_name }
}

fn is_arabic_word(w: &str) -> bool {
    !w.is_empty()
        && w.chars().all(|c| {
            let u = c as u32;
            (c.is_alphabetic() && (0x0600..=0x06FF).contains(&u)) || (0x064B..=0x065F).contains(&u) || u == 0x0640
        })
}

fn is_py_path(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('.')
        && !s.ends_with('.')
        && !s.contains("..")
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        && !s.chars().next().unwrap().is_ascii_digit()
}

/// Parses and validates one data file. All problems are returned together, in Arabic.
pub fn parse_file(file: &str, text: &str) -> Result<PyModule, Vec<String>> {
    let mut errs: Vec<String> = Vec::new();
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut names: Vec<String> = Vec::new();
    let mut py_path: Option<String> = None;
    let mut members: Vec<Entry> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new(); // folded Arabic name -> line (module + members)
    for (i, raw) in text.lines().enumerate() {
        let ln = i + 1;
        let mut err = |msg: String| errs.push(format!("{file} سطر {ln}: {msg}"));
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((left, right)) = line.split_once('=') else {
            err("اكتب السطر بصيغة «دالة اسم = اسم_بايثون».".into());
            continue;
        };
        let right = right.trim();
        let parts: Vec<&str> = left.split_whitespace().collect();
        let Some(kind) = parts.first().and_then(|w| Kind::parse(&normalize_ident(w))) else {
            err("يجب أن تكون أول كلمة وحدة أو دالة أو ثابت أو نوع.".into());
            continue;
        };
        if parts.len() < 2 {
            err(format!("ناقص الاسم العربي بعد «{}».", kind.ar()));
            continue;
        }
        if parts.len() > 2 {
            err(format!(
                "يجب أن يكون الاسم العربي كلمة واحدة. اكتب «{}» بكلمة واحدة (وسطرًا آخر لكلمة أخرى).",
                parts[1..].join(" ")
            ));
            continue;
        }
        let ar_raw = parts[1];
        if !is_arabic_word(ar_raw) {
            err(format!("يجب أن يتألف الاسم «{ar_raw}» من حروف عربية فقط، دون أرقام أو شرطة سفلية أو حروف لاتينية."));
            continue;
        }
        let ar = normalize_ident(ar_raw);
        if config::keyword(&ar).is_some() {
            err(format!("الاسم «{ar}» كلمة محجوزة في نهج. اختر اسمًا آخر."));
            continue;
        }
        if !is_py_path(right) {
            err(format!("اسم بايثون «{right}» غير صالح (تُقبل الحروف اللاتينية والأرقام و _ والنقاط فقط)."));
            continue;
        }
        let folded = fold_name(&ar);
        if let Some(prev) = seen.get(&folded) {
            err(format!("الاسم «{ar}» مكرر (في السطر {prev}). استعمل كل اسم عربي لمعنى واحد."));
            continue;
        }
        seen.insert(folded, ln);
        if kind == Kind::Module {
            match &py_path {
                None => py_path = Some(right.to_string()),
                Some(p) if p != right => {
                    err(format!("في الملف وحدتان مختلفتان («{p}» و«{right}»). خصّص ملفًا لكل وحدة بايثون."));
                    continue;
                }
                _ => {}
            }
            names.push(ar);
        } else {
            members.push(Entry { kind, ar, py: right.to_string(), line: ln });
        }
    }
    let Some(py) = py_path else {
        errs.push(format!("{file}: سطر «وحدة اسم = مكتبة_بايثون» مفقود."));
        return Err(errs);
    };
    let stem = file.strip_suffix(".txt").unwrap_or(file);
    if stem != py {
        errs.push(format!("{file}: يجب أن يطابق اسم الملف اسم وحدة بايثون «{py}.txt»."));
    }
    if members.is_empty() {
        errs.push(format!("{file}: لا توجد دالة أو ثابت."));
    }
    if !errs.is_empty() {
        return Err(errs);
    }
    let index = members.iter().enumerate().map(|(i, m)| (fold_name(&m.ar), i)).collect();
    Ok(PyModule { file: file.to_string(), py_path: py, names, members, index })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_file_loads() {
        let r = registry();
        assert!(r.errors.is_empty(), "أخطاء في ملفات pylib:\n{}", r.errors.join("\n"));
        assert!(!r.modules.is_empty());
        for m in &r.modules {
            assert!(m.members.len() >= 5, "{}: قليلة", m.file);
        }
    }

    #[test]
    fn math_file_lookup() {
        let r = registry();
        let m = r.module("رياضيات").expect("رياضيات");
        assert_eq!(m.py_path, "math");
        assert!(r.module("رياضة").is_some());
        assert_eq!(m.member("جذر").unwrap().py, "sqrt");
        assert_eq!(m.member("باي").unwrap().kind, Kind::Const);
        assert_eq!(m.member("الجذر").unwrap().py, "sqrt");
        assert!(m.member("غير_موجود").is_none());
        assert!(m.members.len() >= 30);
    }

    #[test]
    fn no_module_alias_shared_between_files() {
        let a = ("a.txt", "وحدة أ = a\nدالة س = x\n");
        let b = ("b.txt", "وحدة أ = b\nدالة س = x\n");
        let r = build_registry(&[a, b]);
        assert_eq!(r.errors.len(), 1, "{:?}", r.errors);
        assert!(r.errors[0].contains("مستعمل سابقًا"));
    }

    fn bad(text: &str, want: &str) {
        let e = parse_file("m.txt", text).expect_err(text);
        assert!(e.iter().any(|x| x.contains(want)), "{want} not in {e:?}");
    }

    #[test]
    fn rejects_bad_data() {
        bad("وحدة م = m\nدالة جذر تربيعي = sqrt\n", "كلمة واحدة");
        bad("وحدة م = m\nدالة جذر = a\nدالة جذر = b\n", "مكرر");
        bad("وحدة م = m\nدالة إذا = f\n", "محجوزة");
        bad("وحدة م = m\nدالة اطبع = f\n", "محجوزة");
        bad("وحدة م = m\nدالة جذر2 = f\n", "حروف عربية");
        bad("وحدة م = m\nدالة جذر_ = f\n", "حروف عربية");
        bad("وحدة م = m\nدالة sqrt = f\n", "حروف عربية");
        bad("وحدة م = m\nدالة جذر = أ\n", "غير صالح");
        bad("وحدة م = m\nشي جذر = f\n", "أول كلمة");
        bad("وحدة م = m\nدالة جذر\n", "بصيغة");
        bad("دالة جذر = f\n", "مفقود");
        bad("وحدة م = m\nوحدة ن = other\nدالة ج = f\n", "وحدتان");
        let e = parse_file("other.txt", "وحدة م = m\nدالة ج = f\n").unwrap_err();
        assert!(e[0].contains("m.txt"));
    }

    #[test]
    fn harakat_and_aliases_fold() {
        let m = parse_file("m.txt", "وحدة مَكتبة = m\nوحدة مكتبه = m\nدالة أرضية = floor\n").unwrap_err();
        assert!(m.iter().any(|x| x.contains("مكرر")), "{m:?}");
        let ok = parse_file("m.txt", "وحدة مَكتبة = m\nدالة أَرضية = floor\n").unwrap();
        assert_eq!(ok.member("ارضية").unwrap().py, "floor");
    }
}
