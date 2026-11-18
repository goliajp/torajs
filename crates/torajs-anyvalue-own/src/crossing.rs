//! The entries only a program whose checker admitted an instance of
//! one class into another calls: the write of an admitted heap value
//! and the by-name read that keeps a field's own cell; and the private
//! write of a heap value of the field's own type through an `any`
//! receiver; and the write of an `any` value into an `any[]` slot.
//! Their bodies are torajs-anyvalue's, inline, so they are compiled
//! into this member and no other program links or walks them.

use core::ffi::c_void;

use torajs_anyvalue::cast_own_support::{
    any_member_set_admitted, obj_field_named_cell, priv_set_gate,
};
use torajs_anyvalue::nanbox::{AnyValue, as_void_ptr, is_cell};
use torajs_rc::{AnySlotTag, HeapHeader, Tag};

unsafe extern "C" {
    fn __torajs_any_member_set(
        recv_slot: *mut AnyValue,
        key: *mut c_void,
        tag: u64,
        value: u64,
        hint: i64,
    );
    fn __torajs_any_member_set_soft(
        recv_slot: *mut AnyValue,
        key: *mut c_void,
        tag: u64,
        value: u64,
        hint: i64,
    ) -> i64;
}

/// `__torajs_any_member_set` for a heap value the checker admitted into
/// the field `key` of the receiver's class type.
///
/// # Safety
/// As `__torajs_any_member_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_member_set_admitted(
    recv_slot: *mut AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
    strict: i64,
) {
    unsafe { any_member_set_admitted(recv_slot, key, tag, value, strict) }
}

/// `__torajs_any_member_set_priv` for a heap value of the type the
/// declaring class gives the private field `key`: past the brand gates
/// the receiver is an instance of that class or of a subclass, whose
/// slot for the field is of that type, so the value goes into the slot
/// rather than the declared-field shadow the plain write keeps a heap
/// value of unproven type in.
///
/// # Safety
/// As `__torajs_any_member_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_member_set_priv_admitted(
    recv_slot: *mut AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
    strict: i64,
) {
    if !unsafe { priv_set_gate(recv_slot, key, tag, value) } {
        unsafe { any_member_set_admitted(recv_slot, key, tag, value, strict) }
    }
}

/// `__torajs_any_member_set` for an `any` value written by name into
/// the field `key`, which instances wearing the class tag `class_tag`
/// lay out as an `any[]` slot. On such an instance an array goes into
/// that slot, as the typed lane's stores do: the slot's readers take an
/// array of any element kind, and the instance's typed readers read the
/// slot, never the declared-field shadow the plain write keeps a heap
/// value in. Anything else, and any other receiver, takes the plain
/// [[Set]] (`strict` non-zero: a refusal records the TypeError).
///
/// # Safety
/// As `__torajs_any_member_set`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_member_set_arr(
    recv_slot: *mut AnyValue,
    key: *mut c_void,
    tag: u64,
    value: u64,
    strict: i64,
    class_tag: u64,
) {
    if unsafe { arr_into_class_slot(*recv_slot, tag, value, class_tag) } {
        unsafe { any_member_set_admitted(recv_slot, key, tag, value, strict) }
    } else if strict != 0 {
        unsafe { __torajs_any_member_set(recv_slot, key, tag, value, -1) }
    } else {
        unsafe { __torajs_any_member_set_soft(recv_slot, key, tag, value, -1) };
    }
}

/// Whether `recv` is a class instance wearing `class_tag` and the pair
/// `(tag, value)` an array cell. The tag names one layout, the one the
/// compiler found the field an `any[]` slot in.
///
/// # Safety
/// A cell `recv` boxes is live; a heap payload `value` is live.
#[inline]
unsafe fn arr_into_class_slot(recv: AnyValue, tag: u64, value: u64, class_tag: u64) -> bool {
    if !is_cell(recv) || tag != AnySlotTag::Heap as u64 || value == 0 {
        return false;
    }
    let p = as_void_ptr(recv).cast::<HeapHeader>();
    let cell = value as *const HeapHeader;
    // an object cell's class tag is the u32 right after its header
    unsafe {
        (*p).type_tag == Tag::Obj as u16
            && u64::from(p.add(1).cast::<u32>().read()) == class_tag
            && (*cell).type_tag == Tag::Arr as u16
    }
}

/// The cell `got` crossing into the field `key` of `inst`, with a
/// reference of its own; NULL when it does not cross.
///
/// # Safety
/// `inst` is a live object cell; `key` is a live Str cell; a cell
/// payload of `got` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_obj_field_named_cell(
    got: AnyValue,
    inst: *mut c_void,
    key: *const c_void,
    want: u64,
) -> *mut c_void {
    unsafe { obj_field_named_cell(got, inst, key, want) }
}
