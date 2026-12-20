//! Brackets (نهج 0.2): `ق[1]` reads an element of a list, dictionary or text (counted from 1: 0 and negative positions are errors, the last one is `ق[طول ق]`),
//! `[` after a blank starts a list, and `ق[ك] = ق` / `+=` write through «ضع». Same output from the tree interpreter and the VM.

use std::process::Command;

const LANG: &str = env!("CARGO_BIN_EXE_lang0");

/// (success, stdout, stderr) of `src` on one engine.
fn run(name: &str, engine: &str, src: &str) -> (bool, String, String) {
    let d = std::env::temp_dir().join(format!("lang0-brackets-{}-{name}{engine}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("main.nahj"), src).unwrap();
    let o = Command::new(LANG).args([engine, "شغل", "main.nahj"]).current_dir(&d).output().expect("spawn");
    let _ = std::fs::remove_dir_all(&d);
    let text = |b: &[u8]| String::from_utf8_lossy(b).replace('\r', "");
    (o.status.success(), text(&o.stdout), text(&o.stderr))
}

fn prints(name: &str, src: &str, want: &str) {
    for engine in ["--مفسر", "--vm"] {
        let (ok, out, err) = run(name, engine, src);
        assert!(ok, "{name} {engine}: {err}");
        assert_eq!(out, want, "{name} {engine}");
    }
}

fn fails(name: &str, src: &str, code: &str, needle: &str) {
    let mut said = Vec::new();
    for engine in ["--مفسر", "--vm"] {
        let (ok, _, err) = run(name, engine, src);
        assert!(!ok && err.contains(&format!("خطأ [{code}]")) && err.contains(needle), "{name} {engine}: {err}");
        said.push(err);
    }
    assert_eq!(said[0], said[1], "{name}");
}

#[test]
fn reading() {
    prints("list", "ليكن ق = [10، 20، 30]\nاطبع ق[1] و ق[3] و ق[طول ق] و ق[طول ق - 1]\n", "10 30 30 20\n");
    prints("dict", "ليكن د = قاموس \"أ\" هو 1 و 7 هو 2\nاطبع د[\"أ\"] و د[7]\n", "1 2\n");
    prints("text", "ليكن ن = \"سَلام\"\nاطبع ن[1] و ن[طول ن]\n", "سَ م\n");
    prints("chain", "ليكن م = [[1، 2]، [3، 4]]\nاطبع م[2][1] و [5، 6][2] و \"أب\"[1]\n", "3 6 أ\n");
    prints("inside_text", "ليكن ق = [4، 5]\nاطبع \"أولها {ق[1]} وآخرها {ق[طول ق]}\"\n", "أولها 4 وآخرها 5\n");
    prints("operators", "ليكن ق = [3]\nاطبع -ق[1] و ق[1]^2 و ق[1]! و ق[1] * 2 + ق[1]\n", "-3 9 6 9\n");
}

#[test]
fn the_nearest_value_is_indexed() {
    let src = "نوع طالب له اسم و علامات\nليكن ط = طالب له اسم \"س\" و علامات [50، 60]\nاطبع (علامات ط)[2]\nليكن ق = [5، 6]\n\
               عرّف زد_واحد ن\n    أرجع ن + 1\nاطبع زد_واحد ق[2] و زد_واحد(ق)[1]\n";
    prints("nearest", src, "60\n7 6\n");
    fails("field_of_element", "نوع طالب له علامات\nليكن ط = طالب له علامات [1]\nاطبع علامات ط[1]\n", "X002", "[ ]");
}

#[test]
fn list_literals() {
    prints("lists", "اطبع [] و [1،] و [1, 2] و [[]، [1 + 1]] و طول [1، 2، 3]\n", "[] [1] [1، 2] [[]، [2]] 3\n");
    prints("lines", "ليكن ق = [\n    \"أ\"،\n    \"ب\"،\n]\nاطبع ق و ق[2]\n", "[\"أ\"، \"ب\"] ب\n");
    prints("for", "لكل س في [1، 2]\n    اطبع س\nأضف_إليها = [0]\nأضف 3 إلى أضف_إليها\nاطبع أضف_إليها\n", "1\n2\n[0، 3]\n");
}

#[test]
fn writing() {
    let src = "ليكن ق = [10، 20، 30]\nق[1] = 99\nق[3] += 5\nق[2] -= 1\nليكن د = قاموس \"أ\" هو 10 و \"ب\" هو 20\nد[\"ج\"] = 7\n\
               د[\"أ\"] *= 3\nد[\"ب\"] /= 4\nد[\"ج\"] %= 4\nليكن ن = [\"ا\"]\nن[1] += \"ب\"\nاطبع ق و د و ن\n";
    prints("write", src, "[99، 19، 35] {\"أ\": 30، \"ب\": 5.0، \"ج\": 3} [\"اب\"]\n");
    let inline = "ليكن ق = [1، 1]\nليكن ي = 2\nإذا ي == 2\n    ق[ي] += 1\nلكل س في [1، 2، 3]\n    ق[ي - 1] += س\nإذا ي == 2\n    ق[ي] = 8\nاطبع ق\n";
    prints("blocks", inline, "[7، 8]\n");
    let field = "نوع طالب له علامات\nليكن ط = طالب له علامات [1، 2]\n(علامات ط)[1] = 9\n(علامات ط)[2] += 1\nاطبع علامات ط\n";
    prints("field", field, "[9، 3]\n");
    let step = "ليكن ق = [2، 3]\nليكن ج = 0\nزد ج بـ ق[2]\nأنقص ج بـ ق[1]\nاطبع ج\n";
    prints("step_operand", step, "1\n");
}

/// `+=` reads the key once.
#[test]
fn the_key_is_computed_once() {
    let src = "ليكن ق = [1، 2]\nعرّف الموقع\n    اطبع \"مرة\"\n    أرجع 2\nعرّف موقع\n    اطبع \"مرة\"\n    أرجع 2\nق[موقع] += 5\nق[موقع] += 5\nاطبع ق\n";
    prints("once", src, "مرة\nمرة\n[1، 12]\n");
}

#[test]
fn errors_while_running() {
    fails("range", "ليكن ق = [1، 2]\nاطبع ق[3]\n", "X005", "الموقع 3");
    fails("zero", "ليكن ق = [1، 2]\nليكن ي = 0\nق[ي] = 1\n", "X005", "العد بنهج من 1");
    fails("negative", "ليكن ق = [1، 2]\nليكن ي = 0 - 1\nاطبع ق[ي]\n", "X005", "ق[طول ق]");
    fails("key", "ليكن د = قاموس \"أ\" هو 1\nاطبع د[\"ب\"]\n", "X006", "ب");
    fails("add_missing_key", "ليكن د = قاموس \"أ\" هو 1\nد[\"ب\"] += 1\n", "X006", "ب");
    fails("not_a_container", "اطبع 5[1]\n", "X002", "[ ]");
    fails("text_write", "ليكن ن = \"اب\"\nن[1] = \"ت\"\n", "X002", "ضع");
    fails("constant", "ثابت ق = [1]\nق[1] = 2\n", "X014", "ثابتة");
    fails("append_to_element", "ليكن ق = [[1]]\nأضف 2 إلى ق[1]\n", "X014", "عنصر داخل عنصر");
    fails("spaced_is_a_list", "ليكن ق = [1، 2]\nاطبع ق [1]\n", "X009", "ق");
}

#[test]
fn errors_before_running() {
    fails("zero_written", "ليكن ق = [1، 2]\nق[0] = 1\n", "P048", "العد بنهج من 1");
    fails("negative_written", "ليكن ق = [1، 2]\nاطبع ق[-1]\n", "P048", "للآخر اكتب ق[طول ق]");
    fails("nested", "ليكن ق = [[1]]\nق[1][1] = 2\n", "P047", "عنصر داخل عنصر");
    fails("nested_add", "ليكن ق = [[1]]\nق[1][1] += 2\n", "P047", "عنصر داخل عنصر");
    fails("field_write", "ليكن ق = [1]\nعلامة ق[1] = 2\n", "P047", "عنصر داخل عنصر");
    fails("not_a_place", "(قائمة 1)[1] = 2\n", "P009", "إسناد");
    fails("unclosed", "ليكن ق = [1\nاطبع ق\n", "P004", "[");
    fails("wrong_closer", "ليكن ق = [1)\n", "P004", "]");
    fails("unclosed_index", "ليكن ق = [1]\nاطبع ق[1\n", "P004", "[");
    fails("empty_index", "ليكن ق = [1]\nاطبع ق[]\n", "P001", "قيمة");
}
