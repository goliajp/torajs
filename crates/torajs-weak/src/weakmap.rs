//! WeakMap substrate — pointer-identity-keyed map with auto-eviction
//! when the key dies.
//!
//! Port of `runtime_weakmap.c` (P4.3'-c, 2026-05-24). Each entry
//! registers itself in the shared observer registry under the key,
//! so the `__torajs_weakref_target_dying` broadcast walks back into
//! `__torajs_weakmap_invalidate_key` to drop the entry when the key
//! is reclaimed. The map holds a **strong** ref on the value; only
//! the key is observed weakly.
//!
//! ## Heap layout (24 bytes)
//!
//! ```text
//!   offset 0  : universal heap header (8B)
//!   offset 8  : n_buckets    (u32)
//!   offset 12 : n_entries    (u32)
//!   offset 16 : buckets      (*mut *mut WeakMapEntry)
//! ```
//!
//! ## Entry layout (24 bytes)
//!
//! ```text
//!   offset 0  : key   (*mut c_void) — observed, NOT rc'd
//!   offset 8  : value (u64 AnyValue) — cells strong-rc'd while in
//!               the map; primitives ride the NaN-box bits verbatim
//!               (RC-4 F2 — spec allows any value, only keys must
//!               be held weakly)
//!   offset 16 : next  (*mut WeakMapEntry) — hash-bucket chain
//! ```
//!
//! ## Load-factor + grow
//!
//! `n_buckets` doubles when `(n_entries + 1) * 4 > n_buckets * 3`
//! (i.e. load > 0.75). Rebuild rehash — bounded sizes here make
//! incremental rehash unnecessary. Initial bucket count is 16
//! (must be power-of-2 for the hash mask).

use core::ffi::c_void;
use core::ptr;

use crate::key::{AV_UNDEFINED, av_is_cell};
use crate::layout::{HeapHeader, OBSERVER_WEAKMAP, TAG_WEAKMAP};
use crate::registry::{__torajs_weakref_registry_deregister, __torajs_weakref_registry_register};

/// Initial bucket count. Power-of-2 (required by `hash_ptr_for`'s
/// `n - 1` mask). Matches `runtime_weakmap.c::WEAKMAP_INITIAL_BUCKETS`.
const WEAKMAP_INITIAL_BUCKETS: u32 = 16;

/// `STATIC_LITERAL` flag bit — must match
/// `crate::layout::FLAG_STATIC_LITERAL`. Repeated here to keep `drop`
/// dependency-tight (no inter-module use across helper sweeps).
const FLAG_STATIC_LITERAL: u16 = torajs_abi::FLAG_STATIC_LITERAL;

/// Mirror of `runtime_weakmap.c::WeakMapEntry`. Single-linked-list
/// node in a bucket chain. `value` is a NaN-box `AnyValue` (RC-4
/// F2): cells carry their raw ptr bits and are strong-rc'd while in
/// the map; primitives are stored verbatim with no rc traffic.
#[repr(C)]
struct WeakMapEntry {
    key: *mut c_void,
    value: u64,
    next: *mut WeakMapEntry,
}

/// Mirror of `runtime_weakmap.c::WeakMap`. ABI-shared with the C-side
/// `WeakMap` struct (reached through the TAG dispatch in
/// `__torajs_value_drop_heap` → __torajs_weakmap_drop).
#[repr(C)]
struct WeakMap {
    header: HeapHeader,
    n_buckets: u32,
    n_entries: u32,
    buckets: *mut *mut WeakMapEntry,
    /// Lazy own-property bag (§7.3 ordinary object face). NULL until
    /// the first `wm.z = 1` / `wm[0] = 1`. A WeakMap's entry table is
    /// internal state observed weakly, never properties — so every
    /// ordinary key it answers is this bag's, exactly as for Map
    /// (§24.3 has no exotic property behaviour beyond the entries).
    /// Rotation 611: before this slot existed the three Weak shapes
    /// were the one family the keyed lanes had to keep refusing,
    /// because admitting them would have moved the refusal into
    /// member_set's reject rather than removed it.
    props: *mut c_void,
}

unsafe extern "C" {
    /// torajs-mmalloc libc-compat — v0.7-A2 step 6b cutover.
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(n: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_calloc"]
    fn calloc(nmemb: usize, size: usize) -> *mut c_void;
    #[link_name = "__torajs_libc_free"]
    fn free(p: *mut c_void);

    /// Defined in `torajs-rc` (libtorajs_rc.a); rc-aware retain.
    fn __torajs_rc_inc(p: *mut c_void);
    /// Defined in torajs-value-drop — universal-drop dispatcher.
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-meta — scrub a dying exotic-subclass instance's
    /// identity entry (RFC 20260730 blade 0); gated on
    /// `FLAG_SUBCLASSED` so plain weak collections never call out.
    fn __torajs_subclass_drop_entry(p: *mut c_void);
}

/// Fold a pointer into a bucket index. Same splitmix-style mix as
/// `crate::registry::hash_ptr`, but parameterized on `n_buckets`
/// (per-WeakMap sizing).
#[inline]
fn hash_ptr_for(p: *mut c_void, n_buckets: u32) -> u32 {
    let mut v = p as usize;
    v ^= v >> 33;
    v = v.wrapping_mul(0xff51_afd7_ed55_8ccd);
    v ^= v >> 33;
    v = v.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    v ^= v >> 33;
    (v as u32) & (n_buckets - 1)
}

/// Walk bucket `bkt`'s chain looking for the entry with key `key`.
/// Returns NULL on miss.
///
/// # Safety
/// `m.buckets` must be a valid `*WeakMapEntry`-array of length
/// `m.n_buckets`. `bkt < m.n_buckets`.
#[inline]
unsafe fn find(m: *mut WeakMap, key: *mut c_void, bkt: u32) -> *mut WeakMapEntry {
    let mut cur = unsafe { *(*m).buckets.add(bkt as usize) };
    while !cur.is_null() {
        if unsafe { (*cur).key } == key {
            return cur;
        }
        cur = unsafe { (*cur).next };
    }
    ptr::null_mut()
}

/// Double `n_buckets` + rehash every entry into the fresh array.
/// Called from `set` when load exceeds 0.75. Old `buckets` array
/// is libc-free'd after migration.
///
/// # Safety
/// Same as `find` — `m` is a live WeakMap. After return, `m.buckets`
/// is the new array and `m.n_buckets` doubled.
#[inline]
unsafe fn grow(m: *mut WeakMap) {
    let old_n = unsafe { (*m).n_buckets };
    let old = unsafe { (*m).buckets };
    let new_n = old_n * 2;
    let next_buckets = unsafe { calloc(new_n as usize, core::mem::size_of::<*mut WeakMapEntry>()) }
        as *mut *mut WeakMapEntry;
    for i in 0..old_n as usize {
        let mut cur = unsafe { *old.add(i) };
        while !cur.is_null() {
            let next = unsafe { (*cur).next };
            let bkt = hash_ptr_for(unsafe { (*cur).key }, new_n);
            unsafe {
                (*cur).next = *next_buckets.add(bkt as usize);
                *next_buckets.add(bkt as usize) = cur;
            }
            cur = next;
        }
    }
    unsafe { free(old as *mut c_void) };
    unsafe {
        (*m).buckets = next_buckets;
        (*m).n_buckets = new_n;
    }
}

// ============================================================
// Public (C-callable) API.
// ============================================================

/// `new WeakMap()` — allocate a fresh empty map. Initial `n_buckets`
/// = 16; buckets array zero-init via `calloc`.
///
/// # Safety
/// Takes no pointer arguments.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_create() -> *mut c_void {
    let m = unsafe { malloc(core::mem::size_of::<WeakMap>()) } as *mut WeakMap;
    unsafe {
        (*m).header = HeapHeader {
            refcount: 1,
            type_tag: TAG_WEAKMAP,
            flags: 0,
        };
        (*m).n_buckets = WEAKMAP_INITIAL_BUCKETS;
        (*m).n_entries = 0;
        (*m).props = core::ptr::null_mut();
        (*m).buckets = calloc(
            WEAKMAP_INITIAL_BUCKETS as usize,
            core::mem::size_of::<*mut WeakMapEntry>(),
        ) as *mut *mut WeakMapEntry;
    }
    m as *mut c_void
}

/// `m.set(key, value)` — install or replace. `value` is a NaN-box
/// `AnyValue` (RC-4 F2): cells get a strong ref while in the map,
/// primitives ride the bits verbatim. Replacing incs the new value
/// BEFORE dropping the old one (same-cell replace on a map-held
/// last ref must not free-then-inc). NULL `m` or NULL `key` is a
/// defensive silent no-op (callers guard keys; the any lane and the
/// typed lowering both throw for a primitive key per spec before
/// reaching here).
///
/// # Safety
/// `p` is NULL or a live WeakMap; `key` is NULL or a live heap cell; a heap `value` is live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_set(p: *mut c_void, key: *mut c_void, value: u64) {
    if p.is_null() || key.is_null() {
        return;
    }
    let m = p as *mut WeakMap;
    if unsafe { ((*m).n_entries + 1) * 4 > (*m).n_buckets * 3 } {
        unsafe { grow(m) };
    }
    let bkt = hash_ptr_for(key, unsafe { (*m).n_buckets });
    let existing = unsafe { find(m, key, bkt) };
    if !existing.is_null() {
        let old_val = unsafe { (*existing).value };
        if av_is_cell(value) {
            unsafe { __torajs_rc_inc(value as *mut c_void) };
        }
        if av_is_cell(old_val) {
            unsafe { __torajs_value_drop_heap(old_val as *mut c_void) };
        }
        unsafe { (*existing).value = value };
        return;
    }
    let e = unsafe { malloc(core::mem::size_of::<WeakMapEntry>()) } as *mut WeakMapEntry;
    unsafe {
        (*e).key = key;
        if av_is_cell(value) {
            __torajs_rc_inc(value as *mut c_void);
        }
        (*e).value = value;
        (*e).next = *(*m).buckets.add(bkt as usize);
        *(*m).buckets.add(bkt as usize) = e;
        (*m).n_entries += 1;
        __torajs_weakref_registry_register(key, OBSERVER_WEAKMAP, m as *mut c_void);
    }
}

/// `m.get(key)` — return the value AnyValue (cells handed out with a
/// fresh strong ref the caller owns), or the `undefined` sentinel
/// when absent (spec §24.3.3.3 — miss is undefined, not null).
///
/// # Safety
/// `p` is NULL or a live WeakMap; `key` is NULL or a heap cell pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_get(p: *mut c_void, key: *mut c_void) -> u64 {
    if p.is_null() || key.is_null() {
        return AV_UNDEFINED;
    }
    let m = p as *mut WeakMap;
    let bkt = hash_ptr_for(key, unsafe { (*m).n_buckets });
    let e = unsafe { find(m, key, bkt) };
    if e.is_null() {
        return AV_UNDEFINED;
    }
    let v = unsafe { (*e).value };
    if av_is_cell(v) {
        unsafe { __torajs_rc_inc(v as *mut c_void) };
    }
    v
}

/// `m.has(key)` — 1 / 0 as i64 (SSA-side bool widens to i64).
///
/// # Safety
/// `p` is NULL or a live WeakMap; `key` is NULL or a heap cell pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_has(p: *mut c_void, key: *mut c_void) -> i64 {
    if p.is_null() || key.is_null() {
        return 0;
    }
    let m = p as *mut WeakMap;
    let bkt = hash_ptr_for(key, unsafe { (*m).n_buckets });
    if unsafe { find(m, key, bkt) }.is_null() {
        0
    } else {
        1
    }
}

/// `m.delete(key)` — returns 1 if key was present. Drops the value's
/// strong ref + frees the entry + deregisters from the observer
/// registry (so a later dying-key broadcast skips this map).
///
/// # Safety
/// `p` is NULL or a live WeakMap; `key` is NULL or a heap cell pointer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_delete(p: *mut c_void, key: *mut c_void) -> i64 {
    if p.is_null() || key.is_null() {
        return 0;
    }
    let m = p as *mut WeakMap;
    let bkt = hash_ptr_for(key, unsafe { (*m).n_buckets });
    let mut slot: *mut *mut WeakMapEntry = unsafe { (*m).buckets.add(bkt as usize) };
    while !unsafe { *slot }.is_null() {
        let cur = unsafe { *slot };
        if unsafe { (*cur).key } == key {
            unsafe {
                *slot = (*cur).next;
                let v = (*cur).value;
                if av_is_cell(v) {
                    __torajs_value_drop_heap(v as *mut c_void);
                }
                free(cur as *mut c_void);
                (*m).n_entries -= 1;
                __torajs_weakref_registry_deregister(key, OBSERVER_WEAKMAP, m as *mut c_void);
            }
            return 1;
        }
        slot = unsafe { &raw mut (*cur).next };
    }
    0
}

/// Called by the shared registry's `target_dying` broadcast when a
/// key registered against this WeakMap is being reclaimed. Removes
/// the entry **without** deregistering (the registry cell is being
/// torn down anyway, so re-touching it would be wasted work).
///
/// # Safety
/// `p` is a live WeakMap; `dying_key` is only compared, never dereferenced.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_invalidate_key(p: *mut c_void, dying_key: *mut c_void) {
    if p.is_null() || dying_key.is_null() {
        return;
    }
    let m = p as *mut WeakMap;
    let bkt = hash_ptr_for(dying_key, unsafe { (*m).n_buckets });
    let mut slot: *mut *mut WeakMapEntry = unsafe { (*m).buckets.add(bkt as usize) };
    while !unsafe { *slot }.is_null() {
        let cur = unsafe { *slot };
        if unsafe { (*cur).key } == dying_key {
            unsafe {
                *slot = (*cur).next;
                let v = (*cur).value;
                if av_is_cell(v) {
                    __torajs_value_drop_heap(v as *mut c_void);
                }
                free(cur as *mut c_void);
                (*m).n_entries -= 1;
            }
            return;
        }
        slot = unsafe { &raw mut (*cur).next };
    }
}

/// rc-aware drop. Called from `value_drop_heap`'s TAG_WEAKMAP case
/// when a WeakMap's refcount transitions to zero. Walks every entry,
/// drops its value's strong ref + deregisters from the observer
/// registry, frees the entry, then the buckets array, then the map.
///
/// # Safety
/// `p` is NULL or a WeakMap whose refcount just reached zero; it is freed and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_weakmap_drop(p: *mut c_void) {
    if p.is_null() {
        return;
    }
    let m = p as *mut WeakMap;
    unsafe {
        if (*m).header.flags & FLAG_STATIC_LITERAL != 0 {
            return;
        }
        (*m).header.refcount -= 1;
        if (*m).header.refcount != 0 {
            return;
        }
        if !(*m).props.is_null() {
            __torajs_value_drop_heap((*m).props);
            (*m).props = core::ptr::null_mut();
        }
        for i in 0..(*m).n_buckets as usize {
            let mut cur = *(*m).buckets.add(i);
            while !cur.is_null() {
                let next = (*cur).next;
                let v = (*cur).value;
                if av_is_cell(v) {
                    __torajs_value_drop_heap(v as *mut c_void);
                }
                __torajs_weakref_registry_deregister(
                    (*cur).key,
                    OBSERVER_WEAKMAP,
                    m as *mut c_void,
                );
                free(cur as *mut c_void);
                cur = next;
            }
        }
        if (*m).header.flags & crate::layout::FLAG_SUBCLASSED != 0 {
            __torajs_subclass_drop_entry(p);
        }
        free((*m).buckets as *mut c_void);
        free(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn struct_layouts_match_c() {
        // WeakMapEntry: 3×ptr = 24B, align 8.
        assert_eq!(core::mem::size_of::<WeakMapEntry>(), 24);
        assert_eq!(core::mem::align_of::<WeakMapEntry>(), 8);
        assert_eq!(core::mem::offset_of!(WeakMapEntry, key), 0);
        assert_eq!(core::mem::offset_of!(WeakMapEntry, value), 8);
        assert_eq!(core::mem::offset_of!(WeakMapEntry, next), 16);

        // WeakMap: header(8) + 2×u32(8) + buckets(8) + props(8) = 32B,
        // align 8. The props slot was appended in rotation 611 — the
        // four-field prefix is unchanged, which is why WeakSet can keep
        // reading the same offset for its own bag.
        assert_eq!(core::mem::size_of::<WeakMap>(), 32);
        assert_eq!(
            core::mem::offset_of!(WeakMap, props),
            crate::layout::WEAKCOLL_PROPS_OFF
        );
        assert_eq!(core::mem::align_of::<WeakMap>(), 8);
        assert_eq!(core::mem::offset_of!(WeakMap, header), 0);
        assert_eq!(core::mem::offset_of!(WeakMap, n_buckets), 8);
        assert_eq!(core::mem::offset_of!(WeakMap, n_entries), 12);
        assert_eq!(core::mem::offset_of!(WeakMap, buckets), 16);
    }

    #[test]
    fn hash_in_bounds_power_of_two() {
        // Smoke: hash mask is `n - 1`, must be in-range for power-of-2 n.
        for &n in &[16u32, 32, 64, 1024] {
            for &p in &[0x1usize, 0xdead_beef, 0xffff_ffff_ffff_fff0] {
                let h = hash_ptr_for(p as *mut c_void, n);
                assert!(h < n);
            }
        }
    }
}
