//! A map keyed by value id, stored as one slot per id: the allocator
//! reads and writes a value's home once per value and per operand, too
//! often for a hash lookup, and the ids are dense.

use std::ops::Index;

#[derive(Debug, Clone)]
pub(crate) struct ValueMap<T> {
    slots: Vec<Option<T>>,
}

impl<T: Copy> ValueMap<T> {
    /// An empty map with a slot for every id below `n`.
    pub(crate) fn with_ids(n: usize) -> Self {
        ValueMap {
            slots: vec![None; n],
        }
    }

    pub(crate) fn insert(&mut self, k: u32, v: T) {
        let i = k as usize;
        if self.slots.len() <= i {
            self.slots.resize(i + 1, None);
        }
        self.slots[i] = Some(v);
    }

    pub(crate) fn get(&self, k: &u32) -> Option<&T> {
        self.slots.get(*k as usize)?.as_ref()
    }

    /// The entries, by ascending id.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (u32, T)> + '_ {
        (self.slots.iter().enumerate()).filter_map(|(k, v)| v.map(|v| (k as u32, v)))
    }

    /// One slot per id below the length, `None` where unmapped.
    pub(crate) fn into_slots(self) -> Vec<Option<T>> {
        self.slots
    }
}

impl<T: Copy> Index<&u32> for ValueMap<T> {
    type Output = T;

    fn index(&self, k: &u32) -> &T {
        self.get(k).expect("value id has an entry")
    }
}
