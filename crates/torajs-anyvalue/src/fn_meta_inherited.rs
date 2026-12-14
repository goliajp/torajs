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

use core::ffi::c_void;

use crate::nanbox::{AnyValue, VALUE_UNDEFINED};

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
pub(crate) unsafe fn inherited_meta(ptr: *mut c_void, length: bool) -> AnyValue {
    unsafe {
        match closure_parent(ptr) {
            Some(parent) if length => crate::len_get::__torajs_any_length_get(parent),
            Some(parent) => crate::name_get::__torajs_any_name_get(parent),
            None => VALUE_UNDEFINED,
        }
    }
}
