//! Which cells a cycle-collector phase can descend into, answered off
//! one read of the cell's tag.

use core::ffi::c_void;

use crate::layout::{
    HeapHeader, TAG_CLOSURE, is_class_obj, is_visitable_arr, is_visitable_closure,
    is_visitable_dynobj, is_visitable_wrapper, nan_box_is_cell_like,
};

/// True iff any cycle-collector phase can descend into `p`. Today =
/// declared-class instances + arrays + dynobj dicts + closures +
/// async frames + primitive wrappers + capture boxes + the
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
#[inline(never)]
pub unsafe fn has_walkable_children(p: *mut c_void) -> bool {
    unsafe { walkable(p, |_| true) }
}

/// [`has_walkable_children`], with a class instance answered by
/// `class`: the cycle buffer asks there whether the instance may close
/// a cycle at all, and every other cell pays nothing for the question.
///
/// # Safety
/// As [`has_walkable_children`]; `class` is called only on a cell
/// that satisfies `is_class_obj`.
#[inline]
pub(crate) unsafe fn walkable(p: *mut c_void, class: impl FnOnce(*mut c_void) -> bool) -> bool {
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
        _ if unsafe { is_class_obj(p) } => class(p),
        _ => unsafe { other_walkable(p) },
    }
}

/// [`walkable`] of a cell no earlier arm answered. Out of line: both
/// copies of `walkable` (the collector's and the buffer's, which
/// inlines it) share one body for the shapes neither path is hot on.
///
/// # Safety
/// `p` is a live heap cell with a valid `HeapHeader`.
#[inline(never)]
unsafe fn other_walkable(p: *mut c_void) -> bool {
    unsafe {
        is_visitable_arr(p)
            || is_visitable_dynobj(p)
            || is_visitable_wrapper(p)
            || crate::layout_bag::is_visitable_bag(p)
            || crate::proxy::is_visitable_proxy(p)
            || crate::accessor::is_visitable_accessor(p)
            || crate::capture_box::is_visitable_box(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{FLAG_STATIC_LITERAL, TAG_OBJ};
    use crate::layout_table_stub::{LEAF_TAG, OPEN_TAG};

    /// Whether `walkable` asked the class question of a `TAG_OBJ` cell
    /// with class tag `tag` and header `flags`, and its answer when
    /// the question answers `yes`.
    fn asked(tag: u32, flags: u16, yes: bool) -> (bool, bool) {
        let mut c = [0u64; 6];
        c[0] = (flags as u64) << 48 | (TAG_OBJ as u64) << 32 | 1;
        c[1] = tag as u64;
        let mut asked = false;
        let p = c.as_mut_ptr() as *mut c_void;
        let answer = unsafe {
            walkable(p, |q| {
                assert_eq!(q, p);
                asked = true;
                yes
            })
        };
        (asked, answer)
    }

    #[test]
    fn a_class_cell_is_answered_by_the_class_question() {
        for tag in [LEAF_TAG, OPEN_TAG] {
            assert_eq!(asked(tag, 0, true), (true, true));
            assert_eq!(asked(tag, 0, false), (true, false));
        }
    }

    #[test]
    fn a_static_literal_or_a_cell_without_a_row_is_never_asked() {
        assert_eq!(asked(OPEN_TAG, FLAG_STATIC_LITERAL, true), (false, false));
        assert_eq!(asked(0, 0, true), (false, false));
        assert_eq!(asked(OPEN_TAG + 1, 0, true), (false, false));
    }
}
