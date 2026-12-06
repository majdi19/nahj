//! `س من وحدة` for Nahj modules: the module named on the line wins, the same on both engines.
use std::process::Command;

fn run(name: &str, engine: &str, main: &str) -> (bool, String) {
    let d = std::env::temp_dir().join(format!("nahj-module-from-{}-{name}-{}", std::process::id(), engine.len()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("أدوات.nahj"), "ليكن ط = 3\nعرّف ضعف س\n    أرجع س * 2\nعرّف سلام\n    أرجع \"من أدوات\"\nعرّف اطرح س من ص\n    أرجع ص - س\n").unwrap();
    std::fs::write(d.join("غيرها.nahj"), "عرّف ضعف س\n    أرجع س * 10\nعرّف سلام\n    أرجع \"من غيرها\"\n").unwrap();
    std::fs::write(d.join("م.nahj"), main).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args([engine, "م.nahj"]).current_dir(&d).output().unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (o.status.success(), String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr))
}

fn both(name: &str, main: &str) -> (bool, String) {
    let tree = run(name, "--مفسّر", main);
    assert_eq!(tree, run(name, "--آلة", main), "{name}: the engines differ");
    tree
}

#[test]
fn the_named_module_wins() {
    let src = "استخدم أدوات\nاستخدم غيرها\nاطبع ضعف 4 من أدوات و ضعف 4 من غيرها\nاطبع ط من أدوات\nاطبع سلام من أدوات\nاطبع سلام من غيرها\nاطبع اطرح 3 من 10\nعرّف ف\n    أرجع ضعف 5 من أدوات\nاطبع ف\n";
    assert_eq!(both("wins", src), (true, "8 40\n3\nمن أدوات\nمن غيرها\n7\n10\n".to_string()));
}

#[test]
fn a_local_name_is_not_the_module() {
    let src = "استخدم أدوات\nعرّف ف\n    ليكن أدوات = 10\n    أرجع اطرح 1 من أدوات\nاطبع ف\n";
    assert_eq!(both("local", src), (true, "9\n".to_string()));
}

#[test]
fn before_the_import_is_still_an_error() {
    let (ok, text) = both("early", "عرّف ف\n    أرجع ضعف 1 من أدوات\nاطبع ف\nاستخدم أدوات\n");
    assert!(!ok && text.contains("[X001]"), "{text}");
}
