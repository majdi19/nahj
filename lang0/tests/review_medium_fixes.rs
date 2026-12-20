//! انحدارات أخطاء متوسطة من مراجعة الكود: الباقي العشري، تقريب العشري الكبير، غاما، المتوسط التوافقي، سنة الوقت.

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

/// «استخدم وحدة» ثم نداء دالة منها بوسيط نصي جاهز.
fn lib_call(py_mod: &str, py_fn: &str, args: &str) -> String {
    let reg = lang0::pylib::registry();
    let m = reg.modules.iter().find(|m| m.py_path == py_mod).expect("module");
    let e = m.members.iter().find(|e| e.py == py_fn).expect("member");
    format!("استخدم {}\nاطبع ({} {args} من {})\n", m.main_name(), e.ar, m.main_name())
}

#[test]
fn float_mod_of_large_value_is_exact() {
    let out = run("ليكن س = 100000000000000000000.0\nاطبع س % 3\n").expect("يجب أن ينجح");
    assert_eq!(out.trim(), "1.0");
}

#[test]
fn float_mod_keeps_sign_of_divisor() {
    let out = run("اطبع (-7.5) % 2\nاطبع 7.5 % (-2)\nاطبع 1.0 % 0.1\n").expect("يجب أن ينجح");
    assert_eq!(out.trim(), "0.5\n-0.5\n0.09999999999999995");
}

#[test]
fn round_of_huge_float_with_digits_is_not_infinite() {
    let out = run("ليكن س = عشري (10 ^ 306)\nاطبع (تقريب س إلى 5) == س\n").expect("يجب أن ينجح");
    assert_eq!(out.trim(), "صح");
}

#[test]
fn gamma_of_150_is_finite() {
    let out = run(&lib_call("math", "gamma", "150")).expect("يجب أن ينجح");
    assert!(out.trim().starts_with("38089"), "{out}");
}

#[test]
fn harmonic_mean_rejects_negative_float() {
    let e = run(&lib_call("statistics", "harmonic_mean", "(قائمة -1.0 و 2.0)")).expect_err("يجب أن يفشل");
    assert!(e.contains("سالبة"), "{e}");
}

#[test]
fn time_year_out_of_range_is_an_error_not_a_panic() {
    let args = "(قائمة 9223372036854775807 و 1 و 1 و 0 و 0 و 0 و 0 و 1 و 0)";
    for f in ["mktime", "strftime"] {
        let src = if f == "mktime" { lib_call("time", f, args) } else { lib_call("time", f, &format!("\"%Y\" مع {args}")) };
        let r = std::panic::catch_unwind(|| run(&src));
        let r = r.unwrap_or_else(|_| panic!("انهيار في {f}"));
        let e = r.expect_err("يجب أن يفشل");
        assert!(e.contains("السنة"), "{e}");
    }
}
