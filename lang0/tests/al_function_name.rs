//! A function whose name starts with `ال` may be passed around, but not called by name: the call says so (P023, at the
//! definition for a function of the file), the same from the engine and from the x64 compiler's seed.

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

/// The engine's error, checked to be the x64 compiler's too (Windows: the committed seed).
fn error(name: &str, files: &[(&str, &str)]) -> String {
    let d = dir(name, files);
    let (ok, _, engine) = run(Path::new(LANG), &["افحص", "main.nahj"], &d);
    assert!(!ok, "{name}");
    if cfg!(windows) {
        let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../نهج-بنهج/بذرة_x64/نهج_x64.exe");
        let (ok, _, x64) = run(&seed, &["main.nahj", "out.exe"], &d);
        assert!(!ok, "{name}");
        assert!(x64.starts_with(&engine), "{name}\nengine:\n{engine}\nx64:\n{x64}");
    }
    let _ = std::fs::remove_dir_all(&d);
    engine
}

#[test]
fn a_call_by_name_is_reported_at_the_definition() {
    let calls = [
        "اطبع المجموع ق",
        "المجموع ق",
        "اطبع المجموع قائمة 1 و 2",
        "ليكن س = المجموع ق",
        "اطبع (المجموع ق)",
        "اطبع طول المجموع ق",
        "إذا المجموع ق > 0\n    اطبع 1",
        "اطبع المجموع من ق",
        "المجموع من ق",
    ];
    for (i, call) in calls.iter().enumerate() {
        let e = error(&format!("def{i}"), &[("main.nahj", &format!("{DEF}{call}\n"))]);
        assert!(e.starts_with("خطأ [P023]: لا يمكن استدعاء الدالة «المجموع»"), "{call}\n{e}");
        assert!(e.contains("السطر 1، العمود 6") && e.contains("استدعيتها في السطر 4") && e.contains("«مجموع»"), "{call}\n{e}");
    }
    // only the engine reads a call inside a text
    let d = dir("text", &[("main.nahj", &format!("{DEF}اطبع \"{{المجموع ق}}\"\n"))]);
    let e = run(Path::new(LANG), &["افحص", "main.nahj"], &d).2;
    assert!(e.starts_with("خطأ [P023]: لا يمكن استدعاء الدالة «المجموع»"), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn an_imported_function_is_reported_at_the_call() {
    let module = ("وحدتي.نهج", "عرّف المجموع ق\n    أرجع طول ق\n");
    for (name, call) in [("use0", "اطبع المجموع قائمة 1 و 2"), ("use1", "المجموع قائمة 1 و 2"), ("use2", "المجموع من 3")] {
        let e = error(name, &[("main.nahj", &format!("استخدم وحدتي\n{call}\n")), module]);
        assert!(e.starts_with("خطأ [P023]: تبدأ «المجموع»"), "{call}\n{e}");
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
