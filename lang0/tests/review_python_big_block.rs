//! محوّل بايثون: كتلة عليا طويلة فيها «أضف» لا تنسخ الذيل عند كل جملة (التكلفة تربيعية).
//! تحتاج الخاصية codegen-python (فلا تعمل بلا خاصيات).
#![cfg(feature = "codegen-python")]

use lang0::span::FileId;
use std::time::Instant;

#[test]
fn long_top_level_block_with_a_mutation_transpiles_fast() {
    let mut src = String::from("ليكن ق = قائمة فارغة\nأضف 1 إلى ق\nليكن س = 0\n");
    for _ in 0..6000 {
        src.push_str("س = س + 1\n");
    }
    src.push_str("اطبع س\n");
    let t = Instant::now();
    let py = lang0::codegen::python::transpile_source(&src, FileId(0), Default::default()).expect("تحويل");
    assert!(py.contains("append"), "{py}");
    assert!(t.elapsed().as_secs() < 10, "بطيء: {:?}", t.elapsed());
}
