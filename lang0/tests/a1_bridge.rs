//! Fix round F (page 01: «الجسر مع بايثون: العدد الكبير بيبطّل كائن غامض»): integers of any size cross the Python bridge BY VALUE,
//! both ways, up to the size limit. Needs the `python` feature (Python 3.14 installed); without it the file is empty.
#![cfg(feature = "python")]

use lang0::span::SourceMap;
use lang0::Io;

fn run(src: &str) -> (String, Vec<&'static str>) {
    let mut sm = SourceMap::new();
    let id = sm.add("p.l0".to_string(), src.to_string());
    let mut inp: &[u8] = b"";
    let mut out: Vec<u8> = vec![];
    let r = lang0::run_source(&mut sm, id, &mut Io { input: &mut inp, out: &mut out });
    (String::from_utf8_lossy(&out).replace("\r\n", "\n"), r.err().map(|d| d.iter().map(|x| x.code).collect()).unwrap_or_default())
}

#[test]
fn big_integers_cross_the_bridge_in_both_directions() {
    let src = "\
ليكن م = حاول بايثون \"math\"
ليكن ب = حاول بايثون \"builtins\"
-- Python -> Nahj: a result beyond i64 is a Nahj integer (it prints, compares and computes), not an opaque object
اطبع نادِ \"factorial\" من م مع 30
ليكن ف = حاول نادِ \"factorial\" من م مع 30\nاطبع ف == 265252859812191058636308480000000
-- Nahj -> Python: a big argument arrives as the same Python int
اطبع نادِ \"isqrt\" من م مع (10 ^ 40)
اطبع نادِ \"abs\" من ب مع (0 - (3 ^ 100))
اطبع نادِ \"bit_length\" من (حاول خاصية \"int\" من ب) مع (2 ^ 200)
-- a round trip keeps the value, and the negative sign
اطبع نادِ \"int\" من ب مع \"-123456789012345678901234567890\"
ليكن ق = حاول نادِ \"pow\" من ب مع 7 مع 80\nاطبع ق == 7 ^ 80
";
    let (out, codes) = run(src);
    assert_eq!(codes, Vec::<&str>::new(), "{out}");
    let want = [
        "نجاح 265252859812191058636308480000000",
        "صح",
        "نجاح 100000000000000000000",
        "نجاح 515377520732011331036461129765621272702107522001",
        "نجاح 201",
    ];
    for (i, w) in want.iter().enumerate() {
        assert_eq!(out.lines().nth(i), Some(*w), "line {i}: {out}");
    }
    assert!(out.contains("نجاح -123456789012345678901234567890"), "{out}");
    assert_eq!(out.lines().last(), Some("صح"), "{out}");
}

#[test]
fn a_python_integer_over_the_size_limit_stays_an_opaque_object() {
    let src = "ليكن ب = حاول بايثون \"builtins\"\nاطبع نادِ \"pow\" من ب مع 2 مع 1000001\n";
    let (out, codes) = run(src);
    assert_eq!(codes, Vec::<&str>::new(), "{out}");
    assert!(out.contains("كائن بايثون"), "{out}");
}
