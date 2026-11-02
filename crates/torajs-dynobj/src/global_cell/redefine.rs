//! The `define_redefine` arm for a global-cell entry.

use core::ffi::c_void;

use super::{cell_is_writerless, global_cell_read, global_cell_write};
use crate::layout::{
    ANY_HEAP, BUCKET_FLAG_CONFIGURABLE, BUCKET_FLAG_ENUMERABLE, BUCKET_FLAG_WRITABLE,
    DEFINE_FLAG_CONFIGURABLE, DEFINE_FLAG_ENUMERABLE, DEFINE_FLAG_WRITABLE,
    DEFINE_PRESENT_CONFIGURABLE, DEFINE_PRESENT_ENUMERABLE, DEFINE_PRESENT_VALUE,
    DEFINE_PRESENT_WRITABLE,
};
use crate::nanbox;

unsafe extern "C" {
    /// torajs-anyvalue — §7.2.10 SameValue over two boxed values.
    fn __torajs_anyv_same_value(l: u64, r: u64) -> bool;
}

/// The outcome of a value/attribute redefine over a global-cell entry.
pub(crate) enum CellRedefine {
    /// Value (if any) written through; the entry keeps its flags.
    Done,
    /// Value (if any) written through, and the caller must repack the
    /// entry's flags — a `configurable`/`enumerable` change on a
    /// configurable binding (§10.1.6.3).
    RepackFlags,
}

/// The `define_redefine` arm for a global-cell entry — §10.1.6.3 over
/// one storage. A [[Value]]-only redefine writes THROUGH to the
/// binding; `configurable` / `enumerable` follow §10.1.6.3; `writable:
/// false` is honoured only on a WRITERLESS binding (no compiled bare
/// write exists to bypass it — [`super::KIND_FLAG_WRITERLESS`]) and refused
/// on any other, as is an accessor coming in: honouring either there
/// would be a silent wrong at every compiled write / read. `Err`
/// carries the refusal message; nothing was written and the caller
/// still owns `value`.
pub(crate) unsafe fn redefine_through_cell(
    cur_value_anyv: u64,
    cur_flags: u64,
    tag: u64,
    value: u64,
    flags_byte: u64,
    key: *mut c_void,
) -> Result<CellRedefine, *const u8> {
    let differs = |present: u64, desc: u64, cur: u64| {
        flags_byte & present != 0 && (flags_byte & desc != 0) != (cur_flags & cur != 0)
    };
    let writable_change = differs(
        DEFINE_PRESENT_WRITABLE,
        DEFINE_FLAG_WRITABLE,
        BUCKET_FLAG_WRITABLE,
    );
    let enum_change = differs(
        DEFINE_PRESENT_ENUMERABLE,
        DEFINE_FLAG_ENUMERABLE,
        BUCKET_FLAG_ENUMERABLE,
    );
    let config_change = differs(
        DEFINE_PRESENT_CONFIGURABLE,
        DEFINE_FLAG_CONFIGURABLE,
        BUCKET_FLAG_CONFIGURABLE,
    );
    let cur_configurable = cur_flags & BUCKET_FLAG_CONFIGURABLE != 0;
    let cur_writable = cur_flags & BUCKET_FLAG_WRITABLE != 0;
    let has_value = flags_byte & DEFINE_PRESENT_VALUE != 0;
    let incoming_accessor = has_value
        && tag == ANY_HEAP
        && value != 0
        && unsafe { *((value as *const u8).add(4) as *const u16) }
            == crate::accessor::TAG_ACCESSOR_PAIR;
    let cell = nanbox::cell_ptr(cur_value_anyv) as *const c_void;
    // `writable: false` on a slot the bare compiled writes go straight
    // into cannot be honoured; an accessor replacing the value slot
    // likewise. Both stay loud (registered tr limitation).
    if (writable_change && !unsafe { cell_is_writerless(cell) }) || incoming_accessor {
        return Err(c"Cannot change the attributes of a global variable binding through the global object (not yet supported).".as_ptr() as *const u8);
    }
    // §10.1.6.3 — a non-configurable binding refuses an enumerable /
    // configurable change (the non-cell arm makes the same rejection),
    // and a non-configurable read-only one refuses to become writable
    // (step 4.a) or to take a different value (step 4.a.ii).
    if (enum_change || config_change) && !cur_configurable {
        return Err(c"Cannot change the attributes of a non-configurable global variable binding through the global object.".as_ptr() as *const u8);
    }
    if !cur_configurable && !cur_writable {
        let becomes_writable = writable_change && flags_byte & DEFINE_FLAG_WRITABLE != 0;
        let other_value = has_value && {
            let boxed = nanbox::box_from_pair(tag as i64, value as i64);
            !unsafe { __torajs_anyv_same_value(global_cell_read(cell, key), boxed) }
        };
        if becomes_writable || other_value {
            return Err(c"Cannot redefine a non-configurable, read-only global variable binding through the global object.".as_ptr() as *const u8);
        }
    }
    if has_value && !unsafe { global_cell_write(cell, tag, value) } {
        return Err(c"Cannot store a value of this type into a typed global variable binding through the global object (not yet supported).".as_ptr() as *const u8);
    }
    if enum_change || config_change || writable_change {
        Ok(CellRedefine::RepackFlags)
    } else {
        Ok(CellRedefine::Done)
    }
}
