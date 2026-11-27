//! An `any` array value checked against an annotated element type and
//! shared as it is, never copied: the binding a typed catch parameter
//! makes over a thrown array, which must stay that same array.
//!
//! The check is the one the typed conversion makes
//! (`__torajs_arr_any_to_typed`), with one difference: a number element
//! is any number, so an integer and a double both pass, in a boxed slot
//! and in a typed block of either number kind. Nothing allocates, on
//! either outcome.

use core::ffi::c_void;

use torajs_rc::{
    ARR_KIND_BOOL, ARR_KIND_F64, ARR_KIND_HEAP, ARR_KIND_I64, FLAG_ARR_ANY, HeapHeader,
};

use crate::any::slot_anyvalue_ptr;
use crate::layout::ARR_LEN_OFF;

unsafe extern "C" {
    /// Cross-tier — torajs-anyvalue NaN-box decoder. Tag scheme:
    /// 0=Null, 1=Bool, 2=I64, 3=F64 (bits), 4=Heap, 5=Undef.
    fn __torajs_anyv_unbox_tag(v: u64) -> i64;
}

const TAG_BOOL: i64 = torajs_abi::AnySlotTag::Bool as i64;
const TAG_I64: i64 = torajs_abi::AnySlotTag::I64 as i64;
const TAG_F64: i64 = torajs_abi::AnySlotTag::F64 as i64;
const TAG_HEAP: i64 = torajs_abi::AnySlotTag::Heap as i64;

/// The element class an annotation asks for, spelled as the array kind
/// that carries it: `ARR_KIND_F64` for a number, `ARR_KIND_BOOL`, or
/// `ARR_KIND_HEAP` for any refcounted element.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    Number,
    Bool,
    Heap,
}

impl Class {
    /// The class `kind` spells; the compiler passes only the three
    /// kinds above, `ARR_KIND_F64` being the number.
    fn from_kind(kind: i64) -> Self {
        match kind {
            k if k == i64::from(ARR_KIND_BOOL) => Self::Bool,
            k if k == i64::from(ARR_KIND_HEAP) => Self::Heap,
            _ => Self::Number,
        }
    }

    /// Whether a typed block stamped with element kind `have` holds
    /// elements of this class.
    fn admits_kind(self, have: u16) -> bool {
        match self {
            Self::Number => have == ARR_KIND_I64 || have == ARR_KIND_F64,
            Self::Bool => have == ARR_KIND_BOOL,
            Self::Heap => have == ARR_KIND_HEAP,
        }
    }

    /// Whether a boxed slot `av` whose tag is `tag` holds an element of
    /// this class; `undefined` is no number.
    fn admits_slot(self, tag: i64, av: u64) -> bool {
        match self {
            Self::Number => tag == TAG_I64 || tag == TAG_F64,
            Self::Bool => tag == TAG_BOOL,
            Self::Heap => tag == TAG_HEAP && av != 0,
        }
    }
}

/// `__torajs_arr_cell_checked_from_any(v, kind)` — the boxed array cell
/// `v` holds, when every element is of the class `kind` names
/// (`ARR_KIND_F64` for a number, `ARR_KIND_BOOL`, `ARR_KIND_HEAP`).
/// A hole has no value and passes. Anything else is the catchable error
/// the typed conversion raises (a value that is no array and an element
/// of another class the TypeError, a sparse tail the RangeError),
/// answered as NULL. The cell is not retained: the box's stake passes
/// to the caller with it (a heap box is the cell's pointer).
///
/// # Safety
///
/// `v` is a valid NaN-box.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_arr_cell_checked_from_any(v: u64, kind: i64) -> *mut u8 {
    let cell = unsafe { crate::any_to_typed::__torajs_arr_cell_from_any(v) };
    if cell.is_null() {
        return cell;
    }
    if unsafe {
        crate::sparse_gate::sparse_tail_rejects(
            cell as *const c_void,
            c"sparse array tail is not yet supported in a typed-array conversion"
                .as_ptr()
                .cast(),
        )
    } {
        return core::ptr::null_mut();
    }
    if unsafe { holds_only(cell, Class::from_kind(kind)) } {
        cell
    } else {
        unsafe { crate::any_to_typed::throw_mismatch() }
    }
}

/// Whether every element of the live array `arr` is of `class`.
unsafe fn holds_only(arr: *mut u8, class: Class) -> bool {
    let hdr = arr as *const HeapHeader;
    if unsafe { (*hdr).flags } & FLAG_ARR_ANY == 0 {
        return class.admits_kind(unsafe { (*hdr).arr_elem_kind() });
    }
    let len = unsafe { *(arr.add(ARR_LEN_OFF) as *const u64) };
    // a hole is not an own property (§10.4.2): no value to check
    let may_hole = unsafe { crate::layout::needs_index_mop(arr as *const u8) };
    (0..len).all(|k| {
        if may_hole
            && unsafe {
                crate::define_index_flags::__torajs_arr_index_flags(arr as *const c_void, k)
            } & crate::define::F_HOLE
                != 0
        {
            return true;
        }
        let av = unsafe { *slot_anyvalue_ptr(arr, k) };
        class.admits_slot(unsafe { __torajs_anyv_unbox_tag(av) }, av)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_rc::ARR_KIND_UNSET;

    #[test]
    fn number_admits_both_number_kinds_and_tags() {
        let c = Class::from_kind(i64::from(ARR_KIND_F64));
        assert_eq!(c, Class::Number);
        assert!(c.admits_kind(ARR_KIND_I64));
        assert!(c.admits_kind(ARR_KIND_F64));
        assert!(!c.admits_kind(ARR_KIND_HEAP));
        assert!(!c.admits_kind(ARR_KIND_UNSET));
        assert!(c.admits_slot(TAG_I64, 1));
        assert!(c.admits_slot(TAG_F64, 1));
    }

    #[test]
    fn number_refuses_undefined_null_bool_and_cells() {
        let c = Class::Number;
        let undef = torajs_abi::AnySlotTag::Undef as i64;
        let null = torajs_abi::AnySlotTag::Null as i64;
        for tag in [undef, null, TAG_BOOL, TAG_HEAP] {
            assert!(!c.admits_slot(tag, 8), "tag {tag}");
        }
    }

    #[test]
    fn bool_and_heap_ask_for_their_own_kind() {
        let b = Class::from_kind(i64::from(ARR_KIND_BOOL));
        assert!(b.admits_kind(ARR_KIND_BOOL) && !b.admits_kind(ARR_KIND_I64));
        assert!(b.admits_slot(TAG_BOOL, 1) && !b.admits_slot(TAG_I64, 1));
        let h = Class::from_kind(i64::from(ARR_KIND_HEAP));
        assert!(h.admits_kind(ARR_KIND_HEAP) && !h.admits_kind(ARR_KIND_F64));
        assert!(h.admits_slot(TAG_HEAP, 0x1000));
        assert!(!h.admits_slot(TAG_HEAP, 0));
        assert!(!h.admits_slot(TAG_I64, 1));
    }
}
