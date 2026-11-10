//! The builtin-prototype family a receiver's `constructor` answers —
//! split from the parent so the per-tag table has room to grow. Body
//! verbatim; a child module reaches the parent's imports directly.

use super::*;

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
        // RFC 20260721 刀 4 — an async-form cell (FLAG_FN_ASYNC,
        // bit 7 Closure-private) reflects %AsyncFunction% (§27.7.1);
        // every other closure keeps the Function ctor.
        t if t == Tag::Closure as u16 => {
            let flags = unsafe { (ptr.cast::<u8>().add(6) as *const u16).read() };
            if flags & torajs_rc::FLAG_FN_ASYNC != 0 {
                Some(14)
            } else {
                Some(13)
            }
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
