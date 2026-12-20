//! A boolean is a valid dictionary key (SYNTAX.md, dictionaries: integer, text or boolean): the engine side of the
//! x64 measure `141-قاموس-مفتاح-منطقي` (the x64 side is checked by `نهج-بنهج/فحص_x64.py`).

use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");

#[test]
fn bool_keys_work_and_differ_from_integers() {
    let d = std::env::temp_dir().join(format!("lang0-bool-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.nahj"), "ليكن د = قاموس صح هو 1\nضع 5 في د عند خطأ\nاطبع د\nاطبع 1 ضمن د\nاطبع قيمة صح من د\n").unwrap();
    let o = Command::new(LANG).args(["شغل", "main.nahj"]).current_dir(&d).output().expect("spawn");
    let _ = std::fs::remove_dir_all(&d);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout).replace('\r', ""), "{صح: 1، خطأ: 5}\nخطأ\n1\n");
}
