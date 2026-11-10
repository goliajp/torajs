//! The builtin-prototype family a receiver's `constructor` answers,
//! and the constructor of a non-plain function kind — split from the
//! parent so the per-tag table has room to grow; a child module
//! reaches the parent's imports directly.

use super::*;

unsafe extern "C" {
    /// torajs-dispatch link seams over torajs-meta's function-kind
    /// constructors: %GeneratorFunction% / %AsyncGeneratorFunction%
    /// (kind 0 / 1) and %AsyncFunction%, owned and immortal.
    fn __torajs_genfn_ctor(kind: i64) -> u64;
    fn __torajs_asyncfn_ctor() -> u64;
    /// torajs-meta — the initial name Str cell of a function-kind
    /// constructor cell (borrowed), null for every other closure.
    fn __torajs_fnkind_ctor_name(cell: *const c_void) -> *const u8;
    /// torajs-fnname — the §20.2.3.5 native form from a name Str cell.
    fn __torajs_fn_native_form_from_cell(name_cell: *const u8) -> *mut u8;
}

/// The builtin-prototype family tag of a receiver (`torajs-rc
/// builtin_proto` order: Number 0 / Object 1 / Array 2 / String 3 /
/// Boolean 4 / Symbol 5 / BigInt 6 / RegExp 7 / Date 8 / Error 9 /
/// Promise 10 / Map 11 / Set 12 / Function 13). Wrapper cells
/// answer their inner primitive's family. `None` for struct
/// instances (class chain) and null/undefined (TypeError upstream).
pub(super) fn ctor_family_tag(recv: AnyValue) -> Option<i64> {
    use crate::nanbox::{is_bool, is_cell, is_double, is_int32, is_short_str};
    if is_short_str(recv) {
        return Some(3);
    }
    if is_int32(recv) || is_double(recv) {
        return Some(0);
    }
    if is_bool(recv) {
        return Some(4);
    }
    if !is_cell(recv) {
        return None;
    }
    let ptr = crate::nanbox::as_void_ptr(recv);
    // SAFETY: is_cell guarantees a live heap header.
    let tag = unsafe { (ptr.cast::<u8>().add(4) as *const u16).read() };
    match tag {
        t if t == Tag::Str as u16 => Some(3),
        t if t == Tag::Arr as u16 => Some(2),
        t if t == Tag::DynObj as u16 => Some(1),
        // A struct cell reaches the reify tail only AFTER its class
        // prototype chain missed (the member-get struct arm walks it
        // first), so the §10.1.8.1 chain bottom applies:
        // `Object.prototype.constructor` — the Object family cell.
        t if t == Tag::Obj as u16 => Some(1),
        // A plain function's constructor is %Function%; a generator,
        // async generator or async function's is its kind's
        // ([`fn_kind_ctor`]), none of them a builtin-proto family.
        t if t == Tag::Closure as u16 => {
            let flags = unsafe { (ptr.cast::<u8>().add(6) as *const u16).read() };
            (flags & (torajs_rc::FLAG_FN_ASYNC | torajs_rc::FLAG_FN_GENERATOR) == 0).then_some(13)
        }
        t if t == Tag::BigInt as u16 => Some(6),
        t if t == Tag::Symbol as u16 => Some(5),
        t if t == Tag::RegExp as u16 => Some(REGEXP_PROTO_FAMILY),
        t if t == Tag::Date as u16 => Some(8),
        t if t == Tag::Map as u16 => Some(11),
        t if t == Tag::Set as u16 => Some(12),
        t if t == Tag::WeakMap as u16 => Some(16),
        t if t == Tag::WeakSet as u16 => Some(17),
        t if t == Tag::WeakRef as u16 => Some(18),
        t if t == Tag::FinalizationRegistry as u16 => Some(40),
        t if t == Tag::Promise as u16 => Some(10),
        t if t == Tag::NumberWrapper as u16 => Some(0),
        t if t == Tag::StringWrapper as u16 => Some(3),
        t if t == Tag::BooleanWrapper as u16 => Some(4),
        // RFC 20260823-typedarray-substrate 刀 4 — the buffer family
        // joins at 19, and a typed array's constructor is decided by
        // its element kind (the eleven share one heap tag).
        t if t == Tag::ArrayBuffer as u16 => Some(19),
        // 565-01 — a DataView instance's constructor is DataView;
        // with no arm here the reify walked off the end and the
        // any-lane `v.constructor` threw on a null receiver.
        t if t == Tag::DataView as u16 => Some(super::super::ctor_buffer::DATAVIEW_TAG),
        t if t == Tag::TypedArray as u16 => unsafe {
            super::super::ctor_buffer::typedarray_ctor_tag(recv)
        },
        _ => None,
    }
}

/// The constructor a generator, async generator or async function
/// cell reflects (`flags` its header flags; §27.3.3.1 / §27.4.3.1 /
/// §27.7.3.1), boxed and immortal; `None` for every other closure,
/// whose constructor is %Function%.
pub(crate) fn fn_kind_ctor(flags: u16) -> Option<u64> {
    let is_async = flags & torajs_rc::FLAG_FN_ASYNC != 0;
    if flags & torajs_rc::FLAG_FN_GENERATOR != 0 {
        return Some(unsafe { __torajs_genfn_ctor(i64::from(is_async)) });
    }
    if is_async {
        return Some(unsafe { __torajs_asyncfn_ctor() });
    }
    None
}

/// §20.2.3.5 for a function-kind constructor cell: the native form
/// under its initial name, `None` for every other closure.
///
/// # Safety
/// `ptr` is a live `Tag::Closure` cell.
pub(crate) unsafe fn fn_kind_native_form(ptr: *mut c_void) -> Option<*mut u8> {
    let name = unsafe { __torajs_fnkind_ctor_name(ptr) };
    (!name.is_null()).then(|| unsafe { __torajs_fn_native_form_from_cell(name) })
}
