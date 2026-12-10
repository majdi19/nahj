//! The comma as an argument separator, calls and definitions with parentheses, 1/0 as booleans, `%=` and the hints.
//! Every program runs on the interpreter and on the VM.

use lang0::span::{ignoring_spans, FileId, SourceMap};
use lang0::Io;

/// What a program prints and its errors as (code, message, help), on both engines.
fn run(src: &str) -> (String, Vec<(&'static str, String, String)>) {
    let one = |vm: bool| {
        let mut sm = SourceMap::new();
        let id = sm.add("p.nahj", src.to_string());
        let mut inp: &[u8] = b"";
        let mut out: Vec<u8> = vec![];
        let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
        let errors: Vec<_> = match r {
            Ok(()) => vec![],
            Err(d) => d.iter().map(|x| (x.code, x.message.clone(), x.help.clone().unwrap_or_default())).collect(),
        };
        (String::from_utf8_lossy(&out).replace("\r\n", "\n"), errors)
    };
    let (a, b) = (one(false), one(true));
    assert_eq!(a, b, "interpreter and VM differ on:\n{src}");
    a
}

fn out(src: &str) -> String {
    let (o, e) = run(src);
    assert!(e.is_empty(), "errors {e:?} on:\n{src}");
    o
}

/// The only error: (code, help).
fn error(src: &str) -> (&'static str, String) {
    let (_, e) = run(src);
    assert!(!e.is_empty(), "no error on:\n{src}");
    (e[0].0, e[0].2.clone())
}

fn same_ast(a: &str, b: &str) -> bool {
    let parse = |s: &str| lang0::parser::parse(s, FileId(0)).unwrap_or_else(|e| panic!("{s}: {:?}", e.iter().map(|d| d.code).collect::<Vec<_>>()));
    let (pa, pb) = (parse(a), parse(b));
    ignoring_spans(|| pa == pb)
}

const NAND: &str = "عرّف ناند(ا، ب)\n    أرجع ليس (ا و ب)\n";

#[test]
fn comma_and_parentheses_are_the_same_tree_as_with() {
    let with = "ليكن ن = ناند صح مع خطأ\n";
    for form in ["ناند صح، خطأ", "ناند صح, خطأ", "ناند(صح، خطأ)", "ناند (صح, خطأ)"] {
        assert!(same_ast(&format!("ليكن ن = {form}\n"), with), "{form}");
    }
    let def = "عرّف ناند ا مع ب\n    أرجع ب\n";
    for head in ["عرّف ناند(ا، ب)", "عرّف ناند (ا, ب)", "عرّف ناند ا، ب", "عرّف ناند(ا مع ب)"] {
        assert!(same_ast(&format!("{head}\n    أرجع ب\n"), def), "{head}");
    }
    assert!(same_ast("عرّف ف(أ، ب = 2)\n    أرجع ب\n", "عرّف ف أ مع ب = 2\n    أرجع ب\n"));
    assert!(same_ast("ليكن ن = 5 ثم ناند، خطأ\n", "ليكن ن = 5 ثم ناند مع خطأ\n"));
}

#[test]
fn old_commas_and_parentheses_keep_their_meaning() {
    // items stay items, and one parenthesised value stays one argument
    assert_eq!(out("اطبع 1، 2\nاطبع قائمة 1، 2\n"), "1 2\n[1، 2]\n");
    assert_eq!(out("عرّف ضعف س\n    أرجع س * 2\nاطبع ضعف (1 + 2) * 10\nاطبع ضعف(4)، 5\n"), "60\n8 5\n");
    assert_eq!(out("اطبع عدد(قائمة 1، 2، 3)\n"), "3\n");
    assert_eq!(error("ليكن س = 1، 2\n").0, "P021");
}

#[test]
fn comma_inside_say_explains_the_parentheses() {
    let (code, help) = error(&format!("{NAND}اطبع ناند صح، خطأ\n"));
    assert_eq!(code, "X008");
    assert!(help.contains("ناند(أ، ب)"), "{help}");
}

#[test]
fn spaced_parentheses_with_the_word_with() {
    let src = format!("{NAND}ليكن ا = صح\nليكن ب = خطأ\nاطبع ناند (ا مع ب)\n");
    let (code, help) = error(&src);
    assert_eq!(code, "X009");
    assert!(help.contains("ناند(ا، ب)") && help.contains("ناند ا مع ب"), "{help}");
}

#[test]
fn one_and_zero_are_booleans_and_nothing_else_is() {
    assert_eq!(out("إذا 1 و ليس 0\n    اطبع 1\nليكن س = 0 أو 1\nاطبع س\n"), "1\nصح\n");
    assert_eq!(out("عرّف باقي س\n    أرجع س % 2\nاطبع (قائمة 1، 2، 3) التي باقي\n"), "[1، 3]\n");
    for bad in ["2", "-1", "0.5", "1.0", "\"1\""] {
        for src in [format!("إذا {bad}\n    اطبع 1\n"), format!("اطبع (صح و {bad})\n"), format!("اطبع (ليس {bad})\n")] {
            let (code, help) = error(&src);
            assert_eq!(code, "X018", "{src}");
            assert!(help.contains("1 (صح)"), "{help}");
        }
    }
}

#[test]
fn modulo_assignment() {
    assert_eq!(out("ليكن س = 17\nس %= 5\nاطبع س\n"), "2\n");
    assert!(same_ast("س %= 5\n", "س = س % 5\n"));
}

#[test]
fn double_signs_are_one_error_with_the_word_to_write() {
    for (src, word) in [("إذا صح && خطأ\n    اطبع 1\n", "«و»"), ("إذا صح || خطأ\n    اطبع 1\n", "«أو»")] {
        let (_, e) = run(src);
        assert_eq!(e.len(), 1, "{e:?}");
        assert_eq!(e[0].0, "L012");
        assert!(e[0].2.contains(word), "{}", e[0].2);
    }
}

#[test]
fn english_words_say_what_to_write() {
    for (src, word) in [("ليكن س = None\n", "لا شيء"), ("ليكن س = True\n", "صح"), ("ليكن س = False\n", "خطأ")] {
        let (_, help) = error(src);
        assert!(help.contains(word), "{src}: {help}");
    }
}
