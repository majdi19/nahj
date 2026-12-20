//! «اختر» لا ينسخ القائمة كلها لأخذ عنصر واحد: 100000 اختيار من قائمة بمئة ألف عنصر تنتهي بسرعة.

use lang0::span::SourceMap;
use lang0::Io;
use std::time::Instant;

fn run(src: &str) -> String {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    assert!(r.is_ok(), "{:?}", r.err().map(|d| d[0].message.clone()));
    String::from_utf8_lossy(&out).replace("\r\n", "\n")
}

#[test]
fn choice_from_a_big_list_does_not_copy_it() {
    let src = "استخدم عشوائي\nليكن ق = قائمة فارغة\nلكل س من 1 إلى 100000\n    أضف س إلى ق\nليكن م = 0\nكرر 100000 مرات\n    م = م + اختر ق\nاطبع م > 0\n";
    let t = Instant::now();
    assert_eq!(run(src).trim(), "صح");
    assert!(t.elapsed().as_secs() < 10, "بطيء: {:?}", t.elapsed());
}

#[test]
fn choice_still_picks_a_member_of_a_text_or_list() {
    let out = run("استخدم عشوائي\nاطبع (اختر \"ب\") == \"ب\"\nاطبع (اختر (قائمة 7)) == 7\n");
    assert_eq!(out.trim(), "صح\nصح");
}
