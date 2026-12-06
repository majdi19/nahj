//! A string-keyed map that keeps its values in a Vec and only the key -> position table in a HashMap.
//! Every `HashMap<String, V>` with a different `V` compiles its own copy of the hash table code (about 2 KB each);
//! with this type they all share the one `HashMap<String, usize>`. Lookups stay O(1). Iteration is in insertion order.

use std::collections::HashMap;
use std::ops::Index;

#[derive(Clone)]
pub struct SMap<V> {
    pos: HashMap<String, usize>,
    vals: Vec<V>,
}

impl<V> Default for SMap<V> {
    fn default() -> Self {
        SMap { pos: HashMap::new(), vals: Vec::new() }
    }
}

impl<V> SMap<V> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self, k: &str) -> Option<&V> {
        self.pos.get(k).map(|&i| &self.vals[i])
    }
    pub fn contains_key(&self, k: &str) -> bool {
        self.pos.contains_key(k)
    }
    /// Inserts, replacing the value of an existing key.
    pub fn insert(&mut self, k: String, v: V) {
        match self.pos.get(&k) {
            Some(&i) => self.vals[i] = v,
            None => {
                self.pos.insert(k, self.vals.len());
                self.vals.push(v);
            }
        }
    }
    /// The value of `k`, adding `V::default()` first when it is missing.
    pub fn get_or_default(&mut self, k: &str) -> &mut V
    where
        V: Default,
    {
        let i = match self.pos.get(k) {
            Some(&i) => i,
            None => {
                self.pos.insert(k.to_string(), self.vals.len());
                self.vals.push(V::default());
                self.vals.len() - 1
            }
        };
        &mut self.vals[i]
    }
    pub fn get_mut(&mut self, k: &str) -> Option<&mut V> {
        self.pos.get(k).map(|&i| &mut self.vals[i])
    }
    /// (key, value) pairs in no particular order, like a HashMap.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &V)> {
        self.pos.iter().map(|(k, &i)| (k, &self.vals[i]))
    }
    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.pos.keys()
    }
    pub fn values_mut(&mut self) -> std::slice::IterMut<'_, V> {
        self.vals.iter_mut()
    }
    pub fn values(&self) -> std::slice::Iter<'_, V> {
        self.vals.iter()
    }
}

impl<V> FromIterator<(String, V)> for SMap<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(it: I) -> Self {
        let mut m = SMap::new();
        for (k, v) in it {
            m.insert(k, v);
        }
        m
    }
}

impl<V> Index<&str> for SMap<V> {
    type Output = V;
    fn index(&self, k: &str) -> &V {
        self.get(k).expect("SMap: no entry for key")
    }
}

impl<V> Index<&String> for SMap<V> {
    type Output = V;
    fn index(&self, k: &String) -> &V {
        self.get(k).expect("SMap: no entry for key")
    }
}
