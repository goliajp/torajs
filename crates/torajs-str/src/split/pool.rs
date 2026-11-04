//! Split-block LIFO pool — per-cap cache for the single-block
//! Arr-with-inline-substrs layout produced by [`crate::split::ops::
//! __torajs_str_split`].
//!
//! Block size depends on cap (24 header + 8*cap slots + 32*cap
//! inline substrs), so the pool keys on `cap` and only recycles
//! blocks whose cap matches the caller's request.
//!
//! 16 slots is enough to absorb tight loops over a single cap
//! value (the dominant pattern: `s.split(',')` on uniform-shape
//! inputs). Multi-cap workloads bypass the pool after the slots
//! fill — the leverage is in single-cap tight loops, not in
//! workloads that produce 17 different cap values.

use core::ffi::c_void;
use core::ptr::{self, NonNull};
use core::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};

use crate::substr::SUBSTR_SIZE;

// ============================================================
// Layout constants (cross-layer — Arr is P4.x territory).
//
// Mirrors the canonical Array layout in `torajs-arr::layout`. After
// Round 4 chunk 5a (2026-06-25) the header is 32 bytes:
//   offset 0  — universal heap header (refcount + type_tag + flags)
//   offset 8  — len u64
//   offset 16 — cap u32 + head_offset u32 (packed)
//   offset 24 — props_dynobj u64 (NULL for split blocks; chunk 5b+
//                 enables inline arr-props via this slot)
//   offset 32 — data pointer (RFC 20260706-arr-grow-alias-stability
//                 B1; self-referential → block+40 until the block
//                 grows, when the slots move to a malloc'd buffer and
//                 block+40 keeps the block's own cap)
//   offset 40 — slots[cap] (each 8B substr_ptr for split blocks)
//
// Split blocks additionally carry `cap × SUBSTR_SIZE` inline substrs
// trailing the slot table — local to split's emit, not part of the
// shared Array layout. The three values must move in lockstep with
// `torajs_arr::layout::ARR_DATA_PTR_OFF` / `ARR_CELL_SIZE` and
// `torajs_core::ssa_lower::ARR_DATA_OFF` (chunk 5a comment in each).
// ============================================================

pub(crate) const ARR_HDR_SIZE: usize = torajs_abi::arr::ARR_CELL_SIZE;
pub(crate) const ARR_CAP_OFF: usize = torajs_abi::arr::ARR_CAP_OFF;
const ARR_DATA_PTR_OFF: usize = torajs_abi::arr::ARR_DATA_PTR_OFF;
/// Inline `props_dynobj` slot (Round 4 chunk 5a). Split blocks
/// initialize this to NULL in [`crate::split::ops::write_arr_header`]
/// so `__torajs_arr_drop`'s eventual inline-props dispatch (chunk 5b+)
/// observes a clean slot.
#[allow(dead_code)]
pub(crate) const ARR_PROPS_OFF: usize = torajs_abi::arr::ARR_PROPS_OFF;

const POOL_SLOTS: usize = 16;

// ============================================================
// State — slot[i] holds (block ptr, cap). count is the index of
// the next free slot.
// ============================================================

static BLOCKS: [AtomicPtr<u8>; POOL_SLOTS] =
    [const { AtomicPtr::new(ptr::null_mut()) }; POOL_SLOTS];
static CAPS: [AtomicUsize; POOL_SLOTS] = [const { AtomicUsize::new(0) }; POOL_SLOTS];
static COUNT: AtomicUsize = AtomicUsize::new(0);

// ============================================================
// Block sizing
// ============================================================

/// Exact byte size of a split block for the given `cap`:
/// `ARR_HDR_SIZE + cap * 8 + cap * SUBSTR_SIZE` = `40 + 40 * cap`
/// (B1: cell bumped 32 → 40 for the data-pointer field).
#[inline]
pub fn block_size(cap: u64) -> usize {
    let cap_u = cap as usize;
    ARR_HDR_SIZE + cap_u * 8 + cap_u * SUBSTR_SIZE
}

// ============================================================
// Pool API
// ============================================================

// Step 4 (v0.7-A2 Phase 2e sweep): Layer 1 sized alloc.
unsafe extern "C" {
    #[link_name = "__torajs_malloc"]
    fn malloc(size: usize) -> *mut c_void;
    #[link_name = "__torajs_free"]
    fn sized_free(ptr: *mut c_void, size: usize);
    #[link_name = "__torajs_libc_free"]
    fn libc_free(ptr: *mut c_void);
}

/// Pop the most-recently-pushed block whose cap matches
/// `out_count`, or allocate a fresh one if no match. Returns a
/// raw (uninitialized) block — caller writes the Arr header + len +
/// cap + head + N ptr slots + N inline substr structs before
/// exposing it.
///
/// The cap-match scan walks from the most-recent slot down — tight
/// loops on a single cap value hit on the first compare.
#[inline]
pub fn alloc(out_count: u64) -> NonNull<u8> {
    let want = out_count as usize;
    let count = COUNT.load(Ordering::Relaxed);
    if count > 0 {
        // Scan from most-recent slot. Cap stored as usize for
        // direct compare; ptr swapped to null to clear ownership.
        for i in (0..count).rev() {
            if CAPS[i].load(Ordering::Relaxed) == want {
                // Plain load + store, not an atomic swap: the pool is
                // single-mutator (COUNT itself is read-then-written
                // around this), and an uncontended RMW still costs a
                // locked cycle on every pool hit.
                let p = BLOCKS[i].load(Ordering::Relaxed);
                BLOCKS[i].store(ptr::null_mut(), Ordering::Relaxed);
                // Swap-remove: move last slot's contents to this
                // slot, then shrink count. Preserves LIFO order for
                // the still-occupied slots.
                let last = count - 1;
                if i != last {
                    let last_p = BLOCKS[last].load(Ordering::Relaxed);
                    BLOCKS[last].store(ptr::null_mut(), Ordering::Relaxed);
                    let last_cap = CAPS[last].load(Ordering::Relaxed);
                    BLOCKS[i].store(last_p, Ordering::Relaxed);
                    CAPS[i].store(last_cap, Ordering::Relaxed);
                }
                COUNT.store(last, Ordering::Relaxed);
                if let Some(nn) = NonNull::new(p) {
                    return nn;
                }
                break; // null entry — fall through to malloc
            }
        }
    }
    // Pool miss — fresh allocation.
    let raw = unsafe { malloc(block_size(out_count)) } as *mut u8;
    NonNull::new(raw).unwrap_or_else(|| torajs_abort::abort_with(b"OOM in split block alloc"))
}

/// Push a freed split block onto the LIFO. Returns `true` if
/// accepted, `false` if the pool was full (the caller frees the
/// block through the sized layer).
///
/// `cap` is read from the Arr header by the dispatching
/// `__torajs_arr_free`; we trust it as opaque scalar (no header
/// reread here).
#[inline]
pub fn push(p: NonNull<u8>, cap: u64) -> bool {
    let count = COUNT.load(Ordering::Relaxed);
    if count >= POOL_SLOTS {
        return false;
    }
    BLOCKS[count].store(p.as_ptr(), Ordering::Relaxed);
    CAPS[count].store(cap as usize, Ordering::Relaxed);
    COUNT.store(count + 1, Ordering::Relaxed);
    true
}

// ============================================================
// extern "C" wrapper — called from C-side __torajs_arr_free for
// the SPLIT_BLOCK dispatch path.
// ============================================================

/// `__torajs_arr_free` SPLIT_BLOCK dispatch: parks the block on the
/// split pool, or frees it when the pool is full. The block came from
/// the sized layer (`__torajs_malloc(block_size(cap))`), so it goes
/// back through the sized free; the libc-compat free would read a
/// size header this block does not have.
///
/// # Safety
///
/// `p` is null or a valid SPLIT_BLOCK-flagged Arr block.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_split_block_free_push(p: *mut u8) {
    let Some(nn) = NonNull::new(p) else {
        return;
    };
    let inline = unsafe { p.add(ARR_HDR_SIZE) };
    let data = unsafe { (p.add(ARR_DATA_PTR_OFF) as *const *mut u8).read() };
    let cap = if data == inline {
        unsafe { (p.add(ARR_CAP_OFF) as *const u32).read() as u64 }
    } else {
        // grown: the slots live in a libc-layer buffer, and the header
        // cap describes that buffer, not this block
        unsafe { libc_free(data as *mut c_void) };
        unsafe { (inline as *const u64).read() }
    };
    if !push(nn, cap) {
        unsafe { sized_free(p as *mut c_void, block_size(cap)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    // `free` for cleanup. Layer 1 sized API (Step 4).
    unsafe extern "C" {
        #[link_name = "__torajs_free"]
        fn free(ptr: *mut c_void, size: usize);
    }

    fn drain_pool() {
        // The pool is process-global; cargo test runs `#[test]` fns
        // in parallel, so we wrap ALL pool ops in one sequential
        // `#[test]` (this fn) and pre-drain at entry to be safe even
        // against a future test that leaks state.
        while COUNT.load(Ordering::Relaxed) > 0 {
            let count = COUNT.load(Ordering::Relaxed);
            let last = count - 1;
            BLOCKS[last].store(ptr::null_mut(), Ordering::Relaxed);
            CAPS[last].store(0, Ordering::Relaxed);
            COUNT.store(last, Ordering::Relaxed);
        }
    }

    #[test]
    fn block_size_matches_c_formula() {
        // B1: ARR_HDR_SIZE bumped 32 → 40 for the data-pointer
        // field. block_size = 40 + cap × 40 (8 slot + 32 substr).
        assert_eq!(block_size(0), 40);
        assert_eq!(block_size(1), 40 + 8 + 32);
        assert_eq!(block_size(3), 40 + 24 + 96);
        assert_eq!(block_size(10), 40 + 80 + 320);
    }

    #[test]
    fn pool_ffi_full_roundtrip() {
        // Single test exercising all pool ops sequentially to avoid
        // races on the process-global slot array.
        drain_pool();

        // 1. push then pop same cap → same pointer.
        let raw4 = unsafe { malloc(block_size(4)) } as *mut u8;
        let nn4 = NonNull::new(raw4).unwrap();
        assert!(push(nn4, 4));
        assert_eq!(alloc(4).as_ptr(), raw4);

        // 2. push 4, alloc(5) misses → fresh, alloc(4) still hits.
        assert!(push(nn4, 4));
        let popped5 = alloc(5);
        assert_ne!(popped5.as_ptr(), raw4);
        unsafe { free(popped5.as_ptr() as *mut c_void, block_size(5)) };
        assert_eq!(alloc(4).as_ptr(), raw4);

        // 3. fill pool to capacity → next push returns false.
        let mut filled = Vec::new();
        for _ in 0..POOL_SLOTS {
            let raw = unsafe { malloc(block_size(2)) } as *mut u8;
            filled.push(raw);
            assert!(push(NonNull::new(raw).unwrap(), 2));
        }
        let extra = unsafe { malloc(block_size(2)) } as *mut u8;
        assert!(!push(NonNull::new(extra).unwrap(), 2));
        // Drain back.
        for _ in 0..POOL_SLOTS {
            let p = alloc(2);
            unsafe { free(p.as_ptr() as *mut c_void, block_size(2)) };
        }
        unsafe { free(extra as *mut c_void, block_size(2)) };

        // 4. FFI free_push reads cap from ARR_CAP_OFF.
        let raw3 = unsafe { malloc(block_size(3)) } as *mut u8;
        unsafe { (raw3.add(ARR_CAP_OFF) as *mut u32).write(3) };
        unsafe { (raw3.add(ARR_DATA_PTR_OFF) as *mut *mut u8).write(raw3.add(ARR_HDR_SIZE)) };
        unsafe { __torajs_split_block_free_push(raw3) };
        assert_eq!(alloc(3).as_ptr(), raw3);
        unsafe { free(raw3 as *mut c_void, block_size(3)) };

        // 5. FFI free_push null is no-op success.
        let count_before = COUNT.load(Ordering::Relaxed);
        unsafe { __torajs_split_block_free_push(ptr::null_mut()) };
        assert_eq!(COUNT.load(Ordering::Relaxed), count_before);

        // 6. Clean original cap-4 block (still owned by the test).
        unsafe { free(raw4 as *mut c_void, block_size(4)) };
    }
}
