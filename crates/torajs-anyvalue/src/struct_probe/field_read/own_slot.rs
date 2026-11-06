//! What an instance's own slot for a name holds as a heap cell, and
//! whether the name is an accessor there.

use super::*;

/// The cell the heap-typed data slot `name` of `ptr` holds: `None` when
/// the field is absent, deleted, an accessor, holds a shadow value, is
/// laid out as a slot of another type (an `any` slot holds whatever the
/// any lane wrote), or holds no cell.
///
/// # Safety
/// `ptr` is a live `Tag::Obj` heap pointer.
#[inline]
pub(crate) unsafe fn struct_heap_slot_cell(ptr: *mut c_void, name: &[u8]) -> Option<*mut c_void> {
    let (type_tag, raw, _) = unsafe { struct_field_raw(ptr, name) }?;
    (type_tag >= 4 && raw != 0).then_some(raw as *mut c_void)
}

/// Whether the own property `name` of `ptr` is an accessor: a declared
/// field redefined as one (its pair parked in the sidecar), or an
/// object-literal accessor member neither deleted nor replaced.
///
/// # Safety
/// `ptr` is a live `Tag::Obj` heap pointer.
pub(crate) unsafe fn struct_field_is_accessor(ptr: *mut c_void, name: &[u8]) -> bool {
    let (b, n) = (name.as_ptr(), name.len() as u32);
    let mut shadow = 0u64;
    if unsafe { __torajs_obj_field_shadow(ptr, b, n, &mut shadow) } != 0 {
        return unsafe { is_accessor_pair_box(shadow) };
    }
    let class_tag = unsafe { ptr.cast::<u8>().add(OBJ_CLASS_TAG_OFF).cast::<u32>().read() };
    let layout = unsafe { __torajs_struct_layout_lookup(class_tag) };
    !layout.is_null()
        && unsafe {
            __torajs_struct_accessor_find(layout, b, n, 0) != u32::MAX
                || __torajs_struct_accessor_find(layout, b, n, 1) != u32::MAX
        }
        && unsafe { super::accessor_state(ptr, name) } == super::AccessorState::Live
}
