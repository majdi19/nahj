//! `استخدم نافذة` is a library of the x64 compiler, not of the interpreter: the X017 help says that window programs
//! run with the «شغّل» button of the editor (Midad). Any other missing module keeps the generic help.

use std::process::Command;

mod scratch_dir;
use scratch_dir::Scratch;

/// Run `src` on both engines (they must agree) and return stderr.
fn stderr_of(tag: &str, src: &str) -> String {
    let dir = Scratch::new(tag);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("برنامج.nahj"), src).unwrap();
    let go = |vm: bool| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lang0"));
        if vm {
            c.arg("--vm");
        }
        let o = c.arg("برنامج.nahj").current_dir(&*dir).output().expect("run lang0");
        String::from_utf8_lossy(&o.stderr).replace("\r\n", "\n")
    };
    let tree = go(false);
    assert_eq!(tree, go(true), "the engines differ");
    tree
}

#[test]
fn the_window_library_points_to_the_run_button() {
    let e = stderr_of("window-x017", "استخدم نافذة\nاطبع 1\n");
    assert!(e.contains("[X017]: لم يُعثر على الوحدة «نافذة»."), "{e}");
    assert!(e.contains("«نافذة» مكتبة لبرامج النوافذ، ولا يشغّلها المفسّر."), "{e}");
    assert!(e.contains("تُشغَّل برامج النوافذ بزر التشغيل في محرر مِداد."), "{e}");
}

#[test]
fn another_missing_module_keeps_the_generic_help() {
    let e = stderr_of("other-x017", "استخدم وحدة_ما_في\n");
    assert!(e.contains("[X017]: لم يُعثر على الوحدة «وحدة_ما_في»."), "{e}");
    assert!(!e.contains("بزر «شغّل»"), "{e}");
}
