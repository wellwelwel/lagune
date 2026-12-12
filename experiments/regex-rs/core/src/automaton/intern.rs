//! Tables that number lists and keys in the order they first arrive

use crate::fx::{FxHashMap, hash_words};
use std::rc::Rc;

/// A value a run table can hold, compared and hashed by its bits
pub trait RunValue: Copy + PartialEq {
    fn word(self) -> u64;
}

impl RunValue for u32 {
    #[inline]
    fn word(self) -> u64 {
        self as u64
    }
}

impl RunValue for i32 {
    #[inline]
    fn word(self) -> u64 {
        self as u32 as u64
    }
}

impl RunValue for f64 {
    #[inline]
    fn word(self) -> u64 {
        (self + 0.0).to_bits()
    }
}

/// Numbers each distinct (class, list) pair in the order it is first added
pub struct RunTable<T: RunValue> {
    buckets: FxHashMap<u64, Vec<u32>>,
    pub klasses: Vec<i32>,
    pub runs: Vec<Rc<[T]>>,
}

impl<T: RunValue> Default for RunTable<T> {
    fn default() -> Self {
        Self {
            buckets: FxHashMap::default(),
            klasses: Vec::new(),
            runs: Vec::new(),
        }
    }
}

impl<T: RunValue> RunTable<T> {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn count(&self) -> usize {
        self.runs.len()
    }

    #[inline]
    fn hash(klass: i32, runs: &[T]) -> u64 {
        hash_words(klass, runs.iter().map(|value| value.word()))
    }

    fn find_hashed(&self, hash: u64, klass: i32, runs: &[T]) -> Option<u32> {
        self.buckets.get(&hash)?.iter().copied().find(|&id| {
            self.klasses[id as usize] == klass && *self.runs[id as usize] == *runs
        })
    }

    /// Finds the entry holding the same class and list
    pub fn find(&self, klass: i32, runs: &[T]) -> Option<u32> {
        self.find_hashed(Self::hash(klass, runs), klass, runs)
    }

    fn add_hashed(&mut self, hash: u64, klass: i32, runs: &[T]) -> u32 {
        let id = self.runs.len() as u32;

        self.buckets.entry(hash).or_default().push(id);
        self.klasses.push(klass);
        self.runs.push(Rc::from(runs));
        id
    }

    /// Stores a copy of the list as the next entry, numbered in the order entries arrive
    pub fn add(&mut self, klass: i32, runs: &[T]) -> u32 {
        self.add_hashed(Self::hash(klass, runs), klass, runs)
    }

    /// The entry holding the list, added the first time it is seen, and whether it was new
    pub fn intern(&mut self, klass: i32, runs: &[T]) -> (u32, bool) {
        let hash = Self::hash(klass, runs);

        if let Some(id) = self.find_hashed(hash, klass, runs) {
            return (id, false);
        }

        (self.add_hashed(hash, klass, runs), true)
    }
}

/// Numbers keys in the order they first arrive
#[derive(Default)]
pub struct KeyIndex {
    ids: FxHashMap<u64, u32>,
    pub keys: Vec<u64>,
}

impl KeyIndex {
    pub fn count(&self) -> usize {
        self.keys.len()
    }

    pub fn key_of(&self, key: u64) -> Option<u32> {
        self.ids.get(&key).copied()
    }

    /// Numbers a key the first time it is seen, in the order keys arrive
    pub fn intern(&mut self, key: u64) -> u32 {
        let next = self.keys.len() as u32;
        let entry = *self.ids.entry(key).or_insert(next);

        if entry == next {
            self.keys.push(key);
        }

        entry
    }
}
