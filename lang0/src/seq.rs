//! The containers behind `Value::Str` / `List` / `Dict`, without the quadratic traps (piece «سلاسل», قرارات/قطع.md):
//!
//! * `List`: a `Vec` with a start offset, so removing the FIRST element is O(1) (amortised);
//! * `Dict`: insertion-ordered, a removed entry leaves a tombstone instead of shifting all the later ones;
//! * `TextBuf`: the text of a string plus, for long ones, an index of its grapheme clusters, so `طول` and `عنصر` are
//!   O(1) instead of walking the whole string every time.
//!
//! The web core (wasm) keeps the plain dictionary (build.rs): that trap is the rare one and the size budget is tight.
//!
//! Nothing here is observable by a program. The feature `plain-seq` swaps in the plain types (`Vec`, `IndexMap`, no
//! text index): the removal test of the piece, and the "before" side of its benchmarks.

#![cfg_attr(any(plain_text, plain_list, plain_dict), allow(dead_code))]

#[cfg(not(plain_text))]
use std::cell::OnceCell;

use unicode_segmentation::UnicodeSegmentation;

use crate::value::{Key, Value};

// ---------------------------------------------------------------- list

#[cfg(plain_list)]
pub type List = Vec<Value>;

/// `v[..head]` are the already removed front slots (all `Unit`); the list is `v[head..]`.
#[cfg(not(plain_list))]
#[derive(Clone, Default)]
pub struct List {
    v: Vec<Value>,
    /// Web (and any build without the native pieces): the front offset sits in the list itself.
    #[cfg(not(live))]
    head: usize,
    /// Native: one pointer for everything few lists need (the front offset and the two caches), so that a list costs 8 bytes
    /// more than a `Vec` and not 24.
    #[cfg(live)]
    ext: std::cell::OnceCell<Box<Ext>>,
}

#[cfg(all(live, not(plain_list)))]
#[derive(Clone, Default)]
struct Ext {
    head: usize,
    /// What aggregates remembered about the elements (piece «حي», `live.rs`): kept by `push`, dropped by any other change.
    live: crate::live::Slot,
    /// The hidden membership index (piece «فهرس», `seq_index.rs`): kept by `push`, dropped by any other change.
    #[cfg(index)]
    idx: crate::seq_index::Slot,
}

#[cfg(not(plain_list))]
mod list {
    use super::{List, Value};

    /// Dead front slots are reclaimed once there are this many AND they are at least half of the buffer.
    const RECLAIM: usize = 32;

    impl From<Vec<Value>> for List {
        fn from(v: Vec<Value>) -> List {
            List {
                v,
                #[cfg(not(live))]
                head: 0,
                #[cfg(live)]
                ext: Default::default(),
            }
        }
    }

    impl std::ops::Deref for List {
        type Target = [Value];
        #[inline]
        fn deref(&self) -> &[Value] {
            &self.v[self.head()..]
        }
    }

    impl std::ops::DerefMut for List {
        #[inline]
        fn deref_mut(&mut self) -> &mut [Value] {
            self.forget();
            let h = self.head();
            &mut self.v[h..]
        }
    }

    impl List {
        #[cfg(not(live))]
        #[inline]
        fn head(&self) -> usize {
            self.head
        }

        #[cfg(not(live))]
        fn set_head(&mut self, h: usize) {
            self.head = h;
        }

        #[cfg(not(live))]
        fn forget(&mut self) {}

        #[cfg(live)]
        #[inline]
        fn head(&self) -> usize {
            match self.ext.get() {
                None => 0,
                Some(e) => e.head,
            }
        }

        #[cfg(live)]
        fn set_head(&mut self, h: usize) {
            self.ext.get_or_init(Default::default);
            if let Some(e) = self.ext.get_mut() {
                e.head = h;
            }
        }

        /// The content is about to change some other way than by an append: what was remembered goes.
        #[cfg(live)]
        #[inline]
        fn forget(&mut self) {
            if let Some(e) = self.ext.get_mut() {
                e.live.forget();
                #[cfg(index)]
                e.idx.forget();
            }
        }

        #[cfg(live)]
        pub(crate) fn live(&self) -> &crate::live::Slot {
            &self.ext.get_or_init(Default::default).live
        }

        #[cfg(index)]
        pub(super) fn idx(&self) -> &crate::seq_index::Slot {
            &self.ext.get_or_init(Default::default).idx
        }

        #[inline]
        pub fn push(&mut self, x: Value) {
            #[cfg(index)]
            if let Some(e) = self.ext.get_mut() {
                e.idx.pushed(&x);
            }
            self.v.push(x);
        }

        /// Like `Vec::remove` (panics past the end).
        pub fn remove(&mut self, k: usize) -> Value {
            self.forget();
            let h = self.head();
            if k != 0 || self.v.len() == h + 1 {
                return self.v.remove(h + k);
            }
            let x = std::mem::replace(&mut self.v[h], Value::Unit);
            let h = h + 1;
            if h >= RECLAIM && h * 2 >= self.v.len() {
                self.v = self.v.split_off(h);
                self.set_head(0);
            } else {
                self.set_head(h);
            }
            x
        }
    }
}

/// Lists shorter than this are never indexed (`seq_index.rs`).
pub const INDEX_MIN: usize = 32;

/// The walk: one function for every way into it, so its loop does not depend on where a caller inlined it.
/// Same answer as `values_eq` on every element; a searched integer or text gets a loop of its own (the elements of another kind
/// are skipped without the general comparison).
#[inline(never)]
pub fn walk_has(l: &[Value], x: &Value) -> bool {
    use crate::value::values_eq;
    match x {
        Value::Int(i) => l.iter().any(|y| match y {
            Value::Int(j) => i == j,
            Value::Float(_) => values_eq(y, x),
            _ => false,
        }),
        Value::Str(s) => l.iter().any(|y| matches!(y, Value::Str(t) if s == t)),
        _ => l.iter().any(|y| values_eq(y, x)),
    }
}

/// `x ضمن list`: the answer of a walk with `values_eq`; a long list that is searched again and again answers from its hidden index.
#[cfg(all(index, not(plain_list)))]
#[inline]
pub fn list_contains(l: &List, x: &Value) -> bool {
    // a short list never has an index: no slot is made for it
    if l.len() < INDEX_MIN {
        return walk_has(l, x);
    }
    l.idx().contains(l, x)
}

#[cfg(not(all(index, not(plain_list))))]
pub fn list_contains(l: &List, x: &Value) -> bool {
    l.iter().any(|y| crate::value::values_eq(y, x))
}

// ---------------------------------------------------------------- dict

#[cfg(plain_dict)]
pub type Dict = indexmap::IndexMap<Key, Value>;

/// `map` holds the live entries in insertion order, with `dead` tombstones (`Key::Gone`) among them.
#[cfg(not(plain_dict))]
#[derive(Clone, Default)]
pub struct Dict {
    map: indexmap::IndexMap<Key, Value>,
    dead: u32,
}

#[cfg(not(plain_dict))]
mod dict {
    use super::{Dict, Key, Value};

    /// Up to this many entries a removal simply shifts the later ones (no tombstones in small dictionaries).
    const SMALL: usize = 64;

    fn live(e: &(&Key, &Value)) -> bool {
        !matches!(e.0, Key::Gone(_))
    }

    impl Dict {
        #[inline]
        pub fn len(&self) -> usize {
            self.map.len() - self.dead as usize
        }
        #[inline]
        pub fn get(&self, k: &Key) -> Option<&Value> {
            self.map.get(k)
        }
        #[inline]
        pub fn get_mut(&mut self, k: &Key) -> Option<&mut Value> {
            self.map.get_mut(k)
        }
        #[inline]
        pub fn contains_key(&self, k: &Key) -> bool {
            self.map.contains_key(k)
        }
        #[inline]
        pub fn insert(&mut self, k: Key, v: Value) -> Option<Value> {
            self.map.insert(k, v)
        }
        pub fn iter(&self) -> impl Iterator<Item = (&Key, &Value)> {
            self.map.iter().filter(live)
        }
        pub fn keys(&self) -> impl Iterator<Item = &Key> {
            self.iter().map(|e| e.0)
        }
        pub fn values(&self) -> impl Iterator<Item = &Value> {
            self.iter().map(|e| e.1)
        }

        /// Removes `k`, keeping the order of the others. Amortised O(1): the entry is swapped for a tombstone.
        pub fn shift_remove(&mut self, k: &Key) -> Option<Value> {
            if self.map.len() <= SMALL {
                return self.map.shift_remove(k);
            }
            let i = self.map.get_index_of(k)?;
            // `dead` only goes down when every tombstone goes, so the new tombstone's number is free
            self.map.insert(Key::Gone(self.dead), Value::Unit);
            let (_, v) = self.map.swap_remove_index(i)?;
            self.dead += 1;
            if self.dead as usize * 2 > self.map.len() {
                // by `insert` into an empty map: `retain` would be one more large function in the wasm (budgets.json)
                for (k, v) in std::mem::take(&mut self.map) {
                    if !matches!(k, Key::Gone(_)) {
                        self.map.insert(k, v);
                    }
                }
                self.dead = 0;
            }
            Some(v)
        }
    }

    impl FromIterator<(Key, Value)> for Dict {
        fn from_iter<I: IntoIterator<Item = (Key, Value)>>(it: I) -> Dict {
            Dict { map: it.into_iter().collect(), dead: 0 }
        }
    }
}

// ---------------------------------------------------------------- text

/// Strings shorter than this (in bytes) are walked every time: that is cheaper than keeping an index.
#[cfg(not(slim_text))]
const SHORT: usize = 64;
/// One saved position every `STRIDE` clusters.
const STRIDE: usize = 32;

#[derive(Clone)]
pub struct Index {
    /// All ASCII: positions are bytes (the rule of the language for such strings, `\r\n` included).
    ascii: bool,
    /// Number of clusters, and the byte offset of the last one (non-ASCII only).
    len: usize,
    last: usize,
    /// Byte offset of clusters 0, STRIDE, 2*STRIDE, ...
    marks: Vec<u32>,
}

impl Index {
    /// Adds the clusters of `s[from..]`; `from` is a cluster boundary.
    fn scan(&mut self, s: &str, from: usize) {
        for (off, _) in s[from..].grapheme_indices(true) {
            if self.len % STRIDE == 0 {
                self.marks.push((from + off) as u32);
            }
            self.len += 1;
            self.last = from + off;
        }
    }

    fn new(s: &str) -> Index {
        let mut ix = Index { ascii: s.is_ascii(), len: 0, last: 0, marks: Vec::new() };
        if !ix.ascii {
            ix.scan(s, 0);
        }
        ix
    }
}

#[cfg(not(slim_text))]
#[derive(Clone)]
pub struct TextBuf {
    s: String,
    #[cfg(not(plain_text))]
    ix: OnceCell<Box<Index>>,
}

/// Native: three words, like a `String`, so many short texts cost what they did before the index existed. A text of
/// `LONG` bytes or more moves into a box that has room for the index; shorter ones are walked.
#[cfg(slim_text)]
#[derive(Clone)]
pub struct TextBuf(Repr);

#[cfg(slim_text)]
#[derive(Clone)]
enum Repr {
    Short(String),
    Long(Box<(String, OnceCell<Box<Index>>)>),
}

#[cfg(slim_text)]
const LONG: usize = 256;

/// Number of grapheme clusters, walking the string (an all-ASCII string counts its bytes).
pub fn str_len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.graphemes(true).count()
    }
}

/// Cluster `k` (0-based, `k < str_len(s)`), walking the string.
pub fn str_nth(s: &str, k: usize) -> &str {
    if s.is_ascii() {
        &s[k..k + 1]
    } else {
        s.graphemes(true).nth(k).unwrap_or("")
    }
}

impl TextBuf {
    #[cfg(not(slim_text))]
    pub fn new(s: String) -> TextBuf {
        TextBuf {
            s,
            #[cfg(not(plain_text))]
            ix: OnceCell::new(),
        }
    }

    #[cfg(slim_text)]
    pub fn new(s: String) -> TextBuf {
        TextBuf(if s.len() < LONG { Repr::Short(s) } else { Repr::Long(Box::new((s, OnceCell::new()))) })
    }

    #[cfg(not(slim_text))]
    #[inline]
    pub fn as_str(&self) -> &str {
        &self.s
    }

    #[cfg(slim_text)]
    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Short(s) => s,
            Repr::Long(b) => &b.0,
        }
    }

    #[cfg(plain_text)]
    fn index(&self) -> Option<&Index> {
        None
    }

    #[cfg(not(any(plain_text, slim_text)))]
    fn index(&self) -> Option<&Index> {
        if self.s.len() < SHORT || self.s.len() > u32::MAX as usize {
            return None;
        }
        Some(self.ix.get_or_init(|| Box::new(Index::new(&self.s))))
    }

    #[cfg(slim_text)]
    fn index(&self) -> Option<&Index> {
        match &self.0 {
            Repr::Long(b) if b.0.len() <= u32::MAX as usize => Some(b.1.get_or_init(|| Box::new(Index::new(&b.0)))),
            _ => None,
        }
    }

    /// `طول`.
    pub fn count(&self) -> usize {
        match self.index() {
            Some(ix) if ix.ascii => self.as_str().len(),
            Some(ix) => ix.len,
            None => str_len(self.as_str()),
        }
    }

    /// `عنصر`: cluster `k` (0-based, `k < count()`).
    pub fn nth(&self, k: usize) -> &str {
        let s = self.as_str();
        match self.index() {
            Some(ix) if ix.ascii => &s[k..k + 1],
            Some(ix) => match ix.marks.get(k / STRIDE) {
                Some(&m) => s[m as usize..].graphemes(true).nth(k % STRIDE).unwrap_or(""),
                None => "",
            },
            None => str_nth(s, k),
        }
    }

    /// Appends, and brings the index (if any) up to date: only the old last cluster can change by what follows it.
    #[cfg(not(slim_text))]
    pub fn push_str(&mut self, add: &str) {
        self.s.push_str(add);
        #[cfg(not(plain_text))]
        keep_index(&mut self.ix, &self.s, add);
    }

    #[cfg(slim_text)]
    pub fn push_str(&mut self, add: &str) {
        match &mut self.0 {
            Repr::Short(s) => {
                s.push_str(add);
                if s.len() >= LONG {
                    let s = std::mem::take(s);
                    *self = TextBuf::new(s);
                }
            }
            Repr::Long(b) => {
                let (s, ix) = &mut **b;
                s.push_str(add);
                keep_index(ix, s, add);
            }
        }
    }
}

/// Brings an index up to date after `add` was appended to give `s`.
#[cfg(not(plain_text))]
fn keep_index(cell: &mut OnceCell<Box<Index>>, s: &str, add: &str) {
    if let Some(ix) = cell.get_mut() {
        if s.len() > u32::MAX as usize || (ix.ascii && !add.is_ascii()) {
            cell.take(); // rebuilt when next asked for (once: it can only stop being ASCII once)
        } else if !ix.ascii && !add.is_empty() {
            ix.len -= 1;
            if ix.len % STRIDE == 0 {
                ix.marks.pop();
            }
            let from = ix.last;
            ix.scan(s, from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small deterministic generator (no dependency).
    struct Rng(u64);
    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    /// Pieces that join with their neighbours: harakat, ZWJ emoji, flags, CR LF, Hangul jamo, Indic virama.
    const PIECES: &[&str] = &["a", "Z", " ", "\r", "\n", "ب", "\u{064E}", "\u{0651}", "لا", "\u{200D}", "👨", "👩", "🇯", "🇴", "é", "\u{0301}", "ᄀ", "ᅡ", "क", "\u{094D}", "ष"];

    #[test]
    fn index_matches_the_walk() {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        for round in 0..600 {
            // half the rounds start ASCII, to pass through the ASCII -> Unicode change
            let pool = if round % 2 == 0 { 5 } else { PIECES.len() };
            let mut t = TextBuf::new(String::new());
            let mut model = String::new();
            for step in 0..60 {
                let pool = if step > 40 { PIECES.len() } else { pool };
                let mut add = String::new();
                for _ in 0..rng.below(12) {
                    add.push_str(PIECES[rng.below(pool)]);
                }
                t.push_str(&add);
                model.push_str(&add);
                let n = str_len(&model);
                assert_eq!(t.count(), n, "count of {model:?}");
                if n > 0 {
                    for k in [0, n - 1, rng.below(n), rng.below(n)] {
                        assert_eq!(t.nth(k), str_nth(&model, k), "cluster {k} of {model:?}");
                    }
                }
            }
        }
    }

    #[cfg(not(plain_list))]
    #[test]
    fn list_matches_a_vec() {
        let mut rng = Rng(7);
        let (mut l, mut m) = (List::from(Vec::new()), Vec::<Value>::new());
        for i in 0..20_000 {
            match rng.below(10) {
                0..=4 => {
                    l.push(Value::Int(i));
                    m.push(Value::Int(i));
                }
                5..=7 if !m.is_empty() => assert!(l.remove(0) == m.remove(0)),
                8 if !m.is_empty() => {
                    let k = rng.below(m.len());
                    assert!(l.remove(k) == m.remove(k));
                }
                9 => {
                    l.reverse();
                    m.reverse();
                    assert!(l.clone()[..] == m[..]);
                }
                _ => {}
            }
            assert_eq!(l.len(), m.len());
        }
        assert!(l[..] == m[..]);
    }

    #[cfg(not(plain_dict))]
    #[test]
    fn dict_matches_an_ordered_map() {
        let mut rng = Rng(11);
        let (mut d, mut m) = (Dict::default(), indexmap::IndexMap::<Key, Value>::new());
        for i in 0..60_000 {
            // phases: mostly inserting, then mostly removing (so tombstones pile up and are compacted)
            let removing = (i / 5_000) % 2 == 1;
            let k = Key::Int(rng.below(700) as i64);
            if rng.below(10) < if removing { 8 } else { 3 } {
                let k = match rng.below(4) {
                    0 => m.keys().next().cloned().unwrap_or(k),
                    1 => m.keys().next_back().cloned().unwrap_or(k),
                    _ => k,
                };
                assert!(d.shift_remove(&k) == m.shift_remove(&k));
            } else {
                assert!(d.insert(k.clone(), Value::Int(i)) == m.insert(k, Value::Int(i)));
            }
            assert_eq!(d.len(), m.len());
            if i % 97 == 0 {
                assert!(d.iter().eq(m.iter()));
                assert!(d.clone().keys().eq(m.keys()));
            }
        }
        assert!(d.iter().eq(m.iter()));
    }
}
