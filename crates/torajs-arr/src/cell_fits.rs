//! The boxed adapter's layout test for an array-of-struct slot.
//!
//! A typed body given `toks: Tok[]` indexes the array and reads each
//! element through `Tok`'s layout — sound only for a typed array of
//! cells of that layout or of one extending it field for field. The
//! adapter of such a body asks this kernel ahead of its unbox, the way
//! it asks `__torajs_anyv_struct_fits` for a plain struct slot, and
//! hands a call whose argument does not fit to the body's all-`any`
//! twin, where `toks[i].value` is the generic [[Get]] (§13.3.2.1) and
//! `null.length` the TypeError §13.3.2.1 step 1 asks for.
//!
//! Fits: a `Tag::Arr` cell with raw heap-pointer slots
//! (`ARR_KIND_HEAP`, stamped when the array crossed into `any`) and
//! no exotic index or sparse tail, every live slot of which is a cell
//! `__torajs_anyv_struct_fits` admits — behind `depth - 1` more levels
//! of such arrays for a nested slot type. Everything else does not: an
//! `Array<Any>` block (boxes, not pointers), an unstamped or
//! scalar-kind block, a NULL slot (a `(Tok | null)[]`, whose `.value`
//! read is the TypeError §13.3.2.1 asks for, not a typed null
//! dereference), a string, a `null`, an `undefined`.

use crate::layout::{ARR_HEAD_OFF, ARR_LEN_OFF, arr_data};
use torajs_rc::arr_kind::{SLOT_KIND_NONE, SLOT_KIND_NUM, SLOT_LEVEL_BITS, SLOT_TAG_NONE};
use torajs_rc::{
    ARR_KIND_F64, ARR_KIND_HEAP, ARR_KIND_I64, ARR_KIND_UNSET, FLAG_ARR_ANY, FLAG_ARR_EXOTIC_INDEX,
    FLAG_ARR_SPARSE_TAIL, HeapHeader, HeapHeaderRc, Tag,
};

unsafe extern "C" {
    /// A heap cell's pointer, 0 for every immediate.
    fn __torajs_anyv_cell_ptr(v: u64) -> i64;
    /// 1 when the cell has the class's layout or one extending it, and
    /// wears one of the tags of the class list `kin` when that is not
    /// null.
    fn __torajs_anyv_struct_fits(v: u64, class_tag: u32, kin: *const u8) -> i64;
}

/// `__torajs_anyv_arr_fits(v, class_tag, depth, kin)` — see the module
/// doc. 1 when `v` is an array that fits a slot of `depth` levels of
/// array over cells of `class_tag`; 0 otherwise. `kin` is the element
/// slot's class list (null for none), asked of every element.
///
/// # Safety
/// `v` is a valid NaN-box; a cell it names is live; `kin` is null or a
/// class list.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_arr_fits(
    v: u64,
    class_tag: u32,
    depth: i64,
    kin: *const u8,
) -> i64 {
    let cell = unsafe { __torajs_anyv_cell_ptr(v) } as *const u8;
    i64::from(!cell.is_null() && unsafe { arr_fits(cell, class_tag, depth, kin) })
}

/// `__torajs_anyv_arr_cell(v, shape)` — 1 when `v` is an array block a
/// typed body over non-struct elements can index as it is. The adapter
/// of such an array slot asks it ahead of its pointer unbox and hands
/// every other argument to the all-`any` twin, where `xs.length` on
/// `null` is the TypeError §13.3.2.1 asks for and an element is read
/// through the generic [[Get]].
///
/// `shape` is the slot's shape word (`torajs_rc::arr_kind::
/// SLOT_LEVEL_BITS`). An `any[]` level reads every block kind-aware, so
/// any `Tag::Arr` cell fits it. A declared `number` level read as
/// `any` (`SLOT_KIND_NUM`) reads kind-aware too, but converts what it
/// reads to a number: it takes a block of raw numbers, either kind,
/// and not a block of boxes. Any other level needs a block stamped
/// with exactly its kind: an `Array<Any>` block holds boxes, not raw
/// slots, an unstamped or differently stamped block holds another
/// representation, and an exotic index or a sparse tail is not in the
/// slots at all. A heap level walks every element: each must be a cell
/// with the level's tag, and an array element fits the next level.
///
/// # Safety
/// `v` is a valid NaN-box; a cell it names is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_arr_cell(v: u64, shape: u64) -> i64 {
    let cell = unsafe { __torajs_anyv_cell_ptr(v) } as *const u8;
    i64::from(!cell.is_null() && unsafe { arr_cell_fits(cell, shape) })
}

/// # Safety
/// `arr` is a live heap cell.
unsafe fn arr_cell_fits(arr: *const u8, shape: u64) -> bool {
    const UNFIT: u16 = FLAG_ARR_ANY | FLAG_ARR_EXOTIC_INDEX | FLAG_ARR_SPARSE_TAIL;
    let hdr = unsafe { &*(arr as *const HeapHeader) };
    if hdr.tag() != Tag::Arr {
        return false;
    }
    let kind = shape & 0b111;
    if kind == u64::from(ARR_KIND_UNSET) {
        return true;
    }
    if kind == SLOT_KIND_NUM {
        let raw = hdr.arr_elem_kind();
        return hdr.flags & UNFIT == 0 && (raw == ARR_KIND_I64 || raw == ARR_KIND_F64);
    }
    if kind == SLOT_KIND_NONE || hdr.flags & UNFIT != 0 || u64::from(hdr.arr_elem_kind()) != kind {
        return false;
    }
    if kind != u64::from(ARR_KIND_HEAP) {
        return true;
    }
    let want = (shape >> 3) & SLOT_TAG_NONE;
    let next = shape >> SLOT_LEVEL_BITS;
    unsafe { live_slots(arr) }.all(|p| {
        if p == 0 {
            return false;
        }
        let cell = p as *const u8;
        let tag = unsafe { &*(cell as *const HeapHeader) }.type_tag;
        u64::from(tag) == want && (tag != Tag::Arr as u16 || unsafe { arr_cell_fits(cell, next) })
    })
}

/// The raw words of an array block's live slots, which start at the
/// deque head: a shifted array keeps its data pointer and moves the
/// head instead.
///
/// # Safety
/// `arr` is a live `Tag::Arr` block with raw (non-boxed) slots.
unsafe fn live_slots(arr: *const u8) -> impl Iterator<Item = u64> {
    let len = unsafe { *(arr.add(ARR_LEN_OFF) as *const u64) };
    let head = unsafe { *(arr.add(ARR_HEAD_OFF) as *const u32) } as u64;
    let data = unsafe { arr_data(arr) };
    (head..head + len).map(move |i| unsafe { *(data.add(i as usize * 8) as *const u64) })
}

/// # Safety
/// `arr` is a live heap cell.
unsafe fn arr_fits(arr: *const u8, class_tag: u32, depth: i64, kin: *const u8) -> bool {
    const UNFIT: u16 = FLAG_ARR_ANY | FLAG_ARR_EXOTIC_INDEX | FLAG_ARR_SPARSE_TAIL;
    let hdr = unsafe { &*(arr as *const HeapHeader) };
    if hdr.tag() != Tag::Arr || hdr.flags & UNFIT != 0 || hdr.arr_elem_kind() != ARR_KIND_HEAP {
        return false;
    }
    unsafe { live_slots(arr) }.all(|p| {
        if p == 0 {
            return false;
        }
        if depth <= 1 {
            let fits = unsafe { __torajs_anyv_struct_fits(p, class_tag, kin) };
            return fits == 1;
        }
        unsafe { arr_fits(p as *const u8, class_tag, depth - 1, kin) }
    })
}
