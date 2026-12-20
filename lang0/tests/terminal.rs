//! `استخدم طرفية` without a person: the program runs with pipes for stdin and stdout, so the exact bytes can be compared.
//! (The keys themselves need a console; they were checked in a pseudo console, see `قرارات/أساسيات-اللعبة.md`.)

use std::process::{Command, Stdio};

/// (exit code, stdout, stderr) of one program, on the engine chosen.
fn run(name: &str, source: &str, vm: bool, bidi: Option<&str>) -> (i32, String, String) {
    // the same folder for both engines (each test runs them one after the other): error texts carry the path
    let dir = std::env::temp_dir().join(format!("lang0-term-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("t.nahj");
    std::fs::write(&file, source).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_lang0"));
    command.arg(&file).env("LANG0_VM", if vm { "1" } else { "0" }).env_remove("NAHJ_BIDI").stdin(Stdio::null());
    if let Some(mode) = bidi {
        command.env("NAHJ_BIDI", mode);
    }
    let out = command.output().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn both(name: &str, source: &str) -> (i32, String, String) {
    both_as(name, source, None)
}

/// Like `both`, with the Arabic layout of a console forced by `NAHJ_BIDI`.
fn both_as(name: &str, source: &str, bidi: Option<&str>) -> (i32, String, String) {
    let a = run(name, source, true, bidi);
    let b = run(name, source, false, bidi);
    assert_eq!(a, b, "the VM and the tree interpreter differ for {name}");
    a
}

const SCREEN: &str = "استخدم طرفية\n\
امسح_الشاشة\n\
أخف_المؤشر\n\
انقل_المؤشر 3 مع 5\n\
اعرض 12\n\
اطبع لوّن \"س\" مع \"أخضر\"\n\
أظهر_المؤشر\n";

#[test]
fn screen_codes_are_exact() {
    let (code, out, err) = both("screen", SCREEN);
    assert_eq!((code, err.as_str()), (0, ""));
    assert_eq!(out, "\x1b[2J\x1b[3J\x1b[H\x1b[?25l\x1b[3;5H12\x1b[32mس\x1b[0m\n\x1b[?25h");
}

#[test]
fn no_key_without_a_console_and_a_default_size() {
    let source = "استخدم طرفية\n\
عرّف داخل\n    اقرأ_مفتاح من طرفية\n    أرجع اقرأ_مفتاح\n\
لكل ي من 1 إلى 100\n    إذا اقرأ_مفتاح != \"\"\n        اطبع \"غلط\"\n\
اطبع \"[\" + اقرأ_مفتاح + داخل + \"]\"\n\
انتظر_ملي 1\n\
اطبع حجم_الطرفية\n";
    let (code, out, err) = both("keys", source);
    assert_eq!((code, out.as_str(), err.as_str()), (0, "[]\n[25، 80]\n", ""));
}

#[test]
fn a_hidden_cursor_comes_back() {
    let (code, out, _) = both("end", "استخدم طرفية\nأخف_المؤشر\nاطبع 1\n");
    assert_eq!((code, out.as_str()), (0, "\x1b[?25l1\n\x1b[0m\x1b[?25h"));
    let (code, out, err) = both("error", "استخدم طرفية\nأخف_المؤشر\nاطبع 1 / 0\n");
    assert_eq!((code, out.as_str()), (1, "\x1b[?25l\x1b[0m\x1b[?25h"));
    assert!(err.contains("X003"), "{err}");
}

#[test]
fn bad_values_are_refused() {
    for (name, line, word) in [
        ("color", "اطبع لوّن \"س\" مع \"وردي\"", "وردي"),
        ("zero", "انقل_المؤشر 0 مع 1", "من 1"),
        ("type", "انقل_المؤشر \"أ\" مع 1", "عددًا صحيحًا"),
        ("sleep", "انتظر_ملي (0 - 1)", "2147483647"),
    ] {
        let (code, _, err) = both(name, &format!("استخدم طرفية\n{line}\n"));
        assert_eq!(code, 1, "{name}: {err}");
        assert!(err.contains("X026") && err.contains(word), "{name}: {err}");
    }
}

/// The two terminal game fixtures parse (they wait for keys, so they are not run here).
#[test]
fn the_games_check() {
    let games = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../editor/test/x64-games");
    for game in ["اكس-او.nahj", "الأفعى.nahj"] {
        let out = Command::new(env!("CARGO_BIN_EXE_lang0")).arg("افحص").arg(games.join(game)).stdin(Stdio::null()).output().unwrap();
        assert!(out.status.success(), "{game}: {}", String::from_utf8_lossy(&out.stderr));
    }
}

/// «الفائز: O»: on the screen the O at the left, the colon, then the word from the right in its joined forms.
const WINNER: &str = "O :\u{FEB0}\u{FE8B}\u{FE8E}\u{FED4}\u{FEDF}\u{FE8D}";
const XO_TITLE: &str = "\u{FE9D}\u{FEED}\u{FEAE}\u{FEA8}\u{FEE0}\u{FEDF} \u{FE8F}\u{FEED}\u{FEAE}\u{FEEB} \u{60C}\u{FEAD}\u{FE8E}\u{FEF4}\u{FE98}\u{FEA7}\u{FEFC}\u{FEDF} \u{FEDD}\u{FE8E}\u{FEA7}\u{FEA9}\u{FE87} \u{60C}\u{FED9}\u{FEAE}\u{FEA4}\u{FE98}\u{FEE0}\u{FEDF} \u{FEE2}\u{FEEC}\u{FEB3}\u{FEF7}\u{FE8D} :\u{FEED}\u{FE83}-\u{FEB2}\u{FEDB}\u{FE87}";

#[test]
fn arabic_is_laid_out_for_a_console_only() {
    let source = "استخدم طرفية\nاطبع \"الفائز: O\"\nاطبع \"إكس-أو: الأسهم للتحرك، إدخال للاختيار، هروب للخروج\"\n";
    // a pipe: the text as written
    let (code, out, _) = both("bidi-off", source);
    assert_eq!((code, out.as_str()), (0, "الفائز: O\nإكس-أو: الأسهم للتحرك، إدخال للاختيار، هروب للخروج\n"));
    // forced, as in Windows Terminal
    let (code, out, _) = both_as("bidi-on", source, Some("1"));
    assert_eq!((code, out), (0, format!("{WINNER}\n{XO_TITLE}\n")));
    // classic conhost: a zero-width control at the end of the run (in place of nothing here)
    let (code, out, _) = both_as("bidi-conhost", source, Some("conhost"));
    assert_eq!((code, out), (0, format!("{WINNER}\u{200C}\n{XO_TITLE}\u{200C}\n")));
}

#[test]
fn colors_prompts_and_the_switch() {
    let source = "استخدم طرفية\n\
اطبع لوّن \"الفائز: O\" مع \"أخضر\"\n\
اعرض \"الفائز: \"\n\
اطبع \"O\"\n\
ترتيب_العربية خطأ\n\
اطبع \"الفائز: O\"\n\
ترتيب_العربية صح\n\
ليكن ج = اسأل \"الفائز: O\"\n";
    let (code, out, err) = both_as("bidi-more", source, Some("1"));
    // no input: the question is written (laid out), then the program stops with X016
    assert_eq!(code, 1, "{err}");
    assert_eq!(out, format!("\x1b[32m{WINNER}\x1b[0m\n{WINNER}\nالفائز: O\n{WINNER}"));
    // the engine without the module lays out `اطبع` too
    let (_, out, _) = both_as("bidi-plain", "اطبع \"الفائز: O\"\n", Some("1"));
    assert_eq!(out, format!("{WINNER}\n"));
}
