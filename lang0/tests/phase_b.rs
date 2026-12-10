//! Phase B (spec `قرارات/مرحلة-ب-مواصفة.md`): three messages for the beginner, black-box through the command line.
//! Every program runs on BOTH engines; stdout, stderr and the exit status must be equal.
//! 1. the English bridge, 2. the missing line after «إذا» and friends (P006), 3. an «اسأل» answer that is not a number (X002).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct R {
    ok: bool,
    out: String,
    err: String,
}

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("phase-b-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).replace("\r\n", "\n")
}

/// Runs `src` with `input` on stdin on both engines; the two runs must be identical.
fn go(name: &str, src: &str, input: &str) -> R {
    let d = dir(name);
    std::fs::write(d.join("ب.nahj"), src).unwrap();
    let one = |engine: &str| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_lang0"))
            .args([engine, "ب.nahj"])
            .current_dir(&d)
            .env_remove("LANG0_VM")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = c.stdin.take().unwrap().write_all(input.as_bytes());
        let o = c.wait_with_output().unwrap();
        R { ok: o.status.success(), out: text(&o.stdout), err: text(&o.stderr) }
    };
    let (a, b) = (one("--مفسّر"), one("--آلة"));
    assert_eq!(a.out, b.out, "{name}: stdout differs between the engines");
    assert_eq!(a.err, b.err, "{name}: stderr differs between the engines");
    assert_eq!(a.ok, b.ok, "{name}: exit status differs between the engines");
    a
}

fn fails(name: &str, src: &str, code: &str) -> String {
    let r = go(name, src, "");
    assert!(!r.ok && r.err.contains(&format!("[{code}]")), "{name}: wanted {code}, got {}", r.err);
    r.err
}

/// `lang0 افحص` on a file: does it accept the program?
fn checks(name: &str, src: &str) -> bool {
    let d = dir(name);
    std::fs::write(d.join("م.nahj"), src).unwrap();
    Command::new(env!("CARGO_BIN_EXE_lang0")).args(["افحص", "م.nahj"]).current_dir(&d).output().unwrap().status.success()
}

/// Harakat, shadda and tatweel do not matter when comparing words.
fn norm(s: &str) -> String {
    s.chars().filter(|c| !('\u{064B}'..='\u{0652}').contains(c) && *c != '\u{0640}').collect()
}

const HINT: &str = "تُكتب في نهج";

/// The explanation line of the bridge, if the error has one.
fn bridge_line(err: &str) -> Option<String> {
    let l = err.lines().find(|l| l.contains(HINT))?.trim();
    Some(l.strip_prefix("شرح:").unwrap_or(l).trim_start().to_string())
}

/// The word the user wrote and the Arabic one, then the example after «مثال:».
fn bridge(err: &str, written: &str, arabic: &str) -> String {
    let l = bridge_line(err).unwrap_or_else(|| panic!("no bridge line for «{written}»: {err}"));
    let want = norm(&format!("«{written}» {HINT} «{arabic}»، مثال: "));
    assert!(norm(&l).starts_with(&want), "the line must start with «{want}», got «{l}»");
    let at = l.find("مثال: ").unwrap() + "مثال: ".len();
    l[at..].trim().to_string()
}

/// Turns an example into a whole program that must pass `افحص`.
fn wrap(ex: &str) -> String {
    let unh = |s: &str| norm(s).replace(['أ', 'إ', 'آ'], "ا");
    let mut w = ex.split_whitespace().map(unh);
    let first = w.next().unwrap_or_default();
    match first.as_str() {
        "والا" => format!("إذا صح\n    اطبع 1\n{ex}\n    اطبع 2\n"),
        "اذا" | "لكل" | "طالما" | "عرف" | "كرر" => format!("{ex}\n    اطبع 1\n"),
        "حسب" => format!("{ex}\n    حالة 1\n        اطبع 1\n"),
        "ارجع" => format!("عرّف ف\n    {ex}\n"),
        "توقف" | "تابع" => format!("طالما صح\n    {ex}\n"),
        "حاول" => format!("ليكن ن = {ex}\n"),
        _ => format!("{ex}\n"),
    }
}

/// The example may be followed by more text on its line: try it whole, then cut at each full stop.
fn example_passes(name: &str, rest: &str) -> bool {
    let mut cands = vec![rest.to_string()];
    for (i, c) in rest.char_indices() {
        if c == '.' && rest[i + 1..].starts_with(' ') {
            cands.push(rest[..i].to_string());
        }
    }
    cands.push(rest.trim_end_matches('.').to_string());
    cands.iter().any(|c| !c.trim().is_empty() && checks(name, &wrap(c.trim())))
}

// ---------------------------------------------------------------------------------------------
// 1. the English bridge
// ---------------------------------------------------------------------------------------------

/// (program, the word as written, the Arabic word, the error code that stays). One program per word of the table.
const TABLE: &[(&str, &str, &str, &str)] = &[
    ("print(\"hello\")\n", "print", "اطبع", "X001"),
    ("x = input(\"اسم\")\n", "input", "اسأل", "X001"),
    ("ليكن س = input(\"اسم\")\n", "input", "اسأل", "X001"),
    ("if 3 > 2:\n", "if", "إذا", "P002"),
    ("elif 3 > 2:\n", "elif", "وإلا إذا", "P002"),
    ("else:\n", "else", "وإلا", "P002"),
    ("for i in range(3):\n", "for", "لكل", "P002"),
    ("while 3 > 2:\n", "while", "طالما", "P002"),
    ("def f(x):\n", "def", "عرّف", "P002"),
    ("function f(x):\n", "function", "عرّف", "P002"),
    ("return 5\n", "return", "أرجع", "X001"),
    ("break\n", "break", "توقف", "X001"),
    ("continue\n", "continue", "تابع", "X001"),
    ("اطبع let\n", "let", "ليكن", "X001"),
    ("اطبع var\n", "var", "ليكن", "X001"),
    ("اطبع const\n", "const", "ثابت", "X001"),
    ("اطبع import 5\n", "import", "استخدم", "X001"),
    ("اطبع class 5\n", "class", "نوع", "X001"),
    ("try\n", "try", "حاول", "X001"),
    ("switch 3\n", "switch", "حسب", "X001"),
    ("اطبع true\n", "true", "صح", "X001"),
    ("اطبع false\n", "false", "خطأ", "X001"),
    ("اطبع and\n", "and", "و", "X001"),
    ("اطبع or\n", "or", "أو", "X001"),
    ("اطبع not صح\n", "not", "ليس", "X001"),
    ("اطبع len(\"abc\")\n", "len", "طول", "X001"),
    ("اطبع range(3)\n", "range", "من", "X001"),
];

#[test]
fn every_word_of_the_table_gets_its_bridge_once_and_the_code_stays() {
    for (i, (src, word, ar, code)) in TABLE.iter().enumerate() {
        let name = format!("table{i}");
        let err = fails(&name, src, code);
        assert_eq!(err.matches(HINT).count(), 1, "{src}: the bridge must appear once: {err}");
        bridge(&err, word, ar);
        // the first line of the report keeps the old code; a line-start parse error keeps its old explanation after the bridge
        assert!(err.starts_with(&format!("خطأ [{code}]")), "{src}: {err}");
        if *code == "P002" {
            assert!(err.contains("نقطتين"), "{src}: the old explanation must stay: {err}");
        }
    }
}

#[test]
fn the_example_after_hek_is_a_valid_program() {
    for (i, (src, word, ar, code)) in TABLE.iter().enumerate() {
        let err = fails(&format!("ex{i}"), src, code);
        let ex = bridge(&err, word, ar);
        assert!(example_passes(&format!("exok{i}"), &ex), "{word}: the example «{ex}» is not accepted by افحص");
    }
}

#[test]
fn the_print_example_is_the_one_of_the_spec() {
    let err = fails("print_spec", "print(\"hello\")\n", "X001");
    assert_eq!(bridge(&err, "print", "اطبع"), "اطبع \"مرحبا\"");
    // the line after the old one: the error still points at the same place
    assert!(err.contains("السطر 1، العمود 1"), "{err}");
}

#[test]
fn letter_case_does_not_matter_and_the_word_is_shown_as_written() {
    for (i, (src, word, ar, code)) in [
        ("Print(\"hello\")\n", "Print", "اطبع", "X001"),
        ("PRINT(\"hello\")\n", "PRINT", "اطبع", "X001"),
        ("اطبع True\n", "True", "صح", "X001"),
        ("اطبع FALSE\n", "FALSE", "خطأ", "X001"),
        ("ليكن س = Input(\"اسم\")\n", "Input", "اسأل", "X001"),
        ("If 3 > 2:\n", "If", "إذا", "P002"),
        ("FOR i IN range(3):\n", "FOR", "لكل", "P002"),
        ("Else:\n", "Else", "وإلا", "P002"),
        ("DEF f(x):\n", "DEF", "عرّف", "P002"),
    ]
    .iter()
    .enumerate()
    {
        let err = fails(&format!("case{i}"), src, code);
        assert_eq!(err.matches(HINT).count(), 1, "{src}: {err}");
        let ex = bridge(&err, word, ar);
        assert!(example_passes(&format!("caseex{i}"), &ex), "{src}: «{ex}»");
    }
}

#[test]
fn the_bridge_is_once_per_line_even_when_the_line_has_several_table_words() {
    // `range` is a table word too, but the line is explained once, by its first word
    let err = fails("once_for", "for i in range(len(\"abc\")):\n", "P002");
    assert_eq!(err.matches(HINT).count(), 1, "{err}");
    bridge(&err, "for", "لكل");
    // not only a line start: `print` and `len` on one line of a runtime error stops at the first X001
    let err = fails("once_two", "اطبع print(len(\"abc\"))\n", "X001");
    assert_eq!(err.matches(HINT).count(), 1, "{err}");
}

#[test]
fn the_bridge_stays_silent_when_it_would_be_wrong() {
    let silent = |name: &str, src: &str, code: &str| {
        let err = fails(name, src, code);
        assert!(!err.contains(HINT), "{src}: {err}");
        err
    };
    // a name that is not in the table
    let err = silent("foo", "foo(\"hello\")\n", "X001");
    assert!(err.contains("الاسم «foo» غير معرّف."), "{err}");
    silent("foo_bar", "Foo(1)\n", "X001");
    // the program defines the name itself (here after the wrong use)
    silent("defined", "اطبع print\nليكن print = 3\n", "X001");
    silent("defined_len", "اطبع len(\"abc\")\nليكن len = 3\n", "X001");
    // the word is inside a text or a comment of the line that fails
    silent("in_text", "foo(\"print\")\n", "X001");
    silent("in_text2", "اطبع foo \"if x:\"\n", "X001");
    silent("in_comment", "foo -- print(\"x\")\n", "X001");
    silent("in_comment2", "-- print(\"x\")\nfoo # return 5\n", "X001");
    // a parse error whose line does not start with a table word, whatever else it holds
    silent("mid_line", "ليكن س = (print\n", "P004");
    // an English logic word further along the line is explained where it stands (`english_mid_hint`)
    let err = fails("mid_line_and", "اطبع (3 and\n", "P001");
    assert_eq!(err.matches(HINT).count(), 1, "{err}");
    assert!(err.contains("«and» تُكتب في نهج «و»"), "{err}");
    // errors of the other two messages carry no bridge
    silent("p006", "إذا 3 > 2\nاطبع 1\n", "P006");
}

#[test]
fn valid_programs_stay_the_same() {
    let progs: &[(&str, &str)] = &[
        ("ليكن print = 3\nاطبع print\n", "3\n"),
        ("ليكن input = \"س\"\nاطبع input\n", "س\n"),
        ("ليكن range = قائمة 1 و 2\nاطبع عدد range\n", "2\n"),
        ("عرّف len س\n    أرجع س + 1\nاطبع len 4\n", "5\n"),
        ("ليكن True = 7\nاطبع True\n", "7\n"),
        ("اطبع \"print if else return\"\n-- print(\"x\") if True:\nاطبع 2 -- len\n", "print if else return\n2\n"),
        ("ليكن foo = 1\nإذا foo يساوي 1\n    اطبع \"if\"\n", "if\n"),
        ("ليكن ع = اسأل \"؟ \"\nاطبع ع\n", "؟ نعم\n"),
    ];
    for (i, (src, want)) in progs.iter().enumerate() {
        let r = go(&format!("valid{i}"), src, "نعم\n");
        assert!(r.ok && r.out == *want && r.err.is_empty(), "{src}: ok={} out={:?} err={:?}", r.ok, r.out, r.err);
    }
}

// ---------------------------------------------------------------------------------------------
// 2. the missing line after «إذا» and friends (P006)
// ---------------------------------------------------------------------------------------------

const FORBIDDEN: [&str; 2] = ["كتلة", "عنوان"];

/// The report without the shown source line (so a header word printed there does not count).
fn without_source(err: &str, line: usize) -> String {
    let shown = format!("  {line} │");
    err.lines().filter(|l| !l.starts_with(&shown)).collect::<Vec<_>>().join("\n")
}

/// The source line shown under the location, without the gutter.
fn shown(err: &str, line: usize) -> String {
    let g = format!("  {line} │ ");
    err.lines().find_map(|l| l.strip_prefix(&g)).unwrap_or_else(|| panic!("no shown line {line}: {err}")).trim_end().to_string()
}

fn no_forbidden(err: &str) {
    for w in FORBIDDEN {
        assert!(!err.contains(w), "«{w}» must not appear: {err}");
    }
}

/// A following line at the same level: the error points at it, names the header word and shows it indented.
fn same_level(name: &str, src: &str, line: usize, word: &str, shown_line: &str, example: &str) {
    let err = fails(name, src, "P006");
    assert!(err.contains(&format!("السطر {line}،")), "{name}: wrong line: {err}");
    assert_eq!(shown(&err, line), shown_line, "{name}");
    let rest = without_source(&err, line);
    assert!(rest.contains(&format!("«{word}»")), "{name}: «{word}» is not in the message: {err}");
    assert!(rest.contains("أربع مسافات"), "{name}: {err}");
    no_forbidden(&err);
    let hek = err.lines().find(|l| l.trim_start().starts_with("مثال:")).unwrap_or_else(|| panic!("{name}: no «مثال»: {err}"));
    let after = hek.trim_start().strip_prefix("مثال:").unwrap();
    assert_eq!(after.strip_prefix(' ').unwrap_or(after).trim_end(), example, "{name}: {err}");
    assert!(!err.contains(HINT), "{name}: {err}");
}

#[test]
fn same_level_line_after_a_header_is_pointed_at() {
    same_level("a_if", "إذا 3 > 2\nاطبع 1\n", 2, "إذا", "اطبع 1", "    اطبع 1");
    same_level("a_if_after", "اطبع 0\nإذا 3 > 2\nاطبع 1\nاطبع 2\n", 3, "إذا", "اطبع 1", "    اطبع 1");
    same_level("a_elif", "إذا 3 > 2\n    اطبع 1\nوإلا إذا 4 > 3\nاطبع 2\n", 4, "وإلا إذا", "اطبع 2", "    اطبع 2");
    same_level("a_else", "إذا 3 > 2\n    اطبع 1\nوإلا\nاطبع 2\n", 4, "وإلا", "اطبع 2", "    اطبع 2");
    same_level("a_for", "لكل س من 1 إلى 3\nاطبع س\n", 2, "لكل", "اطبع س", "    اطبع س");
    same_level("a_while", "طالما صح\nاطبع 1\n", 2, "طالما", "اطبع 1", "    اطبع 1");
    same_level("a_def", "عرّف ف\nاطبع 1\n", 2, "عرّف", "اطبع 1", "    اطبع 1");
    same_level("a_repeat", "كرر 3 مرات\nاطبع 1\n", 2, "كرر", "اطبع 1", "    اطبع 1");
    // the word as the user wrote it
    same_level("a_spelling", "اذا 3 > 2\nاطبع 1\n", 2, "اذا", "اطبع 1", "    اطبع 1");
}

#[test]
fn nested_levels_add_four_spaces_to_the_header_level() {
    same_level("n1", "إذا صح\n    إذا 3 > 2\n    اطبع 1\n", 3, "إذا", "    اطبع 1", "        اطبع 1");
    same_level("n2", "إذا صح\n    إذا صح\n        إذا 3 > 2\n        اطبع 1\n", 4, "إذا", "        اطبع 1", "            اطبع 1");
    same_level("n_def", "عرّف ف\n    لكل س من 1 إلى 3\n    أرجع 1\n", 3, "لكل", "    أرجع 1", "        أرجع 1");
    same_level("n_else", "إذا صح\n    اطبع 1\nوإلا\n    إذا 3 > 2\n    اطبع 2\n", 5, "إذا", "    اطبع 2", "        اطبع 2");
}

/// Nothing follows (or the next line goes back out, or it is «وإلا» / «حالة»): the header itself, as before.
fn header_pointed(name: &str, src: &str, line: usize, header: &str) {
    let err = fails(name, src, "P006");
    assert!(err.contains(&format!("السطر {line}،")), "{name}: wrong line: {err}");
    assert_eq!(shown(&err, line), header, "{name}");
    assert!(err.contains("ينقص"), "{name}: must say something is missing: {err}");
    no_forbidden(&err);
    assert!(!err.contains(HINT), "{name}: {err}");
}

#[test]
fn no_following_line_points_at_the_header_itself() {
    header_pointed("h_eof", "اطبع 1\nإذا 3 > 2\n", 2, "إذا 3 > 2");
    header_pointed("h_back", "إذا صح\n    إذا 3 > 2\nاطبع 1\n", 2, "    إذا 3 > 2");
    header_pointed("h_else_next", "اطبع 1\nإذا 3 > 2\nوإلا\n    اطبع 1\n", 2, "إذا 3 > 2");
    header_pointed("h_else_eof", "إذا 3 > 2\n    اطبع 1\nوإلا\n", 3, "وإلا");
    header_pointed("h_case_next", "إذا 3 > 2\nحالة 1\n", 1, "إذا 3 > 2");
    header_pointed("h_for_eof", "اطبع 1\nلكل س من 1 إلى 3\n", 2, "لكل س من 1 إلى 3");
    header_pointed("h_def_eof", "اطبع 1\nعرّف ف\n", 2, "عرّف ف");
    header_pointed("h_while_back", "عرّف ف\n    طالما صح\nاطبع 1\n", 2, "    طالما صح");
}

#[test]
fn a_header_with_its_body_on_the_same_line_stays_p001() {
    let err = fails("same_line", "إذا 3 > 2 ليكن س = 1\n", "P001");
    assert!(err.contains("السطر 1،"), "{err}");
    no_forbidden(&err);
    let err = fails("same_line2", "اطبع 0\nلكل س من 1 إلى 3 اطبع س\n", "P001");
    assert!(err.contains("السطر 2،"), "{err}");
    no_forbidden(&err);
}

#[test]
fn a_complete_block_still_runs() {
    let r = go("p006_ok", "إذا 3 > 2\n    اطبع 1\nوإلا\n    اطبع 2\nاطبع 3\n", "");
    assert!(r.ok && r.out == "1\n3\n" && r.err.is_empty(), "{} {}", r.out, r.err);
}

// ---------------------------------------------------------------------------------------------
// 3. an «اسأل» answer that is not a number (X002)
// ---------------------------------------------------------------------------------------------

const Q: &str = "ليكن ع = اسأل \"كم؟ \"\n";
const OLD: &str = "لا يمكنك مقارنة نص مع صحيح بـ«>».";

fn x002(name: &str, src: &str, input: &str) -> String {
    let r = go(name, src, input);
    assert!(!r.ok && r.err.starts_with("خطأ [X002]: "), "{name}: {} / {}", r.out, r.err);
    r.err
}

/// The new message for an answer that is not a number, compared with 18.
fn not_a_number(name: &str, src: &str, input: &str, answer: &str) -> String {
    let err = x002(name, src, input);
    assert!(err.contains(&format!("الجواب «{answer}» ليس عددًا، فلا يمكن مقارنته بـ18.")), "{name}: {err}");
    assert!(!err.contains("نوع") && !err.contains("صحيح"), "{name}: «نوع»/«صحيح» must not appear: {err}");
    assert!(!err.contains("بـ«>"), "{name}: {err}");
    assert!(err.contains("اسأل_عدد"), "{name}: the explanation must name اسأل_عدد: {err}");
    err
}

#[test]
fn answer_text_in_a_comparison() {
    // directly, through a variable (the location stays), through a function, through a list
    let err = not_a_number("direct", "إذا (اسأل \"كم؟ \") > 18\n    اطبع 1\n", "عشرين\n", "عشرين");
    assert!(err.contains("السطر 1،"), "{err}");
    let err = not_a_number("variable", &format!("{Q}إذا ع > 18\n    اطبع 1\n"), "عشرين\n", "عشرين");
    assert!(err.contains("السطر 2، العمود 5"), "{err}");
    not_a_number("function", "عرّف سؤال ن\n    أرجع اسأل ن\nليكن ع = سؤال \"كم؟ \"\nإذا ع > 18\n    اطبع 1\n", "عشرين\n", "عشرين");
    not_a_number("list", "ليكن ق = قائمة فارغة\nأضف (اسأل \"كم؟ \") إلى ق\nإذا (عنصر 1 من ق) > 18\n    اطبع 1\n", "عشرين\n", "عشرين");
    // the prompt was printed before the error, on stdout
    assert_eq!(go("prompt", &format!("{Q}اطبع ع > 18\n"), "عشرين\n").out, "كم؟ ");
    // a longer answer with a space
    not_a_number("spaces", &format!("{Q}اطبع ع < 18\n"), "ما بعرف\n", "ما بعرف");
}

#[test]
fn every_comparison_spelling_and_either_side() {
    for (i, op) in ["<", ">", "<=", ">=", "لا يقل عن", "لا يزيد عن", "أكبر من", "أصغر من", "لا تقل عن", "أقل من"].iter().enumerate() {
        not_a_number(&format!("op{i}"), &format!("{Q}إذا ع {op} 18\n    اطبع 1\n"), "عشرين\n", "عشرين");
    }
    not_a_number("rhs", &format!("{Q}إذا 18 < ع\n    اطبع 1\n"), "عشرين\n", "عشرين");
    not_a_number("rhs_words", &format!("{Q}إذا 18 أصغر من ع\n    اطبع 1\n"), "عشرين\n", "عشرين");
}

#[test]
fn empty_answer_and_answer_with_a_leading_zero() {
    let err = x002("empty", &format!("{Q}اطبع ع > 18\n"), "\n");
    assert!(err.contains("الجواب فارغ،"), "{err}");
    assert!(!err.contains("«»") && !err.contains("نوع") && !err.contains("صحيح"), "{err}");
    assert!(err.contains("اسأل_عدد"), "{err}");
    let err = x002("zeros", &format!("{Q}اطبع ع > 18\n"), "007\n");
    assert!(err.contains("007") && err.contains("بصفر"), "{err}");
    assert!(!err.contains("نوع") && !err.contains("صحيح"), "{err}");
}

#[test]
fn a_long_answer_still_gives_one_sentence() {
    let long = "أ".repeat(300);
    let err = x002("long", &format!("{Q}اطبع ع > 18\n"), &format!("{long}\n"));
    let first = err.lines().next().unwrap();
    assert!(first.starts_with("خطأ [X002]: الجواب «") && first.ends_with("فلا يمكن مقارنته بـ18."), "{first}");
    assert!(err.contains("اسأل_عدد"), "{err}");
}

#[test]
fn number_answers_and_equality_are_not_errors() {
    for (i, input) in ["20\n", "٢٠\n", "18\n"].iter().enumerate() {
        let r = go(&format!("num{i}"), &format!("{Q}اطبع ع > 18\n"), input);
        assert!(r.ok && r.err.is_empty() && r.out.starts_with("كم؟ "), "{input}: {} {}", r.out, r.err);
    }
    // == and يساوي with a text answer are plain false/true, as before
    let src = format!("{Q}اطبع ع == 18\nاطبع ع يساوي 18\nاطبع ع لا يساوي 18\nاطبع ع == \"عشرين\"\n");
    let r = go("equality", &src, "عشرين\n");
    assert!(r.ok && r.out == "كم؟ خطأ\nخطأ\nصح\nصح\n" && r.err.is_empty(), "{} {}", r.out, r.err);
    // text against text is fine too
    let r = go("text_text", &format!("{Q}اطبع ع == \"عشرين\"\nاطبع ع لا يساوي \"س\"\n"), "عشرين\n");
    assert!(r.ok && r.out == "كم؟ صح\nصح\n" && r.err.is_empty(), "{} {}", r.out, r.err);
}

#[test]
fn a_text_written_in_the_program_keeps_the_old_message() {
    for (i, src) in [
        "إذا \"عشرين\" > 18\n    اطبع 1\n",
        "اطبع \"عشرين\" > 18\n",
        "ليكن ع = \"عشرين\"\nإذا ع > 18\n    اطبع 1\n",
        "ليكن ع = \"عش\" + \"رين\"\nاطبع ع > 18\n",
    ]
    .iter()
    .enumerate()
    {
        let err = x002(&format!("literal{i}"), src, "");
        assert!(err.contains(OLD), "{src}: {err}");
        assert!(!err.contains("الجواب"), "{src}: {err}");
    }
    // the same program text but an answer on stdin does not matter: the text is not from اسأل
    let err = x002("literal_with_stdin", "ليكن ع = \"عشرين\"\nاطبع ع > 18\n", "20\n");
    assert!(err.contains(OLD), "{err}");
}
