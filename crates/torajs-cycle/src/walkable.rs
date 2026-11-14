//! Which cells a cycle-collector phase can descend into, answered off
//! one read of the cell's tag.

use core::ffi::c_void;

use crate::layout::{
    HeapHeader, TAG_CLOSURE, is_class_obj, is_visitable_arr, is_visitable_closure,
    is_visitable_dynobj, is_visitable_wrapper, nan_box_is_cell_like,
};

/// True iff any cycle-collector phase can descend into `p`. Today =
/// declared-class instances + arrays + dynobj dicts + closures +
/// async frames + primitive wrappers + the
/// [`bag_only_props_off`](crate::layout_bag::bag_only_props_off) shapes.
///
/// The cell-like gate is load-bearing, not defensive: an `any`-typed
/// class field is a cycle child (`Type::Any` is refcounted, so the
/// emit side records its offset in `child_offsets`), but the slot
/// holds a NaN-BOX, not a raw pointer. Every other child consumer
/// already gates — `rc_inc` / `rc_dec` / `__torajs_value_drop_heap`
/// all skip non-cell-like bits — and the collector was the one walk
/// that read the slot raw: `class K { v: any }` with `this.v = 1`
/// stored `0xFFFE…0001`, which the phases then dereferenced as a
/// header (wild read) and decremented (wild write). It only ever
/// fired once a program crossed the 1024-candidate auto-collect
/// threshold, so it read as a mysterious SIGSEGV at scale.
///
/// # Safety
/// `p` is NULL or a live heap cell with a valid `HeapHeader`.
#[inline]
pub unsafe fn has_walkable_children(p: *mut c_void) -> bool {
    if !nan_box_is_cell_like(p) {
        return false;
    }
    // Every predicate below accepts its own tags only, so the two
    // env-like shapes are answered off one tag read: a function value
    // released on every call (`p.then(f)` in a loop) reaches here each
    // time it is not walkable, and walked the whole chain before.
    match unsafe { (*(p as *const HeapHeader)).type_tag } {
        TAG_CLOSURE => unsafe { is_visitable_closure(p) },
        // a frame's trace reports its result; the module body's waiter has none, walkable too
        crate::frame::TAG_ASYNC_FRAME => {
            let trace = unsafe { crate::frame::frame_trace_fn(p) };
            debug_assert!(trace.is_some(), "an async frame's desc has no trace");
            trace.is_some()
        }
        _ => unsafe {
            is_class_obj(p)
                || is_visitable_arr(p)
                || is_visitable_dynobj(p)
                || is_visitable_wrapper(p)
                || crate::layout_bag::is_visitable_bag(p)
                || crate::proxy::is_visitable_proxy(p)
                || crate::accessor::is_visitable_accessor(p)
        },
    }
}
