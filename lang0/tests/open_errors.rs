//! A program file that cannot be opened: the reason is in Arabic, and a file that is not UTF-8 says how to save it.

use std::process::Command;

mod scratch_dir;
use scratch_dir::Scratch;

fn open(name: &str, bytes: Option<&[u8]>) -> String {
    let dir = Scratch::new("lang0-open-errors");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join(name);
    match bytes {
        Some(b) => std::fs::write(&f, b).unwrap(),
        None => drop(std::fs::remove_file(&f)),
    }
    let out = Command::new(env!("CARGO_BIN_EXE_lang0")).arg(&f).output().expect("run lang0");
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    // only the path may hold Latin letters besides the encoding's name
    assert!(!err.contains("stream did not") && !err.contains("os error"), "{err}");
    err
}

#[test]
fn not_utf8_says_how_to_save() {
    // windows-1256 (an Arabic ANSI file) and UTF-16
    for b in [&b"\xDE\xE1 1\n"[..], &b"\xFF\xFE\x42\x06\x44\x06"[..]] {
        let err = open("ansi.nahj", Some(b));
        assert!(err.contains("الترميز ليس UTF-8") && err.contains("حفظ باسم"), "{err}");
    }
}

#[test]
fn a_missing_file() {
    assert!(open("ghost.nahj", None).contains("الملف غير موجود."));
}
