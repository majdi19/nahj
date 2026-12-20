//! تحليل نص عربي بالرمز %B أو %a يجب أن يعطي خطأ «لا يطابق القالب» لا انهيارًا (panic) عند قطع حرف UTF-8.

use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str) -> Result<String, String> {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    let out = String::from_utf8_lossy(&out).replace("\r\n", "\n");
    match r {
        Ok(()) => Ok(out),
        Err(d) => Err(format!("{}: {}", d[0].code, d[0].message)),
    }
}

fn program(text: &str, fmt: &str) -> String {
    let reg = lang0::pylib::registry();
    let m = reg.modules.iter().find(|m| m.py_path == "time").expect("time");
    let e = m.members.iter().find(|e| e.py == "strptime").expect("strptime");
    format!("استخدم {}\nاطبع ({} \"{text}\" مع \"{fmt}\" من {})\n", m.main_name(), e.ar, m.main_name())
}

#[test]
fn arabic_text_with_month_or_day_name_is_an_error_not_a_panic() {
    for (text, fmt) in [("يناير", "%B"), ("يناير", "%b"), ("سبت", "%a"), ("سبتمبر", "%A")] {
        let r = std::panic::catch_unwind(|| run(&program(text, fmt)));
        let r = r.unwrap_or_else(|_| panic!("انهيار عند تحليل «{text}» بالقالب «{fmt}»"));
        let e = r.expect_err("يجب أن يفشل التحليل");
        assert!(e.contains("لا يطابق القالب"), "{e}");
    }
}

#[test]
fn english_month_name_still_parses() {
    let out = run(&program("January 2026", "%B %Y")).expect("يجب أن ينجح");
    assert!(out.contains("2026"), "{out}");
}
