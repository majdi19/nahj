//! Syntax audit, messages from the first-try benchmark: `ضع 5 في ع` on a plain variable, `أعد` for `أرجع`, and the warnings against
//! counting from 0 (R009, R010) in programs that run without an error and answer wrong.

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

/// The first error on both engines, which must agree.
fn error(src: &str) -> Diagnostic {
    let (_, a) = run(src, false);
    let (_, b) = run(src, true);
    let (a, b) = (a.expect_err(src), b.expect_err(src));
    assert_eq!((a[0].code, &a[0].message, &a[0].help, &a[0].suggestion), (b[0].code, &b[0].message, &b[0].help, &b[0].suggestion), "{src}");
    a[0].clone()
}

fn prints(src: &str) -> String {
    let (a, ra) = run(src, false);
    let (b, rb) = run(src, true);
    assert!(ra.is_ok() && rb.is_ok(), "{src}: {:?} {:?}", ra.err().map(|d| d[0].message.clone()), rb.err().map(|d| d[0].message.clone()));
    assert_eq!(a, b, "{src}");
    a
}

fn warns(src: &str) -> Vec<Diagnostic> {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    lang0::warnings(&sm, id).into_iter().filter(|d| d.code == "R009" || d.code == "R010").collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    warns(src).iter().map(|d| d.code).collect()
}

#[test]
fn put_on_a_real_container_keeps_its_explanation() {
    for src in ["ليكن ق = [1، 2]\nضع 5 في ق\n", "ليكن ق = قاموس \"أ\" هو 1\nضع 5 في ق\n"] {
        let d = error(src);
        assert_eq!(d.code, "X008", "{src}");
        assert!(d.message.contains("تتطلب «عند»"), "{}", d.message);
    }
    assert_eq!(prints("ليكن ق = [1، 2]\nضع 5 في ق عند 2\nاطبع ق\n"), "[1، 5]\n");
}

#[test]
fn a_return_word_from_another_habit() {
    let d = error("عرّف ف\n    أعد 5\nاطبع ف\n");
    assert_eq!(d.code, "X001");
    assert!(d.help.as_deref().unwrap().contains("قصدك «أرجع»؟ اكتب: أرجع 5"), "{d:?}");
    assert_eq!(d.suggestion.as_deref(), Some("أرجع 5"));
    assert_eq!(prints("عرّف ف\n    أرجع 5\nاطبع ف\n"), "5\n");
    // only at the start of a line: elsewhere it is an ordinary unknown name
    let d = error("اطبع أعد\n");
    assert!(!d.help.unwrap_or_default().contains("قصدك «أرجع»"));
}

const BISECT_0: &str = "عرّف بحث س مع هدف\n    ليكن يسار = 0\n    ليكن يمين = (طول س) - 1\n    طالما يسار <= يمين\n        ليكن وسط = (يسار + يمين) // 2\n        إذا س[وسط] == هدف\n            أرجع وسط + 1\n        وإلا إذا س[وسط] < هدف\n            يسار = وسط + 1\n        وإلا\n            يمين = وسط - 1\n    أرجع 0\nاطبع (بحث [1، 3، 5، 7، 9] مع 7)\n";

#[test]
fn binary_search_from_zero_is_warned_and_still_runs() {
    // the silent wrong answer: 5 instead of 4
    assert_eq!(prints(BISECT_0), "5\n");
    let ws = warns(BISECT_0);
    assert_eq!(ws.iter().map(|d| d.code).collect::<Vec<_>>(), ["R009", "R010"]);
    assert!(ws.iter().all(|d| d.message.starts_with("يبدو أنك تعدّ من الصفر؛ العد بنهج من 1")));
    assert_eq!(ws[0].suggestion.as_deref(), Some("ليكن يسار = 1"));
    assert_eq!(ws[1].suggestion.as_deref(), Some("ليكن يمين = طول س"));
    // the corrected program gives the right answer
    let good = "عرّف بحث س مع هدف\n    ليكن يسار = 1\n    ليكن يمين = طول س\n    طالما يسار <= يمين\n        ليكن وسط = (يسار + يمين) // 2\n        إذا س[وسط] == هدف\n            أرجع وسط\n        وإلا إذا س[وسط] < هدف\n            يسار = وسط + 1\n        وإلا\n            يمين = وسط - 1\n    أرجع 0\nاطبع (بحث [1، 3، 5، 7، 9] مع 7)\n";
    assert_eq!(prints(good), "4\n");
    assert!(codes(good).is_empty());
}

#[test]
fn a_counter_from_zero_read_before_it_moves() {
    assert_eq!(codes("ليكن س = [10، 20]\nليكن ي = 0\nطالما ي < طول س\n    اطبع س[ي]\n    ي = ي + 1\n"), ["R009"]);
    assert_eq!(codes("ليكن س = [10، 20]\nليكن ي = 0\nطالما ي < طول س\n    اطبع عنصر ي من س\n    ي += 1\n"), ["R009"]);
    let d = &warns("ليكن س = [10، 20]\nليكن ي = 0\nاطبع س[ي]\n")[0];
    assert_eq!(d.suggestion.as_deref(), Some("ليكن ي = 1"));
}

#[test]
fn counting_from_one_stays_silent() {
    for src in [
        // moved before the read: the usual counter from 0 that is raised first
        "ليكن س = [10، 20]\nليكن ي = 0\nطالما ي < طول س\n    ي = ي + 1\n    اطبع س[ي]\n",
        "ليكن س = [10، 20]\nليكن ي = 0\nطالما ي < طول س\n    ي += 1\n    اطبع عنصر ي من س\n",
        // one added to the position
        "ليكن س = [10، 20]\nليكن ي = 0\nاطبع س[ي + 1]\n",
        // a mark tested against a written number (0 = nothing yet), not a position
        "ليكن س = [10، 20]\nليكن ح = 0\nإذا ح أكبر من 0\n    اطبع س[ح]\n",
        "ليكن س = [10، 20]\nليكن ح = 0\nإذا ح أكبر من 0\n    ليكن ك = ح * 2\n    اطبع س[ك]\n",
        // worked out with a one added
        "ليكن س = [10، 20]\nليكن ي = 0\nليكن ك = ي + 1\nاطبع س[ك]\n",
        // a dictionary with the key 0
        "ليكن د = قاموس 0 هو \"أ\"\nليكن ي = 0\nاطبع د[ي]\n",
        // a counter that is only counted
        "ليكن س = [10، 20]\nليكن ع = 0\nلكل ك في س\n    ع = ع + 1\nاطبع س[1] + ع\n",
        // the legal bound of a loop that reads the neighbour
        "ليكن س = [1، 2، 3]\nليكن ن = طول س - 1\nليكن ي = 1\nطالما ي <= ن\n    اطبع س[ي] + س[ي + 1]\n    ي = ي + 1\n",
        // a bound that nothing in the loop reads positions of
        "ليكن س = [1، 2، 3]\nليكن ن = طول س - 1\nليكن ي = 1\nطالما ي <= ن\n    ي = ي + 1\n",
        // a bound from an unknown start: not a counter from 0 or 1
        "عرّف ف س مع ب\n    ليكن ن = طول س - 1\n    ليكن ي = ب\n    طالما ي <= ن\n        اطبع س[ي]\n        ي = ي + 1\nف [1، 2] مع 1\n",
    ] {
        assert!(codes(src).is_empty(), "{src}: {:?}", warns(src).iter().map(|d| d.message.clone()).collect::<Vec<_>>());
    }
}

#[test]
fn a_loop_that_stops_one_short() {
    let src = "ليكن س = [1، 2، 3]\nليكن ن = طول س - 1\nليكن ي = 1\nطالما ي <= ن\n    اطبع س[ي]\n    ي = ي + 1\n";
    let ws = warns(src);
    assert_eq!(ws.iter().map(|d| d.code).collect::<Vec<_>>(), ["R010"]);
    assert_eq!(ws[0].suggestion.as_deref(), Some("ليكن ن = طول س"));
    // written in the condition
    let src = "ليكن س = [1، 2، 3]\nليكن ي = 1\nطالما ي <= طول س - 1\n    اطبع س[ي]\n    ي = ي + 1\n";
    assert_eq!(warns(src)[0].suggestion.as_deref(), Some("طالما ي <= طول س"));
}

fn spelling(src: &str) -> Vec<Diagnostic> {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    lang0::warnings(&sm, id).into_iter().filter(|d| d.code == "R011").collect()
}

#[test]
fn another_spelling_of_a_name_is_a_warning_with_the_first_spelling() {
    let ws = spelling("ليكن العلامة = 5\nالعلامه = 6\nاطبع العلامة\n");
    assert_eq!(ws.len(), 1);
    assert_eq!(ws[0].message, "«العلامه» هو نفسه «العلامة» (نهج لا يفرّق بين ه وة في الأسماء)؛ اكتبه «العلامة».");
    assert_eq!(ws[0].suggestion.as_deref(), Some("العلامة"));
    // the program still runs, and writes into the first name
    assert_eq!(prints("ليكن العلامة = 5\nالعلامه = 6\nاطبع العلامة\n"), "6\n");
    // hamza and alef maqsura
    let ws = spelling("ليكن أحمد = 1\nاطبع احمد\nليكن على_ = 2\nليكن موسى = 3\nاطبع موسي\n");
    assert_eq!(ws.iter().map(|d| d.suggestion.clone().unwrap()).collect::<Vec<_>>(), ["أحمد", "موسى"]);
    assert!(ws[0].message.contains("بين ا وأ"), "{}", ws[0].message);
    assert!(ws[1].message.contains("بين ي وى"), "{}", ws[1].message);
}

#[test]
fn a_spelling_variant_is_said_once_per_name() {
    let ws = spelling("ليكن العلامة = 5\nالعلامه = 6\nالعلامه = 7\nاطبع العلامه\n");
    assert_eq!(ws.len(), 1);
    assert_eq!(ws[0].span.start, "ليكن العلامة = 5\n".len() as u32);
}

#[test]
fn one_spelling_and_the_words_of_the_language_stay_silent() {
    assert!(spelling("ليكن العلامة = 5\nالعلامة = 6\nاطبع العلامة\n").is_empty());
    // a built-in word keeps its other spellings: `علي` is a name, never `على`
    assert!(spelling("ليكن علي = 1\nاطبع علي\n").is_empty());
    // text is never folded
    assert!(spelling("ليكن العلامة = 5\nاطبع \"العلامه\"\n").is_empty());
}

#[test]
fn spellings_in_separate_functions_are_not_one_name() {
    // each function has its own parameter: nothing changes silently
    assert!(spelling("عرّف أولى أ\n    أرجع أ\nعرّف ثانية ا\n    أرجع ا\nاطبع أولى 1\n").is_empty());
    // a name of the top level is seen from inside a function
    let ws = spelling("ليكن العلامة = 5\nعرّف غيّر\n    العلامه = 6\nغيّر\n");
    assert_eq!(ws.len(), 1, "{ws:?}");
    assert_eq!(ws[0].suggestion.as_deref(), Some("العلامة"));
}
