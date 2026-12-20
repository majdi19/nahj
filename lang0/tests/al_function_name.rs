//! A function whose name starts with `ال` is called like any other (`عرّف الأكبر_حسب س` ... `الأكبر_حسب 4`), also one of an
//! imported file; a name with the article that is a variable (or no function of the file) stays a reference: the call says so
//! (P001). The same from the engine and from the x64 compiler's seed.

use std::path::{Path, PathBuf};
use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");
const DEF: &str = "عرّف المجموع ق\n    أرجع طول ق\nليكن ق = قائمة 1 و 2\n";

fn dir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0-al-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for (file, src) in files {
        std::fs::write(d.join(file), src).unwrap();
    }
    d
}

/// (succeeded, stdout, first error without the file name)
fn run(program: &Path, args: &[&str], d: &Path) -> (bool, String, String) {
    let o = Command::new(program).args(args).current_dir(d).output().expect("spawn");
    let err = String::from_utf8_lossy(&o.stderr).replace('\r', "");
    let mut first = vec![];
    for (i, line) in err.lines().enumerate() {
        if i > 0 && line.starts_with("خطأ") {
            break;
        }
        match line.split_once('،') {
            Some((head, rest)) if head.starts_with("  ← ") => first.push(rest.trim().to_string()),
            _ if line.starts_with("  مثال:") || line.is_empty() => {}
            _ => first.push(line.to_string()),
        }
    }
    (o.status.success(), String::from_utf8_lossy(&o.stdout).replace('\r', ""), first.join("\n"))
}

/// stdout of the program: the engine's, and on Windows the x64 compiler's too (the committed seed).
fn output(name: &str, files: &[(&str, &str)]) -> String {
    let d = dir(name, files);
    let (ok, out, e) = run(Path::new(LANG), &["شغل", "main.nahj"], &d);
    assert!(ok, "{name}: {out}{e}");
    if cfg!(windows) {
        let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe");
        let (ok, _, e) = run(&seed, &["main.nahj", "out.exe"], &d);
        if !ok {
            // a call of an imported function of that name: the x64 compiler does not read the module while parsing and says so (X031)
            assert!(e.contains("استدعاء غير مدعوم"), "{name} x64: {e}");
        } else {
            let (ok, x64, e) = run(&d.join("out.exe"), &[], &d);
            assert!(ok && x64 == out, "{name} x64: {x64}{e}\nengine: {out}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
    out
}

/// The engine's error, checked to be the x64 compiler's too (Windows: the committed seed).
fn error(name: &str, files: &[(&str, &str)]) -> String {
    let d = dir(name, files);
    let (ok, _, engine) = run(Path::new(LANG), &["افحص", "main.nahj"], &d);
    assert!(!ok, "{name}");
    if cfg!(windows) {
        let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe");
        let (ok, _, x64) = run(&seed, &["main.nahj", "out.exe"], &d);
        // the x64 compiler words its syntax errors its own way: it must reject too (the engine's text is what is checked)
        assert!(!ok && !x64.is_empty(), "{name}\nengine:\n{engine}\nx64:\n{x64}");
    }
    let _ = std::fs::remove_dir_all(&d);
    engine
}

#[test]
fn a_function_of_the_file_is_called_by_its_name() {
    let calls = [
        ("اطبع المجموع ق", "2\n"),
        ("المجموع ق", ""),
        ("اطبع المجموع قائمة 1 و 2", "2\n"),
        ("ليكن س = المجموع ق\nاطبع س", "2\n"),
        ("اطبع (المجموع ق)", "2\n"),
        ("إذا المجموع ق > 0\n    اطبع 1", "1\n"),
        ("اطبع \"{المجموع ق}\"", "2\n"),
        ("اطبع المجموع (قائمة 5 و 6 و 7)", "3\n"),
        ("اطبع (المجموع ق) + (المجموع ق)", "4\n"),
    ];
    for (i, (call, want)) in calls.iter().enumerate() {
        let out = output(&format!("call{i}"), &[("main.nahj", &format!("{DEF}{call}\n"))]);
        assert_eq!(&out, want, "{call}");
    }
}

/// The reported bug: a function with a parameter, named with the article and an underscore.
#[test]
fn the_reported_function_name_is_called() {
    let src = "عرّف الأكبر_حسب س\n    أرجع س * 2\nاطبع الأكبر_حسب 4\nليكن ن = الأكبر_حسب 5\nاطبع ن\n";
    assert_eq!(output("reported", &[("main.nahj", src)]), "8\n10\n");
}

/// `العنصر ن من س` stays the built-in with the article, and a variable with the article is still a reference.
#[test]
fn the_other_names_with_the_article_do_not_change() {
    let src = "ليكن ق = قائمة 7 و 8 و 9\nاطبع العنصر 2 من ق\nليكن الاسم = \"س\"\nاطبع الاسم\nعرّف المضاعف س\n    أرجع س * 2\nاطبع المضاعف 4\n";
    assert_eq!(output("others", &[("main.nahj", src)]), "8\nس\n8\n");
    let e = error("variable", &[("main.nahj", "ليكن الاسم = 5\nاطبع الاسم 3\n")]);
    assert!(e.starts_with("خطأ [P001]"), "{e}");
}

#[test]
fn an_imported_function_is_called_by_its_name() {
    let module = ("وحدتي.نهج", "عرّف المجموع ق\n    أرجع طول ق\n");
    for (name, call, want) in [("use0", "اطبع المجموع قائمة 1 و 2", "2\n"), ("use1", "المجموع قائمة 1 و 2", ""), ("use2", "ليكن ك = المجموع قائمة 4 و 5 و 6\nاطبع ك", "3\n")] {
        let out = output(name, &[("main.nahj", &format!("استخدم وحدتي\n{call}\n")), module]);
        assert_eq!(out, want, "{call}");
    }
}

/// Handing the function over by its name stays legal: web handlers and routes are written like this.
#[test]
fn the_function_as_a_value_still_works() {
    let src = "عرّف المضاعف س\n    أرجع س * 2\nليكن ف = المضاعف\nاطبع ف 4\nليكن ق = قاموس \"أ\" هو المضاعف\nليكن غ = قيمة \"أ\" من ق\nاطبع غ 5\nعرّف المئة\n    أرجع 100\nاطبع المئة + 1\n";
    let module = ("وحدتي.نهج", "عرّف المجموع ق\n    أرجع طول ق\n");
    let user = "استخدم وحدتي\nليكن ف = المجموع\nاطبع ف قائمة 1 و 2\n";
    for (name, main, want) in [("value", src, "8\n10\n101\n"), ("module-value", user, "2\n")] {
        let d = dir(name, &[("main.nahj", main), module]);
        let (ok, out, e) = run(Path::new(LANG), &["شغل", "main.nahj"], &d);
        assert!(ok && out == want, "{name}: {out}{e}");
        if cfg!(windows) {
            let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe");
            let (ok, _, e) = run(&seed, &["main.nahj", "out.exe"], &d);
            assert!(ok, "{name}: {e}");
            let (ok, out, e) = run(&d.join("out.exe"), &[], &d);
            assert!(ok && out == want, "{name} x64: {out}{e}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
