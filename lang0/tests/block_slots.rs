//! A value declared inside a block must be dropped when the block is left, by every way out, as the tree interpreter
//! drops its scope. A slot that kept it made every later change of a shared list a full copy (quadratic loops).
//! Seen deterministically through `--ذاكرة`: the second big text only fits if the first one is gone.

use std::fs;
use std::process::Command;

/// Runs on both engines under a limit that fits one big value and not two; both must print the same.
fn one_fits(case: &str, main: &str) {
    let path = std::env::temp_dir().join(format!("nahj-slots-{}-{case}.nahj", std::process::id()));
    fs::write(&path, main.replace("كبير", "(\"a\" * 20000000)")).unwrap();
    let run = |engine: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(["--ذاكرة", "32م"]).args(engine).arg(&path).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned())
    };
    let (vm, tree) = (run(&[]), run(&["--مفسر"]));
    let _ = fs::remove_file(&path);
    assert_eq!(tree.0, Some(0), "[{case}] the interpreter itself must fit: {}", tree.1);
    assert_eq!(vm, tree, "[{case}] VM (left) differs from the interpreter (right)");
}

/// `body` inside a function and again at the top level, then one more big value after it.
fn both_levels(case: &str, body: &str) {
    let main = format!("{body}ليكن بعدين = كبير\nاطبع طول بعدين\n");
    one_fits(&format!("{case}_top"), &main);
    let inner: String = main.lines().map(|l| format!("    {l}\n")).collect();
    one_fits(&format!("{case}_fn"), &format!("عرّف ف\n{inner}ف\n"));
}

#[test]
fn end_of_if() {
    both_levels("if", "إذا صح\n    ليكن ب = كبير\n    اطبع طول ب\n");
    both_levels("else", "إذا خطأ\n    اطبع 0\nوإلا\n    ليكن ب = كبير\n    اطبع طول ب\n");
}

#[test]
fn end_of_while_and_its_exits() {
    both_levels("while", "ليكن ك = 0\nطالما ك أصغر من 1\n    ك = ك + 1\n    ليكن ب = كبير\n    اطبع طول ب\n");
    both_levels("while_break", "طالما صح\n    ليكن ب = كبير\n    اطبع طول ب\n    توقف\n");
    both_levels("while_continue", "ليكن ك = 0\nطالما ك أصغر من 1\n    ك = ك + 1\n    ليكن ب = كبير\n    اطبع طول ب\n    تابع\n");
    both_levels("while_nested_break", "طالما صح\n    إذا صح\n        ليكن ب = كبير\n        اطبع طول ب\n        توقف\n");
}

#[test]
fn end_of_for_and_its_exits() {
    both_levels("for_var", "لكل ك من 1 إلى 1\n    ليكن ب = كبير\n    اطبع طول ب\n");
    both_levels("for_break", "لكل ك من 1 إلى 3\n    ليكن ب = كبير\n    اطبع طول ب\n    توقف\n");
    both_levels("for_continue", "لكل ك من 1 إلى 1\n    ليكن ب = كبير\n    اطبع طول ب\n    تابع\n");
    // the list a `لكل` walks is held in a hidden slot
    both_levels("for_iterator", "لكل س في قائمة كبير\n    اطبع طول س\n    توقف\n");
    both_levels("for_item", "لكل س في قائمة كبير\n    اطبع طول س\n");
}

#[test]
fn end_of_match() {
    both_levels("match", "حسب كبير\n    حالة ب\n        اطبع طول ب\n");
}

/// A `تابع` must not leave this round's values to the next one.
#[test]
fn next_round_after_continue() {
    both_levels("continue_rounds", "لكل ك من 1 إلى 3\n    ليكن ب = كبير\n    اطبع طول ب\n    تابع\n");
    both_levels("rounds", "لكل ك من 1 إلى 3\n    ليكن ت = \"a\" * 100\n    إذا صح\n        ليكن ب = كبير\n        اطبع طول ب\n");
}

/// What a function value or a nested function kept stays, whatever happens to the slot.
#[test]
fn captures_survive() {
    let main = "عرّف ف\n    ليكن د = 0\n    لكل ك من 1 إلى 2\n        ليكن ق = قائمة ك\n        د = س يعطي مجموع ق + س\n    اطبع طبّق د على (قائمة 0)\n    إذا صح\n        ليكن ن = قائمة 7\n        عرّف ج\n            أرجع ن\n        اطبع ج\nف\n";
    one_fits("captures", main);
}

/// A variable that starts as a number is not exempt from letting go: any later value that is not certainly a number
/// (a big text, a name that holds one, a nested function writing it, a combined assignment) keeps its slot cleared.
#[test]
fn a_number_variable_that_later_holds_something_big() {
    both_levels("num_then_big", "لكل ك من 1 إلى 1\n    ليكن ب = 1\n    ب = كبير\n    اطبع ب == ب\n");
    both_levels("num_then_name", "لكل ك من 1 إلى 1\n    ليكن ج = كبير\n    ليكن ب = 1\n    ب = ج\n    اطبع ب == ب\n");
    both_levels("num_in_if", "إذا صح\n    ليكن ب = 1\n    ب = كبير\n    اطبع ب == ب\n");
    both_levels("num_in_while", "ليكن ك = 0\nطالما ك أصغر من 1\n    ك = ك + 1\n    ليكن ب = 1\n    ب = كبير\n    اطبع ب == ب\n");
    // an in-out parameter writes through the argument
    one_fits("num_inout", "عدّل ضع ق مع ن\n    ق = ن\nإذا صح\n    ليكن ب = 1\n    ضع ب مع كبير\n    اطبع طول ب\nليكن بعدين = كبير\nاطبع طول بعدين\n");
}
