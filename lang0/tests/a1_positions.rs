//! Fix round B (page 01: X004 keeps ONE meaning, «الناتج أكبر من المسموح»): a big integer where only an ordinary integer makes
//! sense (a position, a repeat count, a loop bound, a digit count) is NOT «over a million bits». Positions are X005 (out of
//! range: no list has 2^70 places); counts and bounds are X002 (the value does not fit the place). The message says what the
//! place wanted, and never talks about a million bits.

use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, vm: bool) -> (Vec<&'static str>, String) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.l0".to_string(), src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    match r {
        Ok(()) => (vec![], String::new()),
        Err(d) => (d.iter().map(|x| x.code).collect(), d.iter().map(|x| format!("{} {}", x.message, x.help.clone().unwrap_or_default())).collect::<Vec<_>>().join("\n")),
    }
}

#[test]
fn big_integers_in_i64_places_are_not_the_size_limit() {
    let cases: &[(&str, &str, &str)] = &[
        ("list position (word form)", "ليكن ل = قائمة 1 و 2\nاطبع عنصر (2 ^ 70) من ل\n", "X005"),
        ("text position", "اطبع عنصر (2 ^ 70) من \"abc\"\n", "X005"),
        ("repeat count", "كرر 2 ^ 70 مرات\n    اطبع 1\n", "X002"),
        ("range end", "لكل س من 1 إلى 2 ^ 70\n    اطبع س\n", "X002"),
        ("range start, descending", "لكل س من 2 ^ 70 نزولا إلى 1\n    اطبع س\n", "X002"),
        ("text repeat", "اطبع \"أ\" * (2 ^ 70)\n", "X002"),
        ("list repeat", "اطبع (قائمة 1) * (2 ^ 70)\n", "X002"),
        ("rounding digits", "اطبع تقريب 2.5 إلى (2 ^ 70)\n", "X002"),
        ("remove position", "ليكن ل = قائمة 1 و 2\nاحذف (2 ^ 70) من ل\n", "X005"),
    ];
    let mut bad = vec![];
    for (name, src, want) in cases {
        for vm in [false, true] {
            let (codes, msg) = run(src, vm);
            if codes.first() != Some(want) || msg.contains("مليون") {
                bad.push(format!("{name} [{}]: got {codes:?}, wanted {want}; message: {msg}", if vm { "vm" } else { "tree" }));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn the_size_limit_keeps_its_one_meaning() {
    for vm in [false, true] {
        let (codes, msg) = run("اطبع 10 ^ 10 ^ 10\n", vm);
        assert_eq!(codes, vec!["X004"]);
        assert!(msg.contains("مليون"), "{msg}");
    }
}
