//! A mutating word on a temporary (`ضع 30 في (عنصر 2 من ج) عند 1`) used to change a copy and say nothing. It is X014 with the
//! same text from the tree interpreter, the VM and the x64 compiler's seed (which says it at compile time).

use std::path::{Path, PathBuf};
use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");
const HEAD: &str = "ليكن ج = قائمة (قائمة 1 و 2) و (قائمة 4 و 3)\nليكن ق = قاموس \"س\" هو قائمة 2 و 1\n";

fn fresh(name: &str, src: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0-nested-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.nahj"), src).unwrap();
    d
}

/// (success, stdout + stderr)
fn run(program: &Path, args: &[&str], d: &Path) -> (bool, String) {
    let o = Command::new(program).args(args).current_dir(d).output().expect("spawn");
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    (o.status.success(), text.replace('\r', ""))
}

fn seed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe")
}

/// The `خطأ [..]` line and the `شرح:` line of a report.
fn said(report: &str) -> String {
    report.lines().filter(|l| l.starts_with("خطأ [") || l.trim_start().starts_with("شرح:")).map(str::trim).collect::<Vec<_>>().join("\n")
}

fn refused(name: &str, line: &str, code: &str, needle: &str) {
    let d = fresh(name, &format!("{HEAD}{line}\nاطبع ج و ق\n"));
    let (ok, tree) = run(Path::new(LANG), &["--مفسر", "شغل", "main.nahj"], &d);
    assert!(!ok && tree.contains(&format!("خطأ [{code}]")) && tree.contains(needle), "{name} tree: {tree}");
    let (ok, vm) = run(Path::new(LANG), &["--vm", "شغل", "main.nahj"], &d);
    assert!(!ok, "{name} vm: {vm}");
    assert_eq!(vm, tree, "{name} vm");
    if cfg!(windows) {
        let (ok, x64) = run(&seed(), &["main.nahj", "out.exe"], &d);
        assert!(!ok && !d.join("out.exe").exists(), "{name} x64: {x64}");
        if code == "X014" {
            assert_eq!(said(&x64), said(&tree), "{name} x64");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

const NESTED: &str = "لا يمكنك تعديل عنصر داخل عنصر مباشرةً";
const VALUE: &str = "القيمة، لذا مرّر اسم متغير";

#[test]
fn an_element_of_an_element() {
    refused("put", "ضع 30 في (عنصر 2 من ج) عند 1", "X014", NESTED);
    refused("append", "أضف 30 إلى (عنصر 2 من ج)", "X014", NESTED);
    refused("remove", "احذف 1 من (عنصر 2 من ج)", "X014", NESTED);
    refused("sort", "رتّب (عنصر 2 من ج)", "X014", NESTED);
    refused("reverse", "اعكس (قيمة \"س\" من ق)", "X014", NESTED);
}

#[test]
fn another_temporary() {
    refused("list", "أضف 1 إلى (قائمة 2)", "X014", VALUE);
    refused("dict", "ضع 1 في (قاموس \"أ\" هو 2) عند \"ب\"", "X014", VALUE);
    refused("inside", "عرّف ف\n    ليكن م = قائمة (قائمة 1)\n    ضع 5 في (عنصر 1 من م) عند 1\nف", "X014", "");
}

/// The step words and `=` were already loud on a temporary.
#[test]
fn step_words_stay_loud() {
    refused("step", "زد (عنصر 1 من ج) بـ 1", "P001", "");
    refused("set", "(عنصر 1 من ج) = 0", "P009", "");
}

/// What the help says to do works.
#[test]
fn the_suggested_way_works() {
    let src = format!("{HEAD}ليكن صف = عنصر 2 من ج\nضع 30 في صف عند 1\nضع صف في ج عند 2\nاطبع ج\n");
    let want = "[[1، 2]، [30، 3]]\n";
    let d = fresh("works", &src);
    for engine in ["--مفسر", "--vm"] {
        assert_eq!(run(Path::new(LANG), &[engine, "شغل", "main.nahj"], &d), (true, want.to_string()), "{engine}");
    }
    if cfg!(windows) {
        let (ok, built) = run(&seed(), &["main.nahj", "out.exe"], &d);
        assert!(ok, "{built}");
        assert_eq!(run(&d.join("out.exe"), &[], &d), (true, want.to_string()), "x64");
    }
    let _ = std::fs::remove_dir_all(&d);
}
