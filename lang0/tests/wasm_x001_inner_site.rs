//! انحدار مترجم wasm المكتوب بنهج: X001 لدالة مجهولة داخل وسيط دالة مجهولة أخرى بنفس عدد الوسطاء
//! يجب أن يحمل اسم الداخلية وموضعها، لا اسم الخارجية وموضعها.

use lang0::span::SourceMap;
use lang0::Io;

fn literal(text: &str) -> String {
    let mut o = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' | '"' | '{' | '}' => {
                o.push('\\');
                o.push(c);
            }
            '\n' => o.push_str("\\n"),
            '\r' => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn compile(guest: &str) -> String {
    let core = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../نهج-بنهج/مترجم_wasm.nahj")).expect("مترجم_wasm.nahj");
    let program = format!("عرّف مدخل_المترجم\n    أرجع {}\n{}", literal(guest), core.replace("\r\n", "\n"));
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || {
            let mut sm = SourceMap::new();
            let id = sm.add("t.l0", program);
            let mut inp: &[u8] = b"";
            let mut out: Vec<u8> = vec![];
            let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
            assert!(r.is_ok(), "فشلت الترجمة: {:?}", r.err().map(|d| d[0].message.clone()));
            String::from_utf8_lossy(&out).replace("\r\n", "\n")
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn x001_inner_call_in_parentheses_keeps_its_own_site() {
    // الصيغة بأقواس: الداخلية «علان» (العمود 14) والخارجية «فلان» (العمود 6)
    let out = compile("اطبع فلان (علان 1)\n");
    assert!(out.contains("X001\tعلان"), "{out}");
    assert_eq!(out.matches("X001\tفلان").count(), 1, "{out}");
}

#[test]
fn x001_names_the_inner_unknown_function_too() {
    let out = compile("اطبع فلان علان 5\n");
    // علامتان: الداخلية «علان» (العمود 14) والخارجية «فلان» (العمود 8)، كلٌّ بموضعها
    assert!(out.contains("X001\tعلان"), "{out}");
    assert!(out.contains("X001\tفلان"), "{out}");
    assert_eq!(out.matches("X001\tفلان").count(), 1, "{out}");
}
