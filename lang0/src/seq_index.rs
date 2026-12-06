//! The hidden membership index of a list (piece «فهرس», A2): `س ضمن ق` on a long list that is searched again and again
//! answers from a hash set instead of walking the list. The memory lives in the list itself (`seq::List`): `push` keeps it,
//! every other way to change the content drops it, and a copy starts without it. No program can see it; the answer is
//! always the one a walk with `values_eq` gives.
//!
//! When it is built: the list has at least `MIN_LEN` elements, `BUILD_AFTER` searches walked it since it last changed in
//! some way other than an append (building costs about as much as a score of walks, so a list that changes between every few
//! searches never pays for it), all its elements are of a kind with a hash key, and no memory limit is set.
//! The kinds: integers, floats, texts, booleans, unit. Equality is the language's: an integer equals the float with the
//! same value (so both have one key), `-0.0` is `0.0`, `NaN` equals nothing (it is not stored, and a search for it is
//! `false`). Anything else in the list (a big integer, a list, a dictionary, a struct...) means no index for that list.

use std::cell::Cell;
use std::collections::HashSet;

use crate::value::{Text, Value};

const MIN_LEN: usize = crate::seq::INDEX_MIN;
const BUILD_AFTER: u16 = 24;

#[derive(PartialEq, Eq, Hash)]
enum K {
    Int(i64),
    /// The bits of a float that is not a whole number in the range of `i64`.
    Float(u64),
    Str(Text),
    Bool(bool),
    Unit,
}

enum Probe {
    Key(K),
    /// equal to nothing, itself included
    Never,
    /// no key: the list is walked
    Other,
}

fn probe(v: &Value) -> Probe {
    match v {
        Value::Int(i) => Probe::Key(K::Int(*i)),
        Value::Float(f) => {
            if f.is_nan() {
                Probe::Never
            } else if f.fract() == 0.0 && *f >= -9223372036854775808.0 && *f < 9223372036854775808.0 {
                Probe::Key(K::Int(*f as i64))
            } else {
                Probe::Key(K::Float(f.to_bits()))
            }
        }
        Value::Str(s) => Probe::Key(K::Str(s.clone())),
        Value::Bool(b) => Probe::Key(K::Bool(*b)),
        Value::Unit => Probe::Key(K::Unit),
        _ => Probe::Other,
    }
}

#[derive(Default)]
struct State {
    /// walks since the list last changed other than by an append
    walks: u16,
    /// every element has a key (or is a `NaN`), and these are the keys
    set: Option<HashSet<K>>,
    /// an element without a key: no index until the list changes
    failed: bool,
}

/// The slot inside `seq::List` (8 bytes while empty).
#[derive(Default)]
pub struct Slot(Cell<Option<Box<State>>>);

/// A copy of a list is about to differ from it: it starts with nothing.
impl Clone for Slot {
    fn clone(&self) -> Self {
        Slot::default()
    }
}

impl Slot {
    /// `x ضمن list`: the answer of a walk over `list`.
    #[inline]
    pub fn contains(&self, list: &[Value], x: &Value) -> bool {
        if list.len() < MIN_LEN {
            return crate::seq::walk_has(list, x);
        }
        self.long(list, x)
    }

    #[inline(never)]
    fn long(&self, list: &[Value], x: &Value) -> bool {
        let walk = || crate::seq::walk_has(list, x);
        if crate::stdlib::mem::limited() {
            return walk();
        }
        let k = match probe(x) {
            Probe::Key(k) => k,
            Probe::Never => return false,
            Probe::Other => return walk(),
        };
        let mut st = self.0.take().unwrap_or_default();
        let found = match &st.set {
            Some(set) => set.contains(&k),
            None if st.failed => walk(),
            None => {
                st.walks += 1;
                if st.walks < BUILD_AFTER {
                    walk()
                } else {
                    match build(list) {
                        Some(set) => {
                            let r = set.contains(&k);
                            st.set = Some(set);
                            r
                        }
                        None => {
                            st.failed = true;
                            walk()
                        }
                    }
                }
            }
        };
        self.0.set(Some(st));
        found
    }

    /// `x` was appended to the list.
    #[inline]
    pub fn pushed(&mut self, x: &Value) {
        if let Some(st) = self.0.get_mut() {
            Self::keep(st, x);
        }
    }

    #[cold]
    fn keep(st: &mut State, x: &Value) {
        if let Some(set) = &mut st.set {
            match probe(x) {
                Probe::Key(k) => {
                    set.insert(k);
                }
                Probe::Never => {}
                Probe::Other => {
                    st.set = None;
                    st.failed = true;
                }
            }
        }
    }

    /// The content changed some other way than by an append.
    #[inline]
    pub fn forget(&mut self) {
        if self.0.get_mut().is_some() {
            *self.0.get_mut() = None;
        }
    }
}

fn build(list: &[Value]) -> Option<HashSet<K>> {
    let mut set = HashSet::with_capacity(list.len() * 2);
    for v in list {
        match probe(v) {
            Probe::Key(k) => {
                set.insert(k);
            }
            Probe::Never => {}
            Probe::Other => return None,
        }
    }
    Some(set)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::values_eq;

    fn walk(list: &[Value], x: &Value) -> bool {
        list.iter().any(|y| values_eq(y, x))
    }

    /// Every probe gives the answer of a walk, once the index exists.
    fn agrees(list: &[Value], probes: &[Value]) {
        let slot = Slot::default();
        for _ in 0..BUILD_AFTER + 2 {
            slot.contains(list, &Value::Int(-424242));
        }
        for (i, p) in probes.iter().enumerate() {
            assert_eq!(slot.contains(list, p), walk(list, p), "probe number {i}");
        }
    }

    fn filled() -> Vec<Value> {
        (1..=40).map(Value::Int).collect()
    }

    #[test]
    fn nan_zero_and_the_edges_of_i64() {
        let mut l = filled();
        l.push(Value::Float(f64::NAN));
        l.push(Value::Float(-0.0));
        l.push(Value::Float(9007199254740992.0));
        l.push(Value::Float(9.3e18));
        l.push(Value::Float(-9223372036854775808.0));
        l.push(Value::Float(f64::INFINITY));
        agrees(
            &l,
            &[
                Value::Float(f64::NAN),
                Value::Int(0),
                Value::Float(0.0),
                Value::Float(-0.0),
                Value::Int(9007199254740992),
                Value::Int(9007199254740993),
                Value::Float(9007199254740992.0),
                Value::Float(9.3e18),
                Value::Int(i64::MIN),
                Value::Int(i64::MAX),
                Value::Float(9223372036854775808.0),
                Value::Float(f64::INFINITY),
                Value::Float(f64::NEG_INFINITY),
                Value::Float(7.0),
                Value::Float(7.5),
                Value::Bool(true),
                Value::Unit,
            ],
        );
    }

    #[test]
    fn an_element_without_a_key_leaves_the_walk() {
        let mut l = filled();
        l.push(Value::list(vec![Value::Int(1)]));
        agrees(&l, &[Value::Int(5), Value::list(vec![Value::Int(1)]), Value::Int(99)]);
    }

    #[test]
    fn push_keeps_the_index_and_other_changes_drop_it() {
        let mut list = crate::seq::List::from(filled());
        for _ in 0..BUILD_AFTER + 1 {
            assert!(crate::seq::list_contains(&list, &Value::Int(3)));
        }
        list.push(Value::Int(500));
        assert!(crate::seq::list_contains(&list, &Value::Int(500)));
        list.push(Value::Float(2.5));
        assert!(crate::seq::list_contains(&list, &Value::Float(2.5)));
        assert!(!crate::seq::list_contains(&list, &Value::Int(501)));
        list[0] = Value::Int(900);
        assert!(!crate::seq::list_contains(&list, &Value::Int(1)));
        assert!(crate::seq::list_contains(&list, &Value::Int(900)));
        let copy = list.clone();
        list.push(Value::Int(1234));
        assert!(!crate::seq::list_contains(&copy, &Value::Int(1234)));
    }
}
