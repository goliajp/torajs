//! Field offsets of a primitive wrapper cell: `NumberWrapper`,
//! `StringWrapper`, `BooleanWrapper` and `SymbolWrapper` (the objects
//! `new Number(1)`, `Object("s")` and the like produce).
//!
//! ```text
//! +0   heap header
//! +8   value        f64 (Number), u8 (Boolean), or an owned pointer to
//!                   the Str cell (String) or Symbol cell (Symbol)
//! +16  props        expando property bag, 0 until the first write
//! ```

use crate::HEAP_HEADER_SIZE;

/// The wrapped primitive value, or the pointer to its cell.
pub const VALUE_OFF: usize = HEAP_HEADER_SIZE;

/// The expando property bag (a dynamic object), or 0 until a property
/// is first written to the wrapper.
pub const PROPS_OFF: usize = HEAP_HEADER_SIZE + 8;

/// Size of every wrapper cell.
pub const WRAPPER_SIZE: usize = HEAP_HEADER_SIZE + 16;

const _: () = {
    assert!(VALUE_OFF == 8);
    assert!(PROPS_OFF == 16);
    assert!(WRAPPER_SIZE == 24);
};
