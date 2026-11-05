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
    /// keyed by the params followed by the return type, so a lookup
    /// borrows `key` instead of building an owned pair
    index: HashMap<Vec<Type>, SigId>,
    key: Vec<Type>,
}

impl FnSigs {
    /// The id of `(params, ret)`, interning it when new.
    pub fn intern(&mut self, params: Vec<Type>, ret: Type) -> SigId {
        self.intern_slice(&params, ret)
    }

    /// [`FnSigs::intern`] off borrowed params: a signature seen before
    /// costs no allocation.
    pub fn intern_slice(&mut self, params: &[Type], ret: Type) -> SigId {
        self.key.clear();
        self.key.extend_from_slice(params);
        self.key.push(ret);
        if let Some(&id) = self.index.get(self.key.as_slice()) {
            return id;
        }
        let id = SigId(self.rows.len() as u32);
        self.rows.push((params.to_vec(), ret));
        self.index.insert(self.key.clone(), id);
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

    #[test]
    fn a_borrowed_lookup_finds_the_owned_rows() {
        let mut s = FnSigs::default();
        let a = s.intern(vec![Type::I64, Type::F64], Type::Void);
        // the return type is part of the key, not a trailing param
        let b = s.intern_slice(&[Type::I64], Type::F64);
        assert_eq!(s.intern_slice(&[Type::I64, Type::F64], Type::Void), a);
        assert_eq!(s.intern(vec![Type::I64], Type::F64), b);
        assert_ne!(a, b);
        assert_eq!(s.len(), 2);
    }
}
