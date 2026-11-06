//! §6.2.6.5 ToPropertyDescriptor — the accessor half of the
//! runtime-descriptor walk, split out of `define_from_desc.rs`
//! (file-size HARD RULE: the knife-5 `recv_kind_bit` helper pushed
//! the parent past 500). Same-crate child module — every private
//! parent item stays reachable through `super::`.

use core::ffi::c_void;

use crate::nanbox;

use super::read::{CONFIGURABLE, DescFields, ENUMERABLE, GET, SET, VALUE, WRITABLE};
use super::{
    __torajs_rc_inc, __torajs_throw_type_error, __torajs_value_drop_heap, fold_flag,
    release_desc_field,
};
use crate::define::define_apply;
use crate::layout::{
    ANY_HEAP, ANY_UNDEF, DEFINE_FLAG_CONFIGURABLE, DEFINE_FLAG_ENUMERABLE,
    DEFINE_PRESENT_CONFIGURABLE, DEFINE_PRESENT_ENUMERABLE, DEFINE_PRESENT_VALUE,
};

/// The `ACC_KIND_RECV` bit for a face closure that wants the
/// receiver in argv[0]; 0 for NULL / flag-less faces (header-flag
/// probe shared with the invoke paths in `crate::accessor`).
unsafe fn recv_kind_bit(face: *mut c_void) -> u64 {
    if unsafe { crate::accessor::closure_recv_first(face) } {
        crate::accessor::ACC_KIND_RECV as u64
    } else {
        0
    }
}

/// One accessor field (`get` / `set`) off the read's
/// `(anyv, owned)` pair, normalized to an **owned** closure ref:
/// absent / explicit `undefined` answer NULL; a Closure cell answers
/// its pointer with one transferred ref (borrows inc, getter
/// products transfer as-is); anything else is the §6.2.6.5
/// ToPropertyDescriptor "not callable" TypeError (`Err`, input
/// released).
unsafe fn take_accessor_closure(
    field: Option<(u64, bool)>,
    which: &str,
) -> Result<*mut c_void, ()> {
    let Some((anyv, owned)) = field else {
        return Ok(core::ptr::null_mut());
    };
    if nanbox::unbox_tag(anyv) as u64 == ANY_UNDEF {
        return Ok(core::ptr::null_mut());
    }
    // Closure heap cell — universal header type_tag at +4 (Tag::Closure
    // = 3). The cell gate keeps a ShortStr field on the not-callable
    // path without materializing (the pre-fix `unbox_value` minted an
    // owned Str the throw leg never reclaimed).
    let val = nanbox::cell_ptr(anyv) as u64;
    if val != 0 {
        let type_tag = unsafe { *((val as *const u8).add(4) as *const u16) };
        if type_tag == 3 {
            if !owned {
                unsafe { __torajs_rc_inc(val as *mut c_void) };
            }
            return Ok(val as *mut c_void);
        }
    }
    unsafe { release_desc_field(anyv, owned) };
    unsafe {
        if which == "get" {
            __torajs_throw_type_error(c"Getter must be a function.".as_ptr() as *const u8);
        } else {
            __torajs_throw_type_error(c"Setter must be a function.".as_ptr() as *const u8);
        }
    }
    Err(())
}

/// §6.2.6.5 ToPropertyDescriptor — the accessor half. Answers
/// `Some(_)` when the descriptor named a get / set face: the entry is
/// then already defined (`Some(1)`), refused (`Some(0)` — recorded as
/// a TypeError only for the throwing flavor), or a
/// ToPropertyDescriptor rejection already threw for either flavor
/// (step 15 mix, non-callable face — `Some(0)`); every field is then
/// consumed. `None` hands the caller the data half, fields untouched.
pub(super) unsafe fn try_define_accessor(
    obj_slot: *mut *mut c_void,
    key: *mut c_void,
    fields: &mut DescFields,
    throw_on_refusal: bool,
) -> Option<i64> {
    let (get_present, set_present) = (fields.has(GET), fields.has(SET));
    if !get_present && !set_present {
        return None;
    }
    // §6.2.6.5 step 15 mix rejection — bun-parity messages ('value'
    // wins when both are present, matching JSC).
    let value_present = fields.has(VALUE);
    if value_present || fields.has(WRITABLE) {
        unsafe { fields.release() };
        let msg = if value_present {
            c"Invalid property.  'value' present on property with getter or setter."
        } else {
            c"Invalid property.  'writable' present on property with getter or setter."
        };
        unsafe { __torajs_throw_type_error(msg.as_ptr() as *const u8) };
        return Some(0);
    }
    // take_accessor_closure answers an OWNED ref per closure (borrows
    // inc, getter products transfer); the pair takes both, and the
    // pair's own +1 transfers into the entry via define_apply's
    // ANY_HEAP consume.
    let Ok(get_ptr) = (unsafe { take_accessor_closure(fields.take(GET), "get") }) else {
        unsafe { fields.release() };
        return Some(0);
    };
    let Ok(set_ptr) = (unsafe { take_accessor_closure(fields.take(SET), "set") }) else {
        if !get_ptr.is_null() {
            unsafe { __torajs_value_drop_heap(get_ptr) };
        }
        unsafe { fields.release() };
        return Some(0);
    };
    // RFC 20260717-fnexpr-this-channel knife 5 — a fn-expr face
    // whose body says `this` carries FLAG_CLOSURE_RECV_FIRST on
    // its header; its kinds byte gains ACC_KIND_RECV so the pair
    // invoke puts the receiver in argv[0]. Runtime descriptor
    // walks (defineProperties / Object.create nesting) land here.
    let kinds = (crate::accessor::ACC_KIND_BOXED as u64 | unsafe { recv_kind_bit(get_ptr) })
        | ((crate::accessor::ACC_KIND_BOXED as u64 | unsafe { recv_kind_bit(set_ptr) }) << 8);
    let pair = unsafe { crate::accessor::__torajs_accessor_pair_new(get_ptr, set_ptr, kinds) };
    let mut flags_byte = DEFINE_PRESENT_VALUE;
    // Per-face present bits (chunk D) — the redefine merge keeps
    // the current face when absent from the descriptor.
    if get_present {
        flags_byte |= crate::layout::DEFINE_PRESENT_GET;
    }
    if set_present {
        flags_byte |= crate::layout::DEFINE_PRESENT_SET;
    }
    unsafe {
        fold_flag(
            fields.take(ENUMERABLE),
            DEFINE_PRESENT_ENUMERABLE,
            DEFINE_FLAG_ENUMERABLE,
            &mut flags_byte,
        );
        fold_flag(
            fields.take(CONFIGURABLE),
            DEFINE_PRESENT_CONFIGURABLE,
            DEFINE_FLAG_CONFIGURABLE,
            &mut flags_byte,
        );
    }
    Some(unsafe {
        define_apply(
            obj_slot,
            key,
            ANY_HEAP,
            pair as u64,
            flags_byte,
            throw_on_refusal,
        )
    })
}
