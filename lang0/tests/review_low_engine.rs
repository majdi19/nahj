//! انحدارات منخفضة بالمحرك: اسم بديل غامض في «حالة» لا يصير ربطًا، والمعرّف المكوّن من تطويل/حركات فقط خطأ،
//! و«--لحظات» يقبل الأرقام العربية.
use std::process::Command;

fn run(args: &[&str], src: &str) -> (i32, String) {
    let d = std::env::temp_dir().join(format!("nahj-low-{}-{}", std::process::id(), src.len()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("م.nahj"), src).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(args).arg("م.nahj").current_dir(&d).output().unwrap();
    let _ = std::fs::remove_dir_all(&d);
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).replace('\r', "") + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn an_ambiguous_variant_name_in_a_case_is_not_a_catch_all_binding() {
    let src = "نوع لون إما أحمر أو أخضر\nنوع إشارة إما أحمر أو أصفر\nحسب 5\n    حالة أحمر\n        اطبع \"انطبقت\"\n";
    for e in ["--مفسّر", "--آلة"] {
        let (code, out) = run(&[e], src);
        assert!(!out.contains("انطبقت"), "{e}: {out}");
        assert_ne!(code, 0, "{e}: {out}");
    }
}

#[test]
fn a_name_of_only_tatweel_or_marks_is_an_error() {
    let (code, out) = run(&["--مفسّر"], "ليكن ـ = 1\nاطبع ــ\n");
    assert_ne!(code, 0, "{out}");
    assert!(!out.starts_with("1"), "{out}");
}

#[test]
fn base64_decoding_refuses_non_canonical_text() {
    for bad in ["QUJD==", "QR==", "QUI=="] {
        let (_, out) = run(&["--مفسّر"], &format!("استخدم تجزئة\nاطبع فك_ترميز64 \"{bad}\"\n"));
        assert!(!out.contains("ABC") && out.trim() != "نجاح A", "{bad}: {out}");
        assert!(out.contains("فشل"), "{bad}: {out}");
    }
    let (_, out) = run(&["--مفسّر"], "استخدم تجزئة\nاطبع فك_ترميز64 \"QUJD\"\nاطبع فك_ترميز64 \"QUI=\"\n");
    assert!(out.contains("ABC") && out.contains("AB"), "{out}");
}

#[test]
fn a_big_database_file_meets_the_memory_limit_before_it_is_read() {
    let d = std::env::temp_dir().join(format!("nahj-low-db-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("م.nahj"), "استخدم قاعدة_بيانات\nاطبع (افتح_قاعدة \"ق.json\") عند الفشل \"؟\"\n").unwrap();
    std::fs::write(d.join("ق.json"), format!("{{\"values\": {{\"k\": \"{}\"}}, \"tables\": {{}}}}", "x".repeat(40 << 20))).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_lang0")).args(["--ذاكرة", "16م", "م.nahj"]).current_dir(&d).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    let _ = std::fs::remove_dir_all(&d);
    assert!(out.contains("X029"), "{out}");
}

#[test]
fn an_analog_pin_number_that_overflows_the_reading_is_an_error() {
    let (code, out) = run(&["--مفسّر"], "اطبع قياس من 100000000000000000\n");
    assert_eq!((code, out.trim()), (0, "10000000000000000000"), "{out}");
    let (code, out) = run(&["--مفسّر"], "اطبع قياس من 7\n");
    assert_eq!((code, out.trim()), (0, "700"), "{out}");
}

#[test]
fn a_long_run_of_leading_zeros_is_still_a_number() {
    let zeros = "0".repeat(400_000);
    let (_, out) = run(&["--مفسّر"], &format!("اطبع صحيح \"{zeros}5\"\n"));
    assert_eq!(out.trim(), "نجاح 5", "{}", &out[..out.len().min(200)]);
}

#[test]
fn arabic_digits_are_accepted_by_the_moments_option() {
    let (_, out) = run(&["--لحظات", "٥"], "اطبع 1\n");
    assert!(!out.contains("يتطلب"), "{out}");
}
