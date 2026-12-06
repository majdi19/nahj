//! Item 19 (decision page «عربي-بالكامل»): everything can be written without a Latin key.
//! Every program runs through the command line on BOTH engines; the VM must run it natively (no fallback).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Every character of the Windows layout «Arabic (101)» (KBDA1.DLL, all shift states), plus the new line.
const ARABIC_101: &str = "\n !\"#$%&()*+,-./0123456789:<=>@[\\]^_{|}~×÷،؛؟ءآأؤإئابةتثجحخدذرزسشصضطظعغـفقكلمنهوىيًٌٍَُِّْ‘’";

fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("arabic-only-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn lang0(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lang0")).args(args).current_dir(dir).env_remove("LANG0_VM").output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).replace("\r\n", "\n")
}

/// Runs `src` on both engines and returns the (equal) stdout and the VM run's stderr.
fn run(name: &str, src: &str) -> (bool, String, String) {
    let d = dir(name);
    std::fs::write(d.join("ب.nahj"), src).unwrap();
    let a = lang0(&d, &["--مفسّر", "ب.nahj"]);
    let b = lang0(&d, &["--آلة", "--تقرير_الآلة", "ب.nahj"]);
    assert_eq!(text(&a.stdout), text(&b.stdout), "{name}: the engines differ");
    assert_eq!(a.status.success(), b.status.success(), "{name}: {}", text(&b.stderr));
    if b.status.success() {
        assert!(text(&b.stderr).contains("native"), "{name}: not native: {}", text(&b.stderr));
    }
    (b.status.success(), text(&b.stdout), text(&b.stderr))
}

fn prints(name: &str, src: &str, want: &str) {
    let (ok, out, err) = run(name, src);
    assert!(ok, "{name}: {err}");
    assert_eq!(out, want, "{name}");
}

fn fails(name: &str, src: &str, code: &str) -> String {
    let (ok, _, err) = run(name, src);
    assert!(!ok && err.contains(code), "{name}: wanted {code}, got {err}");
    err
}

#[test]
fn escapes() {
    prints("newline", "اطبع \"أ\\سب\"\n", "أ\nب\n");
    prints("tab", "اطبع \"أ\\جب\"\n", "أ\tب\n");
    prints("same", "اطبع \"\\س\" يساوي \"\\n\"\nاطبع \"\\ج\" يساوي \"\\t\"\n", "صح\nصح\n");
    prints("old", "اطبع \"أ\\nب\\tج\"\n", "أ\nب\tج\n");
    prints("backslash_then_letter", "اطبع \"أ\\\\سب\"\n", "أ\\سب\n");
    prints("length", "اطبع طول \"\\س\\ج\\\\\\\"\\{\\}\"\n", "6\n");
    prints("ends", "اطبع \"\\س\"\n", "\n\n");
    prints("other_escapes", "اطبع \"\\\\ \\\" \\{ \\} {{ }}\"\n", "\\ \" { } { }\n");
    fails("unknown", "اطبع \"\\ش\"\n", "L008");
}

#[test]
fn escapes_beside_and_inside_interpolation() {
    prints("beside", "ليكن ق = 3\nليكن ك = 4\nاطبع \"{ق}\\س{ك}\\ج{ق + ك}\"\n", "3\n4\t7\n");
    prints("value", "ليكن س = \"أ\\سب\"\nاطبع \"[{س}]\"\n", "[أ\nب]\n");
    prints("comparison_inside", "ليكن ق = 3\nاطبع \"{ق ≤ 3} {ق ≥ 4} {ق ≠ 3}\"\n", "صح خطأ خطأ\n");
    // an escape is for text, not for the code between the braces: it was an error and stays one
    fails("inside", "اطبع \"{\\س}\"\n", "L012");
}

#[test]
fn windows_paths_stay_errors() {
    let e = fails("path", "اطبع \"C:\\سطح\"\n", "L008");
    assert!(e.contains("مسار"), "{e}");
    fails("path_deep", "اطبع \"C:\\\\ملفات\\جديد\"\n", "L008");
    prints("path_ok", "اطبع \"C:\\\\سطح\"\n", "C:\\سطح\n");
    prints("not_a_path", "اطبع \"ملف:\\سس\"\n", "ملف:\nس\n");
    // a program that ran before: the Latin letters in such a string keep their meaning
    prints("latin_unchanged", "اطبع \"C:\\new\"\n", "C:\new\n");
}

#[test]
fn paths_inside_a_text_warn_and_change_nothing() {
    // (program, stdout): a drive letter inside a text, and the written path of a file function
    for (i, (src, want)) in [
        ("اطبع \"المسار C:\\سطح\"\n", "المسار C:\nطح\n"),
        ("اطبع \"(C:\\\\ملفات\\جديد)\"\n", "(C:\\ملفات\tديد)\n"),
        ("ليكن ق = 1\nاطبع \"{ق} D:\\جدول\"\n", "1 D:\tدول\n"),
        ("اطبع موجود \"مجلد\\جديد\"\n", "خطأ\n"),
        ("اكتب \"أ\\سب\" في \"مجلد\\سجل\"\nاطبع 1\n", "1\n"),
        ("اقرأ \"مجلد\\سجل\"\nاطبع 1\n", "1\n"),
    ]
    .iter()
    .enumerate()
    {
        let (ok, out, err) = run(&format!("pathwarn{i}"), src);
        assert!(ok && out == *want, "{src}: {out} {err}");
        assert_eq!(err.matches("R003").count(), 1, "{src}: {err}");
    }
    for (i, src) in [
        "اطبع \"أول\\سثاني\"\n",
        "اطبع \"مجلد\\جديد\"\n", // looks exactly like a text with a tab: silent on purpose
        "اطبع \"المسار C:\\\\سطح\"\n",
        "اطبع \"الوقت 5:\\سثم\"\n",
        "اطبع \"س:\\سثاني\"\n",
        "اطبع \"ABC:\\سثاني\"\n",
        "اطبع \"ثم C:\\\\مجلد وبعدها\\سثاني\"\n", // the path ended at the space
        "-- \"المسار C:\\سطح\"\nاطبع \"\\س\"\n",
        "عرّف اقرأ ن\n    أرجع ن\nاطبع اقرأ \"أول\\سثاني\"\n",
        "اطبع \"المسار C:\\new\"\n", // the Latin letters: as before
    ]
    .iter()
    .enumerate()
    {
        let (ok, _, err) = run(&format!("pathquiet{i}"), src);
        assert!(ok && !err.contains("R003"), "{src}: {err}");
    }
}

#[test]
fn comparison_signs() {
    prints("signs", "اطبع 3 ≤ 3\nاطبع 3 ≥ 4\nاطبع 3 ≠ 4\n", "صح\nخطأ\nصح\n");
    prints("in_if", "ليكن ن = 5\nإذا ن ≥ 5\n    اطبع \"كبير\"\nطالما ن ≠ 7\n    ن = ن + 1\nاطبع ن\n", "كبير\n7\n");
    prints("in_text", "اطبع \"≤ ≥ ≠\"\n", "≤ ≥ ≠\n");
}

#[test]
fn quotes_and_stray_backslash_explain_themselves() {
    assert!(fails("curly", "اطبع “أ”\n", "L012").contains("تنصيص مزدوجتين"));
    assert!(fails("stray", "اطبع 6 \\ 2\n", "L012").contains("للقسمة"));
}

#[test]
fn tight_comma_warns_and_changes_nothing() {
    for (i, c) in [",", "،"].iter().enumerate() {
        let (ok, out, err) = run(&format!("tight{i}"), &format!("اطبع 3{c}5\n"));
        assert!(ok && out == "3 5\n" && err.contains("R002") && err.contains("3.5"), "{out} {err}");
    }
    for (i, src) in ["اطبع 3، 5\n", "اطبع 1،2،3\n", "اطبع قائمة 1،2\n", "ليكن ق = قائمة 1،2\nاطبع ق\n", "اطبع \"3،5\"\n", "اطبع 3.5\n"].iter().enumerate() {
        let (ok, _, err) = run(&format!("quiet{i}"), src);
        assert!(ok && !err.contains("R002"), "{src}: {err}");
    }
}

#[test]
fn command_line() {
    let d = dir("cli");
    std::fs::write(d.join("برنامج.نهج"), "اطبع \"هلا\"\nاطبع 1 + \"س\"\n").unwrap();
    std::fs::write(d.join("سليم.نهج"), "استخدم مكتبة_لي\nاطبع ضعف 4\n").unwrap();
    std::fs::write(d.join("مكتبة_لي.نهج"), "عرّف ضعف س\n    أرجع س * 2\n").unwrap();
    // no extension; a file and a module with the Arabic one
    let r = lang0(&d, &["شغل", "سليم"]);
    assert_eq!(text(&r.stdout), "8\n", "{}", text(&r.stderr));
    assert_eq!(text(&lang0(&d, &["سليم.نهج"]).stdout), "8\n");
    // the standard extension is preferred, and the exact name before both
    std::fs::write(d.join("سليم.nahj"), "اطبع \"نهج\"\n").unwrap();
    assert_eq!(text(&lang0(&d, &["سليم"]).stdout), "نهج\n");
    std::fs::write(d.join("سليم"), "اطبع \"بلا\"\n").unwrap();
    assert_eq!(text(&lang0(&d, &["سليم"]).stdout), "بلا\n");
    // a missing file says so, with the name as it was typed
    assert!(text(&lang0(&d, &["غايب"]).stderr).contains("«غايب»"));
    // Arabic options give what the Latin ones give
    for (ar, la) in [(vec!["--جيسون", "--اسم", "ف", "برنامج"], vec!["--json", "--name", "ف", "برنامج.نهج"])] {
        let (x, y) = (lang0(&d, &ar), lang0(&d, &la));
        assert_eq!((text(&x.stdout), text(&x.stderr)), (text(&y.stdout), text(&y.stderr)));
        assert!(text(&x.stderr).contains('{'));
    }
    std::fs::write(d.join("سؤال.nahj"), "اطبع اسأل \"؟ \"\n").unwrap();
    let ask = |flag: &str| {
        use std::io::Write;
        let mut c = Command::new(env!("CARGO_BIN_EXE_lang0"))
            .args([flag, "سؤال"])
            .current_dir(&d)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        c.stdin.take().unwrap().write_all("نعم\n".as_bytes()).unwrap();
        text(&c.wait_with_output().unwrap().stdout)
    };
    assert_eq!(ask("--صدى"), ask("--echo-input"));
    assert!(ask("--صدى").contains("؟ نعم"));
}

/// A whole program whose every character is a key of the Arabic (101) layout, in a file named without a Latin letter.
#[test]
fn program_typed_on_arabic_101_only() {
    let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("arabic_only");
    let src = std::fs::read_to_string(d.join("عينة.نهج")).unwrap().replace("\r\n", "\n");
    let odd: Vec<char> = src.chars().filter(|c| !ARABIC_101.contains(*c)).collect();
    assert!(odd.is_empty(), "not on the keyboard: {odd:?}");
    let want = std::fs::read_to_string(d.join("عينة.out")).unwrap().replace("\r\n", "\n");
    for engine in ["--مفسّر", "--آلة"] {
        let r = lang0(&d, &[engine, "عينة"]);
        assert!(r.status.success(), "{engine}: {}", text(&r.stderr));
        assert_eq!(text(&r.stdout), want, "{engine}");
    }
}

#[cfg(feature = "fmt")]
#[test]
fn formatter() {
    let f = |s: &str| lang0::fmt::format_source(s).unwrap();
    // text never changes, whichever letters its escapes use
    for s in ["اطبع \"أ\\سب\\جت\"\n", "اطبع \"أ\\nب\\tت\"\n", "اطبع \"≤ {3 ≤ 4}\"\n"] {
        assert_eq!(f(s), s);
    }
    assert_eq!(f("اطبع 3 ≤ 4\nاطبع 3 ≥ 4\nاطبع 3 ≠ 4\n"), "اطبع 3 <= 4\nاطبع 3 >= 4\nاطبع 3 != 4\n");
}

#[cfg(feature = "codegen-python")]
#[test]
fn python_output_is_the_same_as_for_the_latin_forms() {
    let py = |s: &str| {
        let mut sm = lang0::span::SourceMap::new();
        let id = sm.add("ب.nahj".to_string(), s.to_string());
        let o = lang0::codegen::python::Options { contest: false, strict: false };
        match lang0::codegen::python::transpile_source(&sm.get(id).text, id, o) {
            Ok(c) => c,
            Err(d) => panic!("{}", lang0::diag::render(&d, &sm)),
        }
    };
    assert_eq!(py("اطبع \"أ\\سب\\ج{1 ≤ 2}\"\nاطبع 3 ≠ 4\n"), py("اطبع \"أ\\nب\\t{1 <= 2}\"\nاطبع 3 != 4\n"));
}

#[cfg(feature = "codegen-arduino")]
#[test]
fn boards() {
    use lang0::codegen::arduino::board_by_name;
    for (n, want) in [("إسب32", "esp32dev"), ("اسب٣٢", "esp32dev"), ("أونو", "uno_r4_minima"), ("أونو_ر4", "uno_r4_minima"), ("أونو-ر4", "uno_r4_minima")] {
        assert_eq!(board_by_name(n).map(|b| b.pio_board), Some(want), "{n}");
    }
    assert!(board_by_name("ميجا").is_none());
}

/// Phase B, management's change: the English hint is the whole explanation (nothing after it, no correction line).
#[test]
fn the_english_hint_is_the_whole_explanation() {
    for (i, (src, code)) in [
        ("if 3 > 2:
    اطبع 1
", "P002"),
        ("while True:
    اطبع 1
", "P002"),
        ("for i in range(3):
    اطبع i
", "P002"),
        ("def f(x):
    return x
", "P002"),
        ("print(\"a\")
", "X001"),
        ("return 5
", "X001"),
        ("let x = 5
", "X001"),
    ]
    .iter()
    .enumerate()
    {
        let err = fails(&format!("english{i}"), src, code);
        // the first message: up to the next one
        let first = err.split("خطأ [").nth(1).unwrap_or("");
        let help: Vec<&str> = first.lines().filter(|l| l.trim_start().starts_with("شرح:")).collect();
        assert_eq!(help.len(), 1, "{err}");
        assert!(help[0].contains("تُكتب في نهج"), "{err}");
        assert!(help[0].matches("مثال:").count() == 1 && !help[0].contains("العنوان") && !help[0].contains(". "), "{err}");
        assert!(!first.lines().any(|l| l.trim_start().starts_with("مثال:")), "{err}");
    }
}
