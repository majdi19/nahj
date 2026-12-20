//! `تقسيم` بعدد مجموعات هائل يجب أن تعطي خطأ لا إجهاض العملية بفشل حجز.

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

#[test]
fn huge_group_count_is_an_error_one_element() {
    let e = run("استخدم إحصاء\nاطبع تقسيم (قائمة 5) مع 1000000000000000000 من إحصاء\n").expect_err("يجب أن يفشل");
    assert!(e.contains("كبير جدًا"), "{e}");
}

#[test]
fn huge_group_count_is_an_error_many_elements() {
    let e = run("استخدم إحصاء\nاطبع تقسيم (قائمة 5 و 6 و 7) مع 1000000000000000000 من إحصاء\n").expect_err("يجب أن يفشل");
    assert!(e.contains("كبير جدًا"), "{e}");
}

#[test]
fn small_group_count_still_works() {
    let out = run("استخدم إحصاء\nاطبع عدد (تقسيم (قائمة 1 و 2 و 3 و 4 و 5) من إحصاء)\n").expect("ينجح");
    assert_eq!(out.trim(), "3");
}
