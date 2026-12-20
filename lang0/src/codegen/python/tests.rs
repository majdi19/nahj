use super::*;
use crate::span::FileId;

fn py(src: &str) -> String {
    transpile_source(src, FileId(0), Options::default()).unwrap_or_else(|d| panic!("transpile failed: {:?}", d.iter().map(|x| x.code).collect::<Vec<_>>()))
}

fn codes(src: &str) -> Vec<&'static str> {
    match transpile_source(src, FileId(0), Options::default()) {
        Ok(_) => vec![],
        Err(d) => d.iter().map(|x| x.code).collect(),
    }
}

#[test]
fn transliteration_is_deterministic_and_ascii() {
    assert_eq!(translit("علامة"), "alama");
    assert_eq!(translit("س"), "x");
    assert_eq!(translit("الطالب"), "talb");
    assert_eq!(translit("أكبر_عددين"), "akbr_addyn");
    assert!(translit("مرحبا٣").is_ascii());
    // a Python keyword is never produced
    assert_eq!(translit("in"), "in_");
}

#[test]
fn colliding_names_get_suffixes() {
    // both transliterate to `s...` family: distinct Arabic names must stay distinct
    let out = py("ليكن سر = 1\nليكن صر = 2\nاطبع سر + صر\n");
    let defs: Vec<&str> = out.lines().filter(|l| l.contains(" = ")).collect();
    assert_eq!(defs.len(), 2, "{out}");
    assert_ne!(defs[0].split(" = ").next(), defs[1].split(" = ").next());
}

#[test]
fn clean_output_for_simple_programs() {
    let out = py("ليكن ع = 3\nاطبع \"مرحبا {ع}\" و ع + 1\n");
    assert!(out.contains("f\"مرحبا {i}\""), "{out}");
    assert!(!out.contains("_nahj_show"), "no prelude for plain ints/strings:\n{out}");
}

#[test]
fn ranges_are_inclusive_and_descending_aware() {
    let up = py("لكل ع من 1 إلى 5\n    اطبع ع\n");
    assert!(up.contains("range(1, 6)"), "{up}");
    let down = py("لكل ع من 5 نزولا إلى 1\n    اطبع ع\n");
    assert!(down.contains("range(5, 0, -1)"), "{down}");
    // the old reading of `من 5 إلى 1` (counting down) is gone: it is an empty ascending range, like in Python
    let empty = py("ليكن ب = 1\nلكل ع من 5 إلى ب\n    اطبع ع\n");
    assert!(empty.contains("range(5, _nahj_i64(b) + 1)"), "{empty}");
    let literal_end = py("لكل ع من 5 إلى 4 + 0\n    اطبع ع\n");
    assert!(literal_end.contains("range(5,"), "{literal_end}");
    let dynamic = py("ليكن ن = 3\nلكل ع من 1 إلى ن\n    اطبع ع\n");
    // a bound that is not a written number goes through the i64 check (a big integer there is X004, not a loop that never ends)
    assert!(dynamic.contains("range(1, _nahj_i64(n) + 1)"), "{dynamic}");
    let dynamic_down = py("ليكن ن = 3\nلكل ع من ن نزولا إلى 1\n    اطبع ع\n");
    assert!(dynamic_down.contains("range(_nahj_i64(n), 0, -1)"), "{dynamic_down}");
}

#[test]
fn positions_are_one_based() {
    let out = py("ليكن ل = قائمة 1 و 2 و 3\nاطبع عنصر 2 من ل\nاطبع عنصر (طول ل) من ل\n");
    assert!(out.contains("l[1]") && out.contains("l[len(l) - 1]"), "{out}");
    // a negative position is not counted from the end: the helper stops it when the program runs
    let out = py("ليكن ل = قائمة 1 و 2 و 3\nاطبع عنصر (-1) من ل\n");
    assert!(out.contains("_nahj_pos(-1)") && !out.contains("l[-1]"), "{out}");
}

#[test]
fn unsupported_constructs_have_arabic_errors() {
    assert_eq!(codes("استخدم إحصاء\n"), vec!["T006"]);
    assert_eq!(codes("اضبط 2 على مخرج\n"), vec!["T006"]);
    assert_eq!(codes("عدّل زد س\n    س = س + 1\nليكن ن = 1\nاطبع (زد ن) + 1\n"), vec!["T003"]);
}

#[test]
fn contest_mode_reads_fast_and_wraps_main() {
    let out = transpile_source("ليكن ن = اسأل \"\"\nاطبع ن\n", FileId(0), Options { contest: true, strict: false }).unwrap();
    assert!(out.contains("sys.stdin.readline") && out.contains("def main():") && out.trim_end().ends_with("main()"), "{out}");
}

#[test]
fn integer_products_are_checked_and_the_big_class_comes_only_with_sums() {
    let only_mul = py("ليكن س = 2 * 3\nاطبع س\n");
    assert!(only_mul.contains("_nahj_mul(2, 3)") && !only_mul.contains("_NahjBig"), "{only_mul}");
    let with_sum = py("ليكن س = 2 * 3\nاطبع س + 1\n");
    assert!(with_sum.contains("class _NahjBig(int)") && with_sum.contains("x + 1"), "{with_sum}");
    // the in-place product is checked too (it was a plain `*=`)
    let in_place = py("ليكن س = 2\nس = س * س\nاطبع س\n");
    assert!(in_place.contains("_nahj_mul(x, x)") && !in_place.contains("*="), "{in_place}");
    assert!(py("ليكن س = 1.5\nس = س * 2\nاطبع س\n").contains("*= 2"));
}

// ---- `و` / `أو` (قرارات/تقصير-و-أو.md): Python's own `and` / `or`, which short-circuit, in the same order ----

#[test]
fn and_or_become_python_and_or_in_order() {
    let out = py("ليكن س = 0\nإذا س لا يساوي 0 و 10 // س أكبر من 1\n    قل 1\nإذا س يساوي 0 أو 10 // س أكبر من 1\n    قل 2\n");
    assert!(out.contains("if x != 0 and 10 // x > 1:"), "{out}");
    assert!(out.contains("if x == 0 or 10 // x > 1:"), "{out}");
}

#[test]
fn the_right_side_of_and_or_never_hoists_statements() {
    // `حاول` on the right would have to run before the whole condition: refused (T002) instead of running always
    assert_eq!(codes("عرّف ف س\n    ليكن ن = نجاح 1\n    إذا س و حاول ن\n        أرجع 1\n    أرجع 0\n"), vec!["T002"]);
}

#[test]
fn strict_wraps_each_side_of_and_or_but_keeps_the_order() {
    let out = transpile_source("عرّف ف أ\n    إذا أ و صح\n        أرجع 1\n    أرجع 0\nقل ف صح\nقل ف 5\n", FileId(0), Options { strict: true, ..Options::default() }).unwrap();
    assert!(out.contains("_nahj_cond(a) and True"), "{out}");
}
