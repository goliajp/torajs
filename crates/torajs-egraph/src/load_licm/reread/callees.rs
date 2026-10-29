//! What `reread` asks of a call's callee, read off the module's
//! function names once rather than compared as strings at every call.

use std::cell::Cell;

use super::super::HEADER_READ_ONLY_CALLS;
use super::owned::{
    ALLOC_CALLS, BORROW_CALLS, IDENTITY_CALLS, INERT_CALLS, PUSH_CALL, RELEASE_CALLS,
};
use crate::interval::elem_header::HEADER_WRITE_CALLS;

pub(super) const ALLOC: u8 = 1;
pub(super) const PUSH: u8 = 1 << 1;
pub(super) const BORROW: u8 = 1 << 2;
pub(super) const RELEASE: u8 = 1 << 3;
pub(super) const INERT: u8 = 1 << 4;
pub(super) const HEADER_WRITE: u8 = 1 << 5;
pub(super) const HEADER_READ_ONLY: u8 = 1 << 6;
pub(super) const IDENTITY: u8 = 1 << 7;

/// What a name is on, for the names a call asks about: most of a
/// module's names are runtime declarations no function here calls.
const LISTS: [(&[&str], u8); 8] = [
    (ALLOC_CALLS, ALLOC),
    (&[PUSH_CALL], PUSH),
    (IDENTITY_CALLS, IDENTITY),
    (BORROW_CALLS, BORROW),
    (RELEASE_CALLS, RELEASE),
    (INERT_CALLS, INERT),
    (HEADER_WRITE_CALLS, HEADER_WRITE),
    (HEADER_READ_ONLY_CALLS, HEADER_READ_ONLY),
];

/// Per function id of the module, the lists its name is on, read off
/// the name the first time a call names the function.
pub(super) struct Callees<'n> {
    names: &'n [String],
    kind: Vec<Cell<Option<u8>>>,
}

impl<'n> Callees<'n> {
    pub(super) fn new(names: &'n [String]) -> Self {
        Callees {
            names,
            kind: vec![Cell::new(None); names.len()],
        }
    }

    /// The lists function `f` is on (none for an id past the names).
    pub(super) fn of(&self, f: u32) -> u8 {
        let Some(cell) = self.kind.get(f as usize) else {
            return 0;
        };
        if let Some(k) = cell.get() {
            return k;
        }
        let n = self.names[f as usize].as_str();
        let k = (LISTS.iter())
            .filter(|(l, _)| l.contains(&n))
            .fold(0, |k, (_, bit)| k | bit);
        cell.set(Some(k));
        k
    }

    pub(super) fn is(&self, f: u32, bits: u8) -> bool {
        self.of(f) & bits != 0
    }
}
