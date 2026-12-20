//! The REPL session: persistent globals between lines (`eval_line`) and between a whole-program run and the
//! lines typed after it (`run_program`). Used by `lang0 جلسة` (terminal), `lang0 --live --repl` (the desktop
//! editor's «نهج›» line) and the wasm exports `session_run` / `repl_eval` (browser REPL, see `wasm_repl.rs`).
//!
//! Rules: a final expression prints its value (strings quoted); `ليكن`/`ثابت`/`عرّف`/`نوع`/`تعداد` print nothing.
//! The program runs on the VM when it is the selected engine and can run it; the lines always use the tree interpreter.

use crate::config::Kw;
use crate::diag::Diagnostic;
use crate::interp::{exec_session, SessionState};
use crate::json::{diags_json, json_str};
use crate::span::{FileId, SourceMap};
use crate::value::{ClosureKind, Value};
use crate::Io;

#[derive(Default)]
pub struct EvalResult {
    /// `= 25`-style text of the value (without the `= `); `None` for definitions, statements and unit values
    pub value_display: Option<String>,
    pub is_definition: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// the text is a statement that is not finished yet (an open block header or an unclosed bracket): the UI continues
    pub incomplete: bool,
    /// file id of the line inside `Session::source_map` (for rendering the diagnostics)
    pub file: FileId,
}

pub struct Session {
    state: SessionState,
    sm: SourceMap,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Session {
        Session { state: SessionState::new(), sm: SourceMap::new() }
    }

    pub fn reset(&mut self) {
        *self = Session::new();
    }

    pub fn source_map(&self) -> &SourceMap {
        &self.sm
    }

    /// Runs a whole program in a FRESH session; its top-level names stay for the lines typed afterwards.
    pub fn run_program(&mut self, src: &str, name: &str, io: &mut Io) -> (Result<(), Vec<Diagnostic>>, FileId) {
        self.state = SessionState::new();
        let text = src.strip_prefix('\u{FEFF}').unwrap_or(src).to_string();
        let id = self.sm.add(name, text);
        let src = self.sm.get(id).text.clone();
        let prog = match crate::parser::parse(&src, id) {
            Ok(p) => p,
            Err(d) => return (Err(d), id),
        };
        let r = exec_session(&mut self.state, &prog, &mut self.sm, id, io, false, crate::vm::enabled()).map(|_| ()).map_err(|d| vec![d]);
        (r, id)
    }

    /// Is `src` a statement that still needs more lines? (parse only, runs nothing)
    pub fn is_incomplete(&mut self, src: &str) -> bool {
        let id = self.sm.add("نهج›", src.to_string());
        match crate::parser::parse(src, id) {
            Ok(_) => false,
            Err(ds) => ds.iter().any(|d| d.code == "P006" || (d.code == "P004" && d.message.ends_with("غير مغلق."))),
        }
    }

    /// The functions of the earlier lines with the prepositions of their headers, and the imported modules: the binding rule
    /// reads a line as it reads the same line in a file.
    fn binding_names(&self) -> (Vec<(String, u64)>, Vec<String>) {
        let (mut functions, mut modules) = (vec![], vec![]);
        for (name, b) in self.state.globals.borrow().iter() {
            match &b.value {
                Value::Func(c) => {
                    if let ClosureKind::Def(d) = &c.kind {
                        let mut slots = 0;
                        for k in [Kw::From, Kw::To, Kw::With, Kw::On, Kw::In, Kw::At, Kw::About] {
                            if d.params.iter().any(|p| p.prep.as_deref() == Some(crate::config::kw_spelling(k))) {
                                slots |= crate::parser::bit(k);
                            }
                        }
                        functions.push((crate::value::fold_name(name), slots));
                    }
                }
                Value::Module(_) => modules.push(name.clone()),
                _ => {}
            }
        }
        (functions, modules)
    }

    pub fn eval_line(&mut self, src: &str, io: &mut Io) -> EvalResult {
        let id = self.sm.add("نهج›", src.to_string());
        let known: Vec<String> = self.state.globals.borrow().keys().map(|k| k.to_string()).collect();
        let (functions, modules) = self.binding_names();
        let prog = match crate::parser::parse_line(src, id, &known, functions, modules).and_then(|mut p| match crate::parser::define_in_session(&mut p, known) {
            ds if ds.is_empty() => Ok(p),
            ds => Err(ds),
        }) {
            Ok(p) => p,
            Err(ds) => {
                let incomplete = ds.iter().any(|d| d.code == "P006" || (d.code == "P004" && d.message.ends_with("غير مغلق.")));
                return EvalResult { diagnostics: ds, incomplete, file: id, ..Default::default() };
            }
        };
        match exec_session(&mut self.state, &prog, &mut self.sm, id, io, true, false) {
            Ok(o) => EvalResult { value_display: o.value_display, is_definition: o.is_definition, file: id, ..Default::default() },
            Err(d) => EvalResult { diagnostics: vec![d], file: id, ..Default::default() },
        }
    }
}

/// `{"ok":bool,["stdout":"...",]"value":str|null,"def":bool,"incomplete":bool,"diagnostics":"...","diags":[...]}`
pub fn eval_report(stdout: Option<&str>, r: &EvalResult, sm: &SourceMap) -> String {
    let mut j = String::from("{\"ok\":");
    j.push_str(if r.diagnostics.is_empty() { "true" } else { "false" });
    if let Some(o) = stdout {
        j.push_str(",\"stdout\":");
        json_str(o, &mut j);
    }
    j.push_str(",\"value\":");
    match &r.value_display {
        Some(v) => json_str(v, &mut j),
        None => j.push_str("null"),
    }
    j.push_str(&format!(",\"def\":{},\"incomplete\":{}", r.is_definition, r.incomplete));
    if r.diagnostics.iter().any(|d| d.code == "X016") {
        j.push_str(",\"needsInput\":true");
    }
    j.push_str(",\"diagnostics\":");
    json_str(&crate::diag::render(&r.diagnostics, sm), &mut j);
    j.push_str(",\"diags\":");
    diags_json(&r.diagnostics, sm, r.file, &mut j);
    j.push('}');
    j
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn ev(s: &mut Session, src: &str, stdin: &str) -> (EvalResult, String) {
        let mut input = Cursor::new(stdin.as_bytes().to_vec());
        let mut out: Vec<u8> = Vec::new();
        let r = s.eval_line(src, &mut Io { input: &mut input, out: &mut out });
        (r, String::from_utf8_lossy(&out).into_owned())
    }

    #[test]
    fn value_expression_prints_and_definition_does_not() {
        let mut s = Session::new();
        let (r, _) = ev(&mut s, "ليكن س = 5\n", "");
        assert!(r.is_definition && r.value_display.is_none() && r.diagnostics.is_empty());
        let (r, _) = ev(&mut s, "س * 5\n", "");
        assert_eq!(r.value_display.as_deref(), Some("25"));
        assert!(!r.is_definition);
        let (r, _) = ev(&mut s, "\"مجدي\"\n", "");
        assert_eq!(r.value_display.as_deref(), Some("\"مجدي\""), "strings keep their quotes");
        let (r, out) = ev(&mut s, "اطبع س\n", "");
        assert!(r.value_display.is_none() && out.trim() == "5");
    }

    #[test]
    fn functions_and_variables_persist_between_lines() {
        let mut s = Session::new();
        ev(&mut s, "عرّف مربع ن\n    أرجع ن * ن\n", "");
        let (r, _) = ev(&mut s, "مربع 4\n", "");
        assert_eq!(r.value_display.as_deref(), Some("16"));
        ev(&mut s, "ليكن ق = قائمة 1 و 2\n", "");
        let (r, _) = ev(&mut s, "عدد ق\n", "");
        assert_eq!(r.value_display.as_deref(), Some("2"));
    }

    #[test]
    fn errors_are_diagnostics_and_session_survives() {
        let mut s = Session::new();
        let (r, _) = ev(&mut s, "اطبع الاسن\n", "");
        assert_eq!(r.diagnostics.len(), 1);
        let (r, _) = ev(&mut s, "1 + 1\n", "");
        assert_eq!(r.value_display.as_deref(), Some("2"));
    }

    #[test]
    fn open_blocks_are_incomplete() {
        let mut s = Session::new();
        assert!(s.is_incomplete("إذا صح"));
        assert!(!s.is_incomplete("إذا صح\n    اطبع 1"));
        assert!(!s.is_incomplete("اطبع 1"));
        let (r, _) = ev(&mut s, "إذا صح\n", "");
        assert!(r.incomplete);
    }

    #[test]
    fn program_run_leaves_its_names_for_the_lines_after_it() {
        let mut s = Session::new();
        let mut input = Cursor::new(b"".to_vec());
        let mut out: Vec<u8> = Vec::new();
        let (r, _) = s.run_program("ليكن اسم = \"مجدي\"\nاطبع \"جاهز\"\n", "برنامج.l0", &mut Io { input: &mut input, out: &mut out });
        assert!(r.is_ok());
        assert_eq!(String::from_utf8_lossy(&out).trim(), "جاهز");
        let (r, _) = ev(&mut s, "اسم\n", "");
        assert_eq!(r.value_display.as_deref(), Some("\"مجدي\""));
        // a new run starts a fresh session
        let mut input = Cursor::new(b"".to_vec());
        let mut out: Vec<u8> = Vec::new();
        let _ = s.run_program("ليكن ب = 1\n", "برنامج.l0", &mut Io { input: &mut input, out: &mut out });
        let (r, _) = ev(&mut s, "اسم\n", "");
        assert_eq!(r.diagnostics.len(), 1, "old names are gone after a new run");
    }

    #[test]
    fn ask_without_input_reports_machine_detectable_status() {
        let mut s = Session::new();
        let mut input = Cursor::new(b"".to_vec());
        let mut out: Vec<u8> = Vec::new();
        let (r, id) = s.run_program("ليكن ا = اسأل \"اسمك؟ \"\nاطبع ا\n", "برنامج.l0", &mut Io { input: &mut input, out: &mut out });
        assert_eq!(String::from_utf8_lossy(&out), "اسمك؟ ", "the prompt is flushed before the failure");
        let j = crate::json::run_report(Some(&String::from_utf8_lossy(&out)), &r, s.source_map(), id);
        assert!(j.contains("\"needsInput\":true"), "{j}");
        let (r, _) = ev(&mut s, "ليكن ك = اسأل\n", "نعم\n");
        assert!(r.diagnostics.is_empty(), "an answer in stdin is consumed by the line");
    }
}
