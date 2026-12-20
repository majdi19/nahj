//! «نسّق --أسلوب»: التعديلات المستقلة تُطبَّق دفعة واحدة، والنتيجة نفسها، والزمن ليس تربيعيًا.
//! تحتاج الخاصية fmt (فلا تعمل بلا خاصيات).
#![cfg(feature = "fmt")]

use lang0::nahw_fmt::convert;
use std::time::Instant;

#[test]
fn many_independent_edits_convert_fast_and_round_trip() {
    let mut plain = String::new();
    let mut grammar = String::new();
    for i in 1..=1500 {
        plain.push_str(&format!("عرّف ف{i}\n    أرجع {i}\n"));
        grammar.push_str(&format!("ف{i} هو {i}\n"));
    }
    let t = Instant::now();
    let got = convert(&plain, true).expect("تحويل");
    assert_eq!(got, grammar);
    let back = convert(&got, false).expect("تحويل عكسي");
    assert_eq!(back, plain);
    assert!(t.elapsed().as_secs() < 20, "بطيء: {:?}", t.elapsed());
}
