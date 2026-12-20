//! «كرر ن مرات» على أردوينو: العدد يُحسب مرة واحدة قبل الدورة الأولى (كما في نهج).
#![cfg(feature = "codegen-arduino")]

use lang0::span::FileId;

#[test]
fn repeat_count_is_hoisted_out_of_the_loop_condition() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    let src = "ليكن ن = 3\nكرر ن مرات\n    ن = ن + 1\n    اطبع ن\n";
    let cpp = match lang0::codegen::arduino::transpile_source(src, FileId(0), board) {
        Ok(c) => format!("{c:?}"),
        Err(_) => panic!("رُفض البرنامج"),
    };
    assert!(cpp.contains("nahj_e"), "{cpp}");
    assert!(!cpp.contains("<= nahj_n)"), "{cpp}");
}
