//! The compact NFKC (`lang0::nfkc`) against the `unicode-normalization` crate it replaced (the oracle).
//! The default run is sampled (fast in debug); `cargo test --release --test nfkc_oracle -- --ignored` runs every
//! pair of the interesting characters.

use lang0::nfkc::nfkc;
use unicode_normalization::char::{canonical_combining_class, decompose_compatible};
use unicode_normalization::UnicodeNormalization;

fn oracle(s: &str) -> String {
    s.nfkc().collect()
}

/// every char that decomposes or has a combining class, plus every char those decompose into
fn interesting() -> Vec<char> {
    let mut set = std::collections::BTreeSet::new();
    for n in 0..=0x10FFFFu32 {
        let Some(c) = char::from_u32(n) else { continue };
        let mut d = Vec::new();
        decompose_compatible(c, |x| d.push(x));
        if d != [c] || canonical_combining_class(c) != 0 {
            set.insert(c);
            set.extend(d);
        }
    }
    set.extend('a'..='z');
    set.extend('A'..='Z');
    set.extend("0123456789 _\u{627}\u{628}\u{644}".chars());
    set.into_iter().collect()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn every_scalar_alone() {
    let mut buf = String::new();
    for n in 0..=0x10FFFFu32 {
        let Some(c) = char::from_u32(n) else { continue };
        buf.clear();
        buf.push(c);
        assert_eq!(nfkc(&buf), oracle(&buf), "U+{n:04X}");
    }
}

#[test]
fn every_hangul_syllable_and_jamo_pairs() {
    for n in 0xAC00..0xAC00 + 11172u32 {
        let s = char::from_u32(n).unwrap().to_string();
        assert_eq!(nfkc(&s), oracle(&s), "U+{n:04X}");
    }
    let jamo: Vec<char> = (0x1100..0x1200u32).chain(0xAC00..0xAC00 + 11172).step_by(7).filter_map(char::from_u32).collect();
    for &a in &jamo {
        for &b in jamo.iter().step_by(3) {
            let s: String = [a, b, '\u{11A8}'].iter().collect();
            assert_eq!(nfkc(&s), oracle(&s), "{s:?}");
        }
    }
}

#[test]
fn random_strings_of_interesting_chars() {
    let set = interesting();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..400_000 {
        let len = 1 + rng.below(8);
        let s: String = (0..len).map(|_| set[rng.below(set.len())]).collect();
        assert_eq!(nfkc(&s), oracle(&s), "{:?}", s.chars().map(|c| c as u32).collect::<Vec<_>>());
    }
}

#[test]
fn starters_with_marks_sampled() {
    let set = interesting();
    let mut rng = Rng(12345);
    for _ in 0..300_000 {
        let a = set[rng.below(set.len())];
        let b = set[rng.below(set.len())];
        let s: String = [a, b].iter().collect();
        assert_eq!(nfkc(&s), oracle(&s), "{s:?}");
    }
}

#[test]
#[ignore]
fn all_pairs_of_interesting_chars() {
    let set = interesting();
    let mut s = String::new();
    for &a in &set {
        for &b in &set {
            s.clear();
            s.push(a);
            s.push(b);
            assert_eq!(nfkc(&s), oracle(&s), "{:?}", (a as u32, b as u32));
        }
    }
}

#[test]
fn arabic_and_mixed_identifiers() {
    for s in ["مرحبا", "ﻣﺮﺣﺒﺎ", "ﷲ", "x\u{0301}\u{0323}y", "ﬁle", "Å", "ｱｲｳ", "①②", "e\u{0301}\u{0300}\u{0323}", "\u{0627}\u{064B}\u{0653}"] {
        assert_eq!(nfkc(s), oracle(s), "{s:?}");
    }
}
