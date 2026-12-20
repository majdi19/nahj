//! Golden-style tests for the generated Arduino C++ text and its Arabic errors.

use super::*;
use crate::span::{FileId, SourceMap};

fn gen_for(src: &str, board: &Board) -> Result<String, Vec<Diagnostic>> {
    transpile_source(src, FileId(0), board)
}

fn gen(src: &str) -> String {
    match gen_for(src, &ESP32) {
        Ok(s) => s,
        Err(d) => panic!("unexpected errors: {:?}", d.iter().map(|x| (x.code, x.message.clone())).collect::<Vec<_>>()),
    }
}

fn codes(src: &str) -> Vec<&'static str> {
    gen_for(src, &ESP32).err().map(|d| d.iter().map(|x| x.code).collect()).unwrap_or_default()
}

/// Spike sanity: spans point at the offending text.
fn err_text(src: &str) -> (String, String) {
    let mut sm = SourceMap::new();
    let id = sm.add("t.l0", src);
    let d = transpile_source(src, id, &ESP32).unwrap_err();
    let sp = d[0].span;
    (d[0].code.to_string(), src[sp.start as usize..sp.end as usize].to_string())
}

const BLINK: &str = "\
اضبط 2 على مخرج
ليكن عداد = 0
اطبع \"بدأ الوميض\"

كل لحظة
    شغّل 2
    اطبع \"عداد\" و عداد
    انتظر 500
    أطفئ 2
    انتظر 500
    عداد = عداد + 1
";

#[test]
fn blink_golden() {
    let expected = "\
// مولَّد من نهج (lang0 أردوينو): لا تعدّل هذا الملف يدويًا.
// ملاحظة: الأعداد الصحيحة هنا محدودة بـ٣٢ بت (int32_t) وتلتف دون تنبيه. نهج على الكمبيوتر يستعمل أعدادًا بلا حد ثابت وخطأ X004.
#include <Arduino.h>
#include <math.h>

int32_t u_adad = 0; // عداد

void setup() {
    Serial.begin(115200);
    pinMode(2, OUTPUT);
    Serial.println(\"بدأ الوميض\");
}

void loop() {
    digitalWrite(2, HIGH);
    Serial.print(\"عداد \");
    Serial.println(u_adad);
    delay(500);
    digitalWrite(2, LOW);
    delay(500);
    u_adad = (u_adad + 1);
}
";
    assert_eq!(gen(BLINK), expected);
}

#[test]
fn uno_r4_differs_only_by_board_settings() {
    assert_eq!(gen_for(BLINK, &UNO_R4).unwrap(), gen(BLINK));
    assert_eq!(
        platformio_ini(&UNO_R4),
        "[env:uno_r4_minima]\nplatform = renesas-ra\nboard = uno_r4_minima\nframework = arduino\nmonitor_speed = 115200\nbuild_flags = -fwrapv\n"
    );
    assert!(platformio_ini(&ESP32).contains("board = esp32dev"));
    assert_eq!(board_by_name("ESP32").unwrap().pio_board, "esp32dev");
    assert_eq!(board_by_name("uno-r4").unwrap().pio_board, "uno_r4_minima");
    assert!(board_by_name("mega").is_none());
}

#[test]
fn functions_and_loops_golden() {
    let src = "\
عرّف مربع س
    أرجع س * س

عرّف متوسط أ مع ب
    أرجع (أ + ب) / 2

ليكن مجموع = 0
لكل ع من 1 إلى 5
    مجموع = مجموع + مربع ع
اطبع \"المتوسط\" و متوسط 3 مع 8
";
    let c = gen(src);
    assert!(c.contains("int32_t u_mrba(int32_t u_s) {\n    return (u_s * u_s);\n}"), "{c}");
    assert!(c.contains("float u_mtwst(int32_t u_a, int32_t u_b) {\n    return ((float)(u_a + u_b) / 2);\n}"), "{c}");
    assert!(c.contains("for (int32_t u_a_2 = 1; u_a_2 <= 5; ++u_a_2) {\n        u_mjmwa = (u_mjmwa + u_mrba(u_a_2));"), "{c}");
    assert!(c.contains("Serial.println(u_mtwst(3, 8));"), "{c}");
    assert!(c.contains("void loop() {}"), "{c}");
}

#[test]
fn decimal_promotes_variables_and_parameters() {
    // a decimal assigned later widens the variable declared as an integer
    let c = gen("ليكن س = 1\nس = 2.5\n");
    assert!(c.contains("float u_s = 1; // س"), "{c}");
    assert!(c.contains("u_s = 2.5f;"), "{c}");
    // division always gives a decimal
    let c = gen("ليكن ن = 7\nليكن ق = ن / 2\n");
    assert!(c.contains("float u_q; // ق"), "{c}");
    assert!(c.contains("int32_t u_n = 7;"), "{c}");
    // a decimal argument widens the parameter, and the function result follows
    let c = gen("عرّف ضعف س\n    أرجع س * 2\nليكن ر = ضعف 1.5\n");
    assert!(c.contains("float u_dh") || c.contains("float u_d"), "{c}");
    assert!(c.contains("(float u_s)"), "{c}");
}

#[test]
fn control_flow_and_ranges() {
    let c = gen("ليكن س = 3\nطالما س أكبر من 0\n    س = س - 1\nإذا س يساوي 0\n    اطبع صح\nوإلا إذا س أصغر من 0\n    اطبع 1\nوإلا\n    اطبع 2\n");
    assert!(c.contains("while (u_s > 0) {"), "{c}");
    assert!(c.contains("if (u_s == 0) {"), "{c}");
    assert!(c.contains("} else if (u_s < 0) {"), "{c}");
    assert!(c.contains("Serial.println(true ? \"صح\" : \"خطأ\");"), "{c}");
    let c = gen("لكل س من 5 نزولا إلى 1\n    اطبع س\nكرر 3 مرات\n    اطبع \"أ\"\nلكل ك من 1 إلى 2 + 2\n    اطبع ك\n");
    assert!(c.contains("for (int32_t u_s = 5; u_s >= 1; --u_s) {"), "{c}");
    assert!(c.contains("for (int32_t nahj_i1 = 1, nahj_e2 = 3; nahj_i1 <= nahj_e2; ++nahj_i1) {"), "{c}");
    assert!(c.contains("for (int64_t nahj_c3 = 1, nahj_e3 = (2 + 2); nahj_c3 <= nahj_e3; ++nahj_c3) {"), "{c}");
    assert!(c.contains("int32_t u_k = nahj_c3;"), "{c}");
    // an ascending range whose end is below its start is just an empty loop: the same header as any ascending loop
    let c = gen("ليكن ب = 1\nلكل س من 5 إلى ب\n    اطبع س\n");
    assert!(c.contains("for (int64_t nahj_c1 = 5, nahj_e1 = u_b; nahj_c1 <= nahj_e1; ++nahj_c1) {"), "{c}");
}

#[test]
fn a_range_ending_at_the_int32_edge_counts_wide() {
    // `++v` past INT32_MAX is undefined: the counter is 64-bit and the variable a copy
    let c = gen("لكل س من 2147483646 إلى 2147483647\n    اطبع س\n");
    assert!(c.contains("for (int64_t nahj_c1 = 2147483646, nahj_e1 = 2147483647; nahj_c1 <= nahj_e1; ++nahj_c1) {"), "{c}");
    assert!(c.contains("int32_t u_s = nahj_c1;"), "{c}");
}

#[test]
fn writing_to_the_loop_variable_does_not_change_the_count() {
    // page 02: the bounds are computed once and the variable does not steer the loop. A body that writes to it gets a hidden counter
    // (the C++ loop variable itself would be moved by the write); a body that does not write keeps the plain header.
    let c = gen("لكل س من 1 إلى 3\n    س = س + 5\n    اطبع س\n");
    assert!(c.contains("for (int32_t nahj_c1 = 1, nahj_e1 = 3; nahj_c1 <= nahj_e1; ++nahj_c1) {"), "{c}");
    assert!(c.contains("int32_t u_s = nahj_c1;"), "{c}");
    let c = gen("لكل س من 3 نزولا إلى 1\n    إذا س يساوي 2\n        س = 10\n    اطبع س\n");
    assert!(c.contains("nahj_c1 >= nahj_e1; --nahj_c1) {"), "{c}");
    let c = gen("لكل س من 1 إلى 3\n    اطبع س\n");
    assert!(c.contains("for (int32_t u_s = 1; u_s <= 3; ++u_s) {"), "{c}");
    assert!(!c.contains("nahj_c"), "{c}");
}

#[test]
fn say_with_interpolation_and_several_args() {
    let c = gen("ليكن ح = 5\nاطبع \"الحرارة {ح} درجة\" و ح\n");
    assert!(c.contains("Serial.print(\"الحرارة \");\n    Serial.print(u_h);\n    Serial.print(\" درجة \");\n    Serial.println(u_h);"), "{c}");
}

#[test]
fn board_reads_and_modes() {
    let c = gen("اضبط 4 على مدخل\nاضبط 5 على مدخل_مرفوع\nليكن ق = قياس من 34\nليكن ز = اقرأ من 4\nكل لحظة\n    انتظر ق\n");
    assert!(c.contains("pinMode(4, INPUT);"), "{c}");
    assert!(c.contains("pinMode(5, INPUT_PULLUP);"), "{c}");
    assert!(c.contains("analogRead(34)"), "{c}");
    assert!(c.contains("digitalRead(4)"), "{c}");
    assert!(c.contains("delay(u_q);"), "{c}");
}

#[test]
fn arabic_errors_point_at_the_span() {
    assert_eq!(codes("ليكن ق = قائمة 1 و 2\n"), vec!["A001"]);
    assert_eq!(err_text("ليكن ق = قائمة 1 و 2\n").1, "قائمة 1 و 2");
    assert_eq!(codes("ثابت ط = 3\nط = 4\n"), vec!["A007"]);
    assert_eq!(codes("اطبع ك\n"), vec!["A002"]);
    assert_eq!(codes("إذا 5\n    اطبع 1\n"), vec!["A003"]);
    assert_eq!(codes("إذا صح\n    كل لحظة\n        اطبع 1\n"), vec!["A006"]);
    assert_eq!(codes("شغّل 2.5\n"), vec!["A003"]);
    assert_eq!(codes("لكل س في قائمة 1 و 2\n    اطبع س\n").first(), Some(&"A001"));
    assert_eq!(err_text("استخدم ملفات\n").0, "A001");
    assert_eq!(codes("ليكن س = 1\nس = صح\n"), vec!["A003"]);
    assert_eq!(codes("ليكن ك = 99999999999999999999\n"), vec!["A004"]);
    assert_eq!(codes("انتظر 99999999999\n"), vec!["A004"]);
    assert_eq!(codes("أرجع 3\n"), vec!["X019"]);
    assert_eq!(codes("اضبط 2 على شيء\n"), vec!["A005"]);
    assert_eq!(codes("اقرأ_ملف \"س\"\n"), vec!["A001"]);
    let d = gen_for("نوع طالب له اسم\n", &ESP32).unwrap_err();
    assert!(d[0].message.contains("غير مدعومة"), "{}", d[0].message);
}

#[test]
fn every_moment_blocks_and_wait_parse() {
    // two blocks become two scopes of loop()
    let c = gen("كل لحظة\n    ليكن أ = 1\n    اطبع أ\nكل لحظة\n    ليكن أ = 2\n    اطبع أ\n");
    assert_eq!(c.matches("    {\n").count(), 2, "{c}");
    // `انتظر` stays reserved inside expressions
    let r = crate::parser::parse("ليكن س = انتظر\n", FileId(0));
    assert!(r.unwrap_err().iter().any(|d| d.code == "P015"));
}

#[test]
fn simulator_runs_the_same_program() {
    use crate::Io;
    let mut sm = SourceMap::new();
    let id = sm.add("blink.l0", BLINK);
    let mut out: Vec<u8> = vec![];
    let mut inp: &[u8] = b"";
    crate::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.starts_with("المنفذ 2 ← مخرج\nبدأ الوميض\nالمنفذ 2 شغّال\nعداد 0\nانتظار 500 مللي ثانية\nالمنفذ 2 مطفأ\n"), "{text}");
    assert_eq!(text.matches("شغّال").count(), crate::stdlib::arduino::loop_rounds());
}

#[test]
fn literals_past_32_bits_are_long() {
    // Numeric promotion: a literal outside the 32-bit range fits Long or Float.
    let g = gen("ليكن ك = 2147483648\nليكن ص = 2147483647\nليكن س = -2147483648\nك = ك + 1\nاطبع ك\n");
    assert!(g.contains("int64_t") && g.contains("2147483648LL"), "{g}");
    assert!(g.contains("= 2147483647;"), "{g}");
    assert!(gen("ليكن ع = 9223372036854775807\nاطبع ع\n").contains("9223372036854775807LL"));
}

// ---- `و` / `أو` (قرارات/تقصير-و-أو.md): C's `&&` and `||` short-circuit, left to right ----

#[test]
fn and_or_become_c_and_or_in_order() {
    let out = gen("ليكن س = 0\nإذا س لا يساوي 0 و 10 // س أكبر من 1\n    قل 1\nإذا س يساوي 0 أو 10 // س أكبر من 1\n    قل 2\n");
    assert!(out.contains("&&") && out.contains("||"), "{out}");
    let a = out.find("&&").unwrap();
    assert!(out[..a].contains("!= 0"), "{out}");
}
