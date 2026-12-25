//! A closure cell whose own `name` or `length` was deleted (and not
//! redefined) reads the one its [[Prototype]] answers (§10.1.8.1
//! OrdinaryGet). Kept out of line so the read entries pay nothing
//! while the delete flag is clear.
//!
//! The walk recurses through `__torajs_any_name_get` /
//! `__torajs_any_length_get` only, never the generic member read: the
//! link-time judgement treats those two entries as reading one fixed
//! key. An accessor on the parent runs with the parent as receiver,
//! the simplification the object arm of the name read already makes.
//!
//! Only the two entries that delete by an arbitrary key refer to the
//! walk: their [`tombstone`] stores its address in [`INHERITED`] and
//! [`read`] calls it through there, so a program that links neither
//! entry does not link it.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::nanbox::{AnyValue, SHORT_STR_TAG, VALUE_UNDEFINED};

type InheritedRead = unsafe fn(*mut c_void, bool) -> AnyValue;

/// [`inherited_meta`], stored by [`tombstone`]; null until a function's
/// `name` or `length` is deleted.
static INHERITED: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

/// Mark the own `name` or `length` of a closure cell deleted; `bit` is
/// `FLAG_FN_NAME_DELETED` or `FLAG_FN_LENGTH_DELETED`. For the two
/// entries that delete by an arbitrary key only: a caller elsewhere
/// links the walk into its programs. The store goes through black_box:
/// a slot that only ever holds one known address is folded back into a
/// direct call at the load, which links the walk again.
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
pub(crate) unsafe fn tombstone(ptr: *mut c_void, bit: u16) {
    let walk = core::hint::black_box(inherited_meta as InheritedRead as *mut ());
    INHERITED.store(walk, Ordering::Relaxed);
    unsafe { crate::member_get::header_flag_set(ptr, bit) };
}

/// The inherited `name` (`length == false`) or `length` of a cell whose
/// delete flag is set and whose property bag has no such entry. The
/// returned value is owned by the caller.
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell, or for `name` a callable Proxy.
#[cold]
#[inline(never)]
pub(crate) unsafe fn read(ptr: *mut c_void, length: bool) -> AnyValue {
    let p = INHERITED.load(Ordering::Relaxed);
    if p.is_null() {
        // nothing was deleted: the cell is a callable Proxy in a slot
        // typed as a function, whose header has a flag of its own at the
        // bit of `FLAG_FN_NAME_DELETED`. Its `name` answers "", as
        // %Function.prototype%'s does (the bare tag is the empty short
        // string); the `length` read asks closures only
        return if length {
            VALUE_UNDEFINED
        } else {
            SHORT_STR_TAG
        };
    }
    // SAFETY: `tombstone` stores nothing but `inherited_meta`
    unsafe { core::mem::transmute::<*mut (), InheritedRead>(p)(ptr, length) }
}

/// The [[Prototype]] of a closure cell as an `any` value, or `None`
/// when the chain ends: a re-parented cell's parent (the three
/// function-kind constructors are born re-parented to %Function%),
/// a typed-array constructor's %TypedArray%, else
/// %Function.prototype%. Generator and async function instances skip
/// their intermediate prototype, which carries no own `name`.
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
unsafe fn closure_parent(ptr: *mut c_void) -> Option<AnyValue> {
    unsafe {
        match crate::member_get_own::closure_user_proto(ptr) {
            Some(Some(parent)) => return Some(parent),
            Some(None) => return None,
            None => {}
        }
        let up = crate::method_value::ctor_buffer::__torajs_builtin_ctor_parent_value(ptr);
        if up != 0 {
            return Some(up);
        }
        let fp = torajs_rc::builtin_proto::__torajs_get_builtin_prototype(13);
        // %Function.prototype% with its own `name` deleted continues
        // to %Object.prototype%, which has none
        if fp.is_null() || fp == ptr {
            return None;
        }
        // a heap cell's pointer bits are its box encoding
        Some(fp as u64)
    }
}

/// `name` (`length == false`) or `length` of a closure cell whose
/// own one is deleted and absent from its property bag. The returned
/// value is owned by the caller.
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
#[cold]
#[inline(never)]
unsafe fn inherited_meta(ptr: *mut c_void, length: bool) -> AnyValue {
    unsafe {
        match closure_parent(ptr) {
            Some(parent) if length => crate::len_get::__torajs_any_length_get(parent),
            Some(parent) => crate::name_get::__torajs_any_name_get(parent),
            None => VALUE_UNDEFINED,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_read_before_any_delete_answers_without_the_walk() {
        let cell = core::ptr::null_mut();
        assert_eq!(unsafe { read(cell, false) }, SHORT_STR_TAG);
        assert_eq!(unsafe { read(cell, true) }, VALUE_UNDEFINED);
    }
}
