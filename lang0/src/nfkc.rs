//! NFKC (Unicode normalization form KC) for identifiers, with compact tables.
//!
//! It replaces the `unicode-normalization` crate in the shipped build: that crate's lookup tables (perfect hashes with
//! 32-bit keys) were about 40 KB of gzip in the web core; the same data as delta-coded varint streams (`nfkc.bin`) is
//! about 11 KB. The result is identical: `tests/nfkc_oracle.rs` compares this module with the crate (still a
//! dev-dependency) on every scalar value, on all Hangul syllables and on millions of random strings made of the
//! characters that matter. The data comes from the crate's tables (Unicode 18), written by `scripts/gen_nfkc.py`
//! (see there for the stream format); it is Unicode data under the Unicode-3.0 licence, like the crate's.
//!
//! The algorithm is the standard one: full compatibility decomposition (Hangul syllables by arithmetic), canonical
//! ordering of each run of non-starters (stable sort by combining class), then canonical composition.

use std::sync::OnceLock;

static BLOB: &[u8] = include_bytes!("nfkc.bin");

struct Tables {
    /// sorted chars that have a decomposition; `off[i]..off[i + 1]` is the slice of `chars` that char `i` becomes
    keys: Vec<u32>,
    off: Vec<u32>,
    chars: Vec<char>,
    /// (first, last, class) runs of chars with a nonzero combining class
    classes: Vec<(u32, u32, u8)>,
    /// ((a << 32) | b, composite), sorted by key
    pairs: Vec<(u64, char)>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn done(&self) -> bool {
        self.0.is_empty()
    }
    fn num(&mut self) -> u32 {
        let (mut n, mut shift) = (0u32, 0);
        loop {
            let b = self.0[0];
            self.0 = &self.0[1..];
            n |= u32::from(b & 0x7F) << shift;
            if b < 0x80 {
                return n;
            }
            shift += 7;
        }
    }
    /// zigzag delta applied to `base`
    fn delta(&mut self, base: u32) -> u32 {
        let z = self.num();
        if z & 1 == 0 { base.wrapping_add(z >> 1) } else { base.wrapping_sub((z >> 1) + 1) }
    }
}

fn ch(n: u32) -> char {
    char::from_u32(n).unwrap_or('\u{FFFD}')
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut head = Reader(BLOB);
        let lens: [usize; 8] = std::array::from_fn(|_| head.num() as usize);
        let mut rest = head.0;
        let mut streams = lens.map(|n| {
            let (s, r) = rest.split_at(n);
            rest = r;
            Reader(s)
        });
        let [mk, ml, mf, mr, cc, pa, pb, pc] = &mut streams;
        let (mut keys, mut off, mut chars) = (Vec::new(), vec![0], Vec::new());
        let (mut key, mut first) = (0u32, 0u32);
        while !mk.done() {
            key = key.wrapping_add(mk.num() + 1);
            first = mf.delta(first);
            keys.push(key);
            chars.push(ch(first));
            for _ in 0..ml.num() {
                chars.push(ch(mr.num()));
            }
            off.push(chars.len() as u32);
        }
        let mut classes = Vec::new();
        let mut end = 0u32;
        while !cc.done() {
            let start = end + cc.num();
            let class = cc.0[0];
            cc.0 = &cc.0[1..];
            end = start + cc.num();
            classes.push((start, end, class));
        }
        let mut pairs = Vec::new();
        let mut a = 0u32;
        while !pa.done() {
            a += pa.num();
            let b = pb.num();
            pairs.push(((u64::from(a) << 32) | u64::from(b), ch(pc.delta(a))));
        }
        Tables { keys, off, chars, classes, pairs }
    })
}

fn class_of(t: &Tables, c: char) -> u8 {
    let c = c as u32;
    let i = t.classes.partition_point(|r| r.1 < c);
    match t.classes.get(i) {
        Some(&(first, _, class)) if first <= c => class,
        _ => 0,
    }
}

// Hangul syllables (Unicode chapter 3.12), by arithmetic.
const S_BASE: u32 = 0xAC00;
const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11A7;
const V_COUNT: u32 = 21;
const T_COUNT: u32 = 28;
const N_COUNT: u32 = V_COUNT * T_COUNT;
const S_COUNT: u32 = 19 * N_COUNT;

fn compose(t: &Tables, a: char, b: char) -> Option<char> {
    let (a, b) = (a as u32, b as u32);
    if (L_BASE..L_BASE + 19).contains(&a) && (V_BASE..V_BASE + V_COUNT).contains(&b) {
        return char::from_u32(S_BASE + ((a - L_BASE) * V_COUNT + (b - V_BASE)) * T_COUNT);
    }
    if (S_BASE..S_BASE + S_COUNT).contains(&a) && (a - S_BASE) % T_COUNT == 0 && (T_BASE + 1..T_BASE + T_COUNT).contains(&b) {
        return char::from_u32(a + (b - T_BASE));
    }
    let key = (u64::from(a) << 32) | u64::from(b);
    t.pairs.binary_search_by_key(&key, |p| p.0).ok().map(|i| t.pairs[i].1)
}

/// The NFKC form of `s`.
pub fn nfkc(s: &str) -> String {
    if s.is_ascii() {
        return s.to_string();
    }
    let t = tables();
    // 1. full compatibility decomposition, each char with its class
    let mut buf: Vec<(u8, char)> = Vec::with_capacity(s.len());
    for c in s.chars() {
        let n = c as u32;
        if n < 0x80 {
            buf.push((0, c));
        } else if (S_BASE..S_BASE + S_COUNT).contains(&n) {
            let i = n - S_BASE;
            buf.push((0, ch(L_BASE + i / N_COUNT)));
            buf.push((0, ch(V_BASE + i % N_COUNT / T_COUNT)));
            if i % T_COUNT != 0 {
                buf.push((0, ch(T_BASE + i % T_COUNT)));
            }
        } else if let Ok(k) = t.keys.binary_search(&n) {
            for &d in &t.chars[t.off[k] as usize..t.off[k + 1] as usize] {
                buf.push((class_of(t, d), d));
            }
        } else {
            buf.push((class_of(t, c), c));
        }
    }
    // 2. canonical ordering: stable sort of every run of non-starters
    let mut i = 0;
    while i < buf.len() {
        if buf[i].0 == 0 {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < buf.len() && buf[j].0 != 0 {
            j += 1;
        }
        // (not the standard sort: its own copy for this type is 3 KB of the wasm; a run of marks in a name is a few)
        crate::small_sort::sort_small(&mut buf[i..j], |a, b| a.0.cmp(&b.0));
        i = j;
    }
    // 3. canonical composition
    let mut out = String::with_capacity(s.len());
    let mut composee: Option<char> = None;
    let mut last: Option<u8> = None;
    let mut pending: Vec<char> = Vec::new();
    for (class, c) in buf {
        let Some(k) = composee else {
            if class != 0 {
                out.push(c);
            } else {
                composee = Some(c);
            }
            continue;
        };
        match last {
            Some(l) if l >= class => {
                // blocked from the composee
                if class == 0 {
                    out.push(k);
                    out.extend(pending.drain(..));
                    composee = Some(c);
                    last = None;
                } else {
                    pending.push(c);
                    last = Some(class);
                }
            }
            _ => match compose(t, k, c) {
                Some(r) => composee = Some(r),
                None if class == 0 && last.is_none() => {
                    out.push(k);
                    composee = Some(c);
                }
                None => {
                    pending.push(c);
                    last = Some(class);
                }
            },
        }
    }
    out.extend(composee);
    out.extend(pending);
    out
}
