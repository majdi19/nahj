//! `--echo-input`: `اسأل` echoes the answer after its prompt. A separate test binary (own process) because the switch is global.
use std::io::Cursor;

use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str, input: &str) -> String {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src.to_string());
    let mut inp = Cursor::new(input.as_bytes().to_vec());
    let mut out: Vec<u8> = Vec::new();
    lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }).expect("runs");
    String::from_utf8(out).unwrap()
}

#[test]
fn echo_modes() {
    let src = "ليكن ا = اسأل \"اسمك؟ \"\nليكن ع = اسأل \"عمرك؟ \"\nاطبع ا و ع";
    lang0::stdlib::set_echo_input(0);
    assert_eq!(run(src, "سامي\n18\n"), "اسمك؟ عمرك؟ سامي 18\n");
    lang0::stdlib::set_echo_input(1);
    assert_eq!(run(src, "سامي\n18\n"), "اسمك؟ سامي\nعمرك؟ 18\nسامي 18\n");
    lang0::stdlib::set_echo_input(2);
    assert_eq!(run(src, "سامي\n18\n"), "اسمك؟ \u{E000}سامي\u{E001}\nعمرك؟ \u{E000}18\u{E001}\nسامي 18\n");
    lang0::stdlib::set_echo_input(0);
}
