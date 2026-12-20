//! انحدارات مولّد بايثون: عودية دوال الأنواع ترفع حد العودية، والاسم المجرد لدالة بلا معاملات يُستدعى قبل خطأ تغيير الثابت.
//! تحتاج الخاصية codegen-python (فلا تعمل بلا خاصيات).
#![cfg(feature = "codegen-python")]

use lang0::span::FileId;

fn py(src: &str) -> String {
    lang0::codegen::python::transpile_source(src, FileId(0), Default::default()).expect("تحويل")
}

#[test]
fn a_recursive_type_method_raises_the_recursion_limit() {
    let src = "نوع عدّاد له قيمة\n    عرّف نزول مع ن\n        إذا ن أكبر من 0\n            أرجع نزول العدّاد مع ن - 1\n        أرجع 0\nليكن ع = عدّاد له قيمة 1\nاطبع نزول ع مع 5\n";
    assert!(py(src).contains("sys.setrecursionlimit(5000)"));
}

#[test]
fn a_bare_zero_param_function_is_called_before_the_const_error() {
    let src = "ثابت ك = 1\nعرّف حيّ\n    اطبع \"مرحبا\"\n    أرجع 2\nك = حيّ\n";
    let out = py(src);
    let calls = out.lines().filter(|l| l.trim_end().ends_with("()") && !l.trim_start().starts_with("def ")).count();
    assert!(calls >= 1, "{out}");
}
