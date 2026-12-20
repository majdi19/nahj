//! انحدارات المفسّر المكتوب بنهج («نهج-بنهج/مفسر.nahj») على المحرك: الكلمة المحجوزة اسمًا في إسناد،
//! والاسم الجديد القريب من اسم ظاهر، وأخطاء عدد الوسطاء التي تطلع وقت تنفيذ النداء لا وقت الترجمة.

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
            '\t' => o.push_str("\\t"),
            '\r' => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// يشغّل البرنامج الضيف بالمفسّر المكتوب بنهج، ويعيد (الخرج، رسالة الخطأ إن وُجدت)
fn run_guest(guest: &str) -> (String, Option<String>) {
    let core = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../نهج-بنهج/مفسر.nahj")).expect("مفسر.nahj");
    let program = format!("{}\nفسّر {}\n", core.replace("\r\n", "\n"), literal(guest));
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || {
            let mut sm = SourceMap::new();
            let id = sm.add("t.l0", program);
            let mut inp: &[u8] = b"";
            let mut out: Vec<u8> = vec![];
            let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
            let out = String::from_utf8_lossy(&out).replace("\r\n", "\n");
            (out, r.err().map(|d| format!("{}: {}", d[0].code, d[0].message)))
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn reserved_word_is_an_ordinary_name_in_assignment() {
    let (out, err) = run_guest("ينقص = 3\nاطبع ينقص\n");
    assert_eq!((out.trim(), err), ("3", None));
}

#[test]
fn near_new_name_is_defined_not_refused() {
    let (out, err) = run_guest("ليكن عدد_الطلاب = 3\nعدد_الطلب = 4\nاطبع عدد_الطلب\nليكن طالبة = 1\nطالبه = 2\nاطبع طالبه\n");
    assert_eq!((out.trim(), err), ("4\n2", None));
}

#[test]
fn bad_arity_in_a_dead_branch_does_not_stop_the_program() {
    let (out, err) = run_guest("عرّف ف س\n    أرجع س\nإذا خطأ\n    اطبع ف 1 مع 2\nاطبع \"تم\"\n");
    assert_eq!((out.trim(), err), ("تم", None));
}

#[test]
fn bad_arity_still_stops_when_the_call_runs() {
    let (_, err) = run_guest("عرّف ف س\n    أرجع س\nاطبع ف 1 مع 2\n");
    assert!(err.is_some(), "يجب أن يتوقف عند تنفيذ النداء");
}

#[test]
fn the_article_item_is_the_word_item() {
    let (out, err) = run_guest("ليكن س = قائمة 5 و 6 و 7\nاطبع العنصر 2 من س\nليكن ي = 3\nاطبع العنصر ي من س و (العنصر (ي - 1) من س)\n");
    assert_eq!((out.trim(), err), ("6\n7 6", None));
}

#[test]
fn item_zero_and_negative_are_x005_in_the_self_hosted_interpreter() {
    for src in ["ليكن س = قائمة 1 و 2\nاطبع عنصر 0 من س\n", "ليكن س = قائمة 1 و 2\nليكن ي = 0 - 1\nاطبع عنصر ي من س\n"] {
        let (_, err) = run_guest(src);
        assert!(err.is_some(), "{src}");
    }
}

#[test]
fn not_within_is_the_negated_membership() {
    let (out, err) = run_guest("ليكن ق = قائمة 1 و 2\nليكن ع = 5\nإذا ع ليس ضمن ق\n    اطبع \"خارج\"\nإذا 1 ليس ضمن ق\n    اطبع \"لا\"\n");
    assert_eq!((out.trim(), err), ("خارج", None));
}
