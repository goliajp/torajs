//! A class static field's cell ([`FLAG`]) gives way to a plain value.
//!
//! The class object's own entry for a static field is a cell over the
//! field's `__sf_` slot, so `C.n` and a read through the object meet
//! one storage. Where the slot cannot hold what the property is asked
//! to hold (a value of another representation, `writable: false`, an
//! accessor, a freeze), the entry takes the slot's current value as a
//! plain value and goes on as an ordinary property, which is what the
//! entry was before it became a cell; the slot stops being its storage.
//! A `var` binding's cell has no such way out and refuses instead.

use core::ffi::c_void;

use super::{
    __torajs_global_cell_drop, KIND_HEAP, KIND_OFF, global_cell_read, global_cell_write,
    value_is_global_cell,
};
use crate::layout::BUCKET_FLAG_WRITABLE;
use crate::nanbox;
use crate::probe::{Entry, bucket_flags};

/// The kind-word bit of a detachable cell.
pub(super) const FLAG: u64 = torajs_abi::dynobj::KIND_FLAG_DETACHABLE;
/// `torajs_rc::Tag::Undefined`: the generic undefined cell's tag.
const TAG_UNDEFINED: u16 = torajs_abi::Tag::Undefined as u16;

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_throw_type_error(msg: *const u8);
    /// torajs-str — the immortal cell a pointer slot may spell
    /// `undefined` with (identity, never content).
    static __TORAJS_STR_UNDEF_CELL: u8;
}

#[cfg(test)]
mod stub {
    #[unsafe(no_mangle)]
    pub static __TORAJS_STR_UNDEF_CELL: [u8; 32] = [0; 32];
}

/// Whether `cell` may give way to a plain value ([`FLAG`]).
#[inline]
pub(super) unsafe fn cell_is_detachable(cell: *const c_void) -> bool {
    let word = unsafe { *((cell as *const u8).add(KIND_OFF) as *const u64) };
    word & FLAG != 0
}

/// Whether a pointer slot's word is `undefined`: null (the slot before
/// its first store), the `string` undefined cell, or (in a slot of any
/// other heap type) the generic undefined cell, `Tag::Undefined`.
pub(super) unsafe fn slot_spells_undefined(kind: u64, word: u64) -> bool {
    word == 0
        || word == (&raw const __TORAJS_STR_UNDEF_CELL) as u64
        || (kind == KIND_HEAP
            && unsafe { *((word as *const u8).add(4) as *const u16) } == TAG_UNDEFINED)
}

/// Entry `e`'s detachable cell, if it holds one, gives way to the slot's
/// current value as a plain entry value. A cell that is not detachable
/// stays.
///
/// # Safety
/// `e` is a live entry.
pub(crate) unsafe fn detach(e: *mut Entry) {
    let cur = unsafe { (*e).value_anyv };
    if !unsafe { value_is_global_cell(cur) } {
        return;
    }
    let cell = nanbox::cell_ptr(cur) as *mut c_void;
    if !unsafe { cell_is_detachable(cell) } {
        return;
    }
    let key = (unsafe { (*e).key_ptr_tagged } & !0x7) as *mut c_void;
    // the read's heap payload is borrowed; the entry takes its own stake
    let plain = unsafe { global_cell_read(cell, key) };
    if nanbox::is_cell(plain) {
        unsafe { __torajs_rc_inc(plain as *mut c_void) };
    }
    unsafe {
        (*e).value_anyv = plain;
        __torajs_global_cell_drop(cell);
    }
}

/// The `set` arm for writable global-cell entry `e`: `(tag, value)`,
/// the caller's transferred pair, lands in the slot. A value the slot
/// cannot spell detaches a class static field's cell and becomes the
/// entry's plain value; on a binding it is refused (TypeError when
/// `throw_on_refusal`). Answers `set`'s 1 / 0.
///
/// # Safety
/// `e` is a live entry whose value is a `GlobalCell`.
pub(crate) unsafe fn set_through_cell(
    e: *mut Entry,
    tag: u64,
    value: u64,
    throw_on_refusal: bool,
) -> i64 {
    debug_assert!(bucket_flags(unsafe { (*e).key_ptr_tagged }) & BUCKET_FLAG_WRITABLE != 0);
    let cell = nanbox::cell_ptr(unsafe { (*e).value_anyv }) as *mut c_void;
    if unsafe { global_cell_write(cell, tag, value) } {
        return 1;
    }
    if unsafe { cell_is_detachable(cell) } {
        unsafe {
            __torajs_global_cell_drop(cell);
            (*e).value_anyv = nanbox::box_from_pair(tag as i64, value as i64);
        }
        return 1;
    }
    unsafe { crate::define::drop_rejected_value(tag, value) };
    if throw_on_refusal {
        unsafe {
            __torajs_throw_type_error(
                c"Cannot store a value of this type into a typed global variable binding through the global object (not yet supported)."
                    .as_ptr() as *const u8,
            );
        }
    }
    0
}
