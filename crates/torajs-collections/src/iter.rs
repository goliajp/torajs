//! MapIter — stateful iterator returned by `m.keys() / .values() /
//! .entries()` + `s.entries()`, plus `m.forEach` helper.
//!
//! Port of `runtime_map.c::{__torajs_map_iter_next,
//! __torajs_map_iter_create_keys/values/entries/set_entries,
//! __torajs_map_iter_step, __torajs_map_iter_drop}` (P4.3-f,
//! 2026-05-24).
//!
//! ## Two surfaces
//!
//! - **`__torajs_map_iter_next`** — used by `Map.prototype.forEach` /
//!   `Set.prototype.forEach` and the runtime kernels that walk a Map.
//!   The caller owns a [`crate::cursor::MapCursor`] record (on its
//!   stack), registered on the Map for the length of the walk. No
//!   MapIter struct; fills (k_tag, k_payload, v_tag, v_payload)
//!   out-params per live entry.
//!
//! - **`MapIter` struct + step/drop** — used by `m.keys() / .values() /
//!   .entries()` (returns a stateful iterator). Holds a strong ref to
//!   source Map (so iteration stays valid past caller-side binding
//!   drop). 4 create variants × `iter.next()` step.
//!
//! ## ENTRIES yield: `[k, v]` Array<Any> per step
//!
//! `MAP_ITER_ENTRIES` (and `MAP_ITER_SET_ENTRIES` which yields
//! `[k, k]` per spec §24.2.3.6) builds a fresh `Array<Any>(2)` per
//! step. Pre-decrement trick: the result will be wrapped by
//! `__torajs_any_box(ANY_HEAP, arr)` which rc_inc's the payload —
//! to land at refcount=1 (single owner), we decrement before
//! returning so any_box's inc balances to 1. Same idiom as
//! C-side `map_iter_make_pair_arr`.

use core::ffi::c_void;

use crate::cursor::MapCursor;
use crate::layout::{ANY_HEAP, ANY_UNDEF, HeapHeader, Map};

unsafe extern "C" {
    /// torajs-mmalloc libc-compat alloc/free — v0.7-A2 step 6b cutover.
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_rc_dec(p: *mut c_void) -> i32;
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-cycle — cycle-root buffer push / scrub (rationale in
    /// `torajs-cycle::buffer`). The push is gated on
    /// `has_walkable_children`, so a bagless cell pays a tag test.
    fn __torajs_cycle_buffer(p: *mut c_void);
    fn __torajs_cycle_unbuffer(p: *mut c_void);
    /// Cross-tier — torajs-arr's Array<Any> alloc (refcount=1; 16B slots).
    fn __torajs_arr_alloc_any(cap: u64) -> *mut c_void;
    /// Cross-tier — push an Any-tagged value into an Array<Any>; may
    /// reallocate; returns the (possibly relocated) array head.
    fn __torajs_arr_push_any(arr: *mut c_void, tag: u64, value: u64) -> *mut c_void;
    /// torajs-anyvalue — NaN-box AnyValue decoders (Step 7e-C).
    fn __torajs_anyv_unbox_tag(v: u64) -> i64;
    fn __torajs_anyv_unbox_value(v: u64) -> i64;
}

/// `type_tag` for MapIter heap blocks (matches `torajs_rc::Tag::MapIter`
/// = 16 and the C-side `__TORAJS_TAG_MAP_ITER`).
pub const TAG_MAP_ITER: u16 = torajs_abi::Tag::MapIter as u16;

/// Iteration kind — what each step yields.
pub const MAP_ITER_KEYS: u32 = 0;
pub const MAP_ITER_VALUES: u32 = 1;
/// `Map.entries()` — yield `[k, v]` Array<Any>.
pub const MAP_ITER_ENTRIES: u32 = 2;
/// `Set.entries()` — yield `[k, k]` per spec §24.2.3.6 (callback's
/// second arg = first).
pub const MAP_ITER_SET_ENTRIES: u32 = 3;

/// MapIter heap block — 48 bytes. The walk record sits right after
/// the header, so `cur.map` is at offset 8 where the cycle collector
/// reads an iterator's source (shared with ArrIter's `arr`).
#[repr(C)]
pub(crate) struct MapIter {
    header: HeapHeader,
    /// The source Map (`cur.map`, one strong reference) and the walk
    /// position, registered on the Map's cursor chain until the walk
    /// runs out or the cell dies. A null `cur.map` is a finished walk.
    pub(crate) cur: MapCursor,
    /// Lazy own-property bag — §24.1.5.1 / §24.2.5.1 mint an
    /// ORDINARY object, so `it.zz = 1` is an ordinary own property
    /// and the cursor / kind are internal state. NULL until
    /// the first such write (see [`MAP_ITER_PROPS_OFF`]).
    props: *mut c_void,
    pub(crate) kind: u32,
    _pad: u32,
}

/// Byte offset of `MapIter::props` — mirrored by torajs-anyvalue
/// (`member_get_layout::ITER_PROPS_OFF`, shared with ArrIter, whose
/// layout puts its bag at the same offset) and torajs-meta.
pub const MAP_ITER_PROPS_OFF: usize = 32;

/// The next live entry of the walk `it`, or `None` once it has run
/// out — at which point the walk leaves the Map's cursor chain and
/// drops its reference to the Map (§24.1.5.1 sets [[IteratedObject]]
/// to undefined), so a later `set` does not revive a finished walk.
///
/// # Safety
/// `it` is a live MapIter.
pub(crate) unsafe fn iter_advance(it: *mut MapIter) -> Option<(*mut Map, usize)> {
    unsafe {
        let m = (*it).cur.map;
        if let Some(at) = MapCursor::step(&mut (*it).cur) {
            return Some((m, at));
        }
        if !m.is_null() {
            MapCursor::close(&mut (*it).cur);
            __torajs_value_drop_heap(m as *mut c_void);
        }
        None
    }
}

/// `__torajs_map_iter_detach(it)` — the cycle collector is breaking
/// the iterator's source edge (it nulls `cur.map` itself): leave the
/// Map's cursor chain first, while both cells are still allocated, so
/// a Map that outlives this iterator keeps no dangling cursor.
///
/// # Safety
/// `iter_p` is a live MapIter.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_detach(iter_p: *mut c_void) {
    unsafe { MapCursor::close(&mut (*(iter_p as *mut MapIter)).cur) }
}

/// `__torajs_map_iter_next(m, c, *out_*)` — advance the walk record
/// `c` ([`crate::cursor::MapCursor`], on the caller's stack) over `m`;
/// returns 1 + fills out-params on a live entry hit, 0 once the walk
/// has run off `n_used`. Used by `forEach` and the runtime kernels that
/// walk a Map / Set. The pairs are BORROWED from the entry.
///
/// The caller writes `c.map = NULL, c.pos = -1` before the first call,
/// which registers `c` on `m`; the call that runs out unregisters it.
/// A walk left early (a throwing callback) unregisters through
/// `__torajs_map_cursor_close`, which is a no-op on a record that is not
/// registered.
///
/// # Safety
/// `m` is null or a live Map; `c` is such a record, at the same
/// address for the whole walk; all `out_*` are valid writable pointers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_next(
    m: *mut c_void,
    c: *mut c_void,
    out_k_tag: *mut i64,
    out_k_payload: *mut i64,
    out_v_tag: *mut i64,
    out_v_payload: *mut i64,
) -> i64 {
    let c = c as *mut MapCursor;
    unsafe {
        if (*c).map.is_null() && (*c).pos == -1 {
            MapCursor::open(c, m as *mut Map);
        }
        let m = (*c).map;
        let Some(at) = MapCursor::step(c) else {
            MapCursor::close(c);
            return 0;
        };
        let e = (*m).entries.add(at);
        let k_anyv = (*e).key_anyv;
        let v_anyv = (*e).value_anyv;
        *out_k_tag = __torajs_anyv_unbox_tag(k_anyv);
        *out_k_payload = __torajs_anyv_unbox_value(k_anyv);
        *out_v_tag = __torajs_anyv_unbox_tag(v_anyv);
        *out_v_payload = __torajs_anyv_unbox_value(v_anyv);
    }
    1
}

/// Internal: alloc a MapIter struct with given source Map + kind.
/// rc_inc's the source Map so iteration stays valid past caller-side
/// binding drop.
unsafe fn create_with_kind(map_p: *mut c_void, kind: u32) -> *mut c_void {
    let it = unsafe { malloc(core::mem::size_of::<MapIter>()) } as *mut MapIter;
    unsafe {
        (*it).header = HeapHeader {
            refcount: 1,
            type_tag: TAG_MAP_ITER,
            flags: 0,
        };
        (*it).kind = kind;
        (*it)._pad = 0;
        // No own property written yet — the bag is minted by the
        // first `it.zz = 1`, never here.
        (*it).props = core::ptr::null_mut();
        if !map_p.is_null() {
            __torajs_rc_inc(map_p);
        }
        MapCursor::open(&mut (*it).cur, map_p as *mut Map);
    }
    it as *mut c_void
}

/// `__torajs_map_iter_create_keys(m)` — KEYS-kind iterator.
///
/// # Safety
/// `m` is null or a live Map heap pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_create_keys(map_p: *mut c_void) -> *mut c_void {
    unsafe { create_with_kind(map_p, MAP_ITER_KEYS) }
}

/// `__torajs_map_iter_create_values(m)` — VALUES-kind iterator.
///
/// # Safety
/// Same as keys.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_create_values(map_p: *mut c_void) -> *mut c_void {
    unsafe { create_with_kind(map_p, MAP_ITER_VALUES) }
}

/// `__torajs_map_iter_create_entries(m)` — ENTRIES `[k, v]` iterator.
///
/// # Safety
/// Same as keys.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_create_entries(map_p: *mut c_void) -> *mut c_void {
    unsafe { create_with_kind(map_p, MAP_ITER_ENTRIES) }
}

/// `__torajs_map_iter_create_set_entries(m)` — SET_ENTRIES `[k, k]`
/// iterator (per spec §24.2.3.6).
///
/// # Safety
/// Same as keys.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_create_set_entries(map_p: *mut c_void) -> *mut c_void {
    unsafe { create_with_kind(map_p, MAP_ITER_SET_ENTRIES) }
}

/// Internal: alloc a fresh `[a, b]` Array<Any>(2) at refcount 1 and
/// hand that one reference to the caller, who transfers it into the
/// `.value` box.
///
/// This used to pre-decrement the refcount to 0 "so the upcoming
/// `__torajs_any_box` wrap rc_inc's it back to exactly 1". That wrap
/// is `__torajs_anyv_box_from_pair`, whose heap arm is a bare
/// `box_void_ptr` — it does not inc, it takes ownership of the
/// reference it is given (its own safety contract says so). So the
/// pre-dec left a LIVE array at refcount 0: the first release ran
/// `0 - 1`, wrapped to u32::MAX, and the block was never freed nor
/// scrubbed from the cycle-root buffer (rotation 323).
unsafe fn make_pair_arr(t1: u8, p1: u64, t2: u8, p2: u64) -> *mut c_void {
    unsafe {
        let mut arr = __torajs_arr_alloc_any(2);
        if t1 == ANY_HEAP && p1 != 0 {
            __torajs_rc_inc(p1 as *mut c_void);
        }
        arr = __torajs_arr_push_any(arr, t1 as u64, p1);
        if t2 == ANY_HEAP && p2 != 0 {
            __torajs_rc_inc(p2 as *mut c_void);
        }
        arr = __torajs_arr_push_any(arr, t2 as u64, p2);
        arr
    }
}

/// `__torajs_map_iter_step(iter, *out_tag, *out_payload)` — advance
/// the cursor + fill out-params with the next yielded (tag, payload)
/// per the iter's kind. Returns 1 on hit, 0 when cursor runs past
/// `n_used`.
///
/// Heap payloads leave here OWNED: the KEYS / VALUES arms rc_inc the
/// entry's slot (rotation 323 — see the note inside), and the ENTRIES
/// arms answer a `make_pair_arr` at refcount 1. The consumer adopts
/// that reference and must not add one of its own. This header said
/// the opposite until rotation 543, and `map_iter_method` was written
/// against the header rather than the body — one stranded reference
/// per yielded heap value.
///
/// # Safety
/// `iter_p` is null or a live MapIter. `out_*` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_step(
    iter_p: *mut c_void,
    out_tag: *mut i64,
    out_payload: *mut i64,
) -> i64 {
    if iter_p.is_null() {
        unsafe {
            *out_tag = ANY_UNDEF as i64;
            *out_payload = 0;
        }
        return 0;
    }
    let it = iter_p as *mut MapIter;
    let Some((m, at)) = (unsafe { iter_advance(it) }) else {
        unsafe {
            *out_tag = ANY_UNDEF as i64;
            *out_payload = 0;
        }
        return 0;
    };
    let e = unsafe { (*m).entries.add(at) };
    let (tag, payload) = unsafe {
        let k_anyv = (*e).key_anyv;
        let v_anyv = (*e).value_anyv;
        let kt = __torajs_anyv_unbox_tag(k_anyv) as u8;
        let kp = __torajs_anyv_unbox_value(k_anyv) as u64;
        match (*it).kind {
            // The `.value` box adopts whatever payload it is
            // handed, so a heap one leaves here already +1'd —
            // the entry keeps its own stake. Without this the box
            // and the map both believed they owned the single
            // reference and the element died under the map.
            k if k == MAP_ITER_KEYS => {
                if kt == ANY_HEAP && kp != 0 {
                    __torajs_rc_inc(kp as *mut c_void);
                }
                (kt as i64, kp as i64)
            }
            k if k == MAP_ITER_VALUES => {
                let vt = __torajs_anyv_unbox_tag(v_anyv);
                let vp = __torajs_anyv_unbox_value(v_anyv);
                if vt == ANY_HEAP as i64 && vp != 0 {
                    __torajs_rc_inc(vp as *mut c_void);
                }
                (vt, vp)
            }
            k if k == MAP_ITER_ENTRIES => {
                let vt = __torajs_anyv_unbox_tag(v_anyv) as u8;
                let vp = __torajs_anyv_unbox_value(v_anyv) as u64;
                let arr = make_pair_arr(kt, kp, vt, vp);
                (ANY_HEAP as i64, arr as i64)
            }
            k if k == MAP_ITER_SET_ENTRIES => {
                let arr = make_pair_arr(kt, kp, kt, kp);
                (ANY_HEAP as i64, arr as i64)
            }
            _ => (ANY_UNDEF as i64, 0),
        }
    };
    unsafe {
        *out_tag = tag;
        *out_payload = payload;
    }
    1
}

/// `__torajs_map_iter_drop(iter)` — rc-aware drop. Releases strong
/// ref on source Map + frees iter struct. Routed via TAG_MAP_ITER
/// in value_drop_heap.
///
/// # Safety
/// `iter_p` is null or a live MapIter.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_map_iter_drop(iter_p: *mut c_void) {
    if iter_p.is_null() {
        return;
    }
    if unsafe { __torajs_rc_dec(iter_p) } == 0 {
        // Still referenced. A live own-property bag makes this cell a
        // potential cycle root — the shape rotation 528 taught the
        // collector to walk, and the reason it can now be reached.
        unsafe { __torajs_cycle_buffer(iter_p) };
        return;
    }
    let it = iter_p as *mut MapIter;
    unsafe {
        let map = (*it).cur.map;
        if !map.is_null() {
            MapCursor::close(&mut (*it).cur);
            __torajs_value_drop_heap(map as *mut c_void);
        }
        // Own-property bag — the universal dispatcher routes it to
        // the dynobj drop.
        let props = (*it).props;
        if !props.is_null() {
            (*it).props = core::ptr::null_mut();
            __torajs_value_drop_heap(props);
        }
        // Scrub from the root buffer before the memory goes away: a
        // cell buffered above that later normal-drops to zero would
        // leave a dangling candidate. No-op when never buffered.
        __torajs_cycle_unbuffer(iter_p);
        free(iter_p);
    }
}
