//! Interpreter unit tests, written in the "نحو" syntax and run through the real parser.

use crate::diag::Diagnostic;
use crate::span::SourceMap;
use crate::Io;

fn run_named(name: &str, src: &str, input: &str) -> (String, Result<(), Vec<Diagnostic>>) {
    let mut sm = SourceMap::new();
    let id = sm.add(name, src);
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let r = crate::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    (String::from_utf8(out).unwrap().replace("\r\n", "\n"), r)
}

fn ok_in(src: &str, input: &str) -> String {
    let (out, r) = run_named("test.l0", src, input);
    if let Err(d) = r {
        panic!("unexpected error {} {}: {} / {:?}\n(output so far: {out})", d[0].code, d.len(), d[0].message, d[0].help);
    }
    out
}

fn ok(src: &str) -> String {
    ok_in(src, "")
}

fn err_in(src: &str, input: &str) -> (String, Diagnostic) {
    let (out, r) = run_named("test.l0", src, input);
    match r {
        Err(mut d) => (out, d.remove(0)),
        Ok(()) => panic!("expected an error, but it ran; output: {out}"),
    }
}

fn err(src: &str) -> Diagnostic {
    err_in(src, "").1
}

fn code(src: &str) -> &'static str {
    err(src).code
}

// ---------------------------------------------------------------- numbers and display

#[test]
fn numbers_and_display() {
    assert_eq!(ok("اطبع 1 + 2 × 3 و 10 / 4 و 10 / 5 و 7 // 2 و -7 // 2 و -7 % 3 و 2 ^ 10 و 2 ^ -1"), "7 2.5 2.0 3 -4 2 1024 0.5\n");
    assert_eq!(ok("اطبع 0.1 و 2.0 و 1 + 0.5 و 1 يساوي 1.0"), "0.1 2.0 1.5 صح\n");
    assert_eq!(ok("اطبع صح و خطأ"), "صح خطأ\n");
    assert_eq!(ok("اطبع"), "\n");
    assert_eq!(ok("اطبع قائمة 1 و \"ب\" و 2.0"), "[1، \"ب\"، 2.0]\n");
    assert_eq!(ok("اطبع قاموس \"أ\" هو 1 و \"ب\" هو قائمة 2"), "{\"أ\": 1، \"ب\": [2]}\n");
    assert_eq!(ok("اطبع قائمة فارغة و قاموس فارغ"), "[] {}\n");
    assert_eq!(ok("اطبع لا شيء و نجاح 5 و فشل \"س\""), "لا شيء نجاح 5 فشل \"س\"\n");
}

#[test]
fn arithmetic_errors() {
    // integers have no fixed width: past i64 they are big integers, and only a result over the size limit is X004
    assert_eq!(ok("اطبع 9223372036854775807 + 1"), "9223372036854775808\n");
    assert_eq!(ok("اطبع 10 ^ 30"), "1000000000000000000000000000000\n");
    assert_eq!(code("اطبع 10 ^ 10 ^ 10"), "X004");
    assert_eq!(code("اطبع 1 / 0"), "X003");
    assert_eq!(code("اطبع 5 % 0"), "X003");
    assert_eq!(code("اطبع \"أ\" - \"ب\""), "X002");
    assert_eq!(code("اطبع 1 أصغر من \"ب\""), "X002");
    assert_eq!(code("اطبع -\"ب\""), "X002");
}

#[test]
fn text_plus_number_x002_help() {
    let d = err("اطبع \"عمر: \" + 5");
    assert_eq!(d.code, "X002");
    assert!(d.message.contains("نص") && d.message.contains("صحيح"), "{}", d.message);
    let help = d.help.unwrap();
    assert!(help.contains("نص 5") && help.contains("{5}"), "{help}");
    assert!(d.suggestion.is_some());
}

#[test]
fn empty_repeated_is_empty_at_once() {
    // used to loop `n` times: with 2^62 this never finished
    assert_eq!(ok("اطبع (قائمة فارغة) × 4611686018427387904"), "[]
");
    assert_eq!(ok("اطبع 4611686018427387904 × (قائمة فارغة)"), "[]
");
    assert_eq!(ok("اطبع عدد (\"\" × 4611686018427387904)"), "0
");
    assert_eq!(ok("اطبع (قائمة فارغة) × -5 و (قائمة 1) × -5 و (قائمة 1) × 2"), "[] [] [1، 1]
");
    assert_eq!(code("اطبع (قائمة فارغة) × 10 ^ 30"), "X002");
    assert_eq!(code("اطبع (قائمة 1) × 4611686018427387904"), "X004");
}

#[test]
fn strings_graphemes_and_ops() {
    assert_eq!(ok("اطبع قسّم \"بَتب\" عند \"ب\""), "[\"بَت\"، \"\"]
");
    assert_eq!(ok("اطبع عدد (قسّم \"مدَّة\" عند \"د\")"), "1
");
    assert_eq!(ok("اطبع قسّم \"بَت\" عند \"\""), "[\"بَ\"، \"ت\"]
");
    assert_eq!(ok("اطبع طول \"مَرْحَبًا\""), "5\n");
    assert_eq!(ok("اطبع عنصر 2 من \"مَرْحَبًا\""), "رْ\n");
    assert_eq!(ok("اطبع عنصر 3 من \"abc\""), "c\n");
    assert_eq!(ok("اطبع \"أ\" × 3"), "أأأ\n");
    assert_eq!(ok("اطبع قسّم \"أ-ب\" عند \"-\""), "[\"أ\"، \"ب\"]\n");
    assert_eq!(ok("اطبع نظّف \"  س  \""), "س\n");
    assert_eq!(ok("اطبع يبدأ \"مرحبا\" مع \"مر\" و ينتهي \"مرحبا\" مع \"با\""), "صح صح\n");
    assert_eq!(ok("اطبع استبدل \"ا ب ا\" من \"ا\" إلى \"ز\""), "ز ب ز\n");
    assert_eq!(ok("اطبع حروف \"اب\""), "[\"ا\"، \"ب\"]\n");
    assert_eq!(ok("اطبع \"ب\" ضمن \"أبج\" و \"س\" ضمن \"أبج\""), "صح خطأ\n");
}

/// `رقم_الحرف` / `حرف_الرقم`: exactly one Unicode scalar each way (the `حروف` word splits by grapheme, these work by scalar).
#[test]
fn code_point_builtins() {
    // Arabic letters, a lone haraka, ASCII, an emoji, the two ends of the range
    assert_eq!(ok("قل رقم_الحرف \"ا\" و رقم_الحرف \"ي\" و رقم_الحرف \"A\""), "1575 1610 65\n");
    assert_eq!(ok("قل رقم_الحرف \"\u{64E}\" و رقم_الحرف \"😀\""), "1614 128512\n");
    assert_eq!(ok("قل حرف_الرقم 1575 و حرف_الرقم 65 و حرف_الرقم 128512 و حرف_الرقم 1614"), "ا A 😀 \u{64E}\n");
    assert_eq!(ok("قل رقم_الحرف (حرف_الرقم 0) و طول (حرف_الرقم 0)"), "0 1\n");
    assert_eq!(ok("قل رقم_الحرف (حرف_الرقم 1114111)"), "1114111\n");
    // the neighbours of the reserved block are fine
    assert_eq!(ok("قل رقم_الحرف (حرف_الرقم 55295) و رقم_الحرف (حرف_الرقم 57344)"), "55295 57344\n");
    // the round trip, every scalar of a text
    assert_eq!(ok("لكل ز في حروف \"نهج 😀\"\n    قل حرف_الرقم (رقم_الحرف ز) يساوي ز"), "صح\nصح\nصح\nصح\nصح\n");
    // usable as a function value
    assert_eq!(ok("قل طبّق رقم_الحرف على (حروف \"اب\")"), "[1575، 1576]\n");
    // a letter with a haraka is two scalars: a clear error, not the first one silently
    let d = err("قل رقم_الحرف \"بَ\"");
    assert_eq!(d.code, "X002");
    assert!(d.message.contains("رمز") && d.message.contains("بَ"), "{}", d.message);
    for t in ["\"\"", "\"اب\"", "\"😀😀\""] {
        assert_eq!(code(&format!("قل رقم_الحرف {t}")), "X002", "{t}");
    }
    // not a valid scalar: negative, the reserved block, past the end, a big integer (never truncated into range)
    for n in ["(-1)", "55296", "56320", "57343", "1114112", "123456789012345678901234567890", "(-123456789012345678901234567890)"] {
        assert_eq!(code(&format!("قل حرف_الرقم {n}")), "X002", "{n}");
    }
    // wrong types
    for s in ["قل رقم_الحرف 65", "قل حرف_الرقم \"ا\"", "قل حرف_الرقم 65.0", "قل حرف_الرقم صح", "قل رقم_الحرف (قائمة \"ا\")"] {
        assert_eq!(code(s), "X002", "{s}");
    }
}

// ---------------------------------------------------------------- names and the article ال

#[test]
fn article_lookup_rule() {
    assert_eq!(ok("ليكن عمر = 18\nاطبع العمر\nليكن الاسم = \"سامي\"\nاطبع اسم"), "18\nسامي\n");
    assert_eq!(ok("ليكن عمر = 18\nالعمر = 19\nاطبع عمر"), "19\n");
}

#[test]
fn x001_suggestions() {
    let d = err("ليكن عمر = 1\nاطبع عمرر");
    assert_eq!(d.code, "X001");
    assert!(d.help.as_ref().unwrap().contains("«عمر»"), "{:?}", d.help);
    let d = err("ليكن اسم = \"س\"\nاطبع الاسن");
    assert!(d.help.unwrap().contains("هل تقصد «اسم»"));
    // `+=` reads first: not a definition (and so does `س = س + 1`)
    assert_eq!(code("مجهول += 1"), "X001");
    assert_eq!(code("اطبع مجهولة"), "X001");
}

#[test]
fn define_without_let() {
    assert_eq!(ok("ع = 1\nع = ع + 1\nاطبع ع"), "2\n");
    // inside a block it goes with the block, exactly like `ليكن`
    assert_eq!(code("إذا صح\n    ح = 1\nاطبع ح"), "X001");
    // a function never makes a silent local of an outside name, even one defined after it
    assert_eq!(code("ليكن ع = 0\nعرّف زد\n    ع = 1\nزد"), "X007");
    assert_eq!(code("عرّف زد\n    ع = 1\nع = 0\nزد"), "X007");
    assert_eq!(ok("عرّف ضعف ن\n    ناتج = ن * 2\n    أرجع ناتج\nاطبع ضعف 4"), "8\n");
    // a constant stays constant
    assert_eq!(code("ثابت ح = 1\nح = 2"), "X007");
    // short and numbered names are not slips
    assert_eq!(ok("س = 1\nص = 2\nعلامة1 = 3\nعلامة2 = 4\nاطبع س + ص + علامة1 + علامة2"), "10\n");
}

#[test]
fn typo_guard() {
    // a new name close to a visible one is a new variable: the program runs, and `lint.rs` warns (R004)
    for src in ["ليكن العلامة = 1\nالعلامت = 2", "ليكن مجموع_العلامات = 0\nمجموعالعلامه = 5", "ليكن المعدل = 0\nالمعدلل = 1"] {
        assert_eq!(ok(src), "", "{src}");
        let mut sm = SourceMap::new();
        let id = sm.add("test.l0", src);
        let found = crate::warnings(&sm, id);
        assert_eq!(found.iter().map(|d| d.code).collect::<Vec<_>>(), ["R004"], "{src}");
    }
    // «ليكن» says the new name is meant: no warning
    assert_eq!(ok("ليكن العلامة = 1\nليكن العلامت = 2\nاطبع العلامت"), "2\n");
}

#[test]
fn constants_and_assignment() {
    assert_eq!(code("ثابت ح = 1\nح = 2"), "X007");
    assert_eq!(ok("ليكن ح = 1\nح = 2\nاطبع ح"), "2\n");
    assert_eq!(ok("ثابت ح = 3\nليكن س = ح × 2\nاطبع س"), "6\n");
    // functions cannot change outside variables
    assert_eq!(code("ليكن ع = 0\nعرّف زد\n    ع = ع + 1\nزد"), "X007");
}

// ---------------------------------------------------------------- control flow

#[test]
fn loops_and_flow() {
    assert_eq!(ok("لكل ن من 1 إلى 3\n    اطبع ن"), "1\n2\n3\n");
    assert_eq!(ok("لكل ن من 3 نزولا إلى 1\n    اطبع ن"), "3\n2\n1\n");
    // the range is empty (not descending) when the start is past the end, in both directions
    assert_eq!(ok("ليكن أ = 3\nليكن ب = 1\nلكل ن من أ إلى ب\n    اطبع ن\nلكل ن من ب نزولا إلى أ\n    اطبع ن\nاطبع \"تم\""), "تم\n");
    assert_eq!(ok("كرر 0 مرات\n    اطبع \"لا\"\nكرر 2 مرات\n    اطبع \"نعم\""), "نعم\nنعم\n");
    assert_eq!(ok("لكل ح في \"اب\"\n    اطبع ح\nلكل ك في قاموس \"س\" هو 1\n    اطبع ك"), "ا\nب\nس\n");
    assert_eq!(
        ok("ليكن ع = 0\nطالما ع أصغر من 10\n    ع = ع + 1\n    إذا ع % 2 يساوي 0\n        تابع\n    إذا ع أكبر من 6\n        توقف\n    اطبع ع"),
        "1\n3\n5\n"
    );
    assert_eq!(ok("إذا 1 يساوي 2 أو ليس 1 يساوي 3\n    اطبع \"أ\"\nوإلا\n    اطبع \"ب\""), "أ\n");
}

#[test]
fn control_flow_errors() {
    assert_eq!(code("إذا 5\n    اطبع 1"), "X018");
    assert_eq!(code("طالما \"س\"\n    اطبع 1"), "X018");
    assert_eq!(code("توقف"), "X019");
    assert_eq!(code("تابع"), "X019");
    assert_eq!(code("أرجع 1"), "X019");
    assert_eq!(code("عرّف ف\n    توقف\nكرر 2 مرات\n    ف"), "X019");
    assert_eq!(code("لكل ن في 5\n    اطبع ن"), "X002");
}

// ---------------------------------------------------------------- functions

#[test]
fn functions_defaults_preps_and_hoisting() {
    assert_eq!(ok("اطبع جمع 1 مع 2\nعرّف جمع أ مع ب\n    أرجع أ + ب"), "3\n");
    assert_eq!(ok("عرّف تحية اسم مع لقب = \"أستاذ\"\n    أرجع اسم + \" \" + لقب\nاطبع تحية \"س\"\nاطبع تحية \"س\" مع \"د\""), "س أستاذ\nس د\n");
    assert_eq!(ok("عرّف ف\n    أرجع 7\nاطبع ف\nليكن ن = ف\nاطبع ن"), "7\n7\n");
    assert_eq!(ok("عرّف نقل مبلغ من أ إلى ب\n    أرجع مبلغ\nاطبع نقل 5 إلى 1 من 2"), "5\n");
}

#[test]
fn call_errors() {
    assert_eq!(code("عرّف ف أ\n    أرجع أ\nاطبع ف 1 مع 2"), "X008");
    assert_eq!(code("عرّف ف أ مع ب\n    أرجع أ\nاطبع ف 1"), "X008");
    assert_eq!(code("ليكن س = 5\nاطبع س 3"), "X009");
    assert_eq!(code("اطبع مجهولة 3"), "X001");
}

#[test]
fn recursion() {
    assert_eq!(ok("عرّف مضروب ن\n    إذا ن يساوي 0\n        أرجع 1\n    أرجع ن × مضروب (ن - 1)\nاطبع مضروب 10"), "3628800\n");
    assert_eq!(ok("عرّف مضروب ن\n    إذا ن يساوي 0\n        أرجع 1\n    أرجع ن × مضروب (ن - 1)\nاطبع مضروب 25"), "15511210043330985984000000\n");
    let d = err("عرّف ف ن\n    أرجع ف (ن + 1)\nاطبع ف 0");
    assert_eq!(d.code, "X015");
    assert_eq!(ok("عرّف جمع ن\n    إذا ن يساوي 0\n        أرجع 0\n    أرجع ن + جمع (ن - 1)\nاطبع جمع 1500"), "1125750\n");
    assert_eq!(
        ok("عرّف زوجي ن\n    إذا ن يساوي 0\n        أرجع صح\n    أرجع فردي (ن - 1)\nعرّف فردي ن\n    إذا ن يساوي 0\n        أرجع خطأ\n    أرجع زوجي (ن - 1)\nاطبع زوجي 100"),
        "صح\n"
    );
}

#[test]
fn closures_capture_by_value() {
    assert_eq!(ok("ليكن س = 1\nليكن ف = ي يعطي س + ي\nس = 10\nاطبع ف 5\nاطبع س"), "6\n10\n");
    assert_eq!(ok("عرّف بناء س\n    أرجع ي يعطي س + ي\nليكن أ = بناء 2\nليكن ب = بناء 10\nاطبع أ 3 و ب 3"), "5 13\n");
    assert_eq!(ok("ليكن ق = قائمة 1 و 2 و 3\nاطبع طبّق (ن يعطي ن × ن) على ق"), "[1، 4، 9]\n");
}

#[test]
fn nested_functions_see_locals() {
    assert_eq!(ok("عرّف خارجية ن\n    ليكن ك = 100\n    عرّف داخلية س\n        أرجع س + ك\n    أرجع داخلية ن\nاطبع خارجية 5"), "105\n");
}

#[test]
fn inout_functions_write_back() {
    assert_eq!(ok("ليكن رصيد = 5\nعدّل ضاعف س\n    س = س × 2\nضاعف رصيد\nضاعف رصيد\nاطبع رصيد"), "20\n");
    assert_eq!(
        ok("نوع طالب له اسم و علامة\nعدّل ضاعف س\n    س = س × 2\nليكن ط = طالب له اسم \"أ\" و علامة 4\nضاعف علامة ط\nاطبع علامة ط"),
        "8\n"
    );
    // the caller must pass a variable, and a constant cannot be changed
    assert_eq!(code("عدّل ضاعف س\n    س = س × 2\nضاعف 5"), "X014");
    assert_eq!(code("ثابت ر = 5\nعدّل ضاعف س\n    س = س × 2\nضاعف ر"), "X014");
}

// ---------------------------------------------------------------- value semantics

#[test]
fn value_semantics_lists_and_dicts() {
    assert_eq!(ok("ليكن أ = قائمة 1 و 2\nليكن ب = أ\nأضف 3 إلى ب\nاطبع أ\nاطبع ب"), "[1، 2]\n[1، 2، 3]\n");
    assert_eq!(
        ok("ليكن د = قاموس \"س\" هو قائمة 1\nليكن ن = د\nضع 5 في د عند \"ص\"\nاطبع د\nاطبع ن"),
        "{\"س\": [1]، \"ص\": 5}\n{\"س\": [1]}\n"
    );
    // a function works on a copy
    assert_eq!(ok("عرّف زد ق\n    أضف 9 إلى ق\n    أرجع ق\nليكن أ = قائمة 1\nليكن ب = زد أ\nاطبع أ\nاطبع ب"), "[1]\n[1، 9]\n");
}

#[test]
fn list_builtins() {
    assert_eq!(ok("ليكن ق = قائمة 3 و 1 و 2\nرتّب ق\nاطبع ق\nاعكس ق\nاطبع ق\nاطبع احذف 1 من ق\nاطبع ق"), "[1، 2، 3]\n[3، 2، 1]\n3\n[2، 1]\n");
    assert_eq!(ok("ليكن ق = قائمة 3 و 1 و 2\nاطبع مرتبة ق و معكوسة ق\nاطبع أول ق و آخر ق"), "[1، 2، 3] [2، 1، 3]\n3 2\n");
    assert_eq!(ok("ليكن ق = قائمة 1 و 2 و 3\nاطبع مجموع ق و متوسط ق و أكبر ق و أصغر ق و عدد ق"), "6 2.0 3 1 3\n");
    assert_eq!(ok("اطبع أكبر قائمة \"أ\" و \"ب\"\nاطبع يحتوي (قائمة 1 و 2) على 2"), "ب\nصح\n");
    assert_eq!(ok("اطبع اجمع (قائمة \"أ\" و \"ب\") مع \"-\"\nاطبع اجمع (قائمة 1 و 2)"), "أ-ب\n12\n");
    assert_eq!(ok("ليكن ق = قائمة 10 و 20\nضع 99 في ق عند 2\nاطبع ق"), "[10، 99]\n");
    assert_eq!(ok("ليكن ق = قائمة 5 و 6\nاطبع عنصر 1 من ق و عنصر (طول ق) من ق"), "5 6\n");
}

#[test]
fn dict_builtins() {
    assert_eq!(ok("ليكن د = قاموس \"أ\" هو 1 و \"ب\" هو 2\nاطبع مفاتيح د و قيم د\nاطبع يحتوي د على \"أ\" و يحتوي د على \"ز\"\nاطبع \"أ\" ضمن د"), "[\"أ\"، \"ب\"] [1، 2]\nصح خطأ\nصح\n");
    assert_eq!(ok("ليكن د = قاموس \"أ\" هو 1 و \"ب\" هو 2\nاطبع احذف \"أ\" من د\nاطبع د"), "1\n{\"ب\": 2}\n");
    assert_eq!(code("ليكن د = قاموس \"أ\" هو 1\nاطبع قيمة \"ب\" من د"), "X006");
    assert_eq!(code("اطبع قاموس 1.5 هو 1"), "X002");
}

#[test]
fn index_errors_and_one_based() {
    assert_eq!(code("ليكن ق = قائمة 1 و 2\nاطبع عنصر 0 من ق"), "X005");
    assert_eq!(code("ليكن ق = قائمة 1 و 2\nاطبع عنصر 3 من ق"), "X005");
    assert_eq!(code("ليكن ق = قائمة 1 و 2\nاطبع عنصر (-3) من ق"), "X005");
    // no wrap-around from the end (decision ن10): -1 is an error, the last one is `عنصر (طول ق) من ق`
    assert_eq!(code("ليكن ق = قائمة 1 و 2\nاطبع عنصر (-1) من ق"), "X005");
    assert_eq!(code("ليكن ق = قائمة 1 و 2\nاطبع عنصر (-1) من \"ab\""), "X005");
    assert_eq!(code("ليكن ق = قائمة فارغة\nاطبع أول ق"), "X005");
    assert_eq!(code("ليكن ق = قائمة فارغة\nاحذف 1 من ق"), "X005");
    assert_eq!(code("اطبع عنصر 1.5 من قائمة 1"), "X002");
    assert_eq!(code("ثابت ق = قائمة 1\nأضف 2 إلى ق"), "X014");
}

// ---------------------------------------------------------------- types

const STUDENT: &str = "نوع طالب له اسم و علامة و درجات\n    عرّف ناجح\n        أرجع علامة الطالب لا تقل عن 50\n    عدّل زد مع ن\n        علامة الطالب = علامة الطالب + ن\n    عرّف خاطئ\n        علامة الطالب = 0\nليكن ط = طالب له اسم \"سامي\" و علامة 45 و درجات قائمة فارغة\n";

#[test]
fn structs_fields_and_methods() {
    assert_eq!(ok(&format!("{STUDENT}اطبع ط\nاطبع اسم ط و علامة ط\nاطبع ناجح ط\nزد ط مع 10\nاطبع علامة ط\nاطبع ناجح ط")), "طالب له اسم \"سامي\" و علامة 45 و درجات []\nسامي 45\nخطأ\n55\nصح\n");
    // value semantics for structs and nested places
    assert_eq!(ok(&format!("{STUDENT}ليكن ن = ط\nعلامة ط = 99\nأضف 3 إلى درجات ط\nاطبع علامة ط و علامة ن و درجات ط و درجات ن")), "99 45 [3] []\n");
    assert_eq!(
        ok(&format!("{STUDENT}ليكن ق = قائمة ط و ط\nاطبع علامة (عنصر 2 من ق)")),
        "45\n"
    );
}

#[test]
fn struct_errors() {
    assert_eq!(code(&format!("{STUDENT}خاطئ ط")), "X014");
    assert_eq!(code(&format!("{STUDENT}ثابت ث = ط\nعلامة ث = 1")), "X007");
    assert_eq!(code(&format!("{STUDENT}ثابت ث = ط\nزد ث مع 1")), "X014");
    assert_eq!(code(&format!("{STUDENT}زد 5 مع 1")), "X001");
    assert_eq!(code(&format!("{STUDENT}اطبع طالب له اسم \"أ\"")), "X008");
    assert_eq!(code(&format!("{STUDENT}اطبع طالب له اسم \"أ\" و علامة 1 و درجات 2 و كذا 3")), "X008");
    let d = err(&format!("{STUDENT}علامت ط = 5"));
    assert_eq!(d.code, "X010");
    assert!(d.help.unwrap().contains("علامة"));
}

#[test]
fn enums_and_match() {
    let shapes = "نوع شكل إما دائرة لها نق أو مستطيل له عرض و طول أو نقطة\n";
    assert_eq!(ok(&format!("{shapes}اطبع دائرة لها نق 2\nاطبع مستطيل له عرض 2 و طول 3\nاطبع نقطة")), "دائرة لها نق 2\nمستطيل له عرض 2 و طول 3\nنقطة\n");
    assert_eq!(
        ok(&format!(
            "{shapes}عرّف مساحة ش\n    حسب ش\n        حالة دائرة\n            أرجع 3 × نق ش ^ 2\n        حالة مستطيل\n            أرجع عرض ش × طول ش\n        وإلا\n            أرجع 0\nاطبع مساحة (دائرة لها نق 2) و مساحة (مستطيل له عرض 2 و طول 3) و مساحة نقطة"
        )),
        "12 6 0\n"
    );
    assert_eq!(code(&format!("{shapes}حسب نقطة\n    حالة دائرة\n        اطبع 1")), "X011");
    assert_eq!(code("حسب 5\n    حالة 1\n        اطبع 1"), "X011");
    assert_eq!(ok("حسب 2\n    حالة 1\n        اطبع \"واحد\"\n    حالة 2\n        اطبع \"اثنان\""), "اثنان\n");
    assert_eq!(ok("حسب \"م\"\n    حالة \"م\"\n        اطبع \"نص\"\n    وإلا\n        اطبع \"غيره\""), "نص\n");
}

// ---------------------------------------------------------------- results

#[test]
fn results_and_try() {
    let src = "عرّف نصف ن\n    إذا ن أكبر من 10\n        أرجع فشل \"كبير\"\n    أرجع نجاح ن\nعرّف جمع٢ أ مع ب\n    ليكن س = حاول نصف أ\n    ليكن ع = حاول نصف ب\n    أرجع نجاح (س + ع)\n";
    assert_eq!(ok(&format!("{src}اطبع جمع٢ 1 مع 2\nاطبع جمع٢ 1 مع 20\nاطبع (جمع٢ 1 مع 20) عند الفشل 0")), "نجاح 3\nفشل \"كبير\"\n0\n");
    assert_eq!(ok("حسب صحيح \"٤٢\"\n    حالة نجاح ن\n        اطبع ن\n    حالة فشل ر\n        اطبع ر"), "42\n");
    assert_eq!(ok("حسب صحيح \"س\"\n    حالة نجاح ن\n        اطبع ن\n    حالة فشل ر\n        اطبع ر"), "«س» ليس عددًا صحيحًا\n");
    assert_eq!(ok("اطبع نجح (صحيح \"5\") و نجح (صحيح \"x\") و عشري \"٢.5\" عند الفشل 0 و صحيح 3.9 و عشري 3"), "صح خطأ 2.5 3 3.0\n");
}

#[test]
fn try_at_top_level_x012() {
    let (out, d) = err_in("اطبع \"قبل\"\nليكن ن = حاول صحيح \"مش رقم\"\nاطبع \"بعد\"", "");
    assert_eq!(d.code, "X012");
    assert_eq!(out, "قبل\n");
    assert!(d.message.contains("ليس عددًا"), "{}", d.message);
    let d = err("ليكن ن = حاول أول (قائمة فارغة)");
    assert_eq!(d.code, "X005");
    assert_eq!(code("ليكن ن = حاول 3"), "X002");
}

// ---------------------------------------------------------------- input and math

#[test]
fn input() {
    assert_eq!(
        ok_in("ليكن ا = اسأل \"اسمك؟ \"\nليكن ع = اسأل \"عمرك؟ \"\nليكن ز = اسأل \"وزنك؟ \"\nاطبع ا و ع + 1 و ز × 2", "سامي\n١٨\n6.5\n"),
        "اسمك؟ عمرك؟ وزنك؟ سامي 19 13.0\n"
    );
    assert_eq!(err_in("اطبع اسأل \"س\"", "").1.code, "X016");
}

#[test]
fn math_builtins() {
    assert_eq!(ok("اطبع مطلق (-4) و مطلق (-2.5) و جذر 9 و تقريب 2.5 و تقريب 3.14159 إلى 2"), "4 2.5 3.0 3 3.14\n");
    assert_eq!(code("اطبع جذر (-1)"), "X002");
    assert_eq!(ok("استخدم رياضيات\nاطبع أرضية 2.7 و سقف 2.1 و جا 0 و جتا 0 و لو 1"), "2 3 0.0 1.0 0.0\n");
    assert_eq!(ok("استخدم رياضيات\nاطبع باي\nاطبع باي رياضيات"), "3.141592653589793\n3.141592653589793\n");
    assert_eq!(ok("اطبع عشوائي من 5 إلى 5"), "5\n");
    assert_eq!(code("اطبع عشوائي من 6 إلى 1"), "X008");
    assert_eq!(ok("اطبع نوع_القيمة (قائمة فارغة) و نوع_القيمة 1.5"), "قائمة عشري\n");
}

// ---------------------------------------------------------------- files and modules

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("lang0-test-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn files_read_write() {
    let dir = temp_dir("files");
    let f = dir.join("بيانات.txt").to_string_lossy().replace('\\', "/");
    let missing = dir.join("مفقود.txt").to_string_lossy().replace('\\', "/");
    let src = format!(
        "اطبع موجود \"{f}\"\nاكتب \"سطر1\\nسطر2\" في \"{f}\"\nاطبع موجود \"{f}\"\nألحق \"\\nسطر3\" في \"{f}\"\nاطبع اقرأ_الأسطر \"{f}\"\nليكن ن = حاول اقرأ \"{f}\"\nاطبع عدد (أسطر ن)\nحسب اقرأ \"{missing}\"\n    حالة نجاح ن\n        اطبع \"موجود\"\n    حالة فشل ر\n        اطبع ر\n"
    );
    let out = ok(&src);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "خطأ");
    assert_eq!(lines[1], "صح");
    assert_eq!(lines[2], "نجاح [\"سطر1\"، \"سطر2\"، \"سطر3\"]");
    assert_eq!(lines[3], "3");
    assert!(lines[4].starts_with("الملف «") && lines[4].ends_with("» غير موجود"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(code("اطبع اقرأ \"\""), "X020");
    assert_eq!(code("اطبع اقرأ 5"), "X002");
}

#[test]
fn user_module_loading() {
    assert_eq!(code("استخدم مفقودة"), "X017");
    let dir = temp_dir("mod");
    std::fs::write(dir.join("أدوات.l0"), "عرّف ضعف ن\n    أرجع ن × 2\nثابت ثابتة = 7\n").unwrap();
    let main = dir.join("main.l0").to_string_lossy().to_string();
    let (out, r) = run_named(&main, "استخدم أدوات\nاطبع ضعف 4 و ثابتة", "");
    assert!(r.is_ok(), "{:?}", r.err().map(|d| d[0].message.clone()));
    assert_eq!(out, "8 7\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "python")]
mod python_bridge {
    use super::*;

    #[test]
    fn math_calls_and_attrs() {
        let src = "ليكن م = حاول بايثون \"math\"\nاطبع حاول نادِ \"sqrt\" من م مع 16\nاطبع حاول خاصية \"pi\" من م\nاطبع حاول نادِ \"pow\" من م مع 2 مع 10";
        assert_eq!(ok(src), "4.0\n3.141592653589793\n1024.0\n");
    }

    #[test]
    fn statistics_on_a_list() {
        let src = "ليكن إ = حاول بايثون \"statistics\"\nاطبع حاول نادِ \"mean\" من إ مع (قائمة 1 و 2 و 3 و 4)";
        assert_eq!(ok(src), "2.5\n");
    }

    #[test]
    fn json_dict_both_ways() {
        let src = "ليكن ج = حاول بايثون \"json\"\n\
                   ليكن نص_ج = حاول نادِ \"dumps\" من ج مع (قاموس \"a\" هو (قائمة 1 و 2))\n\
                   اطبع نص_ج\nاطبع حاول نادِ \"loads\" من ج مع نص_ج";
        assert_eq!(ok(src), "{\"a\": [1, 2]}\n{\"a\": [1، 2]}\n");
    }

    #[test]
    fn exceptions_become_failures() {
        let src = "ليكن م = حاول بايثون \"math\"\nاطبع نادِ \"sqrt\" من م مع -1\nاطبع (نادِ \"sqrt\" من م مع -1) عند الفشل 0\nاطبع نجح (بايثون \"ما_في_هيك\")";
        let out = ok(src);
        assert!(out.starts_with("فشل \"ValueError"), "{out}");
        assert!(out.ends_with("0\nخطأ\n"), "{out}");
    }

    #[test]
    fn opaque_objects_display() {
        assert_eq!(ok("اطبع بايثون \"math\""), "نجاح <كائن بايثون module>\n");
        let src = "ليكن م = حاول بايثون \"fractions\"\nاطبع حاول نادِ \"Fraction\" من م مع 3 مع 4";
        assert_eq!(ok(src), "<كائن بايثون Fraction>\n");
    }
}

// ---------------------------------------------------------------- Arabic names for Python libraries

#[cfg(not(feature = "python"))]
mod pyname_default_build {
    use super::*;

    #[test]
    fn library_without_python_gives_a_clear_arabic_error() {
        let d = err("استخدم نامباي\nاطبع مصفوفة (قائمة 1 و 2)");
        assert_eq!(d.code, "X023");
        assert!(d.message.contains("«نامباي» من مكتبات بايثون"), "{}", d.message);
        assert!(d.message.contains("غير متاحة في المتصفح"));
    }

    #[test]
    fn bridge_builtins_say_the_same() {
        assert_eq!(code("اطبع بايثون \"math\""), "X023");
        assert_eq!(code("اطبع نادِ \"sqrt\" من 1 مع 16"), "X023");
    }

    #[test]
    fn builtin_math_module_still_works_and_python_only_names_explain() {
        assert_eq!(ok("استخدم رياضيات\nاطبع جذر 16 و باي"), "4.0 3.141592653589793\n");
        // names the native table has run without Python; the ones it lacks say so by name
        assert_eq!(ok("استخدم رياضيات\nاطبع لوغثنائي 8"), "3.0\n");
        let d = err("استخدم إحصاء\nاطبع كثافة (قائمة 1 و 2) من إحصاء");
        assert_eq!(d.code, "X023");
        assert!(d.message.contains("«كثافة» من «إحصاء» غير متاحة في نهج وحده"), "{}", d.message);
    }
}

#[cfg(feature = "python")]
mod pyname_python_build {
    use super::*;

    #[test]
    fn target_program() {
        let src = "استخدم رياضيات\nاستخدم إحصاء\nاطبع جذر 16 من رياضيات\nاطبع باي\nليكن علامات = قائمة 70 و 85 و 90 و 55\nاطبع متوسط العلامات\nاطبع انحراف العلامات من إحصاء";
        assert_eq!(ok(src), "4.0\n3.141592653589793\n75.0\n15.811388300841896\n");
    }

    #[test]
    fn extra_args_with_and_constants() {
        let src = "استخدم رياضيات\nاطبع قوة 2 مع 10 من رياضيات\nاطبع لوغثنائي 8\nاطبع إي\nاطبع مضروب 5 من رياضة";
        assert_eq!(ok(src), "1024.0\n3.0\n2.718281828459045\n120\n");
    }

    #[test]
    fn explicit_form_beats_builtin_and_alias_works() {
        // `جذر` is also a built-in; with «من رياضيات» the Python one runs (sqrt of a negative -> Python error)
        assert_eq!(code("استخدم رياضيات\nاطبع جذر (0 - 1) من رياضيات"), "X026"); // native error (Python is not asked)
        assert_eq!(code("استخدم رياضيات\nاطبع جذر (0 - 1)"), "X002"); // plain form: built-in wins
        assert_eq!(ok("استخدم رياضة\nاطبع جذرصحيح 17 من رياضة"), "4\n");
    }

    #[test]
    fn unknown_name_suggests_and_shows_escape_hatch() {
        let d = err("استخدم رياضيات\nاطبع جدر 16 من رياضيات");
        assert_eq!(d.code, "X025");
        let help = d.help.clone().unwrap_or_default();
        assert!(help.contains("هل تقصد") && help.contains("«جذر»"), "{help}");
        assert!(help.contains("نادِ \"") && help.contains("من رياضيات"), "{help}");
        assert_eq!(code("اطبع جذرصحيح 17 من رياضيات"), "X025"); // never imported
    }

    #[test]
    fn escape_hatch_on_arabic_named_module() {
        let src = "استخدم رياضيات\nاطبع حاول نادِ \"isqrt\" من رياضيات مع 17\nاطبع حاول خاصية \"tau\" من رياضيات";
        assert_eq!(ok(src), "4\n6.283185307179586\n");
    }

    #[test]
    fn user_names_win_and_vm_falls_back() {
        // a user function with the same name as a library member beats the library
        assert_eq!(ok("استخدم رياضيات\nعرّف مضروب ن\n    أرجع 99\nاطبع مضروب 5"), "99\n");
        let mut sm = crate::span::SourceMap::new();
        let id = sm.add("t.l0", "استخدم رياضيات\nاطبع جذرصحيح 17 من رياضيات");
        let mut inp: &[u8] = b"";
        let mut out: Vec<u8> = vec![];
        let (r, info) = crate::run_source_with(&mut sm, id, &mut crate::Io { input: &mut inp, out: &mut out }, true);
        assert!(r.is_ok());
        // 29 November (acceptance 3.2): a library whose names are written in Rust (`stdlib::nlib`) runs natively on the VM
        assert!(info.native_vm, "a Rust-written library must run natively: {:?}", info.fallback);
        assert_eq!(String::from_utf8(out).unwrap().trim(), "4");
        // a library that needs real Python is still the tree interpreter's business: the VM falls back
        if let Some(m) = crate::pylib::registry().modules.iter().find(|m| !crate::stdlib::nlib::has_module(&m.py_path)) {
            let mut sm = crate::span::SourceMap::new();
            let id = sm.add("t.l0", format!("استخدم {}
", m.names[0]));
            let mut inp: &[u8] = b"";
            let mut out: Vec<u8> = vec![];
            let (_, info) = crate::run_source_with(&mut sm, id, &mut crate::Io { input: &mut inp, out: &mut out }, true);
            assert!(!info.native_vm, "VM must fall back for Python libraries");
        }
    }
}

mod punctuation {
    use super::ok;

    #[test]
    fn comma_is_an_item_separator() {
        assert_eq!(ok("اطبع 1، 2 و 3"), "1 2 3\n");
        assert_eq!(ok("اطبع 1, 2"), "1 2\n");
        assert_eq!(ok("ليكن ق = قائمة 70، 85، 90 و 55\nاطبع ق"), ok("ليكن ق = قائمة 70 و 85 و 90 و 55\nاطبع ق"));
        assert_eq!(ok("ليكن د = قاموس \"أ\" هو 1، \"ب\" هو 2\nاطبع د"), ok("ليكن د = قاموس \"أ\" هو 1 و \"ب\" هو 2\nاطبع د"));
        let st = "نوع طالب له اسم، علامة\nليكن ط = طالب له اسم \"سامي\"، علامة 70\nاطبع علامة ط";
        assert_eq!(ok(st), "70\n");
    }

    #[test]
    fn full_stop_ends_a_statement() {
        assert_eq!(ok("ليكن س = 5. اطبع س"), "5\n");
        assert_eq!(ok("ليكن س = 5. اطبع س."), "5\n");
        assert_eq!(ok("اطبع 3.5."), "3.5\n");
        assert_eq!(ok("اطبع \"أ.ب\""), "أ.ب\n");
        assert_eq!(ok("اطبع 1. اطبع 2. اطبع 3"), "1\n2\n3\n");
        assert_eq!(ok("اطبع ٣٫٥"), "3.5\n");
    }
}

#[test]
fn two_messages_that_show_the_fix() {
    // a sum before a preposition that its head takes needs no brackets; before one it does not take, the message shows them
    assert_eq!(ok("ليكن ق = قائمة فارغة\nأضف 2 + 3 إلى ق\nقل ق\n"), "[5]\n");
    let d = err("ليكن ق = قائمة فارغة\nأضف 2 + 3 من ق\n");
    assert!(d.code == "P001" && d.help.unwrap_or_default().contains("(أضف س إلى ق) + 1"));
    // `ق يحتوي 5` instead of `يحتوي ق على 5`
    let d = err("ليكن ق = قائمة 1 و 5\nإذا ق يحتوي 5\n    اطبع 1\n");
    assert!(d.code == "X008" && d.help.unwrap_or_default().contains("يحتوي ق على 5"));
}

// ---- `و` / `أو` short-circuit (قرارات/تقصير-و-أو.md): the right side runs only when the left one has not decided ----

const NOISY: &str = "عرّف صدّق م\n    قل \"ص\" و م\n    أرجع صح\nعرّف كذّب م\n    قل \"غ\" و م\n    أرجع خطأ\n";

#[test]
fn and_or_skip_the_right_side_when_the_left_decides() {
    // the right side would print: it must not run
    assert_eq!(ok(&format!("{NOISY}إذا خطأ و صدّق 1\n    قل \"لا\"\nإذا صح أو كذّب 2\n    قل \"نعم\"\n")), "نعم\n");
    // the right side is needed: it runs, once, after the left one
    assert_eq!(ok(&format!("{NOISY}إذا صح و صدّق 1\n    قل \"أ\"\nإذا خطأ أو كذّب 2\n    قل \"لا\"\nوإلا\n    قل \"ب\"\n")), "ص 1\nأ\nغ 2\nب\n");
    // a chain stops at the first one that decides, left to right
    assert_eq!(ok(&format!("{NOISY}ليكن ن = صدّق 1 و كذّب 2 و صدّق 3\nقل ن\n")), "ص 1\nغ 2\nخطأ\n");
    assert_eq!(ok(&format!("{NOISY}ليكن ن = كذّب 1 أو صدّق 2 أو كذّب 3\nقل ن\n")), "غ 1\nص 2\nصح\n");
    // `و` binds tighter than `أو`
    assert_eq!(ok(&format!("{NOISY}ليكن ن = صدّق 1 أو كذّب 2 و كذّب 3\nقل ن\n")), "ص 1\nصح\n");
}

#[test]
fn and_or_guard_errors_on_the_right() {
    assert_eq!(ok("ليكن س = 0\nإذا س لا يساوي 0 و 10 // س أكبر من 1\n    قل \"داخل\"\nوإلا\n    قل \"خارج\"\n"), "خارج\n");
    assert_eq!(ok("ليكن س = 0\nقل س يساوي 0 أو 10 // س أكبر من 1\n"), "صح\n");
    assert_eq!(ok("ليكن ق = قائمة 1 و 2\nإذا (طول ق) أكبر من 5 و (عنصر 9 من ق) يساوي 1\n    قل \"لا\"\nقل \"تمام\"\n"), "تمام\n");
    // not a bool on the right is never looked at when the left decides
    assert_eq!(ok("إذا خطأ و 5\n    قل \"لا\"\nإذا صح أو 5\n    قل \"نعم\"\n"), "نعم\n");
}

#[test]
fn and_or_raise_when_the_right_side_is_reached() {
    let (out, d) = err_in("ليكن س = 0\nقل \"قبل\"\nإذا س يساوي 0 و 10 // س أكبر من 1\n    قل \"لا\"\n", "");
    assert_eq!((out.as_str(), d.code), ("قبل\n", "X003"));
    // the right side is not a bool: X018, on the right side
    let src = "إذا صح و 5\n    قل \"لا\"\n";
    let (_, d) = err_in(src, "");
    assert_eq!((d.code, &src[d.span.start as usize..d.span.end as usize]), ("X018", "5"));
}
