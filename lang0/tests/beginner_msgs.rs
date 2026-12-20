//! Two lines beginners write: an addition after «من», and a word used to close a block; the same from the engine and
//! from the x64 compiler's seed.

use std::path::{Path, PathBuf};
use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");

fn fresh(name: &str, src: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0-beg-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.nahj"), src).unwrap();
    d
}

/// stdout and stderr of a run (it may fail).
fn said(program: &Path, args: &[&str], d: &Path) -> String {
    let o = Command::new(program).args(args).current_dir(d).output().expect("spawn");
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)).replace('\r', "")
}

/// Every piece of `want` is in what both say, and no piece of `never`.
fn both(name: &str, src: &str, want: &[&str], never: &[&str]) {
    check(name, src, want, never, cfg!(windows));
}

fn check(name: &str, src: &str, want: &[&str], never: &[&str], x64: bool) {
    let d = fresh(name, src);
    let mut outs = vec![said(Path::new(LANG), &["شغل", "main.nahj"], &d)];
    if x64 {
        let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe");
        let built = said(&seed, &["main.nahj", "out.exe"], &d);
        let out = d.join("out.exe");
        outs.push(if out.exists() { said(&out, &[], &d) } else { built });
    }
    for out in outs {
        for w in want {
            assert!(out.contains(w), "{name}: missing «{w}» in\n{out}");
        }
        for w in never {
            assert!(!out.contains(w), "{name}: unwanted «{w}» in\n{out}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

const CLOSED: &str = "لا تُغلق الكتلة بكلمة، بل تنتهي برجوع الإزاحة. احذف هذا السطر.";

/// نهج 0.1 gave «من» everything after it, so this line added a list to a text; 0.2 ends the value at the name.
#[test]
fn of_no_longer_swallows_the_addition() {
    let src = "ليكن أسماء = قائمة \"رنا\" و \"ليث\"\nليكن مدن = قائمة \"حيفا\" و \"عمّان\"\nاطبع عنصر 1 من أسماء + \"|\" + عنصر 1 من مدن\n";
    both("swallow", src, &["رنا|حيفا"], &["خطأ"]);
}

#[test]
fn a_word_closing_a_block() {
    let src = "لكل ع في قائمة 1 و 2\n    اطبع ع\nانتهى\n";
    both("closed", src, &["X001", "الاسم «انتهى» غير معرّف.", CLOSED], &["عرّفه"]);
}

#[test]
fn a_defined_name_stays_a_name() {
    both("defined", "ليكن انتهى = 5\nانتهى = انتهى + 1\nاطبع انتهى\n", &["6"], &["احذف"]);
}
