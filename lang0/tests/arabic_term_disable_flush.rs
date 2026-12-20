//! إطفاء ترتيب العربية وفي المخزن سطر ناقص: يخرج المحجوز أولًا.
use lang0::arabic_term::{set_enabled, ArabicOut};
use std::io::Write;

#[test]
fn held_part_comes_out_before_later_writes() {
    std::env::set_var("NAHJ_BIDI", "1");
    let mut sink: Vec<u8> = Vec::new();
    {
        let mut o = ArabicOut::new(&mut sink);
        o.write_all("abc ".as_bytes()).unwrap();
        set_enabled(false);
        o.write_all("xyz".as_bytes()).unwrap();
    }
    assert_eq!(String::from_utf8(sink).unwrap(), "abc xyz");
}
