//! جسر بايثون: قائمة تحوي نفسها أو متداخلة بعمق شديد لا تُفيض المكدس، بل تبقى كائنًا مبهمًا.
//! تحتاج الخاصية python (وبايثون مثبّتة)؛ بدونها الملف فارغ.
#![cfg(feature = "python")]

use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str) -> String {
    let mut sm = SourceMap::new();
    let id = sm.add("p.l0".to_string(), src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let _ = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    String::from_utf8_lossy(&out).replace("\r\n", "\n")
}

#[test]
fn self_containing_list_does_not_overflow_the_stack() {
    let out = run("ليكن م = بايثون \"builtins\" عند الفشل لا شيء\nاطبع نادِ \"eval\" من م مع \"(lambda l: l.append(l) or l)([])\"\n");
    assert!(out.starts_with("نجاح") || out.starts_with("فشل"), "{out}");
}

#[test]
fn very_deep_nesting_does_not_overflow_the_stack() {
    let out = run("ليكن م = بايثون \"builtins\" عند الفشل لا شيء\nاطبع نادِ \"eval\" من م مع \"eval('['*100000+']'*100000)\"\n");
    assert!(!out.is_empty(), "{out}");
}
