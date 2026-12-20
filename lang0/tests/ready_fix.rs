//! Ready fixes (audit of the fuzz corpus, 0.5): the FIRST line of the commonest errors says what to write, with the writer's
//! own names, because the first line is the one a beginner or a model reads. The explanation after it stays short.

use lang0::diag::Diagnostic;
use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, vm: bool) -> Result<(), Vec<Diagnostic>> {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm).0
}

/// The first error on both engines, which must agree.
fn error(src: &str) -> Diagnostic {
    let (a, b) = (run(src, false).expect_err(src), run(src, true).expect_err(src));
    assert_eq!((a[0].code, &a[0].message, &a[0].help, &a[0].suggestion), (b[0].code, &b[0].message, &b[0].help, &b[0].suggestion), "{src}");
    a[0].clone()
}

fn first(src: &str) -> String {
    let d = error(src);
    format!("{}: {}", d.code, d.message)
}

#[test]
fn x005_says_the_position_to_write() {
    assert_eq!(first("ليكن ق = [1، 2، 3]\nاطبع عنصر 5 من ق\n"), "X005: الموقع 5 خارج حدود القائمة (عدد العناصر 3): آخر موقع هو 3؛ اكتب: عنصر 3 من ق");
    assert_eq!(first("ليكن ق = [1، 2، 3]\nاحذف 9 من ق\n"), "X005: الموقع 9 خارج حدود القائمة (عدد العناصر 3): آخر موقع هو 3؛ اكتب: احذف 3 من ق");
    assert_eq!(first("ليكن ق = [1، 2، 3]\nليكن ن = 7\nاطبع ق[ن]\n"), "X005: الموقع 7 خارج حدود القائمة (عدد العناصر 3): آخر موقع هو 3؛ اكتب: ق[طول ق]");
    assert_eq!(first("ليكن ق = [1، 2، 3]\nضع \"ة\" في ق عند 0\n"), "X005: الموقع 0 خارج حدود القائمة (عدد العناصر 3): القوائم تبدأ من 1؛ اكتب: ضع \"ة\" في ق عند 1");
    assert_eq!(first("ليكن ق = [1، 2، 3]\nاطبع عنصر (-2) من ق\n"), "X005: الموقع -2 خارج حدود القائمة (عدد العناصر 3): لا عدّ من الآخر بالسالب؛ اكتب: عنصر (طول ق - 1) من ق");
    assert_eq!(first("ليكن ق = []\nاطبع عنصر 1 من ق\n"), "X005: الموقع 1 خارج حدود القائمة (عدد العناصر 0): القائمة فارغة، فلا موقع فيها؛ اكتب قبل القراءة: إذا (طول ق) > 0");
    assert_eq!(error("ليكن ق = [1، 2، 3]\nاطبع عنصر 5 من ق\n").suggestion.as_deref(), Some("اطبع عنصر 3 من ق"));
}

#[test]
fn x003_names_the_divisor() {
    assert_eq!(first("ليكن س = 5\nليكن ع = 0\nاطبع س / ع\n"), "X003: لا يمكنك القسمة على صفر: «ع» يساوي 0 هنا؛ اكتب قبل القسمة: إذا ع != 0");
    assert_eq!(first("اطبع 10 / (3 - 3)\n"), "X003: لا يمكنك القسمة على صفر: «3 - 3» يساوي 0 هنا؛ اكتب قبل القسمة: إذا 3 - 3 != 0");
    assert_eq!(first("اطبع 10 // 0\n"), "X003: لا يمكنك القسمة على صفر: المقسوم عليه في «10 // 0» هو 0 نفسه؛ اكتب عددًا غير صفر مكان 0");
}

#[test]
fn x006_gives_the_guard_with_the_names() {
    assert_eq!(first("ليكن د = قاموس \"أ\" هو 1\nاطبع قيمة \"ب\" من د\n"), "X006: لا يوجد مفتاح \"ب\" في القاموس؛ اكتب قبل هذا السطر: إذا يحتوي د على \"ب\"");
    assert_eq!(first("ليكن د = قاموس \"أ\" هو 1\nاحذف \"ب\" من د\n"), "X006: لا يوجد مفتاح \"ب\" في القاموس؛ اكتب قبل هذا السطر: إذا يحتوي د على \"ب\"");
}

#[test]
fn x002_gives_the_line_that_works() {
    // `نجاح س // ص` is `(نجاح س) // ص`
    let d = error("عرّف ف أ مع ب\n    أرجع نجاح أ // ب\nاطبع ف 4 مع 2\n");
    assert_eq!(d.message, "لا يمكنك استعمال «//» بين نتيجة وصحيح: «نجاح» تأخذ ما يليها مباشرة؛ اكتب: نجاح (أ // ب)");
    assert_eq!(d.suggestion.as_deref(), Some("أرجع نجاح (أ // ب)"));
    // text and a number
    assert_eq!(first("ليكن ن = 3\nاطبع \"س\" + ن\n"), "X002: لا يمكنك جمع نص مع صحيح؛ اكتب: \"س{ن}\"");
    assert_eq!(first("ليكن ن = 3\nاطبع ن + \"س\"\n"), "X002: لا يمكنك جمع صحيح مع نص؛ اكتب: نص ن + \"س\"");
    // «عند الفشل» on a value that is not a result
    assert_eq!(
        first("ليكن ق = [1، 2]\nاطبع (عنصر 1 من ق) عند الفشل \"x\"\n"),
        "X002: «عند الفشل» تتطلب نتيجة أو خيار، والقيمة هنا من نوع صحيح؛ اكتب: (عنصر 1 من ق) (بلا هذه العبارة، فالقيمة ليست نتيجة)"
    );
    // `عنصر` on a dictionary
    assert_eq!(
        first("ليكن د = قاموس \"أ\" هو 1\nاطبع عنصر 1 من د\n"),
        "X002: «عنصر» تتطلب قائمة أو نص، والقيمة هنا من نوع قاموس؛ اكتب: قيمة 1 من د («قيمة» هي التي تقرأ من قاموس)"
    );
}

#[test]
fn x001_says_the_line_to_define_it() {
    assert_eq!(first("ع += 1\n"), "X001: لم تعرّف «ع» قبل إسناد قيمة إليه؛ اكتب: ليكن ع = 0");
    assert_eq!(first("إذا صح\n    ص = 1\nاطبع ص\n"), "X001: الاسم «ص» غير معرّف؛ اكتب: ص = 0 قبل الكتلة التي في السطر 2");
    assert_eq!(first("عرّف ف\n    أعد 5\nاطبع ف\n"), "X001: الاسم «أعد» غير معرّف؛ اكتب: أرجع 5");
    assert_eq!(first("لكل ي في مدى(5)\n    اطبع ي\n"), "X001: الاسم «مدى» غير معرّف؛ اكتب: لكل ي من 1 إلى 5");
    assert_eq!(first("اطبع ع\n"), "X001: الاسم «ع» غير معرّف؛ اكتب قبل هذا السطر: ليكن ع = ...");
}

#[test]
fn x008_and_x009_and_x018() {
    assert_eq!(first("عرّف جمع أ مع ب\n    أرجع أ + ب\nاطبع جمع 2\n"), "X008: الوسيط «مع ب» مفقود عند استدعاء «جمع»؛ اكتب: جمع 2 مع ب (وضع قيمته مكان الاسم)");
    assert_eq!(first("عرّف وحيد أ\n    أرجع أ\nاطبع وحيد 1 مع 2\n"), "X008: «وحيد» لا تقبل «مع»؛ اكتب: اطبع وحيد 1");
    assert_eq!(first("عرّف جمع أ مع ب\n    أرجع أ + ب\nاطبع جمع 1 إلى 2\n"), "X008: «جمع» لا تقبل «إلى»؛ اكتب: اطبع جمع 1 مع 2");
    assert_eq!(first("عرّف ثابتة\n    أرجع 1\nاطبع ثابتة 1\n"), "X008: مرّرت وسائط زائدة إلى «ثابتة»، وهي تقبل 0 فقط؛ اكتب: ثابتة()");
    assert_eq!(first("اطبع مجموع (قائمة 1 و 2) مع 3\n"), "X008: «مجموع» لا تقبل «مع»؛ اكتب: مجموع (قائمة 1 و 2)");
    assert_eq!(first("ليكن اسم = \"س\"\nاطبع اسم \"زوجي\"\n"), "X009: لا يمكنك استدعاء «اسم» كدالة (نوعها نص)؛ لطباعة قيمتين افصل بينهما بـ«و»: اكتب: اطبع اسم و \"زوجي\"");
    let d = error("ليكن ن = 5\nإذا ن\n    اطبع 1\n");
    assert!(d.message.contains("؛ اكتب مقارنة: ن لا يساوي 0"), "{}", d.message);
}

#[test]
fn parse_errors_lead_with_the_fix() {
    assert_eq!(first("عرّف أكثر أ و ب\n    أرجع 1\n"), "P001: لكل معامل بعد الأول حرف جر قبله (مثل «مع»)؛ اكتب: عرّف أكثر أ مع ب");
    assert_eq!(first("ليكن إذاً = 3\n"), "P014: «إذاً» كلمة محجوزة ولا تصلح اسمًا؛ اكتب: ليكن إذاً_جديد = 3");
    assert_eq!(first("ليكن م = قاموس\nاطبع م.طول\n"), "P021: لا تُستعمل النقطة للوصول إلى الحقول في هذه الصياغة؛ اكتب «طول م» بدل «م.طول»");
}
