//! `ليكن X = ...` (and its prose spelling `اجعل`) where X is already declared in an enclosing block of the same function (or of the
//! same top-level body) assigns to it, exactly as `X = ...` does (قرارات/13-ليكن-داخل-كتلة-يسند.md). The interpreter and the VM agree.

use lang0::diag::Diagnostic;
use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, vm: bool) -> (String, Result<(), Vec<Diagnostic>>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r)
}

/// The output, the same on the tree interpreter and on the VM.
fn prints(src: &str) -> String {
    let (a, ra) = run(src, false);
    let (b, rb) = run(src, true);
    assert!(ra.is_ok() && rb.is_ok(), "{src}: {:?} {:?}", ra.err().map(|d| d[0].message.clone()), rb.err().map(|d| d[0].message.clone()));
    assert_eq!(a, b, "{src}");
    a
}

fn error(src: &str) -> Diagnostic {
    let (_, a) = run(src, false);
    let (_, b) = run(src, true);
    let (a, b) = (a.expect_err(src), b.expect_err(src));
    assert_eq!((a[0].code, &a[0].message), (b[0].code, &b[0].message), "{src}");
    a[0].clone()
}

#[test]
fn the_example_of_the_decision_prints_three() {
    let src = "عرّف ف\n    اجعل ن = 0\n    لكل ح في [1، 2]\n        اجعل ن = ن + ح\n    أرجع ن\nاطبع ف\n";
    assert_eq!(prints(src), "3\n");
}

#[test]
fn loop_body_assigns() {
    // both spellings, at the top level and in a function
    assert_eq!(prints("ليكن ن = 0\nلكل ح في [1، 2، 3]\n    ليكن ن = ن + ح\nاطبع ن\n"), "6\n");
    assert_eq!(prints("اجعل ن = 0\nلكل ح من 1 إلى 4\n    اجعل ن = ن + ح\nاطبع ن\n"), "10\n");
    assert_eq!(prints("عرّف ف\n    ليكن م = 1\n    كرر 3 مرات\n        ليكن م = م * 2\n    أرجع م\nاطبع ف\n"), "8\n");
}

#[test]
fn if_and_else_bodies_assign() {
    let src = "ليكن ن = 0\nإذا صح\n    ليكن ن = 1\nاطبع ن\nإذا 1 == 2\n    ليكن ن = 2\nوإلا\n    ليكن ن = ن + 10\nاطبع ن\n";
    assert_eq!(prints(src), "1\n11\n");
    // and a name an `if` declares for itself dies with it
    assert_eq!(prints("ليكن ن = 1\nإذا صح\n    ليكن م = 5\n    ليكن ن = ن + م\nاطبع ن\n"), "6\n");
    assert_eq!(error("إذا صح\n    ليكن م = 5\nاطبع م\n").code, "X001");
}

#[test]
fn nested_loops_assign_at_every_depth() {
    let src = "ليكن ن = 0\nلكل أ في [1، 2]\n    لكل ب في [10، 20]\n        ليكن ن = ن + أ * ب\nاطبع ن\n";
    assert_eq!(prints(src), "90\n");
    // declared in the outer loop body, assigned in the inner one
    let src = "لكل أ في [1، 2]\n    ليكن ن = 0\n    لكل ب في [1، 2، 3]\n        ليكن ن = ن + ب\n    اطبع ن\n";
    assert_eq!(prints(src), "6\n6\n");
}

#[test]
fn while_loop_assigns() {
    let src = "ليكن ن = 0\nليكن ع = 0\nطالما ع < 4\n    ليكن ع = ع + 1\n    ليكن ن = ن + ع\nاطبع ن\nاطبع ع\n";
    assert_eq!(prints(src), "10\n4\n");
}

#[test]
fn the_loop_name_and_a_parameter_are_declared_names() {
    assert_eq!(prints("لكل ح في [1، 2]\n    ليكن ن = ح\n    إذا صح\n        ليكن ح = ح * 10\n    اطبع ح + ن\n"), "11\n22\n");
    assert_eq!(prints("عرّف ف ك\n    إذا صح\n        ليكن ك = ك + 1\n    أرجع ك\nاطبع (ف 1)\n"), "2\n");
}

#[test]
fn a_function_boundary_makes_a_fresh_scope() {
    // a global the function does not assign: the function declares its own, the global stays
    let src = "ليكن ن = 100\nعرّف ف\n    ليكن ن = 1\n    لكل ح في [1، 2]\n        ليكن ن = ن + ح\n    أرجع ن\nاطبع ف\nاطبع ن\n";
    assert_eq!(prints(src), "4\n100\n");
    // a name that only an OUTER function has: still a fresh local in the inner one
    let src = "عرّف خارج\n    ليكن ن = 1\n    عرّف داخل\n        ليكن ن = 50\n        إذا صح\n            ليكن ن = ن + 1\n        أرجع ن\n    أرجع (داخل) + ن\nاطبع خارج\n";
    assert_eq!(prints(src), "52\n");
    // `ن = ...` of a global from inside a function stays the error it was
    assert_eq!(error("ليكن ن = 1\nعرّف ف\n    ن = 2\nف\n").code, "X007");
}

#[test]
fn the_same_block_keeps_its_old_reading() {
    assert_eq!(prints("ليكن س = 1\nليكن س = س + 1\nاطبع س\n"), "2\n");
    assert_eq!(prints("عرّف ف\n    ليكن ن = 1\n    ليكن ن = ن + 1\n    أرجع ن\nاطبع ف\n"), "2\n");
    // a name declared in an inner block and again after it, in the outer one: two different variables
    assert_eq!(prints("إذا صح\n    ليكن ن = 1\nليكن ن = 7\nاطبع ن\n"), "7\n");
}

#[test]
fn a_constant_is_never_assigned() {
    assert_eq!(error("ثابت ط = 1\nط = 2\n").code, "X007");
    assert_eq!(error("ثابت ط = 1\nإذا صح\n    ط = 2\n").code, "X007");
    // `ليكن` of a constant's name in an inner block declares a new variable there, as before; the constant stays
    assert_eq!(prints("ثابت ط = 1\nإذا صح\n    ليكن ط = 5\n    اطبع ط\nاطبع ط\n"), "5\n1\n");
}

#[test]
fn new_names_and_other_value_kinds_still_declare() {
    assert_eq!(prints("ليكن ق = [1]\nلكل ح في [2، 3]\n    ليكن ق = ق + [ح]\nاطبع ق\n"), "[1، 2، 3]\n");
    // a new type of value is just an assignment, as `ن = \"نص\"` is
    assert_eq!(prints("ليكن ن = 0\nإذا صح\n    ليكن ن = \"نص\"\nاطبع ن\n"), "نص\n");
    // several names on one line
    assert_eq!(prints("ليكن أ = 1\nإذا صح\n    ليكن أ و ب = 5\n    اطبع ب\nاطبع أ\n"), "5\n5\n");
}

/// The same name spelled with or without the article is a name of its own for this rule (it was never the same declaration).
#[test]
fn a_name_spelled_another_way_is_a_new_variable() {
    assert_eq!(prints("ليكن السطر = 5\nإذا صح\n    ليكن سطر = \"ن\"\n    اطبع السطر\nاطبع السطر\n"), "5\n5\n");
}

/// The formatter works on the text and keeps every `ليكن` as written: no definition of this kind is turned into a step (`+=`).
#[cfg(feature = "fmt")]
#[test]
fn the_formatter_keeps_these_lines_and_their_meaning() {
    use lang0::fmt::{format_with, Style};
    for src in [
        "ليكن ن = 0\nلكل ح في [1، 2]\n    ليكن ن = ن + ح\nاطبع ن\n",
        "ليكن ن = 0\nلكل ح في [1، 2]\n    اجعل ن = ن + ح\nاطبع ن\n",
        "عرّف ف\n    ليكن ن = 0\n    إذا صح\n        ليكن ن = ن + 3\n    أرجع ن\nاطبع ف\n",
    ] {
        let before = prints(src);
        for style in [Style::Keep, Style::Short, Style::Prose] {
            let out = format_with(src, style).unwrap();
            assert!(!out.contains("+="), "{style:?}: {out}");
            assert_eq!(prints(&out), before, "{style:?}: {out}");
        }
    }
}
