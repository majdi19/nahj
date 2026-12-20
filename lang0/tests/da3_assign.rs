//! Experiment (branch exp/da3-assign, not for merging): `ضع X في NAME` without `عند` means `NAME = X` when NAME is a plain name
//! (defined: it takes the value; not visible: it is defined, as `NAME = X` does). A variable that holds a list or a dictionary keeps
//! its meaning (`ضع` needs `عند`), and a place that is not a plain name (`س[1]`, `علامة طالب`) is untouched.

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
fn put_on_a_plain_variable_assigns() {
    assert_eq!(prints("ليكن ع = 1\nضع 5 في ع\nاطبع ع\n"), "5\n");
    assert_eq!(prints("ليكن ع = 1\nضع ع + 1 في ع\nاطبع ع\n"), "2\n");
    // any type, as `ع = ...` allows
    assert_eq!(prints("ليكن ع = 1\nضع \"نص\" في ع\nاطبع ع\n"), "نص\n");
    // inside a function, on a local and a parameter
    assert_eq!(prints("عرّف ف أ\n    ضع أ * 2 في أ\n    أرجع أ\nاطبع ف 4\n"), "8\n");
    // in a loop
    assert_eq!(prints("ليكن م = 0\nلكل ي من 1 إلى 4\n    ضع م + ي في م\nاطبع م\n"), "10\n");
}

#[test]
fn put_on_a_name_nobody_defined_defines_it() {
    assert_eq!(prints("ضع 5 في ع\nاطبع ع\n"), "5\n");
    assert_eq!(prints("عرّف ف\n    ضع 3 في ن\n    ضع ن + 1 في ك\n    أرجع ك\nاطبع ف\n"), "4\n");
    // reading the name first is still an unknown name
    assert_eq!(error("ضع ع + 1 في ع\n").code, "X001");
    // a name that a function sees from the top level is not a new local (as for `ع = ...`)
    assert_eq!(error("ضع 1 في ع\nعرّف ف\n    ضع 2 في ع\nف\n").code, "X007");
}

#[test]
fn a_container_keeps_its_meaning() {
    for src in ["ليكن ق = [1، 2]\nضع 5 في ق\n", "ليكن ق = قاموس \"أ\" هو 1\nضع 5 في ق\n"] {
        let d = error(src);
        assert_eq!(d.code, "X008", "{src}");
        assert!(d.message.contains("«عند»"), "{}", d.message);
    }
    assert_eq!(prints("ليكن ق = [1، 2]\nضع 5 في ق عند 2\nاطبع ق\n"), "[1، 5]\n");
    assert_eq!(prints("ليكن د = قاموس \"أ\" هو 1\nضع 5 في د عند \"ب\"\nاطبع د[\"ب\"]\n"), "5\n");
    // an element place that is not a plain name: as before
    assert_eq!(error("ليكن ق = [1، 2]\nضع 5 في ق[1]\n").code, "X014");
}

#[test]
fn a_constant_cannot_be_put_into() {
    assert_eq!(error("ثابت ط = 1\nضع 2 في ط\n").code, "X014");
}
