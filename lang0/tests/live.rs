//! The live piece (`src/live.rs`): with the switch on a program must print exactly what it prints with it off.

#![cfg(live)]

use lang0::config::{set_nahw_here, Nahw};
use lang0::span::SourceMap;
use lang0::Io;

fn run_one(src: &str, vm: bool, on: bool, fault: bool) -> (String, Vec<(&'static str, String, u32)>) {
    set_nahw_here(Some(Nahw { huwa: true, baad: false, hayy: on }));
    // every list is remembered, however short
    lang0::live::set_for_test(0, fault);
    let mut sm = SourceMap::new();
    let id = sm.add("p.nahj", src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let (r, _) = lang0::run_source_with(&mut sm, id, &mut Io { input: &mut inp, out: &mut out }, vm);
    set_nahw_here(None);
    let errors = match r {
        Ok(()) => vec![],
        Err(d) => d.iter().map(|x| (x.code, x.message.clone(), x.span.start)).collect(),
    };
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), errors)
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.below(items.len() as u64) as usize]
    }
}

/// A value to put in a list; floats whose sums depend on the order of the additions, and rarely a text (an error to meet).
fn value(r: &mut Rng) -> String {
    match r.below(40) {
        0 => "\"نص\"".to_string(),
        1..=4 => r.pick(&["0.1", "0.2", "0.3", "10000000000000000.0", "-10000000000000000.0", "2.5"]).to_string(),
        5 => r.pick(&["9223372036854775807", "123456789012345678901234567890"]).to_string(),
        n => (n as i64 - 15).to_string(),
    }
}

fn program(seed: u64) -> String {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut p = String::from(
        "عدّل زوّد ق مع ن\n    أضف ن إلى ق\nعدّل غيّر ق مع ن\n    ضع ن في ق عند 1\nليكن أ = قائمة 3 و 1 و 4\nليكن ب = أ\nالكل هو مجموع أ\nعرّف تقرير\n    اطبع مجموع أ\n    اطبع أكبر أ\nعرّف داخلي ن\n    ليكن م = ب\n    أضف ن إلى م\n    اطبع مجموع م\n    اطبع مجموع ب\n",
    );
    for _ in 0..(8 + r.below(30)) {
        let l = r.pick(&["أ", "ب"]);
        let other = if l == "أ" { "ب" } else { "أ" };
        let v = value(&mut r);
        let cmp = r.pick(&["أكبر من 2", "لا تقل عن 0", "أقل من 3", "تساوي 1", "أكبر من 0.2", "أكبر من -2", "تساوي \"نص\""]);
        let line = match r.below(22) {
            0..=4 => format!("أضف {v} إلى {l}"),
            5 => format!("إذا عدد {l} > 2\n    احذف {} من {l}", r.pick(&["1", "2", "3"])),
            6 => format!("ضع {v} في {l} عند {}", 1 + r.below(2)),
            7 => format!("{} {l}", r.pick(&["رتّب", "اعكس"])),
            8 => format!("{l} = {other}"),
            9 => format!("{} {l} مع {v}", r.pick(&["زوّد", "غيّر"])),
            10 => "تقرير".to_string(),
            11 => format!("داخلي {v}"),
            12 => "اطبع الكل".to_string(),
            13 => format!("اطبع متوسط {l}"),
            14 => format!("اطبع {} {l}", r.pick(&["أكبر", "أصغر"])),
            15 => format!("اطبع {l} التي {cmp}"),
            16 => format!("اطبع مجموع ({l} التي {cmp})"),
            17 => format!("ليكن م{0} = {l} التي {cmp}\nأضف 100 إلى م{0}\nاطبع مجموع م{0}\nاطبع مجموع ({l} التي {cmp})", r.below(1_000_000)),
            _ => format!("اطبع مجموع {l}"),
        };
        p.push_str(&line);
        p.push('\n');
    }
    p.push_str("اطبع مجموع أ\nاطبع مجموع ب\nاطبع أ\nاطبع ب\n");
    p
}

#[test]
fn random_programs_print_the_same_with_the_piece_on() {
    let before = lang0::live::reused();
    let (mut errors, mut clean) = (0, 0);
    for seed in 0..5000u64 {
        let p = program(seed);
        let vm = seed % 2 == 0;
        let off = run_one(&p, vm, false, false);
        let on = run_one(&p, vm, true, false);
        assert_eq!(off, on, "seed {seed} (vm {vm}):\n{p}");
        if off.1.is_empty() {
            clean += 1;
        } else {
            errors += 1;
            assert!(!off.1[0].0.starts_with('P'), "seed {seed}: a program that does not parse tests nothing: {:?}\n{p}", off.1);
        }
    }
    let after = lang0::live::reused();
    let reused = [0, 1, 2].map(|k| after[k] - before[k]);
    println!("clean {clean}, ending in an error {errors}, reads from a remembered state (sum, largest, filter) {reused:?}");
    assert!(clean > 1500 && errors > 200, "clean {clean} errors {errors}");
    assert!(reused.iter().all(|&n| n > 500), "the memory was hardly used: {reused:?}");
}

#[test]
fn the_comparison_catches_a_planted_bug() {
    let caught = (0..300u64).filter(|&seed| {
        let p = program(seed);
        run_one(&p, true, false, false) != run_one(&p, true, true, true)
    });
    let n = caught.count();
    println!("planted bug caught by {n} of 300 programs");
    assert!(n > 20, "{n}");
}

#[test]
fn nested_values_and_each_way_to_change_a_list() {
    for p in [
        "ليكن ق = قائمة (قائمة 1 و 2) و (قائمة 3)\nاطبع أكبر ق\nضع (قائمة 0) في ق عند 2\nاطبع أكبر ق\n",
        "ليكن ق = قائمة 5 و 1\nاطبع أصغر ق\nأضف 0 إلى ق\nاطبع أصغر ق\nاحذف 0 من ق\nاطبع أصغر ق\n",
        "ليكن ق = قائمة 0.1 و 0.2\nاطبع مجموع ق\nأضف 0.3 إلى ق\nاطبع مجموع ق\nأضف 10000000000000000.0 إلى ق\nأضف -10000000000000000.0 إلى ق\nاطبع مجموع ق\nاطبع متوسط ق\n",
        "ليكن ق = قائمة 3 و 7\nليكن ك = ق التي أكبر من 5\nأضف 9 إلى ق\nاطبع ق التي أكبر من 5\nاطبع ك\n",
        "ليكن ق = قائمة 3 و 7 و 9\nعرّف ف ن\n    اطبع طول (ق التي أكبر من 2)\n    ف (ن + 1)\nف 0\n",
        "ليكن ق = قائمة 1\nلكل ن من 2 إلى 200\n    أضف ن إلى ق\nاطبع مجموع ق\nكرر 150 مرات\n    احذف 1 من ق\n    أضف 1 إلى ق\n    اطبع مجموع ق\n    اطبع أكبر ق\n",
        "ليكن ق = قائمة \"ب\" و \"أ\"\nاطبع ق التي تساوي \"أ\"\nأضف \"أ\" إلى ق\nاطبع ق التي تساوي \"أ\"\nاطبع أصغر ق\n",
    ] {
        for vm in [false, true] {
            assert_eq!(run_one(p, vm, false, false), run_one(p, vm, true, false), "{p}");
        }
    }
}
