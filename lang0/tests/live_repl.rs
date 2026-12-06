//! `lang0 --live --repl`: a request is one line; a source sent with raw newlines is refused, never half run behind an `ok:true`.

use std::io::Write;
use std::process::{Command, Stdio};

/// The answers (the text after each U+E005) and everything the process printed, for `requests` sent in one write.
fn live(requests: &str) -> (Vec<String>, String) {
    let file = std::env::temp_dir().join(format!("nahj_live_{}_{}.l0", std::process::id(), requests.len()));
    std::fs::write(&file, "اطبع 0\n").unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_lang0")).args(["--live", "--repl"]).arg(&file).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(requests.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    let _ = std::fs::remove_file(&file);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    (text.lines().filter_map(|l| l.split_once('\u{E005}').map(|x| x.1)).skip(1).map(String::from).collect(), text)
}

const R: char = '\u{E006}';

#[test]
fn a_request_with_escaped_newlines_runs_whole() {
    let (a, text) = live(&format!("{R}ليكن س = 5\\nاطبع س\\nس + 1\n"));
    assert_eq!(a.len(), 1, "{text}");
    assert!(a[0].starts_with("{\"ok\":true") && a[0].contains("\"value\":\"6\"") && text.contains("\n5\n"), "{text}");
}

#[test]
fn raw_lines_after_a_request_are_refused_and_the_next_request_still_works() {
    let (a, text) = live(&format!("{R}ليكن س = 5\nاطبع س\nاطبع س + 1\n{R}1 + 1\n"));
    assert_eq!(a.len(), 2, "one answer for each request: {text}");
    assert!(a[0].starts_with("{\"ok\":false") && a[0].contains("S001"), "{text}");
    assert!(a[1].starts_with("{\"ok\":true") && a[1].contains("\"value\":\"2\""), "{text}");
}

#[test]
fn lines_that_answer_a_question_are_not_refused() {
    let (a, text) = live(&format!("{R}ليكن ا = اسأل \"\"\nنعم\n{R}ا\n"));
    assert_eq!(a.len(), 2, "{text}");
    assert!(a[0].starts_with("{\"ok\":true"), "{text}");
    assert!(a[1].contains("نعم"), "{text}");
}
