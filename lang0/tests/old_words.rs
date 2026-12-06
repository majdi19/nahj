//! The old print words stay accepted (decision of 2 December, `قرارات/أسماء-2-ديسمبر.md`). Everything else in the tests writes the
//! new ones; THIS is the one test that writes the old ones on purpose, so a word move must leave this file alone.

use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, vm: bool) -> (String, bool) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r.is_ok())
}

#[test]
fn the_old_print_words_still_run_and_the_formatter_replaces_them() {
    let old = "قل \"أ\" و 2\nإذا صح فقل 3\n";
    for vm in [false, true] {
        assert_eq!(run(old, vm), ("أ 2\n3\n".to_string(), true), "vm = {vm}");
    }
    #[cfg(any(feature = "tools", feature = "fmt"))]
    assert_eq!(lang0::fmt::format_source(old).unwrap(), "اطبع \"أ\" و 2\nإذا صح فاطبع 3\n");
}
