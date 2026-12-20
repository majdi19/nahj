//! `X عند الفشل Y` is read after the whole application, prepositional arguments included:
//! `ف 1 مع 2 عند الفشل 0` is `(ف 1 مع 2) عند الفشل 0`, not `ف 1 مع (2 عند الفشل 0)` (SYNTAX.md, item 10).

use std::path::PathBuf;
use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");

fn run(name: &str, src: &str) -> (bool, String, String) {
    let d: PathBuf = std::env::temp_dir().join(format!("lang0-fallback-preps-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.nahj"), src).unwrap();
    let o = Command::new(LANG).args(["شغل", "main.nahj"]).current_dir(&d).output().expect("spawn");
    let _ = std::fs::remove_dir_all(&d);
    (o.status.success(), String::from_utf8_lossy(&o.stdout).replace('\r', ""), String::from_utf8_lossy(&o.stderr).replace('\r', ""))
}

const DEFS: &str = "عرّف ف أ مع ب\n    أرجع فشل \"خطأ\"\nعرّف ن أ مع ب\n    أرجع نجاح (أ + ب)\n";

#[test]
fn fallback_covers_the_whole_application() {
    let src = format!(
        "{DEFS}اطبع ف 1 مع 2 عند الفشل 0\nاطبع ن 1 مع 2 عند الفشل 0\nاطبع (ف 1 مع 2) عند الفشل 5\nاطبع ف 1 مع (ن 2 مع 3 عند الفشل 9) عند الفشل 7\nاطبع ن 1 مع (2 + 3) عند الفشل 0\nليكن س = ف 1 مع 2 عند الفشل 4\nاطبع س\n"
    );
    let (ok, out, err) = run("whole", &src);
    assert!(ok, "{out}{err}");
    assert_eq!(out, "0\n3\n5\n7\n6\n4\n");
}

#[test]
fn fallback_is_not_swallowed_by_the_preposition_value() {
    // before: the value `ق` got the fallback (X002: a dict is not a result); now the whole `قيمة ... من ...` call does,
    // so the missing key stays its own error (X006), not a type error about «عند الفشل»
    let (ok, _, err) = run("dict", "ليكن د = قاموس \"أ\" هو 1\nاطبع قيمة \"ب\" من د عند الفشل 5\n");
    assert!(!ok);
    assert!(err.contains("X006"), "{err}");
    assert!(!err.contains("«عند الفشل» تتطلب"), "{err}");
}
