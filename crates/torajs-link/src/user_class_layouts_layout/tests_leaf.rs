//! The leaf flag of a class-layout row: set when no refcounted field
//! of the row can reach an object.

use super::compute_user_class_layouts_layout;
use super::tests::{entry, fmeta};
use super::types::ENTRY_FLAG_LEAF;
use crate::link_config::{UserClassLayoutEntry, UserFieldMetaEntry};

/// The flags word of the one entry `class_layouts` lays out.
fn flags_of(class_layouts: &[UserClassLayoutEntry]) -> u32 {
    let layout = compute_user_class_layouts_layout(class_layouts, 0x4000, 0x1_0000_4000, false);
    layout.entries[0].flags
}

/// A row whose child offsets are `offsets` and whose fields are `fields`.
fn row(offsets: &[u32], fields: Vec<UserFieldMetaEntry>) -> UserClassLayoutEntry {
    UserClassLayoutEntry {
        fields,
        ..entry(offsets)
    }
}

#[test]
fn a_row_whose_children_are_strings_or_bigints_is_a_leaf() {
    let strs = [row(
        &[24, 40],
        vec![fmeta("s", 24, 4), fmeta("n", 32, 2), fmeta("b", 40, 15)],
    )];
    assert_eq!(flags_of(&strs) & ENTRY_FLAG_LEAF, ENTRY_FLAG_LEAF);
    let obj = [row(&[24, 32], vec![fmeta("s", 24, 4), fmeta("o", 32, 7)])];
    assert_eq!(flags_of(&obj) & ENTRY_FLAG_LEAF, 0);
    // a child offset without a field row may hold anything
    assert_eq!(flags_of(&[entry(&[24])]) & ENTRY_FLAG_LEAF, 0);
}
