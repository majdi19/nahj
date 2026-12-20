//! `اختيارات` بعدد k هائل يجب أن تعطي خطأ لا إجهاض العملية بفشل حجز.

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
fn huge_k_is_an_error() {
    let r = run("استخدم عشوائي\nاطبع عدد (اختيارات (قائمة 1 و 2) مع (قائمة 1 و 1) مع 1000000000000000000)\n");
    let e = r.expect_err("يجب أن يفشل");
    assert!(e.contains("كبير جدًا"), "{e}");
}

#[test]
fn small_k_still_works() {
    let out = run("استخدم عشوائي\nاطبع عدد (اختيارات (قائمة 1 و 2) مع (قائمة 1 و 1) مع 5)\n").expect("ينجح");
    assert_eq!(out.trim(), "5");
}
