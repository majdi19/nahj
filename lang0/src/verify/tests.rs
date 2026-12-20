//! Tests for verification. The VC-generation tests need no Z3; the proof tests are skipped (with a
//! message) when no Z3 is found (env `NAHJ_Z3`, or a `.z3-venv` up the directory tree).

use std::path::PathBuf;

use super::gen::VcKind;
use super::*;
use crate::ast::StmtKind;
use crate::span::SourceMap;

fn load(src: &str) -> (Program, SourceMap) {
    let mut sm = SourceMap::new();
    let id = sm.add("test.l0", src);
    let prog = crate::parser::parse(src, id).unwrap_or_else(|d| panic!("parse failed: {d:?}"));
    (prog, sm)
}

fn gen_of(src: &str) -> Generated {
    let (prog, sm) = load(src);
    generate(&prog, &sm)
}

fn kinds(f: &FnVcs) -> Vec<VcKind> {
    f.vcs.iter().map(|v| v.kind).collect()
}

fn z3() -> Option<PathBuf> {
    let p = z3::find();
    if p.is_none() {
        eprintln!("تخطّي: Z3 غير موجود (حط NAHJ_Z3 أو أنشئ .z3-venv)");
    }
    p
}

fn prove(src: &str, z3: &Path) -> Report {
    let (prog, sm) = load(src);
    verify_program(&prog, &sm, z3)
}

fn example(name: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/playground");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

// ----- parsing ---------------------------------------------------------------

#[test]
fn clauses_are_stored_in_the_ast() {
    let (prog, _) = load(
        "عرّف ف ن\n    يشترط ن أكبر من 0\n    يشترط ن أصغر من 9\n    يضمن النتيجة يساوي 1\n    ليكن س = 0\n    طالما س أصغر من ن\n        ثابت الحلقة س لا يزيد عن ن\n        ينقص ن - س\n        س = س + 1\n    أرجع 1\n",
    );
    let StmtKind::Fn(d) = &prog.stmts[0].kind else { panic!() };
    assert_eq!(d.requires.len(), 2);
    assert_eq!(d.ensures.len(), 1);
    assert_eq!(d.body.len(), 3);
    let StmtKind::While { spec, body, .. } = &d.body[1].kind else { panic!() };
    assert_eq!(spec.invariants.len(), 1);
    assert!(spec.decreases.is_some());
    assert_eq!(body.len(), 1);
}

#[test]
fn clause_words_stay_ordinary_names_elsewhere() {
    // `ينقص` as a variable and `ثابت الحلقة = ...` as a constant still work
    let (prog, _) = load("ينقص = 3\nثابت الحلقة = 4\nاطبع ينقص\n");
    assert_eq!(prog.stmts.len(), 3);
}

#[test]
fn misplaced_clause_is_p025() {
    let src = "عرّف ف ن\n    ليكن س = 1\n    يضمن النتيجة يساوي 1\n    أرجع س\n";
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src);
    let err = crate::parser::parse(src, id).unwrap_err();
    assert!(err.iter().any(|d| d.code == "P025"), "{err:?}");
    // a loop clause directly under a function header is misplaced too
    let src = "عرّف ف ن\n    ثابت الحلقة ن أكبر من 0\n    أرجع 1\n";
    let id = sm.add("t2.l0", src);
    assert!(crate::parser::parse(src, id).unwrap_err().iter().any(|d| d.code == "P025"));
}

// ----- runtime checks (bonus) ---------------------------------------------------

fn run(src: &str) -> Result<String, Vec<crate::diag::Diagnostic>> {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src);
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    crate::run_source(&mut sm, id, &mut crate::Io { input: &mut inp, out: &mut out })?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn runtime_precondition_x021_and_postcondition_x022() {
    let f = "عرّف نصف ن\n    يشترط ن لا يقل عن 0\n    يضمن النتيجة × 2 يساوي ن\n    أرجع ن // 2\n";
    assert_eq!(run(&format!("{f}اطبع نصف 10\n")).unwrap(), "5\n");
    let e = run(&format!("{f}اطبع نصف (0 - 4)\n")).unwrap_err();
    assert_eq!(e[0].code, "X021");
    let e = run(&format!("{f}اطبع نصف 7\n")).unwrap_err();
    assert_eq!(e[0].code, "X022");
    assert!(e[0].message.contains("النتيجة × 2 يساوي ن"));
}

// ----- VC generation (no Z3) ------------------------------------------------------

#[test]
fn smt_snapshot_of_a_straight_line_function() {
    let g = gen_of("عرّف مضاعف ن\n    يشترط ن لا يقل عن 0\n    يضمن النتيجة يساوي ن × 2\n    أرجع ن × 2\n");
    assert_eq!(g.funcs.len(), 1);
    assert_eq!(g.funcs[0].vcs.len(), 1);
    let expected = "(set-option :produce-models true)\n\
(declare-const v0 Int) ; ن\n\
(declare-const v1 Int) ; النتيجة\n\
(assert (>= v0 0))\n\
(assert (= v1 (* v0 2)))\n\
(assert (not (= v1 (* v0 2))))\n\
(check-sat)\n\
(get-value (v0 v1))\n";
    assert_eq!(g.funcs[0].vcs[0].smt(&g.decls), expected);
}

#[test]
fn if_branches_are_merged_with_ite() {
    let g = gen_of("عرّف ك أ مع ب\n    يضمن النتيجة لا تقل عن أ\n    ليكن م = ب\n    إذا أ أكبر من ب\n        م = أ\n    أرجع م\n");
    let smt = g.funcs[0].vcs[0].smt(&g.decls);
    assert!(smt.contains("(ite (> v0 v1)"), "{smt}");
    assert!(smt.contains("(or "), "{smt}");
}

#[test]
fn early_return_makes_one_postcondition_obligation_per_path() {
    let g = gen_of("عرّف ك أ مع ب\n    يضمن النتيجة لا تقل عن أ\n    إذا أ أكبر من ب\n        أرجع أ\n    أرجع ب\n");
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::Post, VcKind::Post]);
}

#[test]
fn loop_obligations() {
    let g = gen_of(&example("13-برهان-المجموع.l0"));
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::InvEntry, VcKind::InvKeep, VcKind::Post]);
    let g = gen_of(
        "عرّف ع ن\n    يشترط ن لا يقل عن 0\n    ليكن س = ن\n    طالما س أكبر من 0\n        ثابت الحلقة س لا يقل عن 0\n        ينقص س\n        س = س - 1\n    أرجع س\n",
    );
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::InvEntry, VcKind::MeasureNonNeg, VcKind::InvKeep, VcKind::MeasureDrop]);
    // the loop variable is havocked: the invariant is assumed on a fresh constant
    let keep = g.funcs[0].vcs[2].smt(&g.decls);
    assert!(keep.contains("(داخل الحلقة)"), "{keep}");
}

#[test]
fn division_needs_a_nonzero_divisor_and_uses_floor_semantics() {
    let g = gen_of("عرّف ق أ مع ب\n    يضمن النتيجة يساوي أ // ب\n    أرجع أ // ب\n");
    assert!(kinds(&g.funcs[0]).contains(&VcKind::DivZero));
    let post = g.funcs[0].vcs.iter().find(|v| v.kind == VcKind::Post).unwrap();
    let smt = post.smt(&g.decls);
    assert!(smt.contains("(div (- "), "floor division for negative divisors: {smt}");
    // a literal positive divisor needs neither the guard nor the case split
    let g = gen_of("عرّف ن أ\n    يضمن النتيجة يساوي أ // 2\n    أرجع أ // 2\n");
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::Post]);
    assert!(g.funcs[0].vcs[0].smt(&g.decls).contains("(div v0 2)"));
}

#[test]
fn calls_use_the_callee_contract() {
    let g = gen_of(&example("14-برهان-أكبر.l0"));
    let f = g.funcs.iter().find(|f| f.name == "أكبر_ثلاثة").unwrap();
    // two calls, no preconditions on أكبر_عددين: only the postcondition remains
    assert_eq!(kinds(f), vec![VcKind::Post]);
    let g2 = gen_of("عرّف موجب ن\n    يشترط ن أكبر من 0\n    أرجع ن\nعرّف ط ن\n    يضمن النتيجة أكبر من 0\n    أرجع موجب ن\n");
    let t = g2.funcs.iter().find(|f| f.name == "ط").unwrap();
    assert_eq!(kinds(t), vec![VcKind::CallPre, VcKind::Post]);
}

#[test]
fn unsupported_features_are_reported_not_guessed() {
    let g = gen_of("عرّف ع ق\n    يضمن النتيجة يساوي 1\n    أرجع مجموع ق\n");
    let (_, msg) = g.funcs[0].unsupported.clone().expect("a list sum is not supported");
    assert!(msg.contains("مجموع"), "{msg}");
    assert!(g.funcs[0].vcs.is_empty());
    let g = gen_of("عرّف ع ن\n    يضمن النتيجة يساوي 1\n    ليكن س = 0\n    طالما س أصغر من ن\n        توقف\n    أرجع 1\n");
    assert!(g.funcs[0].unsupported.is_some());
}

#[test]
fn functions_without_clauses_are_skipped() {
    let g = gen_of("عرّف ف ن\n    أرجع ن\nعرّف م ن\n    يضمن النتيجة يساوي ن\n    أرجع ن\n");
    assert_eq!(g.funcs.len(), 1);
    assert_eq!(g.funcs[0].name, "م");
}

#[test]
fn report_is_arabic_even_without_a_solver_answer() {
    let (prog, sm) = load("عرّف ع ق\n    يضمن النتيجة يساوي 1\n    أرجع مجموع ق\n");
    let g = generate(&prog, &sm);
    let rep = Report {
        funcs: g
            .funcs
            .iter()
            .map(|f| FnResult { name: f.name.clone(), key: f.key.clone(), deps: vec![], dep_failed: None, span: f.span, ensures: f.ensures.clone(), conditional: false, vacuous: false, results: vec![], unsupported: f.unsupported.clone(), law: f.law.clone() })
            .collect(),
        examples: vec![],
        outside: false,
    };
    let text = render(&rep, &sm);
    assert!(text.starts_with("؟ تعذّر التحقق من الدالة «ع»"), "{text}");
}

#[test]
fn z3_output_parser() {
    assert_eq!(z3::parse_output("unsat\n(error \"x\")").unwrap(), z3::Answer::Unsat);
    let a = z3::parse_output("sat\n((v0 (- 3))\n (v1 true)\n (v2 12))").unwrap();
    assert_eq!(a, z3::Answer::Sat(vec![("v0".into(), "-3".into()), ("v1".into(), "صح".into()), ("v2".into(), "12".into())]));
    assert!(matches!(z3::parse_output("unknown\n").unwrap(), z3::Answer::Unknown(_)));
}

// ----- proofs with Z3 -------------------------------------------------------------------

#[test]
fn z3_proves_the_sum_and_max_examples() {
    let Some(z3) = z3() else { return };
    for name in ["13-برهان-المجموع.l0", "14-برهان-أكبر.l0"] {
        let (prog, sm) = load(&example(name));
        let rep = verify_program(&prog, &sm, &z3);
        assert!(rep.ok(), "{name}:\n{}", render(&rep, &sm));
        assert!(render(&rep, &sm).contains("✓ تحقق: الدالة"), "{name}");
    }
}

#[test]
fn z3_finds_counterexamples_for_the_wrong_example() {
    let Some(z3) = z3() else { return };
    let (prog, sm) = load(&example("15-برهان-خاطئ.l0"));
    let rep = verify_program(&prog, &sm, &z3);
    assert!(!rep.ok());
    let first_invalid = |name: &str| -> Vec<(String, String)> {
        let f = rep.funcs.iter().find(|f| f.name == name).unwrap();
        match f.results.iter().map(|r| &r.verdict).find(|v| matches!(v, Verdict::Invalid(_))) {
            Some(Verdict::Invalid(c)) => c.clone(),
            _ => panic!("{name}: no counterexample: {f:?}"),
        }
    };
    let cex = first_invalid("نصف");
    let n: i64 = cex.iter().find(|(k, _)| k == "ن").unwrap().1.parse().unwrap();
    assert_eq!(n.rem_euclid(2), 1, "the counterexample must be an odd number, got {n}");
    let cex = first_invalid("مطلق_ناقص");
    let n: i64 = cex.iter().find(|(k, _)| k == "ن").unwrap().1.parse().unwrap();
    assert!(n < 0, "got {n}");
    let text = render(&rep, &sm);
    assert!(text.contains("✗ الدالة نصف:") && text.contains("ينكسر الوعد «") && text.contains("عند: ن =") && text.contains("، النتيجة ="), "{text}");
}

#[test]
fn z3_floor_division_matches_the_interpreter() {
    let Some(z3) = z3() else { return };
    // 7 // -2 is -4 for the interpreter (floor): -4 × -2 = 8 >= 7. SMT's own `div` would give -3.
    let src = "عرّف ف أ مع ب\n    يشترط ب أصغر من 0\n    يضمن النتيجة × ب لا يقل عن أ\n    أرجع أ // ب\n\nعرّف م أ\n    يضمن النتيجة لا تقل عن 0\n    يضمن النتيجة أصغر من 3\n    أرجع أ % 3\n";
    let rep = prove(src, &z3);
    assert!(rep.ok(), "{}", render(&rep, &load(src).1));
    assert_eq!(run(&format!("{src}اطبع ف 7 مع (0 - 2)\nاطبع م (0 - 7)\n")).unwrap(), "-4\n2\n");
}

#[test]
fn z3_checks_loop_invariants_and_termination() {
    let Some(z3) = z3() else { return };
    let ok = "عرّف ع ن\n    يشترط ن لا يقل عن 0\n    يضمن النتيجة يساوي 0\n    ليكن س = ن\n    طالما س أكبر من 0\n        ثابت الحلقة س لا يقل عن 0\n        ينقص س\n        س = س - 1\n    أرجع س\n";
    assert!(prove(ok, &z3).ok());
    // wrong direction: the measure does not decrease
    let bad = ok.replace("س = س - 1", "س = س + 1");
    let rep = prove(&bad, &z3);
    assert!(rep.funcs[0].results.iter().any(|r| r.vc.kind == VcKind::MeasureDrop && matches!(r.verdict, Verdict::Invalid(_))));
    // `من 1 إلى 0` is simply empty (page 02): no obligation on the bounds, and the empty case is not contradictory. The sum
    // without a precondition is therefore refuted (at n = -2 the result is 0, not the formula), instead of being "proved".
    let src = "عرّف ج ن\n    يضمن النتيجة يساوي ن * (ن + 1) // 2\n    ليكن م = 0\n    لكل ي من 1 إلى ن\n        ثابت الحلقة م يساوي (ي - 1) * ي // 2\n        م = م + ي\n    أرجع م\n";
    let rep = prove(src, &z3);
    assert!(rep.funcs[0].results.iter().any(|r| r.vc.kind == VcKind::Post && matches!(r.verdict, Verdict::Invalid(_))), "{rep:?}");
    assert!(!rep.funcs[0].results.iter().any(|r| matches!(r.verdict, Verdict::Error(_))), "{rep:?}");
}

#[test]
fn z3_precondition_of_a_call_is_checked() {
    let Some(z3) = z3() else { return };
    let src = "عرّف موجب ن\n    يشترط ن أكبر من 0\n    يضمن النتيجة يساوي ن\n    أرجع ن\nعرّف سيئ م\n    يضمن النتيجة أكبر من 0\n    أرجع موجب م\nعرّف جيد م\n    يشترط م أكبر من 3\n    يضمن النتيجة أكبر من 0\n    أرجع موجب م\n";
    let rep = prove(src, &z3);
    let bad = rep.funcs.iter().find(|f| f.name == "سيئ").unwrap();
    assert!(bad.results.iter().any(|r| r.vc.kind == VcKind::CallPre && matches!(r.verdict, Verdict::Invalid(_))));
    assert!(rep.funcs.iter().find(|f| f.name == "جيد").unwrap().ok());
}

#[test]
fn a_global_integer_constant_is_used_by_value() {
    // `ثابت رسوم = 2` bound once and never assigned: the prover reads it as the number 2
    let g = gen_of("ثابت رسوم = 2\nعرّف ف ن\n    يشترط ن أكبر من رسوم\n    يضمن النتيجة أكبر من 0\n    أرجع ن - رسوم\n");
    assert!(g.funcs[0].unsupported.is_none(), "{:?}", g.funcs[0].unsupported);
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::Post]);
    // a negative literal too
    assert!(gen_of("ثابت حد = -3\nعرّف ف ن\n    يضمن النتيجة أكبر من حد\n    أرجع 0\n").funcs[0].unsupported.is_none());
}

#[test]
fn a_global_that_can_change_or_is_not_a_literal_stays_blocked() {
    for src in [
        "ليكن رسوم = 2\nعرّف ف ن\n    يضمن النتيجة يساوي ن - 2\n    أرجع ن - رسوم\n",                // mutable
        "ثابت رسوم = 2\nرسوم = 3\nعرّف ف ن\n    يضمن النتيجة يساوي ن - 2\n    أرجع ن - رسوم\n",      // assigned at the top level
        "ثابت رسوم = 2\nثابت رسوم = 3\nعرّف ف ن\n    يضمن النتيجة يساوي ن - 2\n    أرجع ن - رسوم\n", // bound twice
        "ثابت رسوم = 1 + 1\nعرّف ف ن\n    يضمن النتيجة يساوي ن - 2\n    أرجع ن - رسوم\n",            // not a literal
        "ثابت رسوم = 2\nعرّف رسوم\n    أرجع 3\nعرّف ف ن\n    يضمن النتيجة يساوي ن - 2\n    أرجع ن - رسوم\n", // also a function
    ] {
        let g = gen_of(src);
        let f = g.funcs.iter().find(|f| f.name == "ف").unwrap();
        assert!(f.unsupported.is_some(), "should stay blocked:\n{src}");
    }
}

#[test]
fn z3_proves_and_refutes_with_a_global_constant() {
    let Some(z3) = z3() else { return };
    let good = "ثابت رسوم = 2\nعرّف ف ن\n    يشترط ن أكبر من رسوم\n    يضمن النتيجة أكبر من 0\n    أرجع ن - رسوم\n";
    let rep = prove(good, &z3);
    assert!(rep.ok(), "{:?}", rep.funcs);
    let bad = "ثابت رسوم = 2\nعرّف ف ن\n    يشترط ن أكبر من 0\n    يضمن النتيجة أكبر من 0\n    أرجع ن - رسوم\n";
    assert!(!prove(bad, &z3).ok());
    // a local of the same name wins, like in the running program
    let local = "ثابت رسوم = 2\nعرّف ف ن\n    يضمن النتيجة يساوي ن\n    ليكن رسوم = 0\n    أرجع ن - رسوم\n";
    assert!(prove(local, &z3).ok());
}

// ----- `عدّل` functions ------------------------------------------------------------------

const ZID: &str = "عدّل زد س\n    س = س + 1\n";

#[test]
fn a_modify_function_is_verified_like_any_other() {
    // its in-out parameter is a variable; `يضمن` sees the entry values and `النتيجة`, like the running program
    let src = "عدّل اسحب رصيد مع مبلغ\n    يشترط مبلغ أكبر من 0\n    يضمن النتيجة لا تقل عن 0\n    إذا مبلغ أكبر من رصيد\n        أرجع 0\n    رصيد = رصيد - مبلغ\n    أرجع مبلغ\n";
    let g = gen_of(src);
    assert!(g.funcs[0].unsupported.is_none(), "{:?}", g.funcs[0].unsupported);
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::Post, VcKind::Post]);
}

#[test]
fn a_call_to_a_modify_function_writes_back_an_unknown_value() {
    let src = format!("{ZID}عرّف ف ن\n    يضمن النتيجة يساوي ن\n    ليكن س = ن\n    زد س\n    أرجع ن\n");
    let g = gen_of(&src);
    let f = g.funcs.iter().find(|f| f.name == "ف").unwrap();
    assert!(f.unsupported.is_none(), "{:?}", f.unsupported);
}

#[test]
fn modify_calls_the_prover_cannot_follow_stay_blocked() {
    for (src, why) in [
        (format!("{ZID}عرّف ف ن\n    يضمن النتيجة يساوي 1\n    زد 5\n    أرجع 1\n"), "the in-out argument is not a variable"),
        (format!("{ZID}ليكن ع = 0\nعرّف ف ن\n    يضمن النتيجة يساوي 1\n    زد ع\n    أرجع 1\n"), "the in-out argument is a global"),
        (
            "عدّل غيّر س\n    س = \"نص\"\nعرّف ف ن\n    يضمن النتيجة يساوي 1\n    ليكن ك = 0\n    غيّر ك\n    أرجع 1\n".to_string(),
            "the written-back value may be a text",
        ),
        (
            "عدّل غيّر س\n    ليكن س = 1.5\n    س = 2\nعرّف ف ن\n    يضمن النتيجة يساوي 1\n    ليكن ك = 0\n    غيّر ك\n    أرجع 1\n".to_string(),
            "the in-out parameter is shadowed",
        ),
        (
            // the result of a function whose local a modify call may turn into a text is not certain either
            "عدّل غيّر س\n    س = \"نص\"\nعرّف م\n    ليكن ك = 0\n    غيّر ك\n    أرجع ك\nعرّف ف ن\n    يضمن النتيجة يساوي 1\n    ليكن ر = م\n    أرجع 1\n".to_string(),
            "a callee's result passed through a modify call",
        ),
    ] {
        let g = gen_of(&src);
        let f = g.funcs.iter().find(|f| f.name == "ف").unwrap();
        assert!(f.unsupported.is_some(), "should stay blocked ({why}):\n{src}");
    }
}

#[test]
fn z3_proves_and_refutes_modify_functions() {
    let Some(z3) = z3() else { return };
    let body = "عدّل اسحب رصيد مع مبلغ\n    يشترط مبلغ أكبر من 0\n    يضمن النتيجة لا تقل عن 0\n";
    let good = format!("{body}    إذا مبلغ أكبر من رصيد\n        أرجع 0\n    رصيد = رصيد - مبلغ\n    أرجع رصيد\n");
    assert!(prove(&good, &z3).ok(), "{good}");
    let bad = format!("{body}    رصيد = رصيد - مبلغ\n    أرجع رصيد\n");
    let rep = prove(&bad, &z3);
    assert!(!rep.ok(), "{bad}");
    // the caller: the variable it passed keeps nothing but its sort, the others are untouched
    let keeps = format!("{ZID}عرّف ف ن\n    يضمن النتيجة يساوي ن\n    ليكن س = ن\n    زد س\n    أرجع ن\n");
    assert!(prove(&keeps, &z3).ok(), "{keeps}");
    let guesses = format!("{ZID}عرّف ف ن\n    يضمن النتيجة يساوي ن + 1\n    ليكن س = ن\n    زد س\n    أرجع س\n");
    assert!(!prove(&guesses, &z3).ok(), "the written-back value must not be guessed:\n{guesses}");
    // the callee's precondition is an obligation of the caller
    let pre = "عدّل اسحب رصيد مع مبلغ\n    يشترط مبلغ لا يزيد عن رصيد\n    رصيد = رصيد - مبلغ\n";
    let ok_call = format!("{pre}عرّف ف ن\n    يضمن النتيجة يساوي 1\n    يشترط ن أكبر من 5\n    ليكن س = ن\n    اسحب س مع 5\n    أرجع 1\n");
    assert!(prove(&ok_call, &z3).ok(), "{ok_call}");
    let bad_call = format!("{pre}عرّف ف ن\n    يضمن النتيجة يساوي 1\n    ليكن س = ن\n    اسحب س مع 5\n    أرجع 1\n");
    assert!(!prove(&bad_call, &z3).ok(), "{bad_call}");
    // a loop that calls a modify function changes the variable: after the loop it is not the value it had before
    let looped = format!("{ZID}عرّف ف ن\n    يضمن النتيجة يساوي 0\n    ليكن س = 0\n    ليكن ع = 0\n    طالما ع أصغر من 3\n        زد س\n        ع = ع + 1\n    أرجع س\n");
    assert!(!prove(&looped, &z3).ok(), "{looped}");
}

// ----- lists and texts: length and element reads ------------------------------------------------

#[test]
fn lengths_and_element_reads_are_modelled() {
    let g = gen_of("عرّف ط ق\n    يضمن النتيجة لا تقل عن 0\n    أرجع عدد ق\n");
    assert!(g.funcs[0].unsupported.is_none(), "{:?}", g.funcs[0].unsupported);
    let g = gen_of("عرّف أول ق\n    يشترط عدد ق أكبر من 0\n    يضمن النتيجة يساوي عنصر 1 من ق\n    أرجع عنصر 1 من ق\n");
    let f = &g.funcs[0];
    assert!(f.unsupported.is_none(), "{:?}", f.unsupported);
    // the read inside `يضمن` is checked too: out of range there is X005 when running
    assert_eq!(kinds(f), vec![VcKind::Index, VcKind::Index, VcKind::Post]);
}

#[test]
fn list_forms_the_prover_cannot_follow_stay_blocked() {
    for (src, why) in [
        ("عرّف ف ق\n    يضمن النتيجة يساوي عدد ق\n    إذا ق يساوي ق\n        أرجع عدد ق\n    أرجع عدد ق\n", "comparing whole collections"),
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    ليكن ن = عدد ق\n    أرجع ق + 1\n", "arithmetic on a collection"),
        ("عرّف ف ن\n    يضمن النتيجة يساوي 1\n    ليكن ق = قائمة 1 و 2.5\n    أرجع 1\n", "a written list with a decimal"),
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    ليكن ن = عدد ق\n    إذا ق يساوي \"أ\"\n        أرجع 1\n    أرجع 1\n", "comparing a collection with a text"),
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في \"مرحبا\"\n        قل س\n    أرجع 1\n", "a loop over a text"),
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        س = 2\n    أرجع 1\n", "assigning the loop element"),
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        أضف س إلى ق\n    أرجع 1\n", "changing the list"),
        ("عرّف هو ق\n    ليكن ن = عدد ق\n    أرجع ق\nعرّف ف ق\n    يضمن النتيجة يساوي 1\n    ليكن ن = عدد ق\n    ليكن م = هو ق\n    أرجع 1\n", "a function returning a list"),
    ] {
        let g = gen_of(src);
        let f = g.funcs.iter().find(|f| f.name == "ف").unwrap();
        assert!(f.unsupported.is_some(), "should stay blocked ({why}):\n{src}");
    }
}

#[test]
fn z3_proves_and_refutes_list_reads() {
    let Some(z3) = z3() else { return };
    let first = "عرّف أول ق\n    يشترط عدد ق أكبر من 0\n    يضمن النتيجة يساوي عنصر 1 من ق\n    أرجع عنصر 1 من ق\n";
    let rep = prove(first, &z3);
    assert!(rep.ok(), "{}", render_of(first, &rep));
    // without the precondition the read can fall outside: a counterexample with the empty list
    let unsafe_read = "عرّف أول ق\n    يضمن النتيجة يساوي عنصر 1 من ق\n    أرجع عنصر 1 من ق\n";
    let rep = prove(unsafe_read, &z3);
    assert!(!rep.ok());
    let text = render_of(unsafe_read, &rep);
    assert!(text.contains("خارج القائمة") && text.contains("ق = []"), "{text}");
    // the last one
    let last = "عرّف آخر_واحد ق\n    يشترط عدد ق أكبر من 1\n    يضمن النتيجة يساوي عنصر (عدد ق) من ق\n    أرجع عنصر عدد ق من ق\n";
    let rep = prove(last, &z3);
    assert!(rep.ok(), "{}", render_of(last, &rep));
    // a list may be passed where only the length is used
    let pass = "عرّف طوله ق\n    يضمن النتيجة يساوي عدد ق\n    أرجع عدد ق\nعرّف ف ق\n    يشترط عدد ق أكبر من 0\n    يضمن النتيجة أكبر من 0\n    ليكن أ = عنصر 1 من ق\n    أرجع طوله ق\n";
    let rep = prove(pass, &z3);
    assert!(rep.ok(), "{}", render_of(pass, &rep));
}

#[test]
fn z3_text_and_collection_lengths() {
    let Some(z3) = z3() else { return };
    // a written text counts grapheme clusters like the running program: a letter with a haraka is one
    let lit = "عرّف ف ن\n    يضمن النتيجة يساوي 5\n    أرجع عدد \"مَرحبا\"\n";
    let rep = prove(lit, &z3);
    assert!(rep.ok(), "{}", render_of(lit, &rep));
    let nonneg = "عرّف ط س\n    يضمن النتيجة لا تقل عن 0\n    أرجع طول س\n";
    assert!(prove(nonneg, &z3).ok());
    let pos = "عرّف ط س\n    يضمن النتيجة أكبر من 0\n    أرجع طول س\n";
    let rep = prove(pos, &z3);
    assert!(!rep.ok());
    let text = render_of(pos, &rep);
    assert!(text.contains("عدد س = 0"), "the counterexample shows the length:\n{text}");
}

// ----- lists, step 2: written lists, whole-list equality, `لكل` over a list ---------------------------------------

#[test]
fn written_lists_equality_and_list_loops_are_modelled() {
    for src in [
        "عرّف ف ن\n    يضمن النتيجة يساوي 4\n    ليكن ق = قائمة 3 و 4\n    أرجع عنصر 2 من ق\n",
        "عرّف ف ق\n    يشترط ق يساوي قائمة 1 و 2\n    يضمن النتيجة يساوي 3\n    أرجع (عنصر 1 من ق) + (عنصر 2 من ق)\n",
        "عرّف عد ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع لا تقل عن 0\n        ع = ع + 1\n    أرجع ع\n",
    ] {
        let g = gen_of(src);
        assert!(g.funcs[0].unsupported.is_none(), "{:?}\n{src}", g.funcs[0].unsupported);
    }
    // a loop: the invariant on entry, kept by a round, then the promise
    let g = gen_of("عرّف عد ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع لا تقل عن 0\n        ع = ع + 1\n    أرجع ع\n");
    assert_eq!(kinds(&g.funcs[0]), vec![VcKind::InvEntry, VcKind::InvKeep, VcKind::Post]);
}

#[test]
fn z3_proves_and_refutes_written_lists_and_equality() {
    let Some(z3) = z3() else { return };
    let read = "عرّف ف ن\n    يضمن النتيجة يساوي 4\n    ليكن ق = قائمة 3 و 4\n    أرجع عنصر 2 من ق\n";
    let rep = prove(read, &z3);
    assert!(rep.ok(), "{}", render_of(read, &rep));
    let past = "عرّف ف ن\n    يضمن النتيجة يساوي 4\n    ليكن ق = قائمة 3 و 4\n    أرجع عنصر 3 من ق\n";
    let rep = prove(past, &z3);
    assert!(!rep.ok());
    assert!(render_of(past, &rep).contains("خارج القائمة"), "{}", render_of(past, &rep));
    let empty = "عرّف ف ن\n    يضمن النتيجة يساوي 0\n    ليكن ق = قائمة فارغة\n    أرجع عدد ق\n";
    let rep = prove(empty, &z3);
    assert!(rep.ok(), "{}", render_of(empty, &rep));
    // equal lists have the same length and the same elements in order
    let eq = "عرّف ف ق\n    يشترط ق يساوي قائمة 1 و 2\n    يضمن النتيجة يساوي 3\n    أرجع (عنصر 1 من ق) + (عنصر 2 من ق)\n";
    let rep = prove(eq, &z3);
    assert!(rep.ok(), "{}", render_of(eq, &rep));
    let order = "عرّف ف ق\n    يشترط ق يساوي قائمة 1 و 2\n    يضمن النتيجة يساوي 2\n    أرجع عنصر 1 من ق\n";
    assert!(!prove(order, &z3).ok(), "{order}");
    // not equal: the counterexample is a list
    let ne = "عرّف ف ق\n    يضمن النتيجة يساوي 1\n    إذا ق لا يساوي قائمة 5\n        أرجع 2\n    أرجع 1\n";
    let rep = prove(ne, &z3);
    assert!(!rep.ok());
    let text = render_of(ne, &rep);
    assert!(text.contains("ق = ["), "{text}");
}

#[test]
fn z3_proves_and_refutes_list_loops() {
    let Some(z3) = z3() else { return };
    let count = "عرّف عد ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع لا تقل عن 0\n        ع = ع + 1\n    أرجع ع\n";
    let rep = prove(count, &z3);
    assert!(rep.ok(), "{}", render_of(count, &rep));
    // without the invariant nothing is known about ع after the loop
    let bare = "عرّف عد ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في ق\n        ع = ع + 1\n    أرجع ع\n";
    assert!(!prove(bare, &z3).ok());
    // the element can be negative: the invariant breaks, and the counterexample shows the element
    let sum = "عرّف جمع ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع لا تقل عن 0\n        ع = ع + س\n    أرجع ع\n";
    let rep = prove(sum, &z3);
    assert!(!rep.ok());
    let text = render_of(sum, &rep);
    assert!(text.contains("س = -"), "{text}");
    let abs = "عرّف جمع ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع لا تقل عن 0\n        ع = ع + مطلق س\n    أرجع ع\n";
    let rep = prove(abs, &z3);
    assert!(rep.ok(), "{}", render_of(abs, &rep));
    // inside a round the list is not empty, so its first element can be read
    let inside = "عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        ليكن أ = عنصر 1 من ق\n    أرجع 1\n";
    let rep = prove(inside, &z3);
    assert!(rep.ok(), "{}", render_of(inside, &rep));
    // over a written list the elements are known
    let lit = "عرّف ف ن\n    يضمن النتيجة لا تقل عن 0\n    ليكن ع = 0\n    لكل س في قائمة 1 و 2 و 3\n        ثابت الحلقة ع لا تقل عن 0\n        ع = ع + س\n    أرجع ع\n";
    let rep = prove(lit, &z3);
    assert!(rep.ok(), "{}", render_of(lit, &rep));
    // the element is visible in the body only: an invariant naming it is not something the prover can follow
    let g = gen_of("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        ثابت الحلقة س أكبر من 0\n        قل س\n    أرجع 1\n");
    assert!(g.funcs[0].unsupported.is_some());
}

// ----- lists, step 3: «المنجز», the rounds finished, in the loop lines of `لكل … في` ----------------------------------

const DONE_POS: &str = "عرّف عد_الموجبين ق\n    يضمن النتيجة لا تزيد عن عدد ق\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع لا تقل عن 0\n        ثابت الحلقة ع لا تزيد عن المنجز\n        إذا س أكبر من 0\n            ع = ع + 1\n    أرجع ع\n";
const DONE_ALL: &str = "عرّف كم_عنصر ق\n    يضمن النتيجة يساوي عدد ق\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع يساوي المنجز\n        ع = ع + 1\n    أرجع ع\n";
const DONE_LAST: &str = "عرّف آخر_مكان ق مع هدف\n    يضمن النتيجة لا تقل عن 0\n    يضمن النتيجة لا تزيد عن عدد ق\n    ليكن م = 0\n    ليكن مكان = 0\n    لكل س في ق\n        ثابت الحلقة م يساوي المنجز\n        ثابت الحلقة مكان لا تقل عن 0\n        ثابت الحلقة مكان لا تزيد عن م\n        م = م + 1\n        إذا س يساوي هدف\n            مكان = م\n    أرجع مكان\n";

#[test]
fn done_is_read_in_list_loop_lines() {
    for src in [DONE_POS, DONE_ALL, DONE_LAST] {
        let g = gen_of(src);
        assert!(g.funcs[0].unsupported.is_none(), "{:?}\n{src}", g.funcs[0].unsupported);
    }
}

#[test]
fn done_anywhere_else_stays_blocked() {
    for (src, why) in [
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        قل المنجز\n    أرجع 1\n", "in the body"),
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        قل س\n    أرجع المنجز\n", "after the loop"),
        ("عرّف ف ن\n    يضمن النتيجة يساوي 1\n    لكل س من 1 إلى ن\n        ثابت الحلقة المنجز لا تقل عن 0\n        قل س\n    أرجع 1\n", "under a range"),
        ("عرّف ف ق\n    يضمن المنجز يساوي 0\n    أرجع 1\n", "in يضمن"),
        // the loop lines never see the element, `ينقص` included (it is read before the element exists)
        ("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        ينقص س\n        قل س\n    أرجع 1\n", "the element in ينقص"),
    ] {
        let g = gen_of(src);
        let f = &g.funcs[0];
        assert!(f.unsupported.is_some(), "should stay blocked ({why}):\n{src}");
    }
    let g = gen_of("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        قل المنجز\n    أرجع 1\n");
    let (_, msg) = g.funcs[0].unsupported.clone().unwrap();
    assert!(msg.contains("ثابت الحلقة") && msg.contains("لكل"), "the message says where it belongs: {msg}");
}

#[test]
fn z3_proves_the_done_examples() {
    let Some(z3) = z3() else { return };
    for src in [DONE_POS, DONE_ALL, DONE_LAST] {
        let rep = prove(src, &z3);
        assert!(rep.ok(), "{}", render_of(src, &rep));
    }
    // a termination measure over the position
    let dec = "عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        ينقص عدد ق - المنجز\n        قل س\n    أرجع 1\n";
    let rep = prove(dec, &z3);
    assert!(rep.ok(), "{}", render_of(dec, &rep));
}

#[test]
fn z3_refutes_a_wrong_done_invariant_and_shows_the_position() {
    let Some(z3) = z3() else { return };
    // counting only the positive elements is not counting the rounds
    let src = "عرّف ف ق\n    يضمن النتيجة يساوي عدد ق\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع يساوي المنجز\n        إذا س أكبر من 0\n            ع = ع + 1\n    أرجع ع\n";
    let rep = prove(src, &z3);
    assert!(!rep.ok());
    let text = render_of(src, &rep);
    assert!(text.contains("المنجز قبل الدورة ="), "the broken round is told by the rounds before it:\n{text}");
}

#[test]
fn z3_a_program_name_done_wins() {
    let Some(z3) = z3() else { return };
    // a local `منجز` is the program's: the loop line means it, not the rounds finished
    let local = "عرّف ف ق\n    يضمن النتيجة يساوي 1\n    ليكن منجز = 5\n    لكل س في ق\n        ثابت الحلقة المنجز يساوي 5\n        قل س\n    أرجع 1\n";
    let rep = prove(local, &z3);
    assert!(rep.ok(), "{}", render_of(local, &rep));
    let not_rounds = "عرّف ف ق\n    يضمن النتيجة يساوي 1\n    ليكن منجز = 5\n    ليكن ع = 0\n    لكل س في ق\n        ثابت الحلقة ع يساوي المنجز\n        ع = ع + 1\n    أرجع 1\n";
    assert!(!prove(not_rounds, &z3).ok(), "{not_rounds}");
}

#[test]
fn z3_done_belongs_to_the_loop_of_its_line() {
    let Some(z3) = z3() else { return };
    let nested = "عرّف ف ق\n    يضمن النتيجة يساوي 1\n    ليكن ع = 0\n    لكل س في ق\n        ع = 0\n        لكل ص في ق\n            ثابت الحلقة ع يساوي المنجز\n            ع = ع + 1\n    أرجع 1\n";
    let rep = prove(nested, &z3);
    assert!(rep.ok(), "{}", render_of(nested, &rep));
}

#[test]
fn z3_a_guarded_read_needs_its_guard_above_it() {
    let Some(z3) = z3() else { return };
    let head = "عرّف آخر_مكان ق مع هدف\n    يضمن النتيجة لا تقل عن 0\n    ليكن م = 0\n    ليكن مكان = 0\n    لكل س في ق\n";
    let tail = "        م = م + 1\n        إذا س يساوي هدف\n            مكان = م\n    أرجع مكان\n";
    let bounds = "        ثابت الحلقة م يساوي المنجز\n        ثابت الحلقة مكان لا تقل عن 0\n        ثابت الحلقة مكان لا تزيد عن م\n";
    let read = "        ثابت الحلقة مكان يساوي 0 أو عنصر مكان من ق يساوي هدف\n";
    // the short-circuit `أو` skips the read when مكان is 0; the lines above keep مكان inside the list
    let good = format!("{head}{bounds}{read}{tail}");
    let rep = prove(&good, &z3);
    assert!(rep.ok(), "{}", render_of(&good, &rep));
    // the same read ABOVE its guards: at the head nothing keeps مكان inside the list yet
    let bad = format!("{head}{read}{bounds}{tail}");
    let rep = prove(&bad, &z3);
    assert!(!rep.ok());
    assert!(render_of(&bad, &rep).contains("خارج القائمة"), "{}", render_of(&bad, &rep));
}

// ----- a variable the loop body declares and changes itself -------------------------------------------------------

#[test]
fn z3_a_body_local_changed_in_the_loop_is_followed() {
    let Some(z3) = z3() else { return };
    // `ت` starts again every round: it needs no invariant and the loop is still proved
    let each = "عرّف ف ق\n    يضمن النتيجة لا تقل عن 0\n    ليكن مج = 0\n    لكل س في ق\n        ثابت الحلقة مج لا تقل عن 0\n        ليكن ت = س\n        إذا ت أصغر من 0\n            ت = 0 - ت\n        مج = مج + ت\n    أرجع مج\n";
    let rep = prove(each, &z3);
    assert!(rep.ok(), "{}", render_of(each, &rep));
    let range = "عرّف ف ن\n    يضمن النتيجة لا تقل عن 0\n    ليكن مج = 0\n    لكل ي من 1 إلى ن\n        ثابت الحلقة مج لا تقل عن 0\n        ليكن ت = ي\n        ت = ت * ت\n        مج = مج + ت\n    أرجع مج\n";
    let rep = prove(range, &z3);
    assert!(rep.ok(), "{}", render_of(range, &rep));
    // the round's value is not kept: an invariant cannot lean on it (ت is not visible at the head)
    let g = gen_of("عرّف ف ق\n    يضمن النتيجة يساوي 1\n    لكل س في ق\n        ثابت الحلقة ت يساوي 0\n        ليكن ت = 0\n        ت = 1\n    أرجع 1\n");
    assert!(g.funcs[0].unsupported.is_some());
}

fn render_of(src: &str, rep: &Report) -> String {
    let (_, sm) = load(src);
    render(rep, &sm)
}

// ----- laws (`قانون`) and examples (`مثال`) -----------------------------------------------------

const MID_BAD: &str = "عرّف معدل_بين أ مع ب\n    أرجع (أ + ب) // 2\n\nقانون معدل_بين على ط32\n    يشترط أ لا يزيد عن ب\n    يضمن النتيجة لا تقل عن أ\n    يضمن النتيجة لا تزيد عن ب\n";
const MID_GOOD: &str = "عرّف معدل_بين أ مع ب\n    أرجع أ + (ب - أ) // 2\n\nقانون معدل_بين على ط32\n    يشترط أ لا يزيد عن ب\n    يضمن النتيجة لا تقل عن أ\n    يضمن النتيجة لا تزيد عن ب\n";

fn parse_err(src: &str) -> Vec<crate::diag::Diagnostic> {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src);
    crate::parser::parse(src, id).err().expect("must not parse")
}

#[test]
fn a_law_is_stored_in_the_ast() {
    let (prog, _) = load(MID_BAD);
    let StmtKind::Law(l) = &prog.stmts[1].kind else { panic!() };
    assert_eq!(l.func.name, "معدل_بين");
    let w = l.width.expect("width");
    assert_eq!((w.bits, w.signed), (32, false));
    assert_eq!((l.requires.len(), l.ensures.len()), (1, 2));
    // a signed width, and a law with no width
    let (prog, _) = load("عرّف ف ن\n    أرجع ن\n\nقانون ف على ص8\n    يضمن النتيجة يساوي ن\n\nقانون ف\n    يضمن النتيجة يساوي ن\n");
    let StmtKind::Law(a) = &prog.stmts[1].kind else { panic!() };
    let StmtKind::Law(b) = &prog.stmts[2].kind else { panic!() };
    assert_eq!(a.width.map(|w| (w.bits, w.signed)), Some((8, true)));
    assert!(b.width.is_none());
}

#[test]
fn an_example_is_stored_and_the_words_stay_names_elsewhere() {
    let (prog, _) = load("عرّف ف ن\n    أرجع ن\n\nمثال ف 2 = 2\nمثال = 5\nاطبع مثال\nقانون = 3\n");
    assert!(matches!(prog.stmts[1].kind, StmtKind::Example(_)));
    assert!(matches!(prog.stmts[2].kind, StmtKind::Bind { .. } | StmtKind::Assign { .. }));
    assert!(matches!(prog.stmts[4].kind, StmtKind::Bind { .. } | StmtKind::Assign { .. }));
}

#[test]
fn a_malformed_law_is_p041() {
    let e = parse_err("قانون ف على ط33\n    يضمن النتيجة يساوي 1\n");
    assert!(e.iter().any(|d| d.code == "P041" && d.message.contains("ط33")), "{e:?}");
    let e = parse_err("قانون ف على ط32\n    يشترط ن أكبر من 0\n");
    assert!(e.iter().any(|d| d.code == "P041"), "{e:?}");
    let e = parse_err("قانون ف\n    اطبع 1\n");
    assert!(!e.is_empty());
}

#[test]
fn a_normal_run_ignores_laws_and_examples() {
    let src = format!("{MID_BAD}مثال معدل_بين 2 مع 4 = 100\nاطبع معدل_بين 2 مع 4\n");
    assert_eq!(run(&src).unwrap(), "3\n");
}

#[test]
fn a_law_with_a_width_is_encoded_in_bit_vectors() {
    let g = gen_of(MID_BAD);
    let f = g.funcs.iter().find(|f| f.law.is_some()).unwrap();
    assert!(f.unsupported.is_none(), "{:?}", f.unsupported);
    let smt = f.vcs[0].smt(&g.decls);
    assert!(smt.contains("(_ BitVec 32)") && smt.contains("bvadd") && smt.contains("bvudiv") && smt.contains("bvuge"), "{smt}");
    assert!(!smt.contains("Int"), "{smt}");
    // no loops, calls or out-of-range literals under a width
    let g = gen_of("عرّف ف ن\n    ليكن م = 0\n    طالما م أصغر من ن\n        م = م + 1\n    أرجع م\n\nقانون ف على ط8\n    يضمن النتيجة يساوي ن\n");
    assert!(g.funcs[0].unsupported.is_some());
    let g = gen_of("عرّف ف ن\n    أرجع ن + 300\n\nقانون ف على ط8\n    يضمن النتيجة أكبر من 0\n");
    assert!(g.funcs[0].unsupported.as_ref().unwrap().1.contains("300"));
    let g = gen_of("قانون غائبة على ط8\n    يضمن النتيجة أكبر من 0\n");
    assert!(g.funcs[0].unsupported.as_ref().unwrap().1.contains("غائبة"));
}

#[test]
fn bit_vector_values_are_read_back_as_numbers() {
    use super::gen::Bv;
    let u = Bv { bits: 32, signed: false };
    assert_eq!(u.decode("#xffffffff").as_deref(), Some("4294967295"));
    assert_eq!(u.decode("(_ bv7 32)").as_deref(), Some("7"));
    let i = Bv { bits: 8, signed: true };
    assert_eq!(i.decode("#x80").as_deref(), Some("-128"));
    assert_eq!(i.decode("#b01111111").as_deref(), Some("127"));
}

#[test]
fn z3_the_midpoint_bug_is_caught_with_its_counterexample() {
    let Some(z3) = z3() else { return };
    let rep = prove(MID_BAD, &z3);
    assert!(!rep.ok());
    let f = rep.funcs.iter().find(|f| f.law.is_some()).unwrap();
    let r = f.results.iter().find(|r| matches!(r.verdict, Verdict::Invalid(_))).expect("a counterexample");
    let Verdict::Invalid(cex) = &r.verdict else { unreachable!() };
    let get = |n: &str| -> u64 { cex.iter().find(|(k, _)| k == n).unwrap_or_else(|| panic!("{n} in {cex:?}")).1.parse().unwrap() };
    let (a, b) = (get("أ"), get("ب"));
    assert!(a <= b && a + b >= 1 << 32, "the sum must overflow: {a} + {b}");
    let text = render_of(MID_BAD, &rep);
    assert!(text.contains("✗ قانون معدل_بين على ط32: ينكسر الوعد «النتيجة ل"), "{text}");
    assert!(text.contains(&format!("أ = {a}")) && text.contains("قيمة «النتيجة» = "), "{text}");
    assert!(text.contains("السطر 6") || text.contains("السطر 7"), "{text}");
}

#[test]
fn z3_the_fixed_midpoint_is_proved_for_all_inputs() {
    let Some(z3) = z3() else { return };
    let rep = prove(MID_GOOD, &z3);
    assert!(rep.ok(), "{}", render_of(MID_GOOD, &rep));
    let text = render_of(MID_GOOD, &rep);
    assert!(text.contains("✓ قانون معدل_بين على ط32 مبرهن لكل المدخلات التي تحقق الشروط: «النتيجة لا تقل عن أ» و «النتيجة لا تزيد عن ب»"), "{text}");
    assert!(text.contains("قوانين مبرهنة: 1، قوانين بها مشكلات: 0"), "{text}");
}

#[test]
fn z3_a_law_without_a_width_is_about_unbounded_integers() {
    let Some(z3) = z3() else { return };
    // in unbounded integers the first version is as correct as the second: the bug is the width
    let bad = MID_BAD.replace(" على ط32", "");
    let rep = prove(&bad, &z3);
    assert!(rep.ok(), "{}", render_of(&bad, &rep));
    assert!(render_of(&bad, &rep).contains("✓ قانون معدل_بين مبرهن"));
    // and a false law shows its counterexample
    let wrong = "عرّف ف ن\n    أرجع ن * 2\n\nقانون ف\n    يضمن النتيجة أكبر من ن\n";
    let rep = prove(wrong, &z3);
    assert!(!rep.ok());
    let text = render_of(wrong, &rep);
    assert!(text.contains("✗ قانون ف: ينكسر الوعد") && text.contains("عند: ن = ") && text.contains("قيمة «النتيجة» ="), "{text}");
}

#[test]
fn z3_signed_and_unsigned_widths_wrap_at_their_own_edges() {
    let Some(z3) = z3() else { return };
    let src = |w: &str| format!("عرّف تالي ن\n    أرجع ن + 1\n\nقانون تالي على {w}\n    يضمن النتيجة أكبر من ن\n");
    for (w, edge) in [("ط8", "255"), ("ص8", "127"), ("ط16", "65535"), ("ص64", "9223372036854775807")] {
        let s = src(w);
        let rep = prove(&s, &z3);
        assert!(!rep.ok(), "{w}");
        let text = render_of(&s, &rep);
        assert!(text.contains(&format!("عند: ن = {edge}")), "{w}: {text}");
    }
    // floor division and modulo of a signed width follow the interpreter: -7 // 2 is -4, -7 % 2 is 1
    let s = "عرّف ف ن\n    أرجع ن % 2\n\nقانون ف على ص8\n    يضمن النتيجة لا تقل عن 0\n    يضمن النتيجة أصغر من 2\n\nعرّف ق ن\n    يشترط ن أصغر من 0\n    يضمن النتيجة × 2 لا يزيد عن ن\n    أرجع ن // 2\n";
    let rep = prove(s, &z3);
    assert!(rep.funcs.iter().filter(|f| f.law.is_some()).all(|f| f.ok()), "{}", render_of(s, &rep));
}

#[test]
fn z3_a_zero_divisor_is_an_obligation_in_a_law_too() {
    let Some(z3) = z3() else { return };
    let s = "عرّف ف أ مع ب\n    أرجع أ // ب\n\nقانون ف على ط32\n    يضمن النتيجة لا تزيد عن أ\n";
    let rep = prove(s, &z3);
    let text = render_of(s, &rep);
    assert!(!rep.ok() && text.contains("قسمة على صفر") && text.contains("ب = 0"), "{text}");
}

#[test]
fn examples_pass_fail_and_say_what_came_out() {
    let src = "عرّف معدل_بين أ مع ب\n    أرجع (أ + ب) // 2\n\nمثال معدل_بين 2 مع 4 = 3\nمثال معدل_بين 2 مع 4 = 4\nمثال معدل_بين 1 مع 0 // 0 = 0\nعرّف يطبع ن\n    اطبع ن\n    أرجع ن\n\nمثال يطبع 1 = 1\nمثال معدل_بين 7 مع 8 = 7\n";
    let (prog, sm) = load(src);
    let ex = examples::run(&prog, &sm);
    assert_eq!(ex.len(), 5);
    assert_eq!(ex[0].outcome, examples::ExampleOutcome::Pass);
    assert_eq!(ex[1].outcome, examples::ExampleOutcome::Fail { expected: "4".into(), actual: "3".into() });
    assert!(matches!(&ex[2].outcome, examples::ExampleOutcome::Error(m) if m.contains("X003")), "{:?}", ex[2].outcome);
    assert!(matches!(&ex[3].outcome, examples::ExampleOutcome::Skipped(_)), "{:?}", ex[3].outcome);
    assert_eq!(ex[4].outcome, examples::ExampleOutcome::Pass);
    let (text, pass, fail) = render_examples(&ex, &sm);
    assert_eq!((pass, fail), (2, 3));
    assert!(text.contains("✓ مثال معدل_بين 2 مع 4 = 3\n"), "{text}");
    assert!(text.contains("✗ مثال معدل_بين 2 مع 4: المتوقع 4، لكن الناتج 3\n  ← test.l0، السطر 5"), "{text}");
    assert!(!needs_solver(&prog));
}

#[test]
fn an_example_uses_the_constants_and_types_of_the_file() {
    let src = "ثابت ضعف = 2\nعرّف مضاعف ن\n    أرجع ن * ضعف\n\nمثال مضاعف 21 = 42\nمثال مضاعف \"أب\" = \"أبأب\"\n";
    let (prog, sm) = load(src);
    let ex = examples::run(&prog, &sm);
    assert!(ex.iter().all(|e| e.ok()), "{ex:?}");
}
