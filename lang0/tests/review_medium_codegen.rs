//! انحدارات أخطاء المولّدات: ترتيب «يشترط» والقيم الافتراضية في بايثون، والقيمة الافتراضية والقوة السالبة على اللوحة.
//! تحتاج الخاصيتين codegen-python وcodegen-arduino (فلا تعمل بلا خاصيات).
#![cfg(all(feature = "codegen-python", feature = "codegen-arduino"))]

use lang0::span::FileId;

#[test]
fn python_computed_default_is_filled_before_the_requires_assert() {
    let src = "ليكن ن = 3\nعرّف ف س مع م = ن * 2\n    يشترط م أكبر من 0\n    أرجع س + م\nاطبع ف 1\n";
    let py = lang0::codegen::python::transpile_source(src, FileId(0), Default::default()).expect("تحويل");
    let d = py.find("is None").expect("القيمة الافتراضية المحسوبة");
    let a = py.find("assert").expect("الشرط");
    assert!(d < a, "{py}");
}

#[test]
fn arduino_default_is_computed_in_the_callee_scope() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    let src = "عرّف ف س مع ص = س\n    أرجع س + ص\nليكن س = 10\nاطبع ف 3\n";
    let cpp = lang0::codegen::arduino::transpile_source(src, FileId(0), board).expect("تحويل");
    // الوسيط الثاني من «س» الدالة (3) لا من «س» العام (10): يمرّ عبر دالة مغلّفة
    assert!(cpp.contains("[](int32_t"), "{cpp}");
}

#[test]
fn arduino_default_naming_a_missing_caller_variable_is_not_a_false_error() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    let src = "عرّف ف س مع ص = س\n    أرجع س + ص\nاطبع ف 3\n";
    assert!(lang0::codegen::arduino::transpile_source(src, FileId(0), board).is_ok());
}

#[test]
fn arduino_power_halts_on_a_negative_exponent() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    let src = "ليكن أ = 0 - 1\nاطبع 2 ^ أ\n";
    let cpp = lang0::codegen::arduino::transpile_source(src, FileId(0), board).expect("تحويل");
    assert!(cpp.contains("nahj_ipow"), "{cpp}");
    assert!(cpp.contains("الأس سالب"), "{cpp}");
    assert!(!cpp.contains("while (b-- > 0)"), "{cpp}");
}
