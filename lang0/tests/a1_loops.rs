//! Stage A1, criterion 3 (decision page 02): the range loop.
//!   `لكل س من أ إلى ب`         ascending, empty when a > b
//!   `لكل س من أ نزولا إلى ب`   descending (also spelled `نزولًا`), empty when a < b
//! The table a, b in -3..3 in both directions on every engine against Python, the bounds evaluated once, writes to the
//! loop variable that do not change the count, a loop that reaches i64::MAX, and the formatter writing `نزولًا`.
//! The Python engine needs `--features codegen-python`; the wasm engine needs node and a rebuilt lang0.wasm.

#[path = "a1/support.rs"]
mod support;

#[test]
fn loop_table_self_check() {
    support::run_script("loop_table.py", &["--self-check"]);
}

#[test]
fn loop_table_interpreter() {
    support::run_script("loop_table.py", &["--engines", "interp"]);
}

#[test]
fn loop_table_vm() {
    support::run_script("loop_table.py", &["--engines", "vm"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn loop_table_generated_python() {
    support::run_script("loop_table.py", &["--engines", "py"]);
}

#[test]
fn loop_table_wasm() {
    if !support::wasm_wanted("loop_table_wasm") {
        return;
    }
    support::run_script("loop_table.py", &["--engines", "wasm"]);
}

// the two spellings of the descending word, written with code points so the file cannot lose the fathatan
const DOWN_PLAIN: &str = "\u{646}\u{632}\u{648}\u{644}\u{627}"; // نزولا
const DOWN_FATHATAN: &str = "\u{646}\u{632}\u{648}\u{644}\u{64B}\u{627}"; // نزولًا

#[cfg(feature = "fmt")]
fn format_ok(src: &str) -> String {
    match lang0::fmt::format_source(src) {
        Ok(t) => t,
        Err(d) => panic!("the formatter refused {src:?}: {:?}", d.iter().map(|x| x.code).collect::<Vec<_>>()),
    }
}

/// «المنسّق بيكتب `نزولًا`» (page 02): both spellings come out as the one with the fathatan; the result is stable.
#[cfg(feature = "fmt")]
#[test]
fn the_formatter_writes_the_descending_word_with_fathatan() {
    for word in [DOWN_PLAIN, DOWN_FATHATAN] {
        let src = format!("لكل س من 10 {word} إلى 1\n    اطبع س\n");
        let out = format_ok(&src);
        assert!(out.contains(DOWN_FATHATAN), "formatted text lacks the fathatan spelling: {out:?}");
        assert!(!out.contains(DOWN_PLAIN), "formatted text still has the plain spelling: {out:?}");
        assert!(out.contains("إلى 1"), "the rest of the header must stay: {out:?}");
        assert_eq!(format_ok(&out), out, "formatting must be idempotent");
    }
}

#[cfg(feature = "fmt")]
#[test]
fn the_formatter_leaves_ascending_loops_alone() {
    let src = "لكل س من 1 إلى 10\n    اطبع س\n";
    let out = format_ok(src);
    assert_eq!(out, src);
    assert!(!out.contains("\u{646}\u{632}\u{648}\u{644}"), "no descending word may appear: {out:?}");
}

/// The word must also survive nested and function-body loops (indentation is rewritten to four spaces).
#[cfg(feature = "fmt")]
#[test]
fn the_formatter_handles_descending_loops_in_nested_blocks() {
    let src = format!("عرّف ف ن\n  لكل س من ن {DOWN_PLAIN} إلى 1\n      لكل ص من س {DOWN_PLAIN} إلى 1\n          اطبع ص\n");
    let out = format_ok(&src);
    assert_eq!(out.matches(DOWN_FATHATAN).count(), 2, "{out:?}");
    assert!(out.contains("\n    لكل س من ن "), "{out:?}");
    assert_eq!(format_ok(&out), out);
}
