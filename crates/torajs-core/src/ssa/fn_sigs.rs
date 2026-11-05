//! The interned function signatures ([`FnSigs`]): `SigId` is the index
//! of a `(params, ret)` pair, and two equal pairs share one id.
//!
//! Every program interns the signature of each intrinsic it declares,
//! about a thousand of them, so a lookup is a hash probe rather than a
//! walk over the rows interned so far.

use std::ops::Deref;

use super::id_hash::HashMap;
use super::{SigId, Type};

#[derive(Debug, Clone, Default)]
pub struct FnSigs {
    rows: Vec<(Vec<Type>, Type)>,
    index: HashMap<(Vec<Type>, Type), SigId>,
}

impl FnSigs {
    /// The id of `(params, ret)`, interning it when new.
    pub fn intern(&mut self, params: Vec<Type>, ret: Type) -> SigId {
        let key = (params, ret);
        if let Some(&id) = self.index.get(&key) {
            return id;
        }
        let id = SigId(self.rows.len() as u32);
        self.rows.push(key.clone());
        self.index.insert(key, id);
        id
    }

    /// The rows in id order, for the module.
    pub fn into_rows(self) -> Vec<(Vec<Type>, Type)> {
        self.rows
    }
}

impl Deref for FnSigs {
    type Target = [(Vec<Type>, Type)];

    fn deref(&self) -> &Self::Target {
        &self.rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_pairs_share_an_id_in_first_seen_order() {
        let mut s = FnSigs::default();
        let a = s.intern(vec![Type::I64], Type::F64);
        let b = s.intern(vec![Type::F64], Type::F64);
        let c = s.intern(vec![Type::I64], Type::F64);
        let d = s.intern(vec![], Type::I64);
        assert_eq!((a, b, c, d), (SigId(0), SigId(1), SigId(0), SigId(2)));
        assert_eq!(s.len(), 3);
        assert_eq!(s[1], (vec![Type::F64], Type::F64));
    }
}
