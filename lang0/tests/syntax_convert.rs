//! Step 5: the two styles of the formatter (short and prose) print the same program. See `قرارات/صياغتين-مواصفة.md`.

#![cfg(feature = "fmt")]

use std::fs;
use std::path::{Path, PathBuf};

use lang0::fmt::{format_with, Style};
use lang0::span::{ignoring_spans, FileId, SourceMap};
use lang0::Io;

fn short(s: &str) -> String {
    format_with(s, Style::Short).unwrap_or_else(|e| panic!("short: {:?}\n{s}", e.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>()))
}
fn prose(s: &str) -> String {
    format_with(s, Style::Prose).unwrap_or_else(|e| panic!("prose: {:?}\n{s}", e.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>()))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().map_or(false, |x| x == "l0" || x == "nahj") {
            out.push(p);
        }
    }
}

fn ast_equal(a: &str, b: &str) -> bool {
    match (lang0::parser::parse(a, FileId(0)), lang0::parser::parse(b, FileId(0))) {
        (Ok(x), Ok(y)) => ignoring_spans(|| x == y),
        _ => false,
    }
}

fn run(src: &str, vm: bool) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), match r { Ok(()) => vec![], Err(d) => d.iter().map(|x| x.code).collect() })
}

/// Programs: every file of tests/ and tests/fixtures/playground, and the code of the guide pages.
fn programs() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = vec![];
    collect(&root.join("tests"), &mut files);
    files.sort();
    let mut v: Vec<(String, String)> = files.iter().filter_map(|f| Some((f.file_name()?.to_string_lossy().to_string(), fs::read_to_string(f).ok()?))).collect();
    // the guide: every ``` block (without a language, or nahj) of editor/guide-extra and lang0/docs
    for dir in [root.join("..").join("editor").join("guide-extra"), root.join("docs")] {
        let Ok(rd) = fs::read_dir(dir) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            let p = e.path();
            if p.extension().map_or(true, |x| x != "md") {
                continue;
            }
            let text = fs::read_to_string(&p).unwrap_or_default();
            let mut n = 0;
            for (i, part) in text.split("```").enumerate() {
                if i % 2 == 1 {
                    let (lang, body) = part.split_once('\n').unwrap_or(("", part));
                    if lang.trim().is_empty() || lang.trim() == "nahj" || lang.trim() == "نهج" {
                        n += 1;
                        v.push((format!("{}#{n}", p.file_name().unwrap().to_string_lossy()), body.to_string()));
                    }
                }
            }
        }
    }
    v
}

#[test]
fn both_styles_keep_the_program_on_every_program() {
    let mut parsed = 0;
    let (mut changed_short, mut changed_prose, mut refused) = (0, 0, vec![]);
    let mut failures = vec![];
    for (name, src) in programs() {
        if lang0::parser::parse(&src, FileId(0)).is_err() {
            continue;
        }
        parsed += 1;
        let (s, p) = match (lang0::fmt::format_with(&src, Style::Short), lang0::fmt::format_with(&src, Style::Prose)) {
            (Ok(s), Ok(p)) => (s, p),
            (a, b) => {
                refused.push(format!("{name}: short {:?} prose {:?}", a.err().map(|d| d[0].code), b.err().map(|d| d[0].code)));
                continue;
            }
        };
        let plain = lang0::fmt::format_source(&src).unwrap();
        changed_short += (s != plain) as usize;
        changed_prose += (p != plain) as usize;
        // (a) the same tree
        if !ast_equal(&src, &s) || !ast_equal(&src, &p) {
            failures.push(format!("{name}: the tree changed"));
            continue;
        }
        // (c) short -> prose -> short is stable; (d) idempotent
        if short(&prose(&s)) != s {
            failures.push(format!("{name}: short -> prose -> short is not stable"));
        }
        if short(&s) != s || prose(&p) != p {
            failures.push(format!("{name}: not idempotent"));
        }
        // (b) the same output on both engines
        for vm in [false, true] {
            let want = run(&src, vm);
            if run(&s, vm) != want || run(&p, vm) != want {
                failures.push(format!("{name}: the output changed (vm={vm})"));
            }
        }
    }
    eprintln!("{parsed} programs; {changed_short} differ from the plain format in short, {changed_prose} in prose; refused: {refused:?}");
    assert!(parsed > 250, "only {parsed} programs");
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
    assert!(refused.is_empty(), "refused: {refused:?}");
    assert!(changed_prose > 50, "the prose form changed only {changed_prose} programs");
}

#[test]
fn the_example_in_both_forms() {
    let src = "ليكن العمر = اسأل \"كم عمرك؟ \"\nإذا العمر >= 18 و العمر != 40\n    اطبع \"كبير\"\nوإلا إذا العمر == 0\n    اطبع \"جديد\"\nوإلا\n    اطبع \"صغير\"\nليكن ع = 0\nع += العمر * 2\n-- تعليق\n\nاطبع ع!\n";
    let p = prose(src);
    assert_eq!(
        p,
        "اجعل العمر جواب \"كم عمرك؟ \"\nمتى كان العمر لا يقل عن 18 و العمر لا يساوي 40\n    اكتب \"كبير\"\nوإلا متى كان العمر يساوي 0\n    اكتب \"جديد\"\nوإلا\n    اكتب \"صغير\"\nاجعل ع = 0\nع = ع + العمر * 2\n-- تعليق\n\nاكتب مضروب ع\n"
    );
    assert_eq!(short(&p), src);
    assert_eq!(short(src), src);
}

#[test]
fn the_single_equals_condition_is_written_double_in_short_and_in_words_in_prose() {
    assert_eq!(short("إذا س = 3\n    اطبع 1\n"), "إذا س == 3\n    اطبع 1\n");
    assert_eq!(prose("إذا س = 3\n    اطبع 1\n"), "متى كان س يساوي 3\n    اكتب 1\n");
    assert_eq!(short("إذا س ≥ 3 و س ≠ 4\n    اطبع 1\n"), "إذا س >= 3 و س != 4\n    اطبع 1\n");
    assert_eq!(short("إذا س لا تقل عن 3\n    اطبع 1\n"), "إذا س >= 3\n    اطبع 1\n");
}

#[test]
fn what_could_be_another_name_is_left_alone() {
    // the program's own `جواب` and `اسأل`, `اكتب` and compound assignment that must not move
    let own = "ليكن جواب = 5\nاطبع جواب\nليكن ق = اسأل \"س\"\n";
    assert!(prose(own).contains("اسأل"));
    assert!(!prose(own).contains("اجعل ق جواب"));
    let writes = "اكتب \"نص\" في \"ملف.txt\"
اطبع 1
";
    assert!(prose(writes).starts_with("اكتب \"نص\" في"), "the file function stays as written: {}", prose(writes));
    assert!(ast_equal(writes, &prose(writes)));
    // a use that is not clear anywhere (`اكتب` as a value) and the soft word stays `اطبع`
    let value = "ليكن ك = اكتب \"نص\" في \"ملف.txt\"
اطبع 1
";
    assert_eq!(prose(value), "اجعل ك = اكتب \"نص\" في \"ملف.txt\"
اطبع 1
");
    // `وإلا إذا` and the soft word together
    assert_eq!(prose("إذا صح\n    اطبع 1\nوإلا إذا غلط\n    اطبع 2\n"), "متى كان صح\n    اكتب 1\nوإلا متى كان خطأ\n    اكتب 2\n");
}

#[test]
fn comments_and_blank_lines_stay() {
    let src = "-- رأس\nإذا س > 1  -- شرط\n    س += 2\n\n\n    اطبع س\n";
    assert_eq!(prose(src), "-- رأس\nمتى كان س أكبر من 1  -- شرط\n    زد س 2\n\n    اكتب س\n");
    assert_eq!(short(&prose(src)), "-- رأس\nإذا س > 1  -- شرط\n    س += 2\n\n    اطبع س\n");
}

#[test]
fn a_program_with_a_syntax_error_is_refused_not_touched() {
    assert!(format_with("إذا\n", Style::Prose).is_err());
    assert!(format_with("إذا\n", Style::Short).is_err());
}

#[test]
fn the_conditional_expression_and_the_pipe_in_both_styles() {
    let src = "ليكن ع = 20\nاطبع \"كبير\" إذا ع = 20 وإلا \"صغير\"\nإذا ع >= 18\n    اطبع (5 ثم مطلق)\n";
    let p = prose(src);
    assert_eq!(p, "اجعل ع = 20\nاكتب \"كبير\" إذا ع يساوي 20 وإلا \"صغير\"\nمتى كان ع لا يقل عن 18\n    اكتب (5 ثم مطلق)\n");
    assert!(ast_equal(src, &p));
    assert_eq!(short(&p), "ليكن ع = 20\nاطبع \"كبير\" إذا ع == 20 وإلا \"صغير\"\nإذا ع >= 18\n    اطبع (5 ثم مطلق)\n");
    // continuation lines of a pipe keep their shape
    let pipe = "ليكن ق = قائمة 3 و 1\nليكن ك = ق\n    ثم مرتبة\n    ثم أول\n";
    assert_eq!(short(pipe), pipe);
    assert_eq!(short(&prose(pipe)), pipe);
}

#[test]
fn glued_comparison_signs_get_blanks_in_prose() {
    assert_eq!(prose("اطبع ع!=0\n"), "اكتب ع لا يساوي 0\n");
    assert_eq!(prose("اطبع (ع<=3)\n"), "اكتب (ع لا يزيد عن 3)\n");
    assert_eq!(short(&prose("اطبع (ع<=3)\nاطبع ع≥٣\n")), "اطبع (ع <= 3)\nاطبع ع >= ٣\n");
}
