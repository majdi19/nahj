//! Syntax audit phase 4 (n4, name folding, n1 narrowing): the soft words by position, the value words' ready alternative, the
//! spellings of a name, the collision of two definitions, and a statement that starts with a value function.

use lang0::diag::Diagnostic;
use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, vm: bool) -> (String, Result<(), Vec<Diagnostic>>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r)
}

fn error(src: &str) -> Diagnostic {
    let (_, a) = run(src, false);
    let (_, b) = run(src, true);
    let (a, b) = (a.expect_err(src), b.expect_err(src));
    assert_eq!((a[0].code, &a[0].message), (b[0].code, &b[0].message), "{src}");
    a[0].clone()
}

fn prints(src: &str) -> String {
    let (a, ra) = run(src, false);
    let (b, rb) = run(src, true);
    assert!(ra.is_ok() && rb.is_ok(), "{src}: {:?} {:?}", ra.err().map(|d| d[0].message.clone()), rb.err().map(|d| d[0].message.clone()));
    assert_eq!(a, b, "{src}");
    a
}

#[test]
fn soft_words_are_names_outside_their_place() {
    assert_eq!(prints("ليكن مرات = 3\nكرر مرات مرات\n    اطبع مرات\n"), "3\n3\n3\n");
    assert_eq!(prints("ليكن نوع = \"أ\"\nليكن حالة = 2\nليكن تابع = 7\nليكن كرر = 1\nاطبع \"{نوع} {حالة} {تابع} {كرر}\"\n"), "أ 2 7 1\n");
    // parameters, loop variables, fields
    assert_eq!(prints("عرّف ف نوع مع حالة\n    أرجع نوع + حالة\nاطبع (ف 1 مع 2)\n"), "3\n");
    assert_eq!(prints("لكل توقف في [1، 2]\n    اطبع توقف\n"), "1\n2\n");
    assert_eq!(prints("نوع نقطة له مرات و تابع\nليكن ن = نقطة له مرات 1 و تابع 2\nاطبع (مرات ن) + (تابع ن)\n"), "3\n");
    // the keywords still work in their place
    assert_eq!(prints("لكل ي من 1 إلى 5\n    إذا ي == 3 توقف\n    اطبع ي\n"), "1\n2\n");
    assert_eq!(prints("لكل ي من 1 إلى 4\n    إذا ي == 2 تابع\n    اطبع ي\n"), "1\n3\n4\n");
    assert_eq!(prints("كرر 2 مرات\n    اطبع \"س\"\n"), "س\nس\n");
}

#[test]
fn value_words_stay_reserved_and_the_message_gives_a_name() {
    let d = error("ليكن نجاح = 1\n");
    assert_eq!(d.code, "P014");
    assert!(d.help.as_deref().unwrap().contains("نجاح_العملية"), "{d:?}");
    let d = error("ليكن قائمة = 1\n");
    assert_eq!(d.code, "P014");
    assert!(d.help.as_deref().unwrap().contains("قائمة_العناصر"), "{d:?}");
    // a soft word still gets the generic one at the start of a line
    assert_eq!(error("نوع = 1\n").code, "P001");
}

#[test]
fn spellings_of_a_name_are_one_name() {
    assert_eq!(prints("ليكن أمل = 5\nاطبع امل\nاطبع \"{امل} {أمل}\"\n"), "5\n5 5\n");
    assert_eq!(prints("عرّف إعلام عدد\n    أرجع عدد + 1\nاطبع (اعلام 3)\nاطبع (إعلام 4)\n"), "4\n5\n");
    assert_eq!(prints("ليكن كرة = 2\nكرة = كره + 1\nاطبع كرة\n"), "3\n");
    assert_eq!(prints("ليكن مستوى = 2\nاطبع مستوي\n"), "2\n");
    // «علي» is a name, never «على»
    assert_eq!(prints("ليكن علي = 7\nاطبع علي\n"), "7\n");
    // a text is data
    assert_eq!(prints("ليكن أمل = \"أمل\"\nاطبع أمل == \"امل\"\n"), "خطأ\n");
}

#[test]
fn two_definitions_that_fold_equal_are_an_error() {
    let d = error("ليكن كرة = 1\nليكن كره = 2\n");
    assert_eq!(d.code, "P049");
    assert!(d.message.contains("كره") && d.message.contains("كرة"), "{d:?}");
    assert_eq!(error("عرّف إعلام\n    أرجع 1\nعرّف أعلام\n    أرجع 2\n").code, "P049");
    // the same name twice, or the same spelling of a parameter in two functions, or another scope: fine
    assert_eq!(prints("ليكن كرة = 1\nكرة = 2\nعرّف ف\n    ليكن كره = 5\n    أرجع كره\nاطبع (ف)\nاطبع كرة\n"), "5\n2\n");
}

#[test]
fn a_statement_that_starts_with_a_value_function_reads_as_before() {
    // `قيمة م من ق * 2` as a statement: the value times 2, not `من (ق * 2)`
    assert_eq!(prints("ليكن ق = قاموس \"م\" هو 5\nقيمة \"م\" من ق * 2\nاطبع (قيمة \"م\" من ق * 2)\n"), "10\n");
    // a command takes the rest of the line as its last argument
    assert_eq!(prints("ليكن ق = [0، 0، 0]\nليكن ي = 1\nضع 9 في ق عند ي + 1\nاطبع ق\n"), "[0، 9، 0]\n");
}

#[test]
fn the_nahj_compiler_has_the_words_of_the_language() {
    // `نهج-بنهج/مفسر.nahj` keeps the same list as the engine's `ALL_WORDS_FOLDED` (a name that is one of them is never folded)
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../نهج-بنهج/مفسر.nahj")).unwrap().replace("\r\n", "\n");
    let at = src.find("عرّف كلمات_اللغة_المطوية").expect("the table is missing");
    let line = src[at..].lines().find(|l| l.contains("لكل كلمة في قسّم \"")).expect("the list is missing");
    let list = line.split('"').nth(1).unwrap();
    let want = lang0::words::ALL_WORDS_FOLDED.join(" ");
    if list != want {
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../words_expected.tmp"), &want).unwrap();
    }
    assert_eq!(list, want, "the list in مفسر.nahj is stale: the expected one is in words_expected.tmp");
}

#[test]
fn bayna_ma_is_talma_at_the_start_of_a_line() {
    // `بينما` opens a loop like `طالما`; elsewhere it is an ordinary name
    let src = "ليكن ن = 2\nبينما ن > 0\n    اطبع ن\n    ن -= 1\n";
    assert_eq!(prints(src), "2\n1\n");
    assert_eq!(prints("ليكن بينما = 3\nاطبع بينما + 1\n"), "4\n");
}
