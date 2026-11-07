//! A static field's own entry on the class object as a cell over the
//! field's `__sf_<C>__<f>` data global, declared only by a program that
//! can reach the class object as a value.

use core::ffi::c_void;

use super::*;

unsafe extern "C" {
    /// torajs-dynobj — fresh `+1`-rc GlobalCell over a data-global slot.
    fn __torajs_global_cell_alloc(
        slot_ptr: *mut c_void,
        kind: u64,
        init_ptr: *const c_void,
    ) -> *mut c_void;
}

/// One static-field own entry on the class object whose storage IS the
/// field's `__sf_<C>__<f>` data global: the entry holds a GlobalCell
/// over `slot_ptr`, so a read through the class object sees the slot's
/// current value and a write lands in the slot (the kernels see through
/// the cell, as they do for a script's top-level `var`). `kind` is the
/// slot's representation (`global_cell::KIND_*`). The cell is
/// detachable: a write the slot cannot spell, a redefine it cannot
/// honour, or a freeze turns the entry into a plain value. Same
/// attributes and tag-miss posture as `__torajs_class_static_field_define`.
///
/// # Safety
/// `name_str` is a live Str cell (caller-owned); `slot_ptr` is the
/// address of a data global that outlives the class object.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_class_static_field_bind(
    tag: i64,
    name_str: *const u8,
    slot_ptr: *mut c_void,
    kind: u64,
) {
    if !in_range(tag) || name_str.is_null() || slot_ptr.is_null() {
        return;
    }
    let class_anyv = unsafe { CLASSES_BY_TAG_IMM[tag as usize] };
    if !is_cell_imm(class_anyv) {
        return;
    }
    if unsafe { heap_type_tag(class_anyv as *const c_void) } != TAG_DYNOBJ {
        return;
    }
    unsafe {
        let kind = (kind & 0xff) | torajs_abi::dynobj::KIND_FLAG_DETACHABLE;
        let cell = __torajs_global_cell_alloc(slot_ptr, kind, core::ptr::null());
        let mut slot = class_anyv as *mut c_void;
        __torajs_dynobj_define_plain(
            &mut slot,
            name_str,
            ANY_HEAP as u64,
            cell as u64,
            DEFINE_FIELD_FLAGS,
        );
        CLASSES_BY_TAG_IMM[tag as usize] = slot as u64;
    }
}
