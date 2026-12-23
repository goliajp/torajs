//! Which rows of a struct cell its attributes leave out, and which
//! walk its expando entries take.
//!
//! `own` is true for the object being printed: it shows only its
//! enumerable properties. It is false for a cell on another object's
//! prototype chain and for an Error, which show every row.

use core::ffi::c_void;

use crate::struct_field_attrs::{__torajs_obj_field_is_nonenumerable, layout_member_gone};

use super::{
    __torajs_dynobj_iter_flags, __torajs_dynobj_iter_key, __torajs_dynobj_iter_slow_mode,
    __torajs_key_cell_inspect_hidden, __torajs_struct_field_name, slot_key,
};

/// 1 for bun's slow walk (anyvalue `key_hidden` module doc): the
/// expando bag rules the fast walk out, or the cell has no row under
/// it: no visible expando and no `other_rows`. For the printed object
/// only rows of its own count, not its prototype's methods.
///
/// # Safety
/// `props` is null or a live dynobj; `order` holds indices from its
/// print order.
pub(super) unsafe fn expando_walk_slow(
    props: *const c_void,
    order: &[u64],
    other_rows: bool,
    own: i32,
) -> i32 {
    let mut slow = if props.is_null() {
        0
    } else {
        unsafe { __torajs_dynobj_iter_slow_mode(props) }
    };
    if slow == 0 && !other_rows {
        let fast_hit = order.iter().any(|&pi| unsafe {
            let key = __torajs_dynobj_iter_key(props, pi);
            !key.is_null()
                && __torajs_key_cell_inspect_hidden(
                    key,
                    __torajs_dynobj_iter_flags(props, pi),
                    0,
                    own,
                ) == 0
        });
        if !fast_hit && !order.is_empty() {
            slow = 1;
        }
    }
    slow
}

/// A declared field of the printed object that is not enumerable.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell and `kp` points at `klen` bytes.
pub(super) unsafe fn layout_row_hidden(
    cell: *const c_void,
    (kp, klen): (*const u8, usize),
    own: bool,
) -> bool {
    own && unsafe { __torajs_obj_field_is_nonenumerable(cell, kp, klen as u32) } != 0
}

/// Does one of the layout fields `ordered` print? For the printed
/// object a field named `constructor`, one that is gone and a hidden
/// one do not, the same three the row walk skips.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell, `layout` its layout and `ordered`
/// field indices into it.
pub(super) unsafe fn has_visible_field(
    cell: *const c_void,
    layout: *const c_void,
    ordered: &[u32],
    own: bool,
) -> bool {
    if !own {
        return !ordered.is_empty();
    }
    ordered.iter().any(|&i| {
        let name = unsafe { __torajs_struct_field_name(layout, i) };
        let (kp, klen) = unsafe { slot_key(name.ptr, name.len) };
        let bytes = unsafe { core::slice::from_raw_parts(kp, klen) };
        bytes != b"constructor"
            && !unsafe { layout_member_gone(cell, kp, klen as u32) }
            && !unsafe { layout_row_hidden(cell, (kp, klen), own) }
    })
}
