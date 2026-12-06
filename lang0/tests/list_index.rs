//! The hidden membership index of a list (`س ضمن ق`, piece «فهرس», `src/seq_index.rs`) must answer exactly what a walk over the
//! list answers. Each program here searches a list of 40 or more elements many times (so the index is built), changes the
//! list in some way, searches again, and compares every answer with a walk written in the language itself (`يدوي`, which
//! uses `يساوي` only). A difference prints `فرق` and the value; a clean run prints `تم`. Run on the VM, on the tree
//! interpreter, and under `--ذاكرة` (where no index is built).

use std::fs;
use std::process::Command;

/// The oracle and the checker, in the language.
const HELPERS: &str = "عرّف يدوي ق مع س
    لكل ع في ق
        إذا ع يساوي س
            أرجع صح
    أرجع خطأ
عرّف تحقق ق مع س
    إذا (س ضمن ق) يساوي (يدوي ق مع س)
        ليكن ح = 0
    وإلا
        اطبع \"فرق\" و س
عرّف سخّن ق
    لكل ك من 1 إلى 30
        ليكن ح = (7 ضمن ق)
";

/// A list of `n` integers 1..n written as `ق`.
const FILL: &str = "ليكن ق = قائمة فارغة\nلكل ك من 1 إلى 60\n    أضف ك إلى ق\n";

fn run_case(case: &str, body: &str) {
    let src = format!("{HELPERS}{FILL}{body}اطبع \"تم\"\n");
    let path = std::env::temp_dir().join(format!("nahj-index-{}-{case}.nahj", std::process::id()));
    fs::write(&path, src).unwrap();
    let run = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(args).arg(&path).output().unwrap();
        (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    let runs = [("vm", run(&[])), ("interpreter", run(&["--مفسر"])), ("limit", run(&["--ذاكرة", "64م"]))];
    let _ = fs::remove_file(&path);
    for (name, (code, out, err)) in runs {
        assert_eq!((code, out.as_str()), (Some(0), "تم\n"), "[{case}] {name}: {err}");
    }
}

#[test]
fn numbers_that_are_equal_are_found() {
    // an integer equals the float with the same value, and only that one
    run_case(
        "int_float",
        "سخّن ق\nتحقق ق مع 7\nتحقق ق مع 7.0\nتحقق ق مع 7.5\nتحقق ق مع 61\nتحقق ق مع 60.0\nتحقق ق مع 0\nتحقق ق مع (0 - 1)\n\
         أضف 2.5 إلى ق\nتحقق ق مع 2.5\nتحقق ق مع 2\nتحقق ق مع 3.0\n",
    );
    // the negative zero is the zero; 2^53 + 1 is not 2^53 as a float; a huge float is only itself
    run_case(
        "zero_and_2_53",
        "ضع (0 - 0.0) في ق عند 3\nضع 9007199254740992.0 في ق عند 4\nسخّن ق\nتحقق ق مع 0\nتحقق ق مع 0.0\nتحقق ق مع (-0.0)\n\
         تحقق ق مع 9007199254740992\nتحقق ق مع 9007199254740993\nتحقق ق مع 9007199254740992.0\nتحقق ق مع (1000000000000.0 * 1000000000000.0)\nتحقق ق مع 100000000000000000000\n",
    );
    run_case(
        "big_in_list",
        "أضف 100000000000000000000 إلى ق\nسخّن ق\nتحقق ق مع 100000000000000000000\nتحقق ق مع (100000000000.0 * 1000000000.0)\nتحقق ق مع 100000000000000000001\nتحقق ق مع 5\n",
    );
    run_case("bool_and_int", "أضف صح إلى ق\nسخّن ق\nتحقق ق مع صح\nتحقق ق مع خطأ\nتحقق ق مع 1\nتحقق ق مع 0\n");
}

#[test]
fn a_change_after_the_index_was_built_is_seen() {
    run_case("set_item", "سخّن ق\nضع 1000 في ق عند 5\nتحقق ق مع 1000\nتحقق ق مع 5\nضع 5 في ق عند 5\nتحقق ق مع 5\nتحقق ق مع 1000\n");
    run_case("remove_item", "سخّن ق\nليكن ح = احذف 5 من ق\nتحقق ق مع 5\nتحقق ق مع 6\nأضف 5 إلى ق\nتحقق ق مع 5\n");
    run_case("remove_front", "سخّن ق\nلكل ك من 1 إلى 40\n    ليكن ح = احذف 1 من ق\nتحقق ق مع 1\nتحقق ق مع 41\nتحقق ق مع 60\n");
    run_case("append_after", "سخّن ق\nلكل ك من 100 إلى 140\n    أضف ك إلى ق\n    تحقق ق مع ك\n    تحقق ق مع (ك + 1000)\n");
    // the same value twice: removing one of them leaves the other
    run_case("duplicate", "أضف 7 إلى ق\nسخّن ق\nليكن ح = احذف 7 من ق\nتحقق ق مع 7\nليكن ح = احذف 6 من ق\nتحقق ق مع 7\n");
    run_case("sorted_and_reversed", "سخّن ق\nرتّب ق\nتحقق ق مع 60\nاعكس ق\nتحقق ق مع 59\nتحقق ق مع 61\n");
    run_case("interleaved", "لكل ك من 1 إلى 200\n    أضف (ك * 3) إلى ق\n    تحقق ق مع (ك * 3)\n    تحقق ق مع (ك * 3 + 1)\n    إذا ك % 7 يساوي 0\n        ليكن ح = احذف 1 من ق\n");
}

#[test]
fn texts_with_marks() {
    let words = "ليكن ق = قائمة فارغة\nلكل ك من 1 إلى 50\n    أضف (\"ب\" * ك) إلى ق\nأضف \"بَ\" إلى ق\nأضف \"é\" إلى ق\nأضف \"لّا\" إلى ق\n";
    let src = |checks: &str| format!("{words}سخّن ق\n{checks}");
    run_case(
        "marks",
        &src("تحقق ق مع \"بَ\"\nتحقق ق مع \"ب\"\nتحقق ق مع \"é\"\nتحقق ق مع \"é\"\nتحقق ق مع \"لّا\"\nتحقق ق مع \"لا\"\nتحقق ق مع \"\"\nتحقق ق مع (\"ب\" * 7)\n"),
    );
    run_case("texts_then_change", &src("ضع \"جديد\" في ق عند 2\nتحقق ق مع \"جديد\"\nتحقق ق مع (\"ب\" * 2)\n"));
}

#[test]
fn elements_that_are_not_keys() {
    // lists, dictionaries and mixed content: the walk stays the answer
    run_case("lists_inside", "أضف (قائمة 1 و 2) إلى ق\nسخّن ق\nتحقق ق مع (قائمة 1 و 2)\nتحقق ق مع (قائمة 2 و 1)\nتحقق ق مع 5\n");
    run_case("dict_inside", "أضف (قاموس \"أ\" هو 1) إلى ق\nسخّن ق\nتحقق ق مع (قاموس \"أ\" هو 1)\nتحقق ق مع 5\n");
    run_case("search_a_list", "سخّن ق\nتحقق ق مع (قائمة 1)\nتحقق ق مع (قاموس فارغ)\n");
}

#[test]
fn copies_do_not_share_the_index() {
    run_case(
        "copy_then_change",
        "سخّن ق\nليكن ق2 = ق\nأضف 999 إلى ق2\nتحقق ق مع 999\nتحقق ق2 مع 999\nضع 5 في ق2 عند 1\nتحقق ق مع 1\nتحقق ق2 مع 1\nتحقق ق مع 5\nتحقق ق2 مع 5\n",
    );
    run_case(
        "inout_change",
        "عدّل ضيف ق مع س\n    أضف س إلى ق\nسخّن ق\nضيف ق مع 777\nتحقق ق مع 777\nتحقق ق مع 778\n",
    );
    run_case("function_copy", "عرّف زد ق مع س\n    أضف س إلى ق\n    أرجع ق\nسخّن ق\nليكن ك2 = زد ق مع 500\nتحقق ق مع 500\nتحقق ك2 مع 500\n");
}

#[test]
fn many_lists_each_with_its_own_index() {
    run_case(
        "two_lists",
        "ليكن ص = قائمة فارغة\nلكل ك من 1 إلى 60\n    أضف (ك * 2) إلى ص\nسخّن ق\nسخّن ص\nتحقق ق مع 4\nتحقق ص مع 4\nتحقق ص مع 3\nأضف 3 إلى ص\nتحقق ص مع 3\nتحقق ق مع 3\n",
    );
}

#[test]
fn a_nan_built_in_the_language() {
    // 10.0 ^ 400 overflows to infinity, and infinity minus infinity is not a number: equal to nothing, itself included
    let nan = "ليكن لانهاية = 10.0 ^ 400\nليكن شاذ = لانهاية - لانهاية\n";
    // searched for, before and after it is in the list
    run_case(
        "nan_needle",
        &format!("{nan}سخّن ق\nتحقق ق مع شاذ\nأضف شاذ إلى ق\nتحقق ق مع شاذ\nإذا (شاذ ضمن ق)\n    قل \"فرق\"\nتحقق ق مع 7\nتحقق ق مع لانهاية\n"),
    );
    // inside the list when the index is built; infinities are ordinary keys
    run_case(
        "nan_element",
        &format!("{nan}ضع شاذ في ق عند 3\nأضف لانهاية إلى ق\nأضف (0 - لانهاية) إلى ق\nسخّن ق\nتحقق ق مع شاذ\nتحقق ق مع 3\nتحقق ق مع 4\nتحقق ق مع 60\nتحقق ق مع لانهاية\nتحقق ق مع (0 - لانهاية)\nأضف شاذ إلى ق\nتحقق ق مع شاذ\nتحقق ق مع 60\nإذا (شاذ ضمن ق)\n    قل \"فرق\"\n"),
    );
}
