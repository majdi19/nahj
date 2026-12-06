//! A file named like what it imports (`عشوائي.nahj` with `استخدم عشوائي`) is told to rename itself; the same line in a
//! differently named file still reaches the library, and the user's own modules still import.

use std::process::Command;

mod scratch_dir;
use scratch_dir::Scratch;

/// Write `files`, run the first one (both engines must agree), return (stdout, stderr).
fn run(tag: &str, files: &[(&str, &str)]) -> (String, String) {
    let dir = Scratch::new(tag);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let go = |vm: bool| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lang0"));
        if vm {
            c.arg("--vm");
        }
        let o = c.arg(files[0].0).current_dir(&*dir).output().expect("run lang0");
        (String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), String::from_utf8_lossy(&o.stderr).replace("\r\n", "\n"))
    };
    let tree = go(false);
    assert_eq!(tree, go(true), "the engines differ");
    tree
}

fn refused(out: &(String, String), name: &str) {
    let (o, e) = out;
    assert!(o.is_empty(), "ran something: {o}");
    assert!(e.contains(&format!("[X017]: يستورد «استخدم {name}» هذا الملف نفسه، لأن الملف يحمل الاسم «{name}».")), "{e}");
    assert!(e.contains("شرح: كيف تصلحه: غيّر اسم ملفك") && e.contains(&format!("«برنامج_{name}.nahj»")), "{e}");
}

const RANDOM: &str = "اطبع \"بداية\"\nاستخدم عشوائي\nاطبع \"تم\"\n";

#[test]
fn a_file_named_like_a_library_is_told_to_rename() {
    // the line before the import is not printed a second time by a copy of the file loaded as a module
    let (o, e) = run("self-lib", &[("عشوائي.nahj", "استخدم عشوائي\nاطبع \"تم\"\n")]);
    refused(&(o, e), "عشوائي");
    let (o, e) = run("self-lib-late", &[("عشوائي.nahj", RANDOM)]);
    assert_eq!(o, "بداية\n");
    refused(&(String::new(), e), "عشوائي");
}

#[test]
fn a_user_module_that_imports_itself() {
    refused(&run("self-user", &[("أدوات.nahj", "استخدم أدوات\n")]), "أدوات");
    refused(&run("self-module", &[("main.nahj", "استخدم أدوات\n"), ("أدوات.nahj", "استخدم أدوات\n")]), "أدوات");
}

#[test]
fn another_name_still_reaches_the_library() {
    let (o, e) = run("other-name", &[("main.nahj", RANDOM)]);
    assert_eq!((o.as_str(), e.as_str()), ("بداية\nتم\n", ""));
}

#[test]
fn a_user_module_still_imports() {
    let (o, e) = run("user-module", &[("main.nahj", "استخدم أدوات\nاطبع ضعف 4\n"), ("أدوات.nahj", "عرّف ضعف س\n    أرجع س * 2\n")]);
    assert_eq!((o.as_str(), e.as_str()), ("8\n", ""));
}

#[test]
fn a_file_named_like_a_built_in_module_uses_the_module() {
    // the shipped example «خادم-مهام/خادم.nahj» depends on this
    let (o, e) = run("builtin-name", &[("خادم.nahj", "استخدم خادم\nاطبع \"تم\"\n")]);
    assert_eq!((o.as_str(), e.as_str()), ("تم\n", ""));
}
