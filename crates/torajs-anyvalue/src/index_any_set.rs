//! `__torajs_any_index_set` — `recv[idx] = v` where the receiver is
//! an `any` value (write dual of [`crate::index_any`]'s read tree;
//! split out at 刀 9 when the wrapper arm pushed the shared file
//! over the 500-line limit). Verbatim move — the dispatch arms and
//! the pair-ABI ownership ledger are unchanged.

use core::ffi::c_void;

use torajs_rc::{FLAG_ARR_EXOTIC_INDEX, FLAG_FROZEN, FLAG_NON_EXTENSIBLE, FLAG_SEALED, Tag};

use crate::index_any::i64_dec;

use crate::nanbox::{AnyValue, as_void_ptr, is_cell, is_null, is_undefined};

unsafe extern "C" {
    /// torajs-buffer — §10.4.5.5 element write.
    fn __torajs_typedarray_index_set(recv: AnyValue, index: f64, value: AnyValue);
    /// torajs-arr — kind-aware `arr[idx] = (tag, value)` (pair ABI,
    /// tag 4 transfers one rc).
    fn __torajs_arr_index_set(arr: *mut c_void, idx: i64, tag: u64, value: u64);
    /// torajs-arr — §10.4.2.1 store refusal for one index (writable
    /// / hole-vs-extensible, integrity level folded in). Shared with
    /// the typed tier's emitted pre-store gate.
    fn __torajs_arr_index_refuses_store(arr: *const c_void, idx: u64) -> i32;
    /// Universal NaN-box-safe heap dropper (torajs-value-drop).
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-str — release a heap Str reference.
    fn __torajs_str_drop(s: *mut c_void);
    /// torajs-throw — record a pending catchable TypeError.
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    /// torajs-str — heap Str constructor (rc=1) for the decimal key.
    fn __torajs_str_alloc(src: *const u8, len: i64) -> *mut u8;
    /// torajs-dynobj — keyed store (resize writes the relocated
    /// block back through the slot).
    fn __torajs_dynobj_set(obj_slot: *mut *mut c_void, key: *mut c_void, tag: u64, value: u64);
    /// torajs-num — the canonical decimal spelling of an index key.
    fn __torajs_i64_to_str(n: i64) -> *mut c_void;
}

/// `recv[idx] = (tag, value)` where the receiver is an `any` value
/// (RFC 20260704 S3-set). Pair ABI mirrors ssa-lower's
/// `pack_any_slot_value` — for `tag == 4` the caller transfers
/// ownership of one rc; every path that doesn't store the pair
/// releases it.
///
/// - `null` / `undefined` receiver → catchable TypeError.
/// - primitive receivers (numbers / bools, and a heap Str cell) →
///   catchable TypeError. §13.15.2 PutValue on a primitive base runs
///   [[Set]] on the wrapper, which finds no setter and refuses
///   CreateDataProperty on a non-object receiver (a String's own
///   index is non-writable besides); a module-strict program turns
///   the refusal into the TypeError — the answer the member spelling
///   (`n.x = 1`) already gave, while `n[0] = 1` silently discarded
///   the value on the sloppy-mode reading this doc used to cite.
/// - `Tag::Arr` cell → `__torajs_arr_index_set` (kind-aware; OOB →
///   catchable RangeError, kind mismatch → catchable TypeError).
/// - `Tag::DynObj` (L3b #3, chunk 527) → the numeric key
///   stringifies to its decimal form and stores through
///   `__torajs_dynobj_set` (the pair transfers into the bucket); a
///   resize-relocated block writes the fresh cell back through
///   `recv_slot` (NULL for non-Ident receivers — same canonical-slot
///   shape as the member-set gate).
/// - any other heap tag → explicit TypeError.
///
/// # Safety
/// Cell receivers must be valid heap pointers matching their header
/// tag layout; a `tag == 4` `value` must be 0 or a valid owned heap
/// pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_index_set(
    recv: AnyValue,
    idx: i64,
    tag: u64,
    value: u64,
    recv_slot: *mut u64,
) {
    unsafe { any_index_set_impl(recv, idx, tag, value, recv_slot, true) };
}

/// §13.15.2 sloppy-assignment flavor — a [[Set]] refusal (a
/// non-writable index, a non-extensible receiver, a primitive base,
/// a falsish proxy trap) answers `0` instead of recording the strict
/// TypeError; a handled write answers `1`. Same parameterization as
/// `__torajs_any_member_set_soft`. The nullish-base TypeError is not
/// a refusal (§13.15.2 step 1.b ToObject throws in every goal) and
/// both flavors record it.
///
/// # Safety
/// Same contract as [`__torajs_any_index_set`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_any_index_set_soft(
    recv: AnyValue,
    idx: i64,
    tag: u64,
    value: u64,
    recv_slot: *mut u64,
) -> i64 {
    unsafe { any_index_set_impl(recv, idx, tag, value, recv_slot, false) }
}

/// Flavor-carrying core of the two shells above — `throw_on_refusal`
/// picks strict assignment (record the TypeError) or the sloppy /
/// Reflect.set answer (`0`). Returns 1 = written, 0 = refused.
pub(crate) unsafe fn any_index_set_impl(
    recv: AnyValue,
    idx: i64,
    tag: u64,
    value: u64,
    recv_slot: *mut u64,
    throw_on_refusal: bool,
) -> i64 {
    if is_null(recv) || is_undefined(recv) {
        unsafe {
            drop_transferred_pair(tag, value);
            __torajs_throw_type_error(c"cannot set properties of null or undefined".as_ptr());
        }
        return 0;
    }
    if !is_cell(recv) {
        unsafe {
            drop_transferred_pair(tag, value);
            if throw_on_refusal {
                __torajs_throw_type_error(
                    c"cannot assign to a property of this any value".as_ptr(),
                );
            }
        }
        return 0;
    }
    let ptr = as_void_ptr(recv);
    let hdr_tag = unsafe { (ptr.cast::<u8>().add(4) as *const u16).read() };
    // §6.1.7 — a Proxy sees `p[0] = v` spelled `"0"`, and the write
    // is its [[Set]] (RFC 20260823-proxy-substrate 刀 2).
    if hdr_tag == Tag::Proxy as u16 {
        return unsafe { proxy_index_set(recv, ptr, idx, tag, value, throw_on_refusal) };
    }
    // §10.4.5.5 TypedArraySetElement — the coercion runs first and
    // unconditionally, and the store only happens when the index is
    // a valid one. The kernel owns that order; the pair arrives
    // transferred, so it is boxed for the call and released after.
    if hdr_tag == Tag::TypedArray as u16 {
        unsafe {
            let boxed = crate::__torajs_anyv_box_from_pair(tag as i64, value as i64);
            __torajs_typedarray_index_set(recv, idx as f64, boxed);
            crate::__torajs_anyv_rc_dec(boxed);
        }
        return 1;
    }
    if hdr_tag == Tag::Arr as u16 {
        // §10.4.2.1 / OrdinarySetWithOwnDescriptor — a non-writable
        // own index refuses the store, and a module-strict program
        // turns that refusal into a TypeError. The element domain has
        // no per-slot attribute storage, so the flags probe folds in
        // both the defineProperty shadow and the cell's integrity
        // level; an out-of-range index owns nothing and falls through
        // to the kernel's own RangeError. Pre-fix `Object.freeze(a)`
        // left `a[i] = v` MUTATING the frozen array (and a
        // `writable: false` index was equally writable), while
        // `Object.isFrozen` answered true.
        //
        // The probe is a cross-staticlib call, so the hot path skips
        // it on the header word already loaded for `hdr_tag`: an
        // index can only be non-writable through a defineProperty
        // shadow (the exotic bit) or an integrity level, and a plain
        // array carries neither.
        let hflags = unsafe { (ptr.cast::<u8>().add(6) as *const u16).read() };
        // §10.4.2.1 step 1.c / §10.1.9.2 — an index PAST the length of a
        // non-extensible array is a new key, and a new key on a
        // non-extensible receiver is refused before the element domain
        // is asked (pre-fix it fell through to the kernel's RangeError,
        // which no goal may discard).
        let past_end = idx >= 0
            && hflags & (FLAG_FROZEN | FLAG_SEALED | FLAG_NON_EXTENSIBLE) != 0
            && (idx as u64)
                >= unsafe {
                    ptr.cast::<u8>()
                        .add(crate::index_any::MIRROR_ARR_LEN_OFF)
                        .cast::<u64>()
                        .read()
                };
        if past_end
            || (idx >= 0
                && hflags
                    & (FLAG_ARR_EXOTIC_INDEX | FLAG_FROZEN | FLAG_SEALED | FLAG_NON_EXTENSIBLE)
                    != 0
                && unsafe { __torajs_arr_index_refuses_store(ptr, idx as u64) } != 0)
        {
            unsafe {
                drop_transferred_pair(tag, value);
                if throw_on_refusal {
                    __torajs_throw_type_error(
                        c"Attempted to assign to readonly property.".as_ptr(),
                    );
                }
            }
            return 0;
        }
        unsafe { __torajs_arr_index_set(ptr, idx, tag, value) };
        return 1;
    }
    if hdr_tag == Tag::Str as u16 {
        unsafe {
            drop_transferred_pair(tag, value);
            if throw_on_refusal {
                __torajs_throw_type_error(
                    c"cannot assign to a property of this any value".as_ptr(),
                );
            }
        }
        return 0;
    }
    if hdr_tag == Tag::DynObj as u16 {
        let mut buf = [0u8; 20];
        let (start, len) = i64_dec(&mut buf, idx);
        unsafe {
            let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
            let mut obj = ptr;
            let wrote = crate::member_set::dynobj_set_flavored(
                &mut obj,
                key as *mut c_void,
                tag,
                value,
                throw_on_refusal,
            );
            __torajs_str_drop(key as *mut c_void);
            if obj != ptr && !recv_slot.is_null() {
                // Resize relocated the block — the NaN-box cell
                // encoding is the pointer bits; transfer, no rc
                // traffic (same identity, moved storage).
                *recv_slot = crate::nanbox_encode::__torajs_anyv_box_from_pair(4, obj as i64);
            }
            return wrote;
        }
    }
    // RFC 20260721 刀 9 G2c — primitive-wrapper indexed write: the
    // decimal key stores through the member-set wrapper arm (lazy
    // `+16` expando dynobj, StringWrapper non-writable index domain,
    // non-extensible gate all live there). The wrapper cell's
    // identity never moves — only the props slot's stored pointer —
    // so the local recv copy needs no writeback.
    // Blade 2 (RFC 20260714-struct-dynamic-props) — a struct
    // receiver's numeric write rides the same member-set route as
    // the wrappers below: the decimal key hits a layout field named
    // by its §7.1.19 spelling or lands in the +24 expando dict (the
    // non-extensible gate lives in the struct arm). The struct
    // cell's identity never moves either.
    //
    // 405-01 residue close (rotation 408) — a CLOSURE receiver's
    // numeric write rides the same route: member_set's closure arm
    // owns the +24 expando dict, the fn-prop locks and the
    // non-extensible gate, so `f[5] = v` is exactly `f."5" = v`
    // (§7.1.19). Pre-fix this fell to the loud tail below while the
    // matching index READ already resolved through the expando.
    // §25.1 / §25.3 — ArrayBuffer and DataView are ordinary off their
    // index face (a DataView reaches its bytes only through the
    // §25.3.4 methods), so a numeric key is the stringified bag write
    // member_set's buffer arm owns. TypedArray and Arr stay on their
    // §10.4.5 / §10.4.2 element arms above and never reach here.
    //
    // The condition used to enumerate seven tags. It is the same
    // question `member_get_layout::expando_props_off` already answers
    // for every channel that asks it — "does this shape keep an
    // ordinary own-property bag?" — and that table's own doc says it
    // exists so a shape which grows a bag is one line there rather
    // than a new `tag ==` arm in each consumer. This consumer was
    // still spelling its own list, and Map / Set / RegExp were the
    // shapes the two spellings disagreed about: their NAME-key write
    // has worked since member_set grew the stateful-bag arm
    // (`m.z = 1` stores), while `m[0] = 1` fell to the loud tail
    // below. One key, two spellings, two answers — the same shape of
    // bug rotation 610 spent five knives on, one layer down.
    //
    // Each tag the table admits here was probed against bun rather
    // than assumed (the rotation 610-04 lesson: an admit list is asked
    // item by item, never copied): Map / Set / RegExp / ArrIter now
    // agree. Date and MapIter still refuse EARLIER, in the lowering's
    // own index-assign list — a separate seam, registered.
    if crate::member_get_layout::expando_props_off(hdr_tag).is_some() {
        let mut buf = [0u8; 20];
        let (start, len) = i64_dec(&mut buf, idx);
        unsafe {
            let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
            let mut recv_local = recv;
            let wrote = crate::member_set::any_member_set_impl(
                &mut recv_local,
                key as *mut c_void,
                tag,
                value,
                0,
                throw_on_refusal,
            );
            __torajs_str_drop(key as *mut c_void);
            return wrote;
        }
    }
    unsafe {
        drop_transferred_pair(tag, value);
        __torajs_throw_type_error(
            c"indexed write on this receiver through any is not yet implemented".as_ptr(),
        );
    }
    0
}

/// Release a transferred `tag == 4` rc (no-op for immediates).
unsafe fn drop_transferred_pair(tag: u64, value: u64) {
    if tag == 4 {
        unsafe { __torajs_value_drop_heap(value as *mut c_void) };
    }
}

/// The Proxy arm of [`__torajs_any_index_set`] — mint the canonical
/// decimal key, run [[Set]], and answer a refusal in the caller's
/// flavor (the strict assignment TypeError, or `0`).
///
/// # Safety
/// `recv` boxes `ptr`, a live Proxy cell; the `(tag, value)` pair
/// transfers in.
unsafe fn proxy_index_set(
    recv: AnyValue,
    ptr: *mut c_void,
    idx: i64,
    tag: u64,
    value: u64,
    throw_on_refusal: bool,
) -> i64 {
    unsafe {
        let key = __torajs_i64_to_str(idx);
        let r = crate::proxy_seam::set(ptr, key, tag, value, recv);
        __torajs_str_drop(key);
        if let Ok(false) = r {
            if throw_on_refusal {
                __torajs_throw_type_error(c"proxy 'set' trap returned falsish".as_ptr());
            }
            return 0;
        }
        1
    }
}
