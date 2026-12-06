//! Native front-ends of the REPL session (`crate::repl`).
//!
//! `run_terminal`: `lang0 جلسة`, an interactive REPL in a terminal (prompt «نهج›», `…` for continuation lines).
//!
//! `run_live`: `lang0 --live [--repl] ملف.l0`, the editor's desktop protocol over pipes. Everything is on stdout, in order:
//!   - the program's own output, streamed (flushed at each newline and before every `اسأل`);
//!   - U+E002 (ASK) right after the prompt of every `اسأل`, flushed: the program now waits for one line on stdin;
//!   - U+E005 + one JSON line: the run report `{"ok","diagnostics","diags",...}` when the program finished;
//!   - with `--repl` the process stays alive afterwards and reads requests from stdin, one per line:
//!     U+E006 + source (newline written as the two characters `\n`, backslash as `\`);
//!     it answers with U+E005 + `{"ok","value","def","incomplete","diagnostics","diags"}` (see `repl::eval_report`);
//!     lines the evaluated source prints, and its own `اسأل` markers, come before that answer.
//!     A request is ONE line. Lines without U+E006 that arrived with it and that no `اسأل` took (a source sent with raw newlines)
//!     make the answer a refusal (`ok:false`, code S001): only the first line ran. They are never dropped behind an `ok:true`.
//!   End of stdin (or killing the process) ends the session.

use std::io::{self, BufRead, Read, Write};

use crate::diag::Diagnostic;
use crate::repl::{eval_report, Session};
use crate::Io;

pub const CTL: char = '\u{E005}';
pub const REQ: char = '\u{E006}';
const PROMPT: &str = "نهج› ";
const MORE: &str = "… ";

/// Native stdin, shared by program input and any session commands on that stream.
pub struct StdinInput<R> {
    inner: R,
    prefix: &'static [u8],
    at_start: bool,
}

impl<R> StdinInput<R> {
    pub fn new(inner: R) -> Self {
        Self { inner, prefix: &[], at_start: true }
    }
}

impl<R: BufRead> Read for StdinInput<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let n = self.fill_buf()?.read(out)?;
        self.consume(n);
        Ok(n)
    }
}

impl<R: BufRead> BufRead for StdinInput<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        const BOM: &[u8] = b"\xEF\xBB\xBF";
        if self.at_start {
            // Hold matching bytes across short reads. Replay them if the prefix differs from the BOM.
            while self.prefix.len() < BOM.len() {
                let first = self.inner.fill_buf()?.first().copied();
                if first.is_none() && self.prefix.is_empty() {
                    self.at_start = false;
                    return Ok(&[]);
                }
                if first != Some(BOM[self.prefix.len()]) {
                    break;
                }
                self.inner.consume(1);
                self.prefix = &BOM[..self.prefix.len() + 1];
            }
            if self.prefix.len() == BOM.len() {
                self.prefix = &[];
            }
            self.at_start = false;
        }
        if self.prefix.is_empty() { self.inner.fill_buf() } else { Ok(self.prefix) }
    }

    fn consume(&mut self, n: usize) {
        if self.prefix.is_empty() {
            self.inner.consume(n);
        } else {
            self.prefix = &self.prefix[n..];
        }
    }
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// How many lines at the start of the bytes already received are not requests (up to the next request).
fn raw_lines(received: &[u8]) -> usize {
    let req = REQ.to_string();
    received.split_inclusive(|b| *b == b'\n').take_while(|l| !l.starts_with(req.as_bytes())).filter(|l| !l.trim_ascii().is_empty()).count()
}

pub fn run_live(src: &str, name: &str, repl: bool) -> bool {
    crate::stdlib::set_ask_marker(true);
    let mut input = StdinInput::new(io::BufReader::new(io::stdin()));
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut sess = Session::new();
    let (r, id) = sess.run_program(src, name, &mut Io { input: &mut input, out: &mut out });
    let _ = out.flush();
    let ok = r.is_ok();
    let _ = writeln!(out, "{CTL}{}", crate::json::run_report(None, &r, sess.source_map(), id));
    let _ = out.flush();
    if !repl {
        return ok;
    }
    let mut line = String::new();
    loop {
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let l = line.trim_end_matches(['\n', '\r']);
        let Some(req) = l.strip_prefix(REQ) else { continue };
        let src = unescape(req);
        let mut res = sess.eval_line(&src, &mut Io { input: &mut input, out: &mut out });
        let left = raw_lines(input.inner.buffer());
        if left > 0 {
            let at = crate::span::Span { file: res.file, start: 0, end: 0 };
            res.value_display = None;
            res.diagnostics.push(
                Diagnostic::error("S001", at, "وصل الطلب في عدة أسطر. نُفّذ السطر الأول فقط.")
                    .with_help("أرسل الطلب في سطر واحد، واكتب \\n مكان كل سطر جديد (شرطة معكوسة ثم n)."),
            );
        }
        let _ = out.flush();
        let _ = writeln!(out, "{CTL}{}", eval_report(None, &res, sess.source_map()));
        let _ = out.flush();
    }
    ok
}

/// `lang0 جلسة`. Returns the process exit code.
pub fn run_terminal() -> i32 {
    let stdin = io::stdin();
    let mut input = StdinInput::new(stdin.lock());
    let stdout = io::stdout();
    let mut out = crate::arabic_term::ArabicOut::new(stdout.lock());
    let mut sess = Session::new();
    let _ = writeln!(out, "{} {} — جلسة تفاعلية. اكتب :خروج للخروج و :مسح لمسح الشاشة. سطر فارغ ينهي الكتلة.", crate::config::LANG_NAME_AR, crate::config::VERSION);
    let mut buf: Vec<String> = Vec::new();
    let mut line = String::new();
    loop {
        let _ = write!(out, "{}", if buf.is_empty() { PROMPT } else { MORE });
        let _ = out.flush();
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) | Err(_) => {
                let _ = writeln!(out);
                return 0;
            }
            Ok(_) => {}
        }
        let l = line.trim_end_matches(['\n', '\r']).to_string();
        if buf.is_empty() {
            match l.trim() {
                "" => continue,
                ":خروج" | ":exit" | ":quit" => return 0,
                ":مسح" | ":clear" => {
                    let _ = write!(out, "\x1b[2J\x1b[H");
                    continue;
                }
                ":مساعدة" | ":help" => {
                    let _ = writeln!(out, "  تعبير            يطبع قيمته (= ...)\n  {kw_let} س = 5       يعرّف دون طباعة\n  {kw_if} ... / {kw_define} ... تابع عند «…»، ثم أرسل سطرًا فارغًا للتنفيذ\n  :مسح  :خروج", kw_let = w!(kw.let), kw_if = w!(kw.if), kw_define = w!(kw.define));
                    continue;
                }
                _ => {}
            }
        }
        buf.push(l.clone());
        let src = buf.join("\n");
        let block = buf.len() > 1;
        if (block && !l.trim().is_empty()) || (!block && sess.is_incomplete(&src)) {
            continue; // still collecting a block / an open bracket
        }
        buf.clear();
        let src = format!("{}\n", src.trim_end());
        let res = sess.eval_line(&src, &mut Io { input: &mut input, out: &mut out });
        if !res.diagnostics.is_empty() {
            let _ = out.flush();
            eprint!("{}", crate::diag::render(&res.diagnostics, sess.source_map()));
        } else if let Some(v) = res.value_display {
            let _ = writeln!(out, "= {v}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::raw_lines;

    #[test]
    fn raw_lines_stop_at_the_next_request() {
        assert_eq!(raw_lines(b""), 0);
        assert_eq!(raw_lines("اطبع 1\nاطبع 2\n".as_bytes()), 2);
        assert_eq!(raw_lines("\n\r\n".as_bytes()), 0);
        assert_eq!(raw_lines("اطبع 1\n\u{E006}اطبع 2\nاطبع 3\n".as_bytes()), 1);
        assert_eq!(raw_lines("\u{E006}اطبع 2\n".as_bytes()), 0);
    }
}
