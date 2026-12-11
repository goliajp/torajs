//! The reflection name of a native function cell.

use core::ffi::c_void;

use super::{builtin_method_mid, ctor, ns_static};

/// The reflection name of a reified method cell, `None` for
/// ordinary closures — the inspect Closure arms print
/// `[Function: <name>]` from this ahead of the fn-addr registry
/// lookup (a method cell's `fn_addr` is the throwing native entry,
/// never a table hit).
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
pub(crate) unsafe fn builtin_method_name(ptr: *mut c_void) -> Option<&'static str> {
    if let Some(name) = unsafe { ns_static::ns_static_name(ptr) } {
        return Some(name);
    }
    // a ctor cell's mid slot is the UNKNOWN sentinel, so it must
    // answer before the mid chain misses
    if let Some(tag) = ctor::ctor_tag_of_cell(ptr) {
        return ctor::ctor_meta(tag).map(|(name, _)| name);
    }
    let Some(mid) = (unsafe { builtin_method_mid(ptr) }) else {
        // a native function minted at run time is in none of the tables
        return crate::proxy_revocable::ctor_value::minted_fn_name(ptr);
    };
    torajs_rc::any_method_meta(mid).map(|(name, _)| name)
}
