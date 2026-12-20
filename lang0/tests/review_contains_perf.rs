//! «ضمن» على النصوص: فحص العضوية لا يقطّع النص كله، وقاعدة «الحرف الكامل» كما كانت.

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
fn membership_in_a_big_text_is_fast() {
    let src = "ليكن نص = \"\"\nكرر 100000 مرات\n    نص = نص + \"كلمةٌ \"\nليكن ع = 0\nكرر 20000 مرات\n    إذا \"كلمةٌ\" ضمن نص\n        ع = ع + 1\nاطبع ع\n";
    let t = Instant::now();
    assert_eq!(run(src).trim(), "20000");
    assert!(t.elapsed().as_secs() < 10, "بطيء: {:?}", t.elapsed());
}

#[test]
fn whole_letter_rule_is_kept() {
    // ب مع الفتحة حرف واحد: «ب» وحدها ليست داخله، لكنها موجودة في موضع آخر حدّاه حدّا حرف
    let out = run("اطبع \"ب\" ضمن \"بَ\"\nاطبع \"ب\" ضمن \"بَ ب\"\nاطبع \"بَ\" ضمن \"ابَ\"\nاطبع \"\" ضمن \"س\"\n");
    assert_eq!(out.trim(), "خطأ\nصح\nصح\nصح");
}
