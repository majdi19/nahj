//! The example written inside a help text is real code of the language: it parses and runs.

use std::process::Command;

fn run(name: &str, src: &str) -> (bool, String, String) {
    let path = std::env::temp_dir().join(format!("nahj-help-{}-{name}.nahj", std::process::id()));
    std::fs::write(&path, src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).arg(&path).output().unwrap();
    let _ = std::fs::remove_file(&path);
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

#[test]
fn the_example_of_division_by_zero_runs() {
    let (ok, _, err) = run("zero", "اطبع 1 / 0\n");
    assert!(!ok && err.contains("X003"), "{err}");
    let example = err.split("قبل القسمة هكذا ").nth(1).expect("the help has an example").lines().next().unwrap();
    for (b, want) in [("2", "5.0\n"), ("0", "")] {
        let (ok, out, err) = run(b, &format!("ليكن أ = 10\nليكن ب = {b}\n{example}\n"));
        assert!(ok, "the example «{example}» with ب = {b}: {err}");
        assert_eq!(out, want, "«{example}»");
    }
}
