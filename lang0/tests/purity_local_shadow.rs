//! النقاء: معامل باسم دالة عامة نقية لا يجعل الدالة التي تستدعيه نقية (المفسّر يحلّ الاسم المحلي أولًا).
use lang0::lexer::normalize_ident;
use lang0::span::SourceMap;

#[test]
fn a_parameter_named_like_a_pure_function_is_not_that_function() {
    let src = "عرّف ف س\n    أرجع س\nعرّف اطبعها س\n    اطبع س\n    أرجع س\nعرّف نفّذ ف\n    أرجع ف 1\nاطبع نفّذ دالة اطبعها\n";
    let mut sm = SourceMap::default();
    let id = sm.add("p.nahj", src);
    let prog = lang0::parser::parse(src, id).expect("parse");
    let verdicts = lang0::purity::analyze(&prog);
    let run = verdicts.iter().find(|v| !v.method && v.name == normalize_ident("نفّذ")).expect("نفّذ");
    assert!(!run.pure, "a function value held in a parameter is unknown, so impure");
}
