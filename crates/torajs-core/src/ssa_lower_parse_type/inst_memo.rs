//! The generic-instantiation memo: one nominal sid per instantiation
//! key (`"Box<number>"`) for the whole of `lower()`.

use std::collections::HashMap;

use crate::ssa::StructId;

#[derive(Default)]
pub(crate) struct InstMemo {
    sids: HashMap<String, StructId>,
}

impl InstMemo {
    pub(crate) fn get(&self, key: &str) -> Option<StructId> {
        self.sids.get(key).copied()
    }

    pub(crate) fn insert(&mut self, key: String, sid: StructId) {
        self.sids.insert(key, sid);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (&String, &StructId)> {
        self.sids.iter()
    }
}
