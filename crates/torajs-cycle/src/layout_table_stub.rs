//! The class-layout table a unit test reads in place of the one
//! torajs-link emits into every `tr build` binary: tag 1 wears a leaf
//! row, tag 2 a row that may reach an object. Neither has children.

use crate::layout::{CLASS_LAYOUT_FLAG_LEAF, ClassLayout};

const fn row(flags: u32) -> ClassLayout {
    ClassLayout {
        n_children: 0,
        flags,
        child_offsets: core::ptr::null(),
        field_metadata_ptr: core::ptr::null(),
        method_table_ptr: core::ptr::null(),
    }
}

/// The leaf row's class tag.
pub(crate) const LEAF_TAG: u32 = 1;
/// The other row's class tag.
pub(crate) const OPEN_TAG: u32 = 2;

#[unsafe(no_mangle)]
pub static __torajs_n_class_layouts: u32 = 2;
#[unsafe(no_mangle)]
pub static __torajs_class_layouts: [ClassLayout; 2] = [row(CLASS_LAYOUT_FLAG_LEAF), row(0)];
