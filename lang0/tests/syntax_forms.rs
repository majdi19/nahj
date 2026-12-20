//! The two forms of the language (short and prose): see `قرارات/صياغتين-مواصفة.md`. Every step of the experiment has its tests here.

use lang0::span::{ignoring_spans, FileId, SourceMap};
use lang0::Io;

/// What a program prints and the error codes, on the interpreter (`vm = false`) or the VM.
fn run(src: &str, vm: bool) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    let codes = match r {
        Ok(()) => vec![],
        Err(d) => d.iter().map(|x| x.code).collect(),
    };
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), codes)
}

/// Both engines agree; returns the common result.
fn both(src: &str) -> (String, Vec<&'static str>) {
    let a = run(src, false);
    let b = run(src, true);
    assert_eq!(a, b, "interpreter and VM differ on:\n{src}");
    a
}

fn out(src: &str) -> String {
    let (o, c) = both(src);
    assert!(c.is_empty(), "errors {c:?} on:\n{src}");
    o
}

fn codes(src: &str) -> Vec<&'static str> {
    both(src).1
}

fn same_ast(a: &str, b: &str) -> bool {
    let pa = lang0::parser::parse(a, FileId(0)).unwrap_or_else(|e| panic!("{a}: {:?}", e.iter().map(|d| d.code).collect::<Vec<_>>()));
    let pb = lang0::parser::parse(b, FileId(0)).unwrap_or_else(|e| panic!("{b}: {:?}", e.iter().map(|d| d.code).collect::<Vec<_>>()));
    ignoring_spans(|| pa == pb)
}

// ---------------------------------------------------------------- step 1: comparison symbols, `=` in conditions

#[test]
fn step1_unicode_comparison_signs() {
    assert_eq!(out("ليكن س = 5\nإذا س ≥ 5\n    اطبع 1\nإذا س ≤ 4\n    اطبع 2\nإذا س ≠ 4\n    اطبع 3\n"), "1\n3\n");
    assert!(same_ast("اطبع 5 ≥ 3\nاطبع 5 ≤ 3\nاطبع 5 ≠ 3\n", "اطبع 5 >= 3\nاطبع 5 <= 3\nاطبع 5 != 3\n"));
}

#[test]
fn step1_single_equals_in_conditions_is_equality() {
    assert_eq!(out("ليكن س = 3\nإذا س = 3\n    اطبع \"أ\"\nوإلا إذا س = 4\n    اطبع \"ب\"\n"), "أ\n");
    assert_eq!(out("ليكن س = 4\nإذا س = 3\n    اطبع \"أ\"\nوإلا إذا س = 4\n    اطبع \"ب\"\n"), "ب\n");
    assert_eq!(out("ليكن س = 0\nطالما س = 0\n    س = 1\nاطبع س\n"), "1\n");
    assert_eq!(out("ليكن س = 3\nليكن ص = 4\nإذا س = 3 و ص = 4\n    اطبع \"كلاهما\"\n"), "كلاهما\n");
    assert!(same_ast("إذا س = 3\n    اطبع 1\n", "إذا س == 3\n    اطبع 1\n"));
    assert!(same_ast("طالما س = 3\n    اطبع 1\n", "طالما س يساوي 3\n    اطبع 1\n"));
    assert!(same_ast("إذا س\n    اطبع 1\nوإلا إذا س = 3\n    اطبع 2\n", "إذا س\n    اطبع 1\nوإلا إذا س == 3\n    اطبع 2\n"));
}

#[test]
fn step1_other_positions_behave_as_before() {
    // assignment is still assignment, and `=` in any other position keeps its old errors
    assert_eq!(out("ليكن س = 1\nس = 2\nاطبع س\n"), "2\n");
    assert_eq!(codes("ليكن عمر == 18"), vec!["P003"]);
    assert_eq!(codes("لكل س في ق = 3\n    اطبع 1\n"), vec!["P003"]);
    assert_eq!(codes("اطبع 1 = 2\n"), vec!["P001"]);
    assert_eq!(codes("ليكن س = 1\nاطبع (س = 2)\n"), vec!["P001"]);
    assert_eq!(codes("ليكن ق = قائمة 1 و 2\nكرر 2 مرات\n    ق = 5\n    اطبع ق = 1\n"), vec!["P001"]);
    // the interpolation inside a condition's text is not a condition
    assert_eq!(codes("إذا صح\n    اطبع \"{١ = ١}\"\n"), vec!["P001"]);
    // a condition that is only a chained `=` is still an error
    assert_eq!(codes("إذا س = 3 = 4\n    اطبع 1\n"), vec!["P010"]);
}

// ---------------------------------------------------------------- step 2: += -= *= /=

#[test]
fn step2_compound_assignment_is_the_written_out_assignment() {
    for (short, long) in [
        ("س += 1", "س = س + 1"),
        ("س -= 1", "س = س - 1"),
        ("س *= 2", "س = س * 2"),
        ("س /= 2", "س = س / 2"),
        ("س -= 1 + 2", "س = س - (1 + 2)"),
        ("س *= 2 + 3", "س = س * (2 + 3)"),
        ("س += طول ق", "س = س + طول ق"),
        ("علامة الطالب += 5", "علامة الطالب = علامة الطالب + 5"),
        ("علامة الطالب /= 2", "علامة الطالب = علامة الطالب / 2"),
    ] {
        assert!(same_ast(&format!("{short}\n"), &format!("{long}\n")), "{short}");
    }
}

#[test]
fn step2_compound_assignment_runs_like_the_long_form() {
    let pre = "نوع طالب له اسم و علامة\nليكن الطالب = طالب له اسم \"سامي\" و علامة 70\nليكن س = 10\n";
    for (short, long) in [
        ("س += 5\nاطبع س\n", "س = س + 5\nاطبع س\n"),
        ("س -= 3\nاطبع س\n", "س = س - 3\nاطبع س\n"),
        ("س *= 2 + 1\nاطبع س\n", "س = س * (2 + 1)\nاطبع س\n"),
        ("س /= 4\nاطبع س\n", "س = س / 4\nاطبع س\n"),
        ("علامة الطالب += 5\nاطبع علامة الطالب\n", "علامة الطالب = علامة الطالب + 5\nاطبع علامة الطالب\n"),
        ("علامة الطالب -= 20\nعلامة الطالب *= 2\nاطبع علامة الطالب\n", "علامة الطالب = علامة الطالب - 20\nعلامة الطالب = علامة الطالب * 2\nاطبع علامة الطالب\n"),
        ("كرر 3 مرات\n    س += 1\nاطبع س\n", "كرر 3 مرات\n    س = س + 1\nاطبع س\n"),
    ] {
        assert_eq!(out(&format!("{pre}{short}")), out(&format!("{pre}{long}")), "{short}");
    }
    assert_eq!(out("ليكن س = 10\nس += 5\nاطبع س\n"), "15\n");
    // errors are the long form's errors
    assert_eq!(codes("ليكن س = 1\nس /= 0\n"), codes("ليكن س = 1\nس = س / 0\n"));
    assert_eq!(codes("ثابت س = 1\nس += 1\n"), codes("ثابت س = 1\nس = س + 1\n"));
    assert_eq!(codes("س += 1\n"), codes("س = س + 1\n"));
}

#[test]
fn step2_what_is_not_a_place_is_still_refused() {
    assert_eq!(codes("اطبع 1 += 2\n"), vec!["P020"]);
    assert_eq!(codes("5 += 2\n"), vec!["P009"]);
    assert_eq!(codes("اطبع س += 1\n"), vec!["P020"]);
}

// ---------------------------------------------------------------- step 3: factorial `!`

#[test]
fn step3_factorial_values() {
    assert_eq!(out("اطبع 5!\nاطبع 0!\nاطبع 1!\nاطبع 10!\n"), "120\n1\n1\n3628800\n");
    assert_eq!(out("ليكن ن = 6\nاطبع ن!\nاطبع (ن - 1)!\nاطبع ن! + 1\nاطبع 2 * 3!\nاطبع 3!!\n"), "720\n120\n721\n12\n720\n");
    assert_eq!(out("اطبع 25!\n"), "15511210043330985984000000\n");
    // postfix binds to the atom before it: the argument of an application, a power
    assert_eq!(out("اطبع مطلق 3!\n"), "6\n");
    assert_eq!(out("اطبع 2 ^ 3!\n"), "64\n");
}

#[test]
fn step3_not_equal_is_still_not_equal() {
    // `!=` is always "not equal": `5!=120` is `5 != 120`
    assert!(same_ast("اطبع 5!=120\n", "اطبع 5 != 120\n"));
    assert_eq!(out("اطبع 5!=120\n"), "صح\n");
    // the factorial compared with 120, three unambiguous ways
    assert_eq!(out("اطبع 5! == 120\nاطبع 5!==120\nاطبع (5!)==120\nاطبع 5! != 120\nاطبع 5!!=120\n"), "صح\nصح\nصح\nخطأ\nخطأ\n");
    assert!(same_ast("إذا 5! = 120\n    اطبع 1\n", "إذا 5! == 120\n    اطبع 1\n"));
    assert_eq!(out("إذا 5! = 120\n    اطبع \"ok\"\n"), "ok\n");
    assert_eq!(out("ليكن ن = 5\nاطبع ن != 4\nاطبع ن!=4\n"), "صح\nصح\n");
}

#[test]
fn step3_same_errors_as_the_library_function() {
    let lib = |arg: &str| both(&format!("استخدم رياضيات\nاطبع مضروب {arg}\n"));
    let bang = |arg: &str| both(&format!("اطبع ({arg})!\n"));
    for arg in ["(0 - 1)", "2.5", "\"س\"", "صح"] {
        let (lo, lc) = lib(arg);
        let (bo, bc) = bang(arg);
        assert_eq!(lc, bc, "{arg}");
        assert_eq!(lo, bo, "{arg}");
    }
    let msg = |src: &str| {
        let mut sm = SourceMap::new();
        let id = sm.add("p.nahj", src.to_string());
        let mut inp: &[u8] = b"";
        let mut out: Vec<u8> = vec![];
        lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }).unwrap_err()[0].message.clone()
    };
    assert_eq!(msg("اطبع (0 - 1)!\n"), msg("استخدم رياضيات\nاطبع مضروب (0 - 1)\n"));
    assert_eq!(msg("اطبع 2.5!\n"), msg("استخدم رياضيات\nاطبع مضروب 2.5\n"));
    // the same limit
    assert_eq!(codes("اطبع 100000000!\n"), codes("استخدم رياضيات\nاطبع مضروب 100000000\n"));
    assert_eq!(codes("اطبع 100000000!\n"), vec!["X004"]);
}

#[test]
fn step3_a_user_name_does_not_change_the_bang() {
    assert_eq!(out("ليكن مضروب = 7\nاطبع 4!\nاطبع مضروب\n"), "24\n7\n");
    assert_eq!(out("عرّف مضروب س\n    أرجع 0\nاطبع 4!\nاطبع مضروب 4\n"), "24\n0\n");
}

#[test]
fn step3_a_lone_bang_is_still_an_error() {
    assert_eq!(codes("اطبع !5\n"), vec!["L012"]);
    assert_eq!(codes("اطبع 5 !\n"), vec!["L012"]);
    assert_eq!(codes("اطبع \"س\" !\n"), vec!["L012"]);
}

#[cfg(feature = "codegen-python")]
#[test]
fn step3_python_output_runs_like_nahj() {
    use lang0::codegen::python::{transpile_source, Options};
    let py = ["python", "python3", "py"].into_iter().find(|c| std::process::Command::new(c).arg("--version").output().map_or(false, |o| o.status.success()));
    let Some(py) = py else { return };
    for src in ["اطبع 5!\nاطبع (3 + 2)! + 1\nليكن ن = 4\nاطبع ن!\nاطبع 5!=120\n", "ليكن مضروب = 2\nاطبع 6!\nاطبع مضروب\n"] {
        let code = transpile_source(src, FileId(0), Options::default()).unwrap_or_else(|e| panic!("{:?}", e.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>()));
        let o = std::process::Command::new(py).arg("-I").arg("-X").arg("utf8").arg("-c").arg(&code).env("PYTHONIOENCODING", "utf-8").output().unwrap();
        assert!(o.status.success(), "{}\n{code}", String::from_utf8_lossy(&o.stderr));
        let got = String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n");
        // Python prints True/False the Nahj way through the prelude; compare with Nahj
        assert_eq!(got, out(src), "{src}\n{code}");
    }
}

#[cfg(feature = "codegen-arduino")]
#[test]
fn step3_arduino_refuses_the_factorial_clearly() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    let r = lang0::codegen::arduino::transpile_source("ليكن ن = 4\nاطبع ن!\n", FileId(0), board);
    let d = r.expect_err("the factorial has no Arduino meaning here");
    assert!(d.iter().all(|x| x.code.starts_with('A') || x.code.starts_with('T')), "{:?}", d.iter().map(|x| x.code).collect::<Vec<_>>());
    assert!(d.iter().all(|x| x.help.is_some() || !x.message.is_empty()));
}

#[cfg(feature = "verify")]
#[test]
fn step3_the_verifier_refuses_the_factorial_clearly() {
    let src = "عرّف ف ن\n    يشترط ن >= 0\n    يضمن النتيجة >= 1\n    أرجع ن!\n";
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let prog = lang0::parser::parse(src, id).unwrap();
    let g = lang0::verify::generate(&prog, &sm);
    assert_eq!(g.funcs.len(), 1);
    // refused with a reason, never proved by treating `!` as something else
    assert!(g.funcs[0].unsupported.is_some(), "the factorial must be reported as not provable");
}

// ---------------------------------------------------------------- step 4: the prose words

fn run_in(src: &str, input: &str) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp = input.as_bytes();
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), match r { Ok(()) => vec![], Err(d) => d.iter().map(|x| x.code).collect() })
}

#[test]
fn step4_prose_words_are_the_same_program() {
    assert!(same_ast("اجعل س = 5\nاكتب س\n", "ليكن س = 5\nاطبع س\n"));
    assert!(same_ast("اجعل ع جواب \"كم؟\"\n", "ليكن ع = اسأل \"كم؟\"\n"));
    assert!(same_ast("اجعل ع = جواب \"كم؟\"\n", "ليكن ع = اسأل \"كم؟\"\n"));
    assert!(same_ast("متى كان س > 1\n    اطبع 1\nوإلا متى كان س > 0\n    اطبع 2\nوإلا\n    اطبع 3\n", "إذا س > 1\n    اطبع 1\nوإلا إذا س > 0\n    اطبع 2\nوإلا\n    اطبع 3\n"));
    assert!(same_ast("اكتب 1 و 2\n", "اطبع 1 و 2\n"));
}

#[test]
fn step4_prose_program_runs() {
    let src = "اجعل العمر جواب \"كم عمرك؟ \"\nمتى كان العمر >= 18\n    اكتب \"كبير\"\nوإلا\n    اكتب \"صغير\"\n";
    assert_eq!(run_in(src, "20\n"), ("كم عمرك؟ كبير\n".to_string(), vec![]));
    assert_eq!(run_in(src, "7\n"), ("كم عمرك؟ صغير\n".to_string(), vec![]));
    // without the `=` only the prose word may leave it out
    assert_eq!(codes("ليكن س 5\n"), vec!["P001"]);
    assert_eq!(codes("اجعل س\n"), vec!["P001"]);
}

#[test]
fn step4_say_keeps_printing_and_the_old_words_are_unchanged() {
    assert_eq!(out("اطبع \"أ\"\nاطبع \"ب\"\n"), "أ\nب\n");
    assert_eq!(out("ليكن س = 1\nإذا س = 1\n    اطبع \"ج\"\n"), "ج\n");
}

#[test]
fn step4_names_that_are_prose_words_keep_working() {
    // `اكتب` the file function (it is also a word of the prose form): the program with a use that is not clear stays as before
    let w = "\"nahw_syntax_forms_tmp.txt\"";
    assert_eq!(out(&format!("اكتب \"سطر\" في {w}\nاطبع (اقرأ {w})\n")).contains("سطر"), true);
    let _ = std::fs::remove_file("nahw_syntax_forms_tmp.txt");
    // a user's own `اكتب`, as a variable and as a function
    assert_eq!(out("ليكن اكتب = 5\nاطبع اكتب\n"), "5\n");
    assert_eq!(out("عرّف اكتب س\n    أرجع س + 1\nاطبع اكتب 4\n"), "5\n");
    assert_eq!(out("ليكن اكتب = 5\nاكتب = 6\nاطبع اكتب\n"), "6\n");
    // `جواب`: a variable, a function, a field
    assert_eq!(out("ليكن جواب = 7\nاطبع جواب\n"), "7\n");
    assert_eq!(out("عرّف جواب س\n    أرجع س * 2\nاطبع جواب 4\n"), "8\n");
    assert_eq!(out("نوع س_ له جواب\nليكن ك = س_ له جواب 9\nاطبع جواب ك\n"), "9\n");
    // `متى` and `كان` alone are names; only the pair at the start of a line is the keyword
    assert_eq!(out("ليكن متى = 1\nليكن كان = 2\nاطبع متى + كان\n"), "3\n");
    assert_eq!(out("عرّف متى س\n    أرجع س\nليكن كان = 3\nاطبع (متى كان)\n"), "3\n");
}

#[test]
fn step4_the_clash_is_a_clear_message() {
    // `اجعل` and the pair `متى كان` at the start of a line are reserved now
    assert_eq!(codes("ليكن اجعل = 5\n"), vec!["P014"]);
    let (_, c) = run_in("عرّف متى س\n    أرجع س\nليكن كان = 3\nمتى كان\n", "");
    assert_eq!(c, vec!["P029"]);
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", "ليكن اجعل = 5\n".to_string());
    let d = lang0::parser::parse("ليكن اجعل = 5\n", id).err().unwrap();
    assert_eq!(d[0].code, "P014");
    assert!(d[0].message.contains("اجعل"), "{}", d[0].message);
}

// ---------------------------------------------------------------- round 2: the conditional expression

#[test]
fn cond_expression_values_and_laziness() {
    assert_eq!(out("ليكن ع = 20\nاطبع \"كبير\" إذا ع >= 18 وإلا \"صغير\"\n"), "كبير\n");
    assert_eq!(out("ليكن ع = 7\nليكن ر = \"أ\" إذا ع = 8 وإلا \"ب\"\nاطبع ر\n"), "ب\n");
    // only the chosen branch runs
    assert_eq!(out("اطبع 1 إذا صح وإلا 1 / 0\n"), "1\n");
    assert_eq!(out("اطبع 1 / 0 إذا غلط وإلا 2\n"), "2\n");
    assert_eq!(codes("اطبع 1 / 0 إذا صح وإلا 1\n"), vec!["X003"]);
    // right-associative nesting
    let grade = |s: i32| out(&format!("ليكن س = {s}\nاطبع \"ج\" إذا س > 5 وإلا \"ب\" إذا س > 2 وإلا \"أ\"\n"));
    assert_eq!((grade(9), grade(4), grade(1)), ("ج\n".into(), "ب\n".into(), "أ\n".into()));
    assert!(same_ast("اطبع 1 إذا س = 2 وإلا 3 إذا س = 4 وإلا 5\n", "اطبع 1 إذا س == 2 وإلا (3 إذا س == 4 وإلا 5)\n"));
    // in an assignment, a return, an argument, with `و` inside the condition
    assert_eq!(out("عرّف ف ن\n    أرجع ن إذا ن < 2 وإلا ن * ف (ن - 1)\nاطبع ف 5\n"), "120\n");
    assert_eq!(out("ليكن س = 3\nليكن ص = 4\nليكن ر = 1 إذا س = 3 و ص = 4 وإلا 0\nاطبع ر\n").lines().next(), Some("1"));
    assert_eq!(out("ليكن ن = 3\nاطبع مطلق (0 - 5 إذا ن = 3 وإلا 5)\n"), "5\n");
    // the statement `إذا` is not touched
    assert_eq!(out("إذا صح\n    اطبع \"ب\"\nوإلا\n    اطبع \"ج\"\n"), "ب\n");
}

#[test]
fn cond_expression_without_else_is_a_clear_error() {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", "ليكن س = 1\nاطبع 5 إذا س = 1\n".to_string());
    let d = lang0::parser::parse("ليكن س = 1\nاطبع 5 إذا س = 1\n", id).err().unwrap();
    assert_eq!(d[0].code, "P030");
    assert!(d[0].message.contains("وإلا"), "{}", d[0].message);
}

#[cfg(feature = "codegen-python")]
#[test]
fn cond_and_pipe_in_python() {
    use lang0::codegen::python::{transpile_source, Options};
    let py = ["python", "python3", "py"].into_iter().find(|c| std::process::Command::new(c).arg("--version").output().map_or(false, |o| o.status.success()));
    let Some(py) = py else { return };
    for src in [
        "ليكن ع = 20\nاطبع \"كبير\" إذا ع >= 18 وإلا \"صغير\"\nاطبع 1 إذا ع = 3 وإلا 2 إذا ع = 20 وإلا 3\n",
        "عرّف ضعف س\n    أرجع س * 2\n5 ثم ضعف ثم ضعف ثم اطبع\nاطبع (قائمة 3 و 1 و 2 ثم مرتبة ثم أول)\n",
    ] {
        let code = transpile_source(src, FileId(0), Options::default()).unwrap_or_else(|e| panic!("{:?}", e.iter().map(|d| (d.code, d.message.clone())).collect::<Vec<_>>()));
        let o = std::process::Command::new(py).arg("-I").arg("-X").arg("utf8").arg("-c").arg(&code).output().unwrap();
        assert!(o.status.success(), "{}\n{code}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n"), out(src), "{src}\n{code}");
    }
}

#[cfg(feature = "codegen-arduino")]
#[test]
fn cond_and_pipe_on_arduino_are_clear() {
    let board = lang0::codegen::arduino::board_by_name("uno").expect("a board");
    for src in ["ليكن ن = 4\nليكن ك = 1 إذا ن = 4 وإلا 2\n"] {
        // either it is generated or it is refused with a coded diagnostic, never a crash
        match lang0::codegen::arduino::transpile_source(src, FileId(0), board) {
            Ok(cpp) => assert!(!cpp.is_empty()),
            Err(d) => assert!(d.iter().all(|x| x.code.starts_with('A') || x.code.starts_with('T')), "{:?}", d.iter().map(|x| x.code).collect::<Vec<_>>()),
        }
    }
}

// ---------------------------------------------------------------- round 2: the pipe

#[test]
fn pipe_calls_and_precedence() {
    let pre = "عرّف ضعف س\n    أرجع س * 2\n";
    assert_eq!(out(&format!("{pre}5 ثم ضعف ثم ضعف ثم اطبع\n")), "20\n");
    assert_eq!(out(&format!("{pre}اطبع (1 + 2 ثم ضعف)\n")), "6\n");
    assert_eq!(out("اطبع (قائمة 3 و 1 و 2 ثم مرتبة ثم أول)\n"), out("اطبع (أول (مرتبة (قائمة 3 و 1 و 2)))\n"));
    assert!(same_ast("اطبع (\"مرحبا\" ثم يبدأ مع \"مر\")\n", "اطبع (يبدأ \"مرحبا\" مع \"مر\")\n"));
    assert!(same_ast("ليكن ب = 1 ثم ضعف ثم ضعف\n", "ليكن ب = ضعف (ضعف 1)\n"));
    assert_eq!(out("ليكن ق = قائمة 70 و 90 و 85 و 60\nاطبع (ق ثم التي لا تقل عن 80)\n"), out("ليكن ق = قائمة 70 و 90 و 85 و 60\nاطبع (ق التي لا تقل عن 80)\n"));
    assert_eq!(out(&format!("{pre}ليكن ق = قائمة 70 و 90 و 85\nاطبع (ق ثم التي لا تقل عن 80 ثم طول)\n")), "2\n");
    // the condition and the pipe: the pipe is the loosest
    assert_eq!(out(&format!("{pre}اطبع (1 إذا صح وإلا 2 ثم ضعف)\n")), "2\n");
}

#[test]
fn pipe_evaluates_once_and_in_order() {
    let src = "ليكن ن = 0\nعرّف أول_خطوة س\n    اطبع \"أ\"\n    أرجع س + 1\nعرّف ثاني_خطوة س\n    اطبع \"ب\"\n    أرجع س * 10\nاطبع (1 ثم أول_خطوة ثم ثاني_خطوة)\n";
    assert_eq!(out(src), "أ\nب\n20\n");
}

#[test]
fn pipe_continues_on_deeper_indented_lines() {
    let pre = "عرّف ضعف س\n    أرجع س * 2\n";
    let one = out(&format!("{pre}ليكن ق = 5 ثم ضعف ثم ضعف\nاطبع ق\n"));
    let many = out(&format!("{pre}ليكن ق = 5\n    ثم ضعف\n    ثم ضعف\nاطبع ق\n"));
    assert_eq!((one, many), ("20\n".to_string(), "20\n".to_string()));
    assert!(same_ast(&format!("{pre}ليكن ق = 5\n    ثم ضعف\n    ثم ضعف\nاطبع ق\n"), &format!("{pre}ليكن ق = 5 ثم ضعف ثم ضعف\nاطبع ق\n")));
    // inside a block too
    assert_eq!(out(&format!("{pre}كرر 2 مرات\n    5\n        ثم ضعف\n        ثم اطبع\n")), "10\n10\n");
}

#[test]
fn pipe_word_stays_a_name_elsewhere_and_errors_are_clear() {
    assert_eq!(out("ليكن ثم = 3\nاطبع ثم\nاطبع ثم + 1\n"), "3\n4\n");
    assert_eq!(out("عرّف ثم س\n    أرجع س + 1\nاطبع ثم 4\n"), "5\n");
    assert_eq!(codes("ليكن ق = 1\nق ثم أضف 5\n"), vec!["P031"]);
    // the error is at the failing step
    let src = "ليكن س = 5\nاطبع (3 ثم س)\n";
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut o: Vec<u8> = vec![];
    let d = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut o }).unwrap_err();
    let at = src.rfind("س").unwrap() as u32;
    assert!(d[0].span.start == at, "{:?} {}", d[0].span, d[0].message);
}

#[test]
fn the_soft_word_stays_a_name_when_an_import_could_own_it() {
    // `اكتب` is also the turtle's write (pylib/turtle.txt): with any Python library imported it is never read as the prose `اطبع`
    assert!(!same_ast("استخدم سلحفاة\nاكتب \"مرحبا\"\n", "استخدم سلحفاة\nاطبع \"مرحبا\"\n"));
    assert!(same_ast("استخدم رياضيات\nاكتب \"مرحبا\"\n", "استخدم رياضيات\nاطبع \"مرحبا\"\n"));
    assert!(same_ast("اكتب \"مرحبا\"\n", "اطبع \"مرحبا\"\n"));
}

// ---------------------------------------------------------------- additional syntax edge cases

#[test]
fn a_users_name_that_is_a_new_word_inside_a_text() {
    // the interpolation is parsed on its own: it must not read the user's `جواب` as the built-in
    assert_eq!(out("ليكن جواب = 5\nاطبع \"{جواب}\"\nاطبع جواب\n"), "5\n5\n");
    assert_eq!(out("عرّف جواب س\n    أرجع س\nاطبع \"{جواب 3}\"\n"), "3\n");
}

#[test]
fn a_users_name_that_is_a_new_word_in_the_session() {
    let mut s = lang0::repl::Session::new();
    let mut ev = |line: &str| {
        let mut inp: &[u8] = b"";
        let mut o: Vec<u8> = vec![];
        let r = s.eval_line(line, &mut Io { input: &mut inp, out: &mut o });
        assert!(r.diagnostics.is_empty(), "{line}: {:?}", r.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>());
        r.value_display
    };
    ev("ليكن جواب = 5\n");
    assert_eq!(ev("جواب\n"), Some("5".to_string()));
    assert_eq!(ev("جواب + 1\n"), Some("6".to_string()));
}

#[test]
fn a_users_then_turns_the_pipe_off() {
    // `ثم` was a free name: a program that gives it a meaning keeps its old reading, a block that starts with it too
    let pre = "عرّف ثم س\n    اطبع س + 1\nليكن ك = 4\n";
    assert_eq!(out(&format!("{pre}إذا صح\n    ثم ك\n")), "5\n");
    assert_eq!(out(&format!("{pre}كرر 2 مرات\n    ثم ك\n")), "5\n5\n");
    assert_eq!(out("ليكن ثم = 4\nليكن ك = 2\nإذا صح\n    اطبع ثم و ك\n"), "4 2\n");
    // the pipe still works with a constructor field list on the same line
    assert_eq!(out("نوع ن_ له أ\nعرّف تحويل س\n    أرجع أ س\nليكن ك = ن_ له أ 5\nاطبع (ك ثم تحويل)\n"), "5\n");
}

#[test]
fn a_comparison_after_the_pipe_asks_for_parentheses() {
    let pre = "عرّف ضعف س\n    أرجع س * 2\n";
    for cond in ["إذا 5 ثم ضعف == 10", "إذا 5 ثم ضعف = 10", "إذا 5 ثم ضعف أكبر من 3"] {
        assert_eq!(codes(&format!("{pre}{cond}\n    اطبع 1\n")), vec!["P031"], "{cond}");
    }
    assert_eq!(out(&format!("{pre}إذا (5 ثم ضعف) = 10\n    اطبع 1\n")), "1\n");
}

#[test]
fn only_a_question_may_drop_the_equals_sign() {
    // a two-word name by mistake must not become "the value is the second word"
    assert_eq!(codes("اجعل العمر الجديد = 5\n"), vec!["P001"]);
    assert_eq!(codes("اجعل س 5\n"), vec!["P001"]);
    let (o, c) = run_in("اجعل س اسأل \"؟\"\nاكتب س\n", "7\n");
    assert_eq!((o.as_str(), c), ("؟7\n", vec![]));
}

#[test]
fn long_prose_files_stay_fast() {
    // was quadratic: seconds for a few thousand lines of the prose form
    let mut src = String::from("اجعل س = 0\n");
    for _ in 0..8000 {
        src.push_str("متى كان س لا يقل عن 0 و س لا يساوي 5\n    س = س + 1\n");
    }
    src.push_str("اكتب س\n");
    let t = std::time::Instant::now();
    let p = lang0::parser::parse(&src, FileId(0));
    assert!(p.is_ok());
    #[cfg(feature = "fmt")]
    {
        let short = lang0::fmt::format_with(&src, lang0::fmt::Style::Short).unwrap();
        lang0::fmt::format_with(&short, lang0::fmt::Style::Prose).unwrap();
    }
    assert!(t.elapsed().as_secs() < 20, "{:?}", t.elapsed());
}

// ---------------------------------------------------------------- the conditional is its own node (not two closures)

#[test]
fn cond_reads_the_binding_the_line_around_it_reads() {
    // a name a function declares over a global of the same name, inside a block: the closure form read the outer value
    assert_eq!(out("ليكن ع = 3\nعرّف تجربة\n    إذا صح\n        ليكن ع = 994\n        اطبع 1 إذا غلط وإلا ع\n        اطبع ع إذا ع > 100 وإلا 0\nتجربة\nاطبع ع\n"), "994\n994\n3\n");
    // `ليكن` of a name an enclosing block of the same function declared assigns (قرارات/13-ليكن-داخل-كتلة-يسند.md): the conditional reads that one
    assert_eq!(out("عرّف ف س\n    ليكن ع = س\n    كرر 2 مرات\n        ليكن ع = ع + 1\n        اطبع ع إذا صح وإلا 0\n    أرجع ع إذا صح وإلا 0\nاطبع (ف 5)\n"), "6\n7\n7\n");
}

#[test]
fn try_inside_a_branch_returns_from_the_function() {
    let src = "عرّف ف س\n    ليكن ع = (حاول صحيح س) إذا صح وإلا 0\n    اطبع \"بعدها\"\n    أرجع نجاح ع\nاطبع ف \"x\"\n";
    let o = out(src);
    assert!(!o.contains("بعدها") && o.starts_with("فشل"), "{o}");
}

#[test]
fn cond_errors_and_deep_recursion() {
    assert_eq!(codes("اطبع 1 إذا 5 وإلا 2\n"), vec!["X018"]);
    assert_eq!(out("عرّف ف ن\n    أرجع 0 إذا ن = 0 وإلا 1 + ف (ن - 1)\nاطبع (ف 1500)\n"), "1500\n");
    assert!(same_ast("س += 1 إذا صح وإلا 2\n", "س = س + (1 إذا صح وإلا 2)\n"));
}

// ---------------------------------------------------------------- the prose words for the factorial and for the compound assignment

#[test]
fn prose_factorial_is_the_same_program() {
    for (a, b) in [("اطبع مضروب 5\n", "اطبع 5!\n"), ("ليكن ن = 4\nاطبع مضروب ن + 1\n", "ليكن ن = 4\nاطبع ن! + 1\n"), ("اطبع مضروب (3 + 1) == 24\n", "اطبع (3 + 1)! == 24\n"), ("اطبع \"{مضروب 4}\"\n", "اطبع \"{4!}\"\n")] {
        assert!(same_ast(a, b), "{a}");
        assert_eq!(out(a), out(b));
    }
    // a user's own `مضروب` keeps its meaning, and the library one is the same function
    assert_eq!(out("عرّف مضروب س\n    أرجع 0\nاطبع مضروب 4\n"), "0\n");
    assert_eq!(out("استخدم رياضيات\nاطبع مضروب 4\n"), "24\n");
    assert_eq!(codes("اطبع مضروب (-1)\n"), codes("اطبع (-1)!\n"));
}

#[test]
fn step_words_are_the_compound_assignment() {
    for (a, b) in [("زد ع 1", "ع += 1"), ("انقص ع 2", "ع -= 2"), ("اضرب ع 3", "ع *= 3"), ("اقسم ع ص", "ع /= ص"), ("زد ع \"أ\"", "ع += \"أ\"")] {
        assert!(same_ast(&format!("{a}\n"), &format!("{b}\n")), "{a}");
    }
    assert_eq!(out("ليكن ع = 5\nكرر 2 مرات\n    زد ع 1\nاطبع ع\n"), "7\n");
    // a user's own word, here the division of the error example
    assert_eq!(out("عرّف اقسم أ على ب\n    أرجع أ / ب\nاطبع اقسم 10 على 4\n"), "2.5\n");
    assert_eq!(out("عرّف زد س\n    أرجع س + 1\nاطبع زد 4\n"), "5\n");
}

#[cfg(feature = "fmt")]
#[test]
fn both_new_words_go_back_and_forth() {
    use lang0::fmt::{format_with, Style};
    let short = "ليكن ع = 5\nع += 1\nع -= 2\nاطبع ع!\nاطبع (ع - 1)! + 3\nإذا ع! > 3\n    ع *= 2  # تعليق\nاطبع ع\n";
    let prose = format_with(short, Style::Prose).unwrap();
    for line in ["زد ع 1", "انقص ع 2", "اكتب مضروب ع", "اكتب مضروب (ع - 1) + 3", "متى كان مضروب ع أكبر من 3", "    اضرب ع 2  # تعليق"] {
        assert!(prose.contains(line), "{line}\n{prose}");
    }
    assert_eq!(format_with(&prose, Style::Short).unwrap(), short);
    assert_eq!(format_with(&prose, Style::Prose).unwrap(), prose);
    assert!(same_ast(short, &prose));
    // a program that owns the words keeps the short signs
    let own = "عرّف مضروب س\n    أرجع س\nعرّف زد س\n    أرجع س\nليكن ع = 3\nع += 1\nاطبع ع!\n";
    let p = format_with(own, Style::Prose).unwrap();
    assert!(p.contains("ع = ع + 1") && p.contains("ع!"), "{p}");
}

#[test]
fn a_name_with_the_article_owns_the_new_words_too() {
    assert_eq!(out("ليكن المضروب = ن يعطي ن + 1\nاطبع مضروب 4\n"), "5\n");
    assert_eq!(out("عرّف الزد س\n    أرجع س\nاطبع زد 4\n"), "4\n");
}

#[test]
fn shadowed_names_are_read_by_every_new_form() {
    // the conditional, the pipe, `!`, the step words and a short function, all after a `ليكن` that shadows a global inside a function's block
    let src = "ليكن ع = 3
عرّف ضعف س
    أرجع س * 2
عرّف تجربة
    إذا صح
        ليكن ع = 4
        اطبع ع إذا ع = 4 وإلا 0
        اطبع (ع ثم ضعف)
        اطبع ع!
        زد ع 1
        اطبع مضروب ع
        ليكن ف = س يعطي س + ع
        اطبع ف 1
تجربة
اطبع ع
";
    assert_eq!(out(src), "4
8
24
120
6
3
");
}

// ---------------------------------------------------------------- the two clearer messages

/// The first diagnostic of a program: its code and help.
fn first_help(src: &str) -> (&'static str, String) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, true);
    let d = r.expect_err(src);
    (d[0].code, format!("{} {}", d[0].message, d[0].help.clone().unwrap_or_default()))
}

#[test]
fn a_pipe_after_say_asks_for_parentheses() {
    let fns = "عرّف ضاعف س\n    أرجع س * 2\n";
    for line in ["اطبع 7 ثم ضاعف\n", "اطبع \"أ\" و 7 ثم ضاعف ثم ضاعف\n"] {
        let (code, text) = first_help(&format!("{fns}{line}"));
        assert_eq!(code, "P031", "{line}");
        assert!(text.contains("أقواس"), "{text}");
    }
    assert_eq!(out(&format!("{fns}اطبع (7 ثم ضاعف)\n7 ثم ضاعف ثم اطبع\n")), "14\n14\n");
}

#[test]
fn a_step_word_taken_by_the_program_is_named() {
    let src = "عرّف زيادة زد\n    أرجع زد\nعرّف زد س\n    أرجع س\nليكن ع = 1\nزد ع 1\n";
    let (code, text) = first_help(src);
    assert_eq!(code, "X009");
    assert!(text.contains("ع += ...") && text.contains("«زد» اسم في برنامجك"), "{text}");
    // an ordinary X009 keeps its help
    let (code, text) = first_help("ليكن س = 5\nليكن ص = س 3\n");
    assert_eq!(code, "X009");
    assert!(text.contains("الأقواس"), "{text}");
    // a print line that joins two things without «و»: the line with it
    let (code, text) = first_help("ليكن س = 5\nاطبع س 3\n");
    assert_eq!(code, "X009");
    assert!(text.contains("اكتب «و» بين القيمتين"), "{text}");
}

#[test]
fn the_unknown_name_help_names_a_real_keyword() {
    for src in ["اطبع س\n", "س += 1\n"] {
        let (code, text) = first_help(src);
        assert_eq!(code, "X001", "{src}");
        assert!(text.contains("ليكن") && !text.contains("«متغير»"), "{text}");
    }
}

#[test]
fn brackets_stick_to_the_nearest_value() {
    assert!(same_ast("ليكن س = علامات الطالب[1]
", "ليكن س = علامات (الطالب[1])
"));
    assert!(same_ast("ليكن س = ف(ق)[1]
", "ليكن س = ف (ق[1])
"));
    assert!(same_ast("ليكن س = ق[1][2]
", "ليكن س = (ق[1])[2]
"));
    // after a blank it is a list
    assert!(same_ast("ليكن س = طول [1]
", "ليكن س = طول (قائمة 1)
"));
    assert!(!same_ast("ليكن س = طول [1]
", "ليكن س = طول[1]
"));
}
