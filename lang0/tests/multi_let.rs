//! Several names in one line (قرارات/عدة-تعريفات.md): where the error is, what stays the logical «و», and that the formatter
//! keeps the written form. What the accepted programs print is in `tests/cases/multi_*.l0`.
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

#[test]
fn rejected_forms_and_their_places() {
    for (src, want) in [
        ("ليكن احمد و اسعد", ("P042", 1, 13)),
        ("ليكن احمد و اسعد\nاطبع 1", ("P042", 1, 13)),
        ("ليكن أ و ب 5", ("P042", 1, 12)),
        ("ليكن أ و ب == 0", ("P003", 1, 12)),
        ("ليكن أ و ب = 1، 2", ("P043", 1, 15)),
        ("أ و ب = 1، 2", ("P043", 1, 10)),
        ("ليكن ب = 0\nليكن أ = 1 و ب = 2", ("P044", 2, 14)),
        ("ليكن أ = 1 و أ = 2", ("P044", 1, 14)),
        ("ليكن أ و أ = 0", ("P044", 1, 10)),
        ("ليكن أ و ب = 0 و أ = 1", ("P044", 1, 18)),
        ("لكل ي من 1 إلى 2\n    ليكن أ = 1 و ي = 2", ("P044", 2, 18)),
        ("ليكن ع = 1\nعرّف د\n    ليكن أ = 1 و ع = 2\n    أرجع أ", ("P044", 3, 18)),
    ] {
        assert_eq!(first_error(src), Some(want), "{src}");
    }
    // still errors, as before
    for src in ["ثابت أ و ب = 0", "ليكن أ = ب = 0", "أ = 1 و ب = 2", "أ و ب += 1", "ليكن أ و = 0", "ليكن أ و صح = 0"] {
        assert!(first_error(src).is_some(), "{src}");
    }
}

#[test]
fn the_logical_and_stays() {
    for src in [
        "ليكن ك = صح و خطأ",
        "ليكن ب = 1\nليكن ك = صح و ب == 2",
        "ليكن ب = 1\nليكن ك = (صح و ب = 2) إذا خطأ وإلا 3",
        "ليكن ب = 1\nليكن ك = 1 إذا صح و ب = 1 وإلا 2",
        "أ و ب == 0",
        "اطبع 1 و 2",
    ] {
        let got = first_error(src);
        assert!(got.map_or(true, |e| e.0 != "P044"), "{src}: {got:?}");
    }
    assert_eq!(first_error("ليكن ب = 1\nليكن ك = 1 إذا صح و ب = 1 وإلا 2"), None);
}

#[test]
fn the_help_of_a_missing_value() {
    let d = lang0::parser::parse("ليكن احمد و اسعد", FileId(0)).err().expect("rejected");
    assert_eq!(d[0].message, "ينقص «=» والقيمة بعد «ليكن احمد و اسعد».");
    assert_eq!(d[0].suggestion.as_deref(), Some("ليكن احمد و اسعد = 0"));
}

#[test]
fn a_near_name_is_a_warning_not_an_error() {
    let mut sm = SourceMap::new();
    let id = sm.add("م.nahj".to_string(), "ليكن العلامة = 1\nالعلامت = 2\n".to_string());
    let w = lang0::warnings(&sm, id);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!((w[0].code, w[0].suggestion.as_deref()), ("R004", Some("العلامة")));
    // another spelling of the same name is not a new variable: it is R011 (the first spelling wins)
    let mut sm = SourceMap::new();
    let id = sm.add("م.nahj".to_string(), "ليكن العلامة = 1\nالعلامه = 2\n".to_string());
    assert_eq!(lang0::warnings(&sm, id).iter().map(|d| d.code).collect::<Vec<_>>(), ["R011"]);
    for quiet in ["ليكن العلامة = 1\nليكن العلامت = 2\n", "س = 1\nص = 2\n", "ليكن العلامة = 1\nالعلامة = 2\n", "أ و ب = 1\n"] {
        let mut sm = SourceMap::new();
        let id = sm.add("م.nahj".to_string(), quiet.to_string());
        assert_eq!(lang0::warnings(&sm, id).len(), 0, "{quiet}");
    }
}

#[cfg(feature = "fmt")]
#[test]
fn the_formatter_keeps_the_forms() {
    use lang0::fmt::{format_source, format_with, Style};
    for src in [
        "ليكن أ = 1 و ب = 2\n",
        "ليكن أ و ب = 0\n",
        "ليكن أ و ب = 0 و ج = 1\n",
        "أ و ب = 50\n",
        "ليكن أ = 1 و ب = أ == 1 و صح\n",
    ] {
        assert_eq!(format_source(src).unwrap(), src);
        for style in [Style::Short, Style::Prose] {
            let styled = format_with(src, style).unwrap();
            assert_eq!(format_with(&styled, Style::Keep).unwrap(), styled, "{src}");
        }
    }
    let asked = format_with("ليكن أ = اسأل \"؟\" و ب = اسأل \"؟\"\nس و ص = اسأل \"؟\"\n", Style::Prose).unwrap();
    assert!(asked.contains("و ب = ") && asked.contains("و ص = "), "{asked}");
}
