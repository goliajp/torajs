//! What the header passes ask of a direct callee, by function id: its
//! name is compared with the kernel lists once per callee, the first
//! time a pass asks, not once per call instruction and pass.

use std::cell::Cell;

use torajs_core::ssa::FuncId;

use crate::interval::elem_header::{HEADER_WRITE_CALLS, NO_USER_CODE_CALLS};

/// The pop's length-lock raiser reads the flags and length, and at
/// most deletes shadow entries inside the props dynobj; it writes no
/// header word. The `any[]` pair reads run a getter only on an accessor
/// or hole index, which a tracked array has only once it counts as
/// leaked (born with slot holes, or handed to a leaking kernel), and
/// otherwise write at most the slot they read. They hold that only while the
/// keyed reads answer undefined past the length without asking the
/// prototype, as `__torajs_arr_push_any` calls no inherited indexed
/// setter: once either walks the chain it can hand the array to user
/// code and has to count as a leaking call. The hole read's test reads
/// the flags and writes nothing.
const HEADER_READ_ONLY_CALLS: &[&str] = &[
    "__torajs_arr_delete_tail_guard",
    "__torajs_arr_hole_is_undefined",
    "__torajs_arr_species_guard",
    "__torajs_arr_get_any_tag",
    "__torajs_arr_get_any_value",
];

/// One of [`HEADER_WRITE_CALLS`].
pub(crate) const HEADER_WRITE: u8 = 1;
/// One of [`NO_USER_CODE_CALLS`].
pub(crate) const NO_USER_CODE: u8 = 2;
/// One of [`HEADER_READ_ONLY_CALLS`].
pub(crate) const HEADER_READ_ONLY: u8 = 4;
const KNOWN: u8 = 0x80;

/// The kernel kinds of the functions of one module, `names` being
/// index-aligned with its functions. A function id past `names` is no
/// kernel.
pub(crate) struct CallKinds<'n> {
    names: &'n [String],
    kinds: Vec<Cell<u8>>,
}

impl<'n> CallKinds<'n> {
    pub(crate) fn new(names: &'n [String]) -> Self {
        Self {
            names,
            kinds: vec![Cell::new(0); names.len()],
        }
    }

    /// Whether `f` is of the kind `kind` (one of the constants above).
    pub(crate) fn is(&self, f: FuncId, kind: u8) -> bool {
        let Some(cell) = self.kinds.get(f.0 as usize) else {
            return false;
        };
        let mut k = cell.get();
        if k == 0 {
            let n = self.names[f.0 as usize].as_str();
            let bit = |list: &[&str], b: u8| if list.contains(&n) { b } else { 0 };
            k = KNOWN
                | bit(HEADER_WRITE_CALLS, HEADER_WRITE)
                | bit(NO_USER_CODE_CALLS, NO_USER_CODE)
                | bit(HEADER_READ_ONLY_CALLS, HEADER_READ_ONLY);
            cell.set(k);
        }
        k & kind != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hole_test_reads_the_header_and_runs_no_user_code() {
        let names = ["__torajs_arr_hole_is_undefined".to_string()];
        let kinds = CallKinds::new(&names);
        assert!(kinds.is(FuncId(0), HEADER_READ_ONLY));
        assert!(kinds.is(FuncId(0), NO_USER_CODE));
        assert!(!kinds.is(FuncId(0), HEADER_WRITE));
    }
}
