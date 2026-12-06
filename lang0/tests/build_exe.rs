//! `ابنِ`: the built executable behaves like a plain run of the same program (stdout, stderr, exit code), carries its
//! imports with it, and reads no module from the disk around it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const LANG: &str = env!("CARGO_BIN_EXE_lang0");

fn fresh(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0-build-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn put(d: &Path, rel: &str, text: &str) {
    let p = d.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn run(exe: &Path, args: &[&str], cwd: &Path, input: &str) -> Output {
    let mut c = Command::new(exe).args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("spawn");
    c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Build `main.nahj` of `d`, move the executable to an empty folder, and compare it there with a plain run in `d`.
fn same(name: &str, files: &[(&str, &str)], input: &str, code: i32) -> (String, String) {
    let d = fresh(name);
    for (rel, src) in files {
        put(&d, rel, src);
    }
    let plain = run(Path::new(LANG), &["شغل", "main.nahj"], &d, input);
    let away = fresh(&format!("{name}-away"));
    let exe = away.join(format!("برنامج{}", std::env::consts::EXE_SUFFIX));
    let built = run(Path::new(LANG), &["ابنِ", "main.nahj", "-o", exe.to_str().unwrap()], &d, "");
    assert!(built.status.success(), "{name}: {}", text(&built.stderr));
    // the sources are gone: the program must not need them
    std::fs::remove_dir_all(&d).unwrap();
    // arguments given to a built program are not the tool's commands
    let got = run(&exe, &["نسخة"], &away, input);
    assert_eq!(got.status.code(), Some(code), "{name}: {}{}", text(&got.stdout), text(&got.stderr));
    assert_eq!(plain.status.code(), Some(code), "{name}: {}", text(&plain.stderr));
    assert_eq!(text(&got.stdout), text(&plain.stdout), "{name}");
    assert_eq!(text(&got.stderr), text(&plain.stderr), "{name}");
    let _ = std::fs::remove_dir_all(&away);
    (text(&got.stdout), text(&got.stderr))
}

#[test]
fn arithmetic_loop_and_text() {
    let (out, _) = same("hello", &[("main.nahj", "ليكن م = 0\nلكل ك من 1 إلى 100\n    م = م + ك\nاطبع \"المجموع\" و م\n")], "", 0);
    assert!(out.contains("5050"), "{out}");
}

#[test]
fn reads_arabic_input() {
    let src = "ليكن ا = اسأل \"اسمك؟ \"\nليكن ع = اسأل_عدد \"عمرك؟ \"\nاطبع \"أهلا\" و ا\nاطبع ع + 1\n";
    let (out, _) = same("input", &[("main.nahj", src)], "مجدي\n30\n", 0);
    assert!(out.contains("مجدي") && out.contains("31"), "{out}");
}

#[test]
fn runtime_error_and_exit_code() {
    let (out, err) = same("error", &[("main.nahj", "اطبع \"قبل\"\nليكن ب = 0\nاطبع 1 / ب\n")], "", 1);
    assert!(out.contains("قبل") && err.contains("X003"), "{out}{err}");
}

#[test]
fn input_that_ends() {
    same("eof", &[("main.nahj", "ليكن ا = اسأل \"اسمك؟ \"\nاطبع ا\nليكن ب = اسأل \"كمان؟ \"\nاطبع ب\n")], "واحد\n", 1);
}

#[test]
fn several_files() {
    // a module that imports another one
    let files = [
        ("main.nahj", "استخدم أدوات
استخدم أشكال
اطبع ضعف 21
اطبع مساحة 3
"),
        ("أدوات.nahj", "عرّف ضعف س
    أرجع س * 2
"),
        ("أشكال.nahj", "استخدم ثوابت
عرّف مساحة ن
    أرجع ن * ن * ط
"),
        ("ثوابت.nahj", "ليكن ط = 3
"),
    ];
    let (out, _) = same("modules", &files, "", 0);
    assert_eq!(out, "42
27
");
}

#[test]
fn error_inside_a_module() {
    let files = [("main.nahj", "استخدم أدوات\nاطبع اقسم 1\n"), ("أدوات.nahj", "عرّف اقسم س\n    أرجع س / 0\n")];
    let (_, err) = same("module-error", &files, "", 1);
    assert!(err.contains("أدوات.nahj"), "{err}");
}

#[test]
fn missing_module_is_the_same_diagnostic() {
    let (_, err) = same("missing", &[("main.nahj", "اطبع 1\nاستخدم غايبة\n")], "", 1);
    assert!(err.contains("X017"), "{err}");
}

#[cfg(feature = "packs")]
#[test]
fn a_pack_of_the_project() {
    let files = [("main.nahj", "استخدم عدة\nاطبع مفرد\n"), ("حزم/عدة/عدة.nahj", "عرّف مفرد\n    أرجع 1\n")];
    let (out, _) = same("pack", &files, "", 0);
    assert_eq!(out, "1\n");
}

#[test]
fn a_built_program_ignores_files_beside_it() {
    let d = fresh("beside");
    put(&d, "main.nahj", "استخدم غايبة\nاطبع قيمة_سرية\n");
    let exe = d.join(format!("p{}", std::env::consts::EXE_SUFFIX));
    let built = run(Path::new(LANG), &["ابنِ", "main.nahj", "-o", "p"], &d, "");
    assert!(built.status.success(), "{}", text(&built.stderr));
    put(&d, "غايبة.nahj", "ليكن قيمة_سرية = 7\n");
    let got = run(&exe, &[], &d, "");
    assert_eq!(got.status.code(), Some(1), "{}", text(&got.stdout));
    assert!(text(&got.stderr).contains("X017"), "{}", text(&got.stderr));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn default_name_and_failed_builds() {
    let d = fresh("names");
    put(&d, "main.nahj", "اطبع 1\n");
    assert!(run(Path::new(LANG), &["ابنِ", "main.nahj"], &d, "").status.success());
    let exe = d.join(format!("main{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(text(&run(&exe, &[], &d, "").stdout), "1\n");
    // building again replaces it
    put(&d, "main.nahj", "اطبع 2\n");
    assert!(run(Path::new(LANG), &["build", "main.nahj"], &d, "").status.success());
    assert_eq!(text(&run(&exe, &[], &d, "").stdout), "2\n");
    // a syntax error, in the program or in a module, builds nothing
    for (main, module) in [("اطبع (\n", "ليكن س = 1\n"), ("استخدم وحدة\n", "ليكن = \n")] {
        put(&d, "bad.nahj", main);
        put(&d, "وحدة.nahj", module);
        let out = run(Path::new(LANG), &["ابنِ", "bad.nahj", "-o", "bad"], &d, "");
        assert_eq!(out.status.code(), Some(1), "{main}");
        assert!(!d.join(format!("bad{}", std::env::consts::EXE_SUFFIX)).exists(), "{main}");
    }
    let out = run(Path::new(LANG), &["ابنِ", "ناقص.nahj"], &d, "");
    assert_eq!(out.status.code(), Some(1));
    let _ = std::fs::remove_dir_all(&d);
}
