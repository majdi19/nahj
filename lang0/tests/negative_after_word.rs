//! A `-` right after a word that takes a value is the sign of that value: `عند الفشل -1`, `حاول`, `نجاح`, `فشل` and the step
//! words; the same output from the engine and from the x64 compiler's seed.

use std::path::{Path, PathBuf};
use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");

fn fresh(name: &str, src: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0-neg-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.nahj"), src).unwrap();
    d
}

fn output(program: &Path, args: &[&str], d: &Path) -> String {
    let o = Command::new(program).args(args).current_dir(d).output().expect("spawn");
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).replace('\r', "")
}

fn same(name: &str, src: &str, want: &str) {
    let d = fresh(name, src);
    assert_eq!(output(Path::new(LANG), &["شغل", "main.nahj"], &d), want, "{name}");
    if cfg!(windows) {
        let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe");
        output(&seed, &["main.nahj", "out.exe"], &d);
        assert_eq!(output(&d.join("out.exe"), &[], &d), want, "{name} x64");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn after_the_fallback() {
    same("fallback", "ليكن س = \"x\"\nاطبع صحيح س عند الفشل -1\nاطبع صحيح س عند الفشل - 2.5\nاطبع (صحيح س عند الفشل -1) + 10\nليكن ب = 4\nاطبع صحيح س عند الفشل -ب\n", "-1\n-2.5\n9\n-4\n");
}

#[test]
fn after_success_fail_and_try() {
    let src = "عرّف ف ن\n    إذا ن > 0 فأرجع نجاح -1\n    أرجع فشل -2\nعرّف ج ن\n    ليكن ق = حاول ف ن\n    أرجع نجاح ق\nحسب ج 1\n    حالة نجاح ق\n        اطبع ق\n    حالة فشل خ\n        اطبع خ\nحسب ج 0\n    حالة نجاح ق\n        اطبع ق\n    حالة فشل خ\n        اطبع خ\n";
    same("result", src, "-1\n-2\n");
}

#[test]
fn after_a_step_word() {
    same("step", "ليكن س = 5\nزد س -1\nاطبع س\nزد س بـ -2\nاطبع س\nانقص س -10\nاطبع س\nإذا صح زد س -2\nاطبع س\n", "4\n2\n12\n10\n");
    same("step-mul-div", "ليكن س = 6\nاضرب س -1\nاطبع س\nاضرب س بـ -2\nاطبع س\nاقسم س -2\nاطبع س\nاقسم س بـ - 2.0\nاطبع س\nإذا صح اضرب س -2\nاطبع س\nزد س - 1\nانقص س بـ -1.5\nاطبع س\n", "-6\n12\n-6.0\n3.0\n-6.0\n-5.5\n");
}
