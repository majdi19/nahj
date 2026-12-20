//! انحدارات الأخطاء المنخفضة في المكتبة الأصلية: fromtimestamp وfsum وrandrange وتحويل JSON العميق.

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

/// (الاسم العربي، اسم الوحدة) للعضو بحسب اسمه في بايثون.
fn member(module: &str, py: &str) -> (String, String) {
    let reg = lang0::pylib::registry();
    let m = reg.modules.iter().find(|m| m.py_path == module).expect("الوحدة");
    let e = m.members.iter().find(|e| e.py == py).expect("العضو");
    (e.ar.to_string(), m.main_name().to_string())
}

#[test]
fn fromtimestamp_rejects_year_before_one() {
    let (f, m) = member("datetime", "datetime.fromtimestamp");
    let e = run(&format!("استخدم {m}\nاطبع ({f} (0 - 100000000000) من {m})\n")).expect_err("يجب أن يفشل");
    assert!(e.contains("خارج المدى"), "{e}");
    // أول السنة 1 وما بعده يبقى مقبولًا
    run(&format!("استخدم {m}\nاطبع ({f} 1000000000 من {m})\n")).expect("ينجح");
}

#[test]
fn fsum_nan_input_gives_nan_but_inf_minus_inf_is_domain_error() {
    let (f, m) = member("math", "fsum");
    let (nan, _) = member("math", "nan");
    let (inf, _) = member("math", "inf");
    let out = run(&format!("استخدم {m}\nاطبع ({f} (قائمة ({nan} من {m}) و 1) من {m})\n")).expect("nan بلا خطأ");
    assert!(out.contains("غير_رقم"), "{out}");
    let e = run(&format!("استخدم {m}\nاطبع ({f} (قائمة ({inf} من {m}) و (0 - ({inf} من {m}))) من {m})\n")).expect_err("خطأ مجال");
    assert!(e.contains("المجال"), "{e}");
}

#[test]
fn randrange_with_min_step_does_not_overflow() {
    let (f, m) = member("random", "randrange");
    let r = std::panic::catch_unwind(|| {
        run(&format!("استخدم {m}\nاطبع ({f} 0 مع (0 - 10) مع (0 - 9223372036854775807 - 1) من {m})\n"))
    });
    let out = r.expect("لا انهيار").expect("ينجح");
    assert_eq!(out.trim(), "0");
}

#[test]
fn deep_json_is_an_error_not_a_stack_overflow() {
    let (f, m) = member("json", "dumps");
    let src = format!(
        "استخدم {m}\nليكن ق = قائمة فارغة\nكرر 100000 مرات\n    ق = قائمة ق\nاطبع ({f} ق من {m})\n"
    );
    let e = run(&src).expect_err("يجب أن يفشل");
    assert!(e.contains("عمق"), "{e}");
}

#[test]
fn shallow_json_still_works() {
    let (f, m) = member("json", "dumps");
    let out = run(&format!("استخدم {m}\nاطبع ({f} (قائمة (قائمة 1) و 2) من {m})\n")).expect("ينجح");
    assert_eq!(out.trim(), "[[1], 2]");
}
