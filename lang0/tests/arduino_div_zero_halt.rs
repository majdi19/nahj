//! انحدار: القسمة الصحيحة والباقي على اللوحة توقفان برسالة عند الصفر (لا سلوك غير معرّف في C++).
//! تحتاج الخاصية codegen-arduino (فلا تعمل بلا خاصيات).
#![cfg(feature = "codegen-arduino")]

use lang0::span::FileId;

#[test]
fn arduino_floordiv_and_mod_halt_on_zero() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    let src = "ليكن ب = 0\nاطبع 7 // ب\nاطبع 7 % ب\n";
    let cpp = lang0::codegen::arduino::transpile_source(src, FileId(0), board).expect("تحويل");
    assert!(cpp.contains("nahj_floordiv") && cpp.contains("nahj_mod"), "{cpp}");
    assert!(cpp.matches("if (b == 0) nahj_halt").count() >= 2, "{cpp}");
    assert!(cpp.contains("b == -1"), "{cpp}");
    // دالة الإيقاف تُعرَّف قبل المساعدتين
    assert!(cpp.find("nahj_halt(const char*").unwrap() < cpp.find("nahj_floordiv(").unwrap_or(usize::MAX), "{cpp}");
}
