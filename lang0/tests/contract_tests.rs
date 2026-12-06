//! `lang0 اختبر` (قرارات/اختبار-العقود-مواصفة.md) on the cases of tests/contract_cases (written before the tool, by someone
//! else). The sizes of the shrunk inputs and the times are measured by scripts/contract_cases.py.
#![cfg(feature = "contract-tests")]

use std::path::{Path, PathBuf};
use std::process::Command;

fn lang0(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(args).output().expect("run lang0");
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn test(f: &Path) -> (i32, String) {
    // the time is generous: this is a debug build, maybe on a busy machine
    let (code, out, err) = lang0(&["اختبر", f.to_str().unwrap(), "--مهلة", "20"]);
    assert_eq!(err, "", "{}", f.display());
    (code, out)
}

fn cases(kind: &str) -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/contract_cases");
    let mut all: Vec<PathBuf> =
        ["a", "b"].iter().flat_map(|s| std::fs::read_dir(root.join(s).join(kind)).unwrap().map(|e| e.unwrap().path())).collect();
    all.sort();
    all
}

fn temp(name: &str, src: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lang0-contract-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join(name);
    std::fs::write(&f, src).unwrap();
    f
}

#[test]
fn every_planted_break_is_found_and_its_line_breaks() {
    let files = cases("broken");
    assert!(files.len() >= 30);
    for f in files {
        let (code, out) = test(&f);
        assert_eq!(code, 1, "{}: {out}", f.display());
        let line = out.lines().skip_while(|l| !l.starts_with('✗')).nth(1).unwrap().trim();
        let src = std::fs::read_to_string(&f).unwrap();
        let g = temp("line.nahj", &format!("{src}\n{line}\n"));
        let (code, _, err) = lang0(&[g.to_str().unwrap()]);
        assert!(code == 1 && err.contains("[X0"), "{}: {line}: {err}", f.display());
    }
}

#[test]
fn no_false_alarm() {
    for f in cases("ok") {
        let (code, out) = test(&f);
        assert!(code == 0 && !out.contains('✗'), "{}: {out}", f.display());
    }
}

#[test]
fn the_shrunk_line() {
    let f = temp(
        "shrunk.nahj",
        "عرّف خصم سعر مع نسبة\n    يشترط سعر لا يقل عن 0 و نسبة لا يقل عن 0 و نسبة لا يزيد عن 100\n    يضمن النتيجة لا تزيد عن سعر\n    إذا نسبة يساوي 37\n        أرجع سعر + 1\n    أرجع سعر - سعر * نسبة // 100\n",
    );
    let (code, out) = test(&f);
    assert_eq!(code, 1);
    assert!(out.contains("    اطبع خصم 0 مع 37\n"), "{out}");
    assert_eq!(test(&f), (code, out));
}

#[test]
fn nothing_with_an_effect_runs() {
    let mark = temp("mark.txt", "");
    std::fs::remove_file(&mark).unwrap();
    let path = mark.to_str().unwrap().replace('\\', "/");
    let src = format!(
        "ثابت ملف = اكتب \"س\" في \"{path}\"\nعرّف يكتب ن\n    يضمن النتيجة يساوي ن\n    ليكن م = اكتب \"س\" في \"{path}\"\n    أرجع ن\nعرّف ينادي ن\n    يضمن النتيجة يساوي ن\n    أرجع يكتب ن\nعدّل يغيّر ن\n    يشترط ن أكبر من 0\n    ن = ن + 1\nعرّف سليمة ن\n    يضمن النتيجة يساوي ن\n    أرجع ن\nاطبع \"ممنوع\"\nليكن آخر = اكتب \"س\" في \"{path}\"\n"
    );
    let (code, out) = test(&temp("effects.nahj", &src));
    assert_eq!(code, 0, "{out}");
    assert!(!mark.exists());
    assert!(!out.contains("ممنوع"));
    for name in ["يكتب", "ينادي", "يغيّر"] {
        assert!(out.contains(&format!("- «{name}»: جرى تجاوزها")), "{out}");
    }
    assert!(out.contains("✓ «سليمة»"), "{out}");
}

#[test]
fn a_call_of_a_name_that_is_not_loaded_is_not_guessed() {
    let src = "ليكن مطلق = س يعطي س - 1\nعرّف ف ن\n    يضمن النتيجة لا تقل عن 0\n    أرجع مطلق ن\nعرّف ج ن\n    يضمن النتيجة لا تقل عن 0\n    أرجع ف ن\n";
    let (code, out) = test(&temp("unloaded.nahj", src));
    assert!(code == 0 && out.contains("- «ف»: جرى تجاوزها") && out.contains("- «ج»: جرى تجاوزها"), "{out}");
}

#[test]
fn an_exponential_function_ends_in_time() {
    let src = "عرّف فيبو ن\n    يشترط ن لا يقل عن 0\n    يضمن النتيجة لا تقل عن 0\n    إذا ن أصغر من 2\n        أرجع ن\n    أرجع فيبو (ن - 1) + فيبو (ن - 2)\n";
    let (code, out) = test(&temp("fib.nahj", src));
    assert!(code == 0 && out.contains("✓ «فيبو»"), "{out}");
}

#[test]
fn an_endless_function_stops_nothing_else() {
    let src = "عرّف للأبد ن\n    يضمن النتيجة يساوي 0\n    طالما ن أكبر من 3\n        ن = ن + 1\n    أرجع 0\nعرّف نصف ن\n    يضمن النتيجة * 2 يساوي ن\n    أرجع ن // 2\n";
    let f = temp("endless.nahj", src);
    let (code, out, _) = lang0(&["اختبر", f.to_str().unwrap(), "--مهلة", "3"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("؟ «للأبد»: انتهت المهلة") && out.contains("    اطبع للأبد 4\n"), "{out}");
    assert!(out.contains("    اطبع نصف 1\n"), "{out}");
}

#[test]
fn a_file_without_contracts_and_a_wrong_one() {
    let (code, out) = test(&temp("none.nahj", "اطبع 1\n"));
    assert!(code == 0 && out.contains("لا توجد دوال لها شروط"), "{out}");
    let f = temp("wrong.nahj", "إذا\n");
    let (code, _, err) = lang0(&["اختبر", f.to_str().unwrap()]);
    assert!(code == 1 && err.contains("[P0"), "{err}");
}
