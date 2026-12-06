//! Last-use moves (`src/vm/liveness.rs`) change speed only: the VM must print and fail exactly like the tree
//! interpreter. These tests cover programs where a last-use move could be observable.

use std::fs;
use std::process::Command;

/// Runs `main` (beside `extra` module files) on both engines; they must agree. Returns what they printed.
fn agree(case: &str, main: &str, extra: &[(&str, &str)], flags: &[&str]) -> String {
    let dir = std::env::temp_dir().join(format!("nahj-moves-{}-{case}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (name, text) in extra {
        fs::write(dir.join(format!("{name}.nahj")), text).unwrap();
    }
    fs::write(dir.join("main.nahj"), main).unwrap();
    let run = |engine: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(flags).args(engine).arg("main.nahj").current_dir(&dir).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let vm = run(&[]);
    let tree = run(&["--مفسر"]);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(vm, tree, "[{case}] VM (left) differs from the interpreter (right)");
    format!("{}{}", vm.1, vm.2)
}

const READS_GLOBAL: &str = "ليكن ق = قائمة 1 و 2\nعرّف زد س\n    اطبع طول ق\n    أرجع س\n";

/// A function that reads a global and later declares a local of the same name must not take the global away.
#[test]
fn global_read_before_a_local_of_the_same_name() {
    let main = format!("{READS_GLOBAL}عرّف ف\n    ق = زد ق\n    ليكن ق = 5\n    اطبع ق\nف\nاطبع ق\n");
    agree("global_then_local", &main, &[], &[]);
    let main = format!("{READS_GLOBAL}عرّف ف ش\n    إذا ش\n        ليكن ق = قائمة 9\n        اطبع ق\n    ق = زد ق\n    اطبع ق\nف خطأ\nاطبع ق\n");
    agree("global_then_block_local", &main, &[], &[]);
}

/// `الالب` finds the variable `الب`: a later read in that spelling keeps it.
#[test]
fn another_spelling_of_the_same_variable() {
    let main = "عرّف ف\n    ليكن الب = قائمة 1 و 2\n    ليكن س = الب\n    اطبع الالب\n    اطبع س\nف\n";
    assert_eq!(agree("al_al", main, &[], &[]), "[1، 2]\n[1، 2]\n");
}

const COUNTER: &str = "نوع عداد له ن\n    عدّل NAME مع س\n        ن العداد = (ن العداد) + س\n";

/// A mutating method may write into a field of the first argument, whatever the head also names: keep its root.
#[test]
fn a_method_writing_through_a_field_place() {
    let main = format!(
        "{}نوع علبة له ع\nعرّف زيد ص مع س\n    أرجع 0\nعرّف ف\n    ليكن ب = علبة له ع (عداد له ن 1)\n    زيد (ع ب) مع 5\n    اطبع \"تم\"\nف\n",
        COUNTER.replace("NAME", "الزيد")
    );
    agree("method_other_spelling", &main, &[], &[]);
    let module = COUNTER.replace("NAME", "أول");
    let main = "استخدم عدادات\nنوع علبة له ع\nعرّف ف\n    ليكن ب = علبة له ع (عداد له ن 1)\n    أول (ع ب) مع 5\n    اطبع \"تم\"\nف\n";
    agree("module_method_field", main, &[("عدادات", &module)], &[]);
    let main = "استخدم عدادات\nعرّف ف\n    ليكن ب = عداد له ن 1\n    أول ب مع 5\n    اطبع \"تم\"\nف\n";
    agree("module_method_bare", main, &[("عدادات", &module)], &[]);
}

/// Under `--ذاكرة` nothing is moved, so the same programs stop with X029.
#[test]
fn the_memory_limit_sees_the_same_copies() {
    let main = "عرّف زد ق مع س\n    أضف س إلى ق\n    أرجع ق\nعرّف ابن\n    ليكن ق = قائمة 0\n    لكل ك من 1 إلى 1000000\n        أضف ك إلى ق\n    ق = زد ق مع 5\n    أرجع طول ق\nاطبع ابن\n";
    for limit in ["28م", "36م", "44م", "200م"] {
        agree(&format!("limit_{limit}"), main, &[], &["--ذاكرة", limit]);
    }
}

/// Appending in place keeps the larger capacity, which a limit counts: not done under one.
#[test]
fn the_memory_limit_after_a_list_append() {
    let main = "ليكن ق = قائمة 0\nلكل ك من 1 إلى 600000\n    أضف ك إلى ق\nق = ق + (قائمة 1)\nليكن س = \"a\" * 14000000\nاطبع طول س\n";
    // (at lower limits both stop inside the loop; the engines have always named different columns there)
    for limit in ["30م", "36م", "48م"] {
        agree(&format!("append_{limit}"), main, &[], &["--ذاكرة", limit]);
    }
}
