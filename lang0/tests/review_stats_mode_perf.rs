//! «منوال» يعدّ بالتجزئة لا بالبحث الخطي: قائمة من مئة ألف عدد مختلف تنتهي بسرعة، والنتائج كما كانت.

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
fn mode_of_many_distinct_values_is_fast() {
    let src = "استخدم إحصاء\nليكن ق = قائمة فارغة\nلكل س من 1 إلى 100000\n    أضف س إلى ق\nاطبع منوال ق\n";
    let t = Instant::now();
    assert_eq!(run(src).trim(), "1");
    assert!(t.elapsed().as_secs() < 10, "بطيء: {:?}", t.elapsed());
}

#[test]
fn mode_keeps_first_seen_order_and_number_equality() {
    // 1 و1.0 قيمة واحدة؛ والأول ظهورًا يفوز عند التعادل
    let out = run("استخدم إحصاء\nاطبع منوال (قائمة 5 و 1 و 1.0 و 5 و 2)\nاطبع منوالات (قائمة \"ب\" و \"ا\" و \"ب\" و \"ا\" و 3)\n");
    assert!(out.starts_with("5\n"), "{out}");
    let second = out.lines().nth(1).unwrap_or("");
    assert!(second.contains('ب') && second.contains('ا') && !second.contains('3'), "{out}");
    // 1 و1.0 دمجا في عنصر واحد عدّه 2 فيتعادل مع 5 ويفوز الأسبق
    let out = run("استخدم إحصاء\nاطبع منوال (قائمة 1.0 و 1 و 2)\n");
    assert_eq!(out.trim(), "1.0");
}
