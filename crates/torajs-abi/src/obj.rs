//! Field offsets of a class-instance or object-literal cell
//! ([`Tag::Obj`](crate::Tag::Obj)).
//!
//! ```text
//! +0   heap header
//! +8   class_tag    u32; 0 for an object without a registered layout
//! +12  u32 used while private elements are installed
//! +16  vtable
//! +24  props        expando property bag, 0 until the first write
//! +32  field 0, then one 8-byte slot per declared field
//! ```
//!
//! A reader of the class tag loads only the low 32 bits of the word at
//! [`CLASS_TAG_OFF`]: the upper half is not part of the tag.

use crate::HEAP_HEADER_SIZE;

/// The `u32` class tag that selects the cell's field layout.
pub const CLASS_TAG_OFF: usize = HEAP_HEADER_SIZE;

/// The cell's method table.
pub const VTABLE_OFF: usize = HEAP_HEADER_SIZE + 8;

/// The expando property bag (a dynamic object) holding properties that
/// are not declared fields, or 0 until the first such write.
pub const PROPS_OFF: usize = HEAP_HEADER_SIZE + 16;

/// First declared field. Field `i` is at `FIELDS_OFF + 8 * i`, so this
/// is also the size of everything before the fields.
pub const FIELDS_OFF: usize = HEAP_HEADER_SIZE + 24;

const _: () = {
    assert!(CLASS_TAG_OFF == 8);
    assert!(VTABLE_OFF == 16);
    assert!(PROPS_OFF == 24);
    assert!(FIELDS_OFF == 32);
    assert!(PROPS_OFF == crate::closure::PROPS_OFF);
};
