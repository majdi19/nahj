//! Diagnostics: the one error type every phase produces.
//!
//! Every message is Arabic, explains WHAT happened, WHY, and HOW to fix it.
//! `code` is a stable ASCII id used by tests (e.g. "L001"); prefixes:
//! L = lexer, P = parser, R = resolver/pre-run checks, X = runtime.

use crate::config::{self, DigitStyle};
use crate::span::{SourceMap, Span};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    /// Main message (one sentence, Arabic).
    pub message: String,
    pub span: Span,
    /// Extra spans with short notes.
    pub labels: Vec<(Span, String)>,
    /// Explanation / how to fix (Arabic).
    pub help: Option<String>,
    /// A corrected snippet to show ("مثال:").
    pub suggestion: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diagnostic {
            severity: Severity::Error,
            code,
            message: message.into(),
            span,
            labels: vec![],
            help: None,
            suggestion: None,
        }
    }
    pub fn warning(code: &'static str, span: Span, message: impl Into<String>) -> Self {
        Diagnostic { severity: Severity::Warning, ..Self::error(code, span, message) }
    }
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
    pub fn with_suggestion(mut self, s: impl Into<String>) -> Self {
        self.suggestion = Some(s.into());
        self
    }
    pub fn with_label(mut self, span: Span, note: impl Into<String>) -> Self {
        self.labels.push((span, note.into()));
        self
    }
}

/// Render diagnostics as plain text (used by the CLI and tests).
pub fn render(diags: &[Diagnostic], sm: &SourceMap) -> String {
    render_with(diags, sm, config::DEFAULT_DIGITS)
}

pub fn render_with(diags: &[Diagnostic], sm: &SourceMap, style: DigitStyle) -> String {
    let mut out = String::new();
    for d in diags {
        let title = match d.severity {
            Severity::Error => "خطأ",
            Severity::Warning => "تنبيه",
        };
        let file = sm.get(d.span.file);
        let (line, col) = sm.line_col(d.span.file, d.span.start);
        let line_s = config::digits(&line.to_string(), style);
        let col_s = config::digits(&col.to_string(), style);
        out.push_str(&format!("{title} [{}]: {}\n", d.code, d.message));
        out.push_str(&format!("  ← {}، السطر {line_s}، العمود {col_s}\n", file.name));
        let text = sm.line_text(d.span.file, line);
        if !text.is_empty() {
            out.push_str(&format!("  {line_s} │ {text}\n"));
        }
        for (sp, note) in &d.labels {
            let (l, _) = sm.line_col(sp.file, sp.start);
            out.push_str(&format!("  ملاحظة (السطر {}): {note}\n", config::digits(&l.to_string(), style)));
        }
        if let Some(h) = &d.help {
            out.push_str(&format!("  شرح: {h}\n"));
        }
        if let Some(s) = &d.suggestion {
            out.push_str(&format!("  مثال: {s}\n"));
        }
    }
    out
}
