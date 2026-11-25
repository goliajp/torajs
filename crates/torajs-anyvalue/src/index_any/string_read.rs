//! Integer-key reads on a string receiver: the code unit below the
//! length, otherwise the property the decimal key names.

use core::ffi::c_void;

use super::dynobj_read::named_index_get;
use super::{__torajs_str_drop, __torajs_str_index_get};
use crate::nanbox::{
    AnyValue, VALUE_UNDEFINED, as_void_ptr, box_void_ptr, is_short_str, short_str_bytes,
    short_str_len, try_box_short_str,
};
use crate::nanbox_ffi_materialize::materialize_short_str;

/// A string receiver's [[Get]] at an integer key: the code unit when
/// the key is below the length, otherwise the property the key names
/// — no own property of the String exotic object (§10.4.3.5
/// StringGetOwnProperty answers only the indices below the length),
/// so §10.1.8.1 goes on to %String.prototype%'s digit key, whose
/// getter sees the string itself as `this`.
pub(super) unsafe fn string_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    let own = unsafe { string_own_index(recv, idx) };
    if own != VALUE_UNDEFINED {
        return own;
    }
    unsafe { named_index_get(recv, idx) }
}

/// The code unit at `idx` of a short string or a Str cell, as a
/// one-unit string; `undefined` past either end.
pub(super) unsafe fn string_own_index(recv: AnyValue, idx: i64) -> AnyValue {
    if !is_short_str(recv) {
        return unsafe { index_str_cell(as_void_ptr(recv) as *mut u8, idx) };
    }
    let len = short_str_len(recv) as usize;
    let bytes = short_str_bytes(recv);
    let payload = &bytes[..len];
    if payload.iter().all(|b| *b < 0x80) {
        // ASCII: byte index == UTF-16 code-unit index.
        if idx < 0 || idx as usize >= len {
            return VALUE_UNDEFINED;
        }
        return try_box_short_str(&payload[idx as usize..idx as usize + 1])
            .unwrap_or(VALUE_UNDEFINED);
    }
    // Non-ASCII payload: materialize to a heap Str and reuse the
    // heap path so code-unit semantics match the typed tier. The
    // returned Substr holds its own parent reference, so the
    // temporary parent drops safely right after.
    unsafe {
        let parent = materialize_short_str(recv);
        let out = index_str_cell(parent, idx);
        __torajs_str_drop(parent as *mut c_void);
        out
    }
}

/// Shared `Tag::Str` arm — `str_index_get` returns a fresh rc=1
/// Substr (ownership transfers into the box) or NULL for OOB.
unsafe fn index_str_cell(s: *mut u8, idx: i64) -> AnyValue {
    unsafe {
        let sub = __torajs_str_index_get(s, idx);
        if sub.is_null() {
            VALUE_UNDEFINED
        } else {
            box_void_ptr(sub as *mut c_void)
        }
    }
}
