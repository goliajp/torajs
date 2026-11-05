//! A heap field read by name through a receiver that may hold an object
//! laid out otherwise than its type: the value the [[Get]] answered
//! crosses as the field's own cell, keeping its identity, when nothing
//! else could have put it there.
//!
//! A struct cell laying the field out as a heap slot holds a cell its
//! own typed writes put there (a write of another kind stays in the
//! declared-field shadow), so the answer crosses when it is that cell,
//! an object only when it fits the field's class too (its own typed
//! writes follow its own type, whose class may be wider than the
//! field's):
//! an instance of another class, or the struct cell of an object of no
//! class, reached the receiver through a checked crossing or through a
//! cast that judged that slot's cell (`anyv_cast::obj::open`). A slot
//! the instance lays out as `any` holds whatever the any lane wrote, so
//! its answer crosses only through the cast. A dynamic object (the
//! run-time copy of a spread) holds what was
//! copied or written under the name: the answer crosses when its heap
//! family is the field's, and for an array, when it is a typed block of
//! the field's element kind.
//!
//! Its entry is `torajs-anyvalue-own`'s, an archive member of its own;
//! being inline, the read is compiled there, so a program that never
//! calls it links none of it.

use core::ffi::c_void;

use torajs_rc::{
    ARR_KIND_UNSET, FAMILY_CLASS_SHIFT, FAMILY_KIND_SHIFT, FLAG_ARR_ANY, HeapHeader, Tag,
};

use crate::arg_struct_coerce::{__torajs_anyv_struct_fits, OBJ_TAG_OFF};
use crate::nanbox::{AnyValue, as_void_ptr, is_cell};

/// The cell `got` crossing into the field `key` of `inst`, with a
/// reference of its own; NULL when it does not cross, `got` untouched.
/// `want` is the field's heap tag, an array's element kind at
/// [`FAMILY_KIND_SHIFT`] or an object's class tag at
/// [`FAMILY_CLASS_SHIFT`], or 0 when no family test can tell the
/// field's cells apart.
///
/// # Safety
/// `inst` is a live object cell; `key` is a live Str cell; a cell
/// payload of `got` is live.
#[inline]
pub unsafe fn obj_field_named_cell(
    got: AnyValue,
    inst: *mut c_void,
    key: *const c_void,
    want: u64,
) -> *mut c_void {
    if !is_cell(got) {
        return core::ptr::null_mut();
    }
    let p = as_void_ptr(got);
    // the struct cell of an object of no class lays its slot out by its
    // own type, whose class may be wider than the field's (a `B` slot
    // read as a `D` field): an object it holds crosses only when it fits
    // the field's class too
    let fits = if unsafe { tag_of(inst) } == Tag::Obj as u16 {
        p == unsafe { own_heap_cell(inst, key) }
            && (want & 0xffff != Tag::Obj as u64 || unsafe { of_family(got, want) })
    } else {
        want != 0 && unsafe { of_family(got, want) }
    };
    if !fits {
        return core::ptr::null_mut();
    }
    unsafe { torajs_rc::__torajs_rc_inc(p) };
    p
}

/// The cell the instance `ptr`'s own heap-typed slot for `key` holds
/// (NULL when the slot holds none, when the name holds a value its slot
/// could not, which the declared-field shadow keeps, or when the field
/// is laid out as an `any` slot, which holds whatever the any lane
/// wrote).
///
/// # Safety
/// `ptr` is a live `Tag::Obj` cell; `key` is a live Str cell.
#[inline]
unsafe fn own_heap_cell(ptr: *mut c_void, key: *const c_void) -> *mut c_void {
    let k = unsafe { torajs_rc::str_wtf8::StrWtf8::of(key) };
    (unsafe { crate::struct_probe::field_read::own_slot::struct_heap_slot_cell(ptr, k.as_bytes()) })
        .unwrap_or(core::ptr::null_mut())
}

/// Whether the cell `got` is of the family `want` spells: an object
/// fits the layout of the class tag it names.
///
/// # Safety
/// `got` is a live heap cell.
#[inline]
unsafe fn of_family(got: AnyValue, want: u64) -> bool {
    let p = as_void_ptr(got);
    let tag = unsafe { tag_of(p) };
    if tag as u64 != want & 0xffff {
        return false;
    }
    if tag == Tag::Obj as u16 {
        let class_tag = (want >> FAMILY_CLASS_SHIFT) as u32;
        return unsafe { __torajs_anyv_struct_fits(got, class_tag, core::ptr::null()) } == 1;
    }
    let kind = (want >> FAMILY_KIND_SHIFT) as u16;
    if kind == 0 {
        return true;
    }
    let hdr = unsafe { &*p.cast::<HeapHeader>() };
    let have = hdr.arr_elem_kind();
    hdr.flags & FLAG_ARR_ANY == 0 && (have == kind || have == ARR_KIND_UNSET)
}

/// The heap tag of the live cell `p`.
///
/// # Safety
/// `p` is a live heap cell.
#[inline]
unsafe fn tag_of(p: *mut c_void) -> u16 {
    unsafe { p.cast::<u8>().add(OBJ_TAG_OFF).cast::<u16>().read() }
}
