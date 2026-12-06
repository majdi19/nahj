//! A bare name of a function without parameters calls it; `دالة اسم` is the function itself (decision «دالة-بلا-وسائط»).
use std::process::Command;

fn run(name: &str, engine: &str, src: &str) -> (bool, String) {
    let d = std::env::temp_dir().join(format!("nahj-zero-arg-{}-{name}-{}", std::process::id(), engine.len()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("م.nahj"), src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args([engine, "م.nahj"]).current_dir(&d).output().unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (o.status.success(), String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr))
}

fn both(name: &str, src: &str) -> (bool, String) {
    let tree = run(name, "--مفسّر", src);
    assert_eq!(tree, run(name, "--آلة", src), "{name}: the engines differ");
    tree
}

fn prints(name: &str, src: &str, out: &str) {
    assert_eq!(both(name, src), (true, out.to_string()), "{name}");
}

#[test]
fn a_bare_name_calls() {
    prints("bare", "عرّف الوقت\n    أرجع 7\nاطبع الوقت\nليكن س = الوقت\nاطبع س + الوقت\nاطبع \"{الوقت}\"\nعرّف تحية\n    اطبع \"هلا\"\nتحية\n", "7\n14\n7\nهلا\n");
}

#[test]
fn the_function_word_gives_the_value() {
    prints("zero", "عرّف تحية\n    اطبع \"هلا\"\nعرّف مرتين ف\n    ف\n    ف\nمرتين دالة تحية\n", "هلا\nهلا\n");
    prints("kept", "عرّف الوقت\n    أرجع 7\nليكن ف = دالة الوقت\nاطبع ف + 1\n", "8\n");
    prints("params", "عرّف ضعف س
    أرجع س * 2
اطبع طبّق دالة ضعف على (قائمة 1 و 2)
", "[2، 4]
");
}

#[test]
fn a_valueless_function_where_a_value_is_wanted_is_p040() {
    let (ok, text) = both("hint", "عرّف تحية
    اطبع 1
عرّف مرتين ف
    ف
مرتين تحية
");
    assert!(!ok && text.contains("[P040]") && text.contains("دالة تحية"), "{text}");
    // keeping what it gives back (nothing) is the way to get the empty value
    prints("kept_nothing", "عرّف بلا_قيمة
    أرجع
ليكن س = بلا_قيمة
اطبع 1
", "1
");
}
