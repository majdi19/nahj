//! Arithmetic in words (قرارات/الحساب-بالكلمات.md): what stays as it was, where the errors are, that the formatter keeps the
//! written form, that a defined number word is the program's name from there on (R005) and that a session's own names win. What the
//! programs print is in `tests/cases/words_*.l0`.
use lang0::span::{FileId, SourceMap};

fn first_error(src: &str) -> Option<(&'static str, usize, usize)> {
    let mut sm = SourceMap::new();
    let id = sm.add("م.nahj".to_string(), src.to_string());
    let d = lang0::parser::parse(src, id).err()?.into_iter().next()?;
    let at = d.span.start as usize;
    let line = src[..at].matches('\n').count() + 1;
    let column = src[..at].rsplit('\n').next().unwrap().chars().count() + 1;
    Some((d.code, line, column))
}

fn run(src: &str) -> String {
    let mut sm = SourceMap::new();
    let id = sm.add("م.nahj".to_string(), src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut lang0::Io { input: &mut inp, out: &mut out });
    let mut s = String::from_utf8(out).unwrap().replace("\r\n", "\n");
    if let Err(d) = r {
        s.push_str(d[0].code);
    }
    s
}

/// Both spellings of a program are the same tree.
fn same(words: &str, symbols: &str) {
    let tree = |s: &str| lang0::parser::parse(s, FileId(0)).unwrap_or_else(|d| panic!("{s}: {d:?}"));
    let (a, b) = (tree(words), tree(symbols));
    assert!(lang0::span::ignoring_spans(|| a == b), "{words} <> {symbols}");
}

#[test]
fn a_word_form_is_the_symbol_form() {
    for (words, symbols) in [
        ("ليكن س يساوي 5", "ليكن س = 5"),
        ("ثابت س يساوي 5", "ثابت س = 5"),
        ("ليكن س يساوي 5\nس يساوي س زائد 1", "ليكن س = 5\nس = س + 1"),
        ("ليكن أ و ب يساوي 0", "ليكن أ و ب = 0"),
        ("ليكن أ يساوي 1 و ب يساوي 2", "ليكن أ = 1 و ب = 2"),
        ("أ و ب يساوي 4", "أ و ب = 4"),
        ("العدد يساوي 3", "العدد = 3"),
        ("عرّف د أ مع ب يساوي 2\n    أرجع أ", "عرّف د أ مع ب = 2\n    أرجع أ"),
        ("اطبع 1 زائد 2 ناقص 3 ضرب 4 تقسيم 5 أس 6", "اطبع 1 + 2 - 3 * 4 / 5 ^ 6"),
        ("اطبع 2 ** 3 ** 2", "اطبع 2 ^ 3 ^ 2"),
        ("اطبع -2 أس 2", "اطبع -2 ^ 2"),
        ("ليكن س = 1\nاطبع س ناقص -1", "ليكن س = 1\nاطبع س - -1"),
        ("اطبع (1 زائد 2) ضرب 3", "اطبع (1 + 2) * 3"),
        ("اطبع صفر و خمسة وعشرون و ثلاثمئة وخمسة وعشرون و خمسة عشر", "اطبع 0 و 25 و 325 و 15"),
        ("اطبع \"{خمسة زائد خمسة}\"", "اطبع \"{5 + 5}\""),
        ("حسب 5\n    حالة خمسة\n        اطبع 1\n    وإلا\n        اطبع 2", "حسب 5\n    حالة 5\n        اطبع 1\n    وإلا\n        اطبع 2"),
        ("لكل ي من واحد إلى ثلاثة\n    اطبع ي", "لكل ي من 1 إلى 3\n    اطبع ي"),
    ] {
        same(words, symbols);
    }
}

#[test]
fn old_programs_keep_their_meaning() {
    for (src, want) in [
        // a comparison with «يساوي» stays one wherever a value is read
        ("ليكن ن = 2\nليكن ك = صح و ن يساوي 2\nاطبع ك", "صح\n"),
        ("ليكن ن = 2\nاطبع ن يساوي 3", "خطأ\n"),
        ("ليكن ن = 2\nإذا ن يساوي 2\n    اطبع 1", "1\n"),
        // names of the program's own
        ("ليكن زائد = 4\nاطبع زائد + 1", "5\n"),
        ("عرّف ضرب أ في ب\n    أرجع أ + ب\nاطبع ضرب 2 في 3", "5\n"),
        // the logical «و» has a space after it
        ("ليكن س = 20\nاطبع س == 20 و س == 20", "صح صح\n"),
        ("ليكن س = صح\nليكن ك = س و عشرون == 20\nاطبع ك", "صح\n"),
        // a name that starts with «و»
        ("ليكن وزن = 3\nاطبع خمسة زائد وزن", "8\n"),
        // after a function the word is its argument, as before
        ("عرّف مربع ن\n    أرجع ن * ن\nعرّف زائد ن\n    أرجع ن\nاطبع مربع زائد 3", "9\n"),
    ] {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn a_wrong_order_of_a_number_says_where() {
    for (src, want) in [
        ("اطبع عشرون وخمسة", ("P045", 1, 6)),
        ("اطبع خمسة وعشرة", ("P045", 1, 6)),
        ("اطبع 1\nاطبع خمسة ومئة", ("P045", 2, 6)),
        ("اطبع مئة وألف", ("P045", 1, 6)),
        ("اطبع صفر وخمسة", ("P045", 1, 6)),
        ("اطبع خمسة وخمسة", ("P045", 1, 6)),
        ("اطبع \"{عشرون وخمسة}\"", ("P045", 1, 8)),
    ] {
        assert_eq!(first_error(src), Some(want), "{src}");
    }
}

/// The warnings of a program as (code, line, column).
fn warned(src: &str) -> Vec<(&'static str, usize, usize)> {
    let mut sm = SourceMap::new();
    let id = sm.add("م.nahj".to_string(), src.to_string());
    lang0::parser::parse(src, id).unwrap_or_else(|d| panic!("{src}: {d:?}"));
    lang0::warnings(&sm, id)
        .iter()
        .map(|d| {
            let (line, column) = sm.line_col(id, d.span.start);
            (d.code, line as usize, column as usize)
        })
        .collect()
}

/// Every way to define a number word parses, and warns once, at the first definition.
#[test]
fn a_defined_number_word_warns_at_the_definition() {
    for (src, line, column) in [
        ("ليكن خمسة = 1
اطبع خمسة", 1, 6),
        ("ثابت ألف = 1", 1, 6),
        ("صفر = 9
صفر = 8
اطبع صفر", 1, 1),
        ("خمسة يساوي 8
اطبع خمسة", 1, 1),
        ("ليكن أ و ثلاثة = 0", 1, 10),
        ("ليكن أ = 1 و ثلاثة = 2", 1, 14),
        ("أ و ست = 4", 1, 5),
        ("لكل واحد من 5 إلى 6
    اطبع واحد", 1, 5),
        ("عرّف خمسة
    أرجع 50
اطبع خمسة + 1", 1, 6),
        ("عرّف د ست
    أرجع ست", 1, 8),
        ("عرّف د أ مع عشرة
    أرجع عشرة", 1, 13),
        ("نوع تسعة له أ", 1, 5),
        ("نوع ط له أ و ست", 1, 14),
        ("نوع ش إما
    اثنان
    ب", 2, 5),
        ("حسب نجاح 1
    حالة نجاح ثمانية
        اطبع ثمانية", 2, 15),
        ("ليكن ف = مئة يعطي مئة", 1, 10),
        ("استخدم ثماني", 1, 8),
    ] {
        assert_eq!(warned(src), [("R005", line, column)], "{src}");
    }
}

/// Before its definition the word is still the number; from there on it is the program's name.
#[test]
fn a_defined_number_word_is_the_name_from_there_on() {
    for (src, want) in [
        ("اطبع خمسة
ليكن خمسة = 100
اطبع خمسة", "5
100
"),
        ("اطبع خمسة زائد 1
خمسة = 7
خمسة = خمسة زائد 1
اطبع خمسة و \"{خمسة}\"", "6
8 8
"),
        ("اطبع \"{عشرة}\"
ليكن عشرة = 3
اطبع \"{عشرة}\"", "10
3
"),
        ("ليكن واحد = 2
اطبع واحد و مئة وواحد", "2 101
"),
        // names are exact: the other spelling of the word is still the number
        ("ليكن أربعة = 9
اطبع اربعة و أربعة", "4 9
"),
        ("اطبع خمسة
عرّف خمسة
    أرجع 50
اطبع خمسة + 1", "5
51
"),
        ("عرّف ضعف ست
    أرجع ست * 2
اطبع ضعف 4", "8
"),
        ("لكل واحد من 5 إلى 6
    اطبع واحد", "5
6
"),
        ("حسب نجاح 3
    حالة نجاح ثمانية
        اطبع ثمانية", "3
"),
    ] {
        assert_eq!(run(src), want, "{src}");
    }
}

/// A comparison written `=` and a literal in a pattern define nothing: the word stays a number, with no warning.
#[test]
fn a_comparison_or_a_literal_defines_nothing() {
    for (src, want) in [
        ("ليكن س = 5
إذا خمسة = س
    اطبع خمسة", "5
"),
        ("ليكن س = 5
طالما خمسة = س
    س = 6
اطبع خمسة", "5
"),
    ] {
        assert_eq!(run(src), want, "{src}");
        assert_eq!(warned(src), [], "{src}");
    }
    assert_eq!(warned("اطبع خمسة
ليكن وعشرون = 1"), []);
}

/// A number word that is only read, never defined, is a number.
#[test]
fn reading_a_number_word_is_not_defining_it() {
    for (src, want) in [
        ("نوع ن له أ\nاطبع خمسة", "5\n"),
        ("حسب 15\n    حالة خمسة عشر\n        اطبع 1\n    وإلا\n        اطبع 2", "1\n"),
        ("حسب 105\n    حالة مئة وخمسة\n        اطبع 1\n    وإلا\n        اطبع 2", "1\n"),
        ("ليكن س = 5\nإذا س يساوي خمسة\n    اطبع س", "5\n"),
        ("نوع طالب له علامة\nليكن ط = طالب له علامة خمسة\nاطبع علامة ط", "5\n"),
    ] {
        assert_eq!(run(src), want, "{src}");
    }
}

#[test]
fn a_session_name_wins() {
    let mut s = lang0::repl::Session::new();
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let mut io = lang0::Io { input: &mut inp, out: &mut out };
    let mut eval = |line: &str| s.eval_line(line, &mut io).value_display;
    assert_eq!(eval("خمسة زائد خمسة").as_deref(), Some("10"));
    // a number word a line defines is the session's name in the lines after it
    eval("ليكن خمسة = 100");
    assert_eq!(eval("خمسة").as_deref(), Some("100"));
    assert_eq!(eval("\"{خمسة}\"").as_deref(), Some("\"100\""));
    eval("ليكن زائد = 1");
    assert_eq!(eval("خمسة + زائد").as_deref(), Some("101"));
    eval("س يساوي 7");
    assert_eq!(eval("س").as_deref(), Some("7"));
}

#[cfg(feature = "fmt")]
#[test]
fn the_formatter_keeps_the_forms() {
    use lang0::fmt::{format_source, format_with, Style};
    for src in [
        "ليكن س يساوي 5\nس يساوي س زائد 1\n",
        "ليكن س = خمسة وعشرون\nس يساوي س ** 2\n",
        "ليكن س = 2 أس 3 ^ 2\nاطبع س ضرب 2 تقسيم 4 ناقص 1\n",
        "ليكن أ و ب يساوي إحدى عشرة\n",
        "ليكن ص تساوي 3\n",
    ] {
        assert_eq!(format_source(src).unwrap(), src);
        for style in [Style::Short, Style::Prose] {
            let styled = format_with(src, style).unwrap();
            assert_eq!(format_with(&styled, Style::Keep).unwrap(), styled, "{src}");
            for word in ["يساوي", "زائد", "**", "أس", "ضرب", "خمسة وعشرون", "إحدى عشرة"] {
                assert_eq!(styled.matches(word).count(), src.matches(word).count(), "{src} -> {styled}");
            }
        }
    }
}
