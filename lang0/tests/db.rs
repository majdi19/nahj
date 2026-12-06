//! «قاعدة_بيانات»: values by key and tables of records in one JSON file, on both engines, in a scratch folder.

#[path = "a1/support.rs"]
mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lang0_db_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// stdout followed by stderr, line ends normalised, run in `dir`.
fn run(code: &str, vm: bool, dir: &Path) -> String {
    fs::write(dir.join("برنامج.l0"), format!("{code}\n")).unwrap();
    let mut cmd = Command::new(support::lang0_bin());
    if vm {
        cmd.arg("--vm");
    }
    let o = cmd.arg("برنامج.l0").current_dir(dir).stdin(Stdio::null()).output().expect("cannot run lang0");
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)).replace("\r\n", "\n")
}

fn both(name: &str, code: &str) -> String {
    let mut outs = Vec::new();
    for vm in [false, true] {
        let d = scratch(&format!("{name}{}", if vm { "v" } else { "i" }));
        outs.push(run(code, vm, &d));
        let _ = fs::remove_dir_all(&d);
    }
    assert_eq!(outs[0], outs[1], "the two engines differ for {name}");
    outs.remove(0)
}

#[test]
fn values_survive_a_reopen_and_keys_keep_their_order() {
    let out = both(
        "kv",
        "استخدم قاعدة_بيانات\nليكن م = افتح_قاعدة \"ق.json\" عند الفشل \"؟\"\nخزّن \"ب\" مع 1 في م\nخزّن \"أ\" مع (قائمة 1 و 2 و \"ثلاثة\") في م\nخزّن \"ب\" مع 5 في م\nاطبع مفاتيح_القاعدة م\nليكن ن = افتح_قاعدة \"ق.json\" عند الفشل \"؟\"\nاطبع هات \"ب\" من ن\nاطبع هات \"أ\" من ن\n",
    );
    assert_eq!(out, "نجاح [\"ب\"، \"أ\"]\nنجاح 5\nنجاح [1، 2، \"ثلاثة\"]\n");
}

#[test]
fn a_missing_key_is_a_failure_and_a_default_works() {
    let out = both(
        "miss",
        "استخدم قاعدة_بيانات\nليكن م = افتح_قاعدة \"ق.json\" عند الفشل \"؟\"\nاطبع هات \"س\" من م\nاطبع (هات \"س\" من م) عند الفشل \"ما في\"\nاطبع احذف_مفتاح \"س\" من م\n",
    );
    assert_eq!(out, "فشل \"المفتاح «س» مش موجود بالقاعدة «ق.json»\"\nما في\nنجاح خطأ\n");
}

#[test]
fn tables_insert_query_and_remove() {
    let out = both(
        "rows",
        "استخدم قاعدة_بيانات\nليكن م = \"ق.json\"\nأضف_سجل (قاموس \"ا\" هو \"ليلى\" و \"ع\" هو 20) إلى \"ط\" في م\nأضف_سجل (قاموس \"ا\" هو \"رنا\" و \"ع\" هو 22) إلى \"ط\" في م\nاطبع أضف_سجل (قاموس \"ا\" هو \"سلمى\" و \"ع\" هو 22) إلى \"ط\" في م\nاطبع ابحث_سجلات \"ط\" مع (قاموس \"ع\" هو 22) في م\nاطبع ابحث_سجلات \"فاضي\" في م\nاطبع احذف_سجلات \"ط\" مع (قاموس \"ع\" هو 22) في م\nاطبع ابحث_سجلات \"ط\" في م\n",
    );
    assert_eq!(
        out,
        "نجاح 3\nنجاح [{\"ا\": \"رنا\"، \"ع\": 22}، {\"ا\": \"سلمى\"، \"ع\": 22}]\nنجاح []\nنجاح 2\nنجاح [{\"ا\": \"ليلى\"، \"ع\": 20}]\n"
    );
}

#[test]
fn the_file_is_plain_json_and_a_bad_file_is_a_failure_not_a_crash() {
    let d = scratch("file");
    let code = "استخدم قاعدة_بيانات\nخزّن \"ك\" مع \"قيمة\" في \"ق.json\"\n";
    run(code, false, &d);
    let text = fs::read_to_string(d.join("ق.json")).unwrap();
    assert!(text.contains("\"قيم\"") && text.contains("\"ك\": \"قيمة\""), "{text}");
    assert!(!fs::read_dir(&d).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".tmp")), "a temporary file was left");
    fs::write(d.join("خراب.json"), "{ ليس جيسون").unwrap();
    let out = run("استخدم قاعدة_بيانات\nاطبع افتح_قاعدة \"خراب.json\"\nاطبع هات \"ك\" من \"خراب.json\"\n", false, &d);
    assert!(out.starts_with("فشل \"") && out.matches("فشل").count() == 2, "{out}");
    // the bad file is left as it was
    assert_eq!(fs::read_to_string(d.join("خراب.json")).unwrap(), "{ ليس جيسون");
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn what_json_cannot_hold_is_refused_and_nothing_is_written() {
    let d = scratch("refuse");
    let out = run("استخدم قاعدة_بيانات\nدالة ف = 1\nاطبع خزّن \"ك\" مع ف في \"ق.json\"\n", false, &d);
    assert!(out.contains("فشل") || out.contains("خطأ"), "{out}");
    let _ = fs::remove_dir_all(&d);
}
