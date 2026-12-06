//! JSON rendering of run results and diagnostics. Shared by the wasm exports and the native `--json` mode.
//!
//! Shape: `{"ok":bool,["stdout":"...",]"diagnostics":"...","diags":[{severity,code,message,help,suggestion,
//! line,col,endLine,endCol,from,to}]}` (line/col 1-based in chars; from/to are UTF-16 offsets for CodeMirror).

use crate::diag::{self, Diagnostic};
use crate::span::{FileId, SourceMap};

pub fn json_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn utf16_off(text: &str, byte: u32) -> usize {
    let mut b = (byte as usize).min(text.len());
    while !text.is_char_boundary(b) {
        b -= 1;
    }
    text[..b].encode_utf16().count()
}

/// Positions are in the file of each span (an error inside an imported file points there, not into the program; reading
/// such an offset against the program's text panicked). `_id` is the program.
pub fn diags_json(ds: &[Diagnostic], sm: &SourceMap, _id: crate::span::FileId, j: &mut String) {
    j.push('[');
    for (i, d) in ds.iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        let (file, end) = (d.span.file, d.span.end.max(d.span.start));
        let text = &sm.get(file).text;
        let (l, c) = sm.line_col(file, d.span.start);
        let (el, ec) = sm.line_col(file, end);
        j.push_str(&format!(
            "{{\"severity\":\"{}\",\"code\":\"{}\",\"line\":{l},\"col\":{c},\"endLine\":{el},\"endCol\":{ec},\"from\":{},\"to\":{},\"message\":",
            if d.severity == diag::Severity::Error { "error" } else { "warning" },
            d.code,
            utf16_off(text, d.span.start),
            utf16_off(text, end),
        ));
        json_str(&d.message, j);
        j.push_str(",\"help\":");
        json_str(d.help.as_deref().unwrap_or(""), j);
        j.push_str(",\"suggestion\":");
        json_str(d.suggestion.as_deref().unwrap_or(""), j);
        j.push('}');
    }
    j.push(']');
}


/// Full report of one run. `stdout` is included only when the caller captured it (wasm).
pub fn run_report(stdout: Option<&str>, result: &Result<(), Vec<Diagnostic>>, sm: &SourceMap, id: FileId) -> String {
    run_report_with(stdout, result, &[], sm, id)
}

/// `run_report` plus the warnings of the program (they come first, and never change `ok`).
pub fn run_report_with(stdout: Option<&str>, result: &Result<(), Vec<Diagnostic>>, warnings: &[Diagnostic], sm: &SourceMap, id: FileId) -> String {
    let (ok, errors): (bool, &[Diagnostic]) = match result {
        Ok(()) => (true, &[]),
        Err(d) => (false, d),
    };
    let list_owned: Vec<Diagnostic> = warnings.iter().chain(errors.iter()).cloned().collect();
    let list: &[Diagnostic] = &list_owned;
    let text = if list.is_empty() { String::new() } else { diag::render(list, sm) };
    let mut j = String::from("{\"ok\":");
    j.push_str(if ok { "true" } else { "false" });
    // the program asked for input and the answers ran out: machine-detectable (the browser re-runs with one more answer)
    if list.iter().any(|d| d.code == "X016") {
        j.push_str(",\"needsInput\":true");
    }
    if let Some(o) = stdout {
        j.push_str(",\"stdout\":");
        json_str(o, &mut j);
    }
    j.push_str(",\"diagnostics\":");
    json_str(&text, &mut j);
    j.push_str(",\"diags\":");
    diags_json(list, sm, id, &mut j);
    j.push('}');
    j
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::Span;

    #[test]
    fn a_span_in_another_file_is_read_in_that_file() {
        let mut sm = SourceMap::new();
        let program = sm.add("p", "-- عربي عربي عربي");
        let module = sm.add("m", "x\nabcdefgh / 0");
        let d = Diagnostic::error("X003", Span::new(module, 13, 14), "m");
        let mut j = String::new();
        diags_json(&[d], &sm, program, &mut j);
        assert!(j.contains("\"line\":2,\"col\":12"), "{j}");
    }
}
