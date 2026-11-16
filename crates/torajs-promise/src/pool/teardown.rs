//! The rc-aware drop kernel: a promise losing its last reference
//! tears down what it still owns and goes back to the allocator. The
//! derived cells its death leaves unreferenced are torn down in a
//! loop ([`free_chain`]), so the depth of a pending chain is never
//! the depth of the native stack.

use core::ffi::c_void;
use core::ptr;

use super::{FLAG_STATIC_LITERAL, FLAG_SUBCLASSED, free, promise_release_};
use crate::layout::{
    CB_FRAME_TAG, CB_INLINE_TAG, Promise, PromiseCb, RX_CLOSURE, RX_NONE, STATE_PENDING,
    as_promise, frame_cell, inline_cell,
};
use crate::reaction::candidate::{FLAG_LIST_EDGE, cycle_candidate, offer_root};
use torajs_rc::{FLAG_BUFFERED, rc_dec_cell};

unsafe extern "C" {
    /// Universal-drop dispatcher in torajs-value-drop. Routes the heap
    /// pointer to its type-specific drop helper.
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-cycle — cycle-root buffer scrub (the push is
    /// `reaction::candidate::offer_root`'s).
    fn __torajs_cycle_unbuffer(p: *mut c_void);
    /// torajs-meta — scrub a dying exotic-subclass instance's
    /// identity entry (RFC 20260730 blade 0); gated on
    /// `FLAG_SUBCLASSED` so plain promises never call out.
    fn __torajs_subclass_drop_entry(p: *mut c_void);
}

/// rc-aware drop. Called from `value_drop_heap`'s TAG_PROMISE case.
/// On last owner: free residual cb list, drop heap value if any,
/// give the block back to the allocator.
///
/// # Safety
/// `p` is NULL or a live Promise cell; the caller gives up its reference.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_drop(p: *mut c_void) {
    if p.is_null() {
        return;
    }
    unsafe { release_cell(p) };
}

/// [`__torajs_promise_drop`] of a pointer known to be a live cell,
/// inlined into a kernel's own release (the run of a `then` chain
/// releases each link's source here).
///
/// # Safety
/// `p` is a live Promise cell; the caller gives up its reference.
#[inline(always)]
pub(crate) unsafe fn release_cell(p: *mut c_void) {
    let pp = as_promise(p);
    if !unsafe { rc_dec_cell(p) } {
        unsafe { released_alive(pp) };
        return;
    }
    if unsafe { owns_nothing(pp) } {
        unsafe { promise_release_(pp) };
        return;
    }
    unsafe { free_dead(pp) };
}

/// Bytes of the word at +8 (`state` .. `rx_param_repr`) that can make
/// a dead cell own something: `value_is_heap` (+9) and `rx_kind` (+13).
const OWNING_BYTES: u64 = 0x0000_ff00_0000_ff00;

// the mask reads the word little-endian
const _: () = {
    assert!(cfg!(target_endian = "little"));
    assert!(core::mem::offset_of!(Promise, state) == 8);
    assert!(core::mem::offset_of!(Promise, value_is_heap) == 9);
    assert!(core::mem::offset_of!(Promise, rx_kind) == 13);
};

/// A dead cell with no reaction list, no inline reaction, no heap
/// value, no expando, no identity entry, never buffered — nothing for
/// [`free_cell`] to release, so its block goes straight back to the
/// allocator. One test over the words that hold those facts; a cell
/// it turns away takes [`free_dead`], whose teardown releases exactly
/// what is there. The caller has already seen the count reach zero,
/// which a STATIC_LITERAL cell never does.
#[inline(always)]
unsafe fn owns_nothing(pp: *mut Promise) -> bool {
    unsafe {
        let flags = (*pp).header.flags & (FLAG_SUBCLASSED | FLAG_BUFFERED);
        let bytes = ptr::read((&raw const (*pp).state).cast::<u64>()) & OWNING_BYTES;
        (flags as usize | (*pp).callbacks as usize | (*pp).props as usize | bytes as usize) == 0
    }
}

/// [`__torajs_promise_drop`] after the last reference went, for a cell
/// [`owns_nothing`] turned away. Out of line, so the releases that
/// free nothing more run without the teardown's frame. The cell heads
/// the same loop the derived cells its death frees go through, so the
/// teardown is laid out once.
#[inline(never)]
unsafe fn free_dead(pp: *mut Promise) {
    // Defensive: STATIC_LITERAL Promise (none in practice today; the
    // universal drop dispatch sees the bit and skips, but re-check
    // here to keep the invariant if dispatch path changes).
    if unsafe { (*pp).header.flags } & FLAG_STATIC_LITERAL != 0 {
        return;
    }
    unsafe { free_chain(pp) };
}

/// A release left `pp` referenced. Only a cell that can close a ring
/// is a candidate root (`reaction::candidate`).
#[inline(always)]
unsafe fn released_alive(pp: *mut Promise) {
    if unsafe { cycle_candidate(pp) } {
        unsafe { offer_root(pp) };
    }
}

/// Free `pp`, which just lost its last reference. A derived cell its
/// list holds (inline, or through a record's block) that the release
/// leaves unreferenced goes to `on_dead` instead of being freed here:
/// [`free_chain`] collects such cells on a stack rather than in nested
/// calls.
#[inline(always)]
unsafe fn free_cell(pp: *mut Promise, on_dead: impl FnMut(*mut Promise)) {
    unsafe {
        release_reactions(pp, on_dead);
        // An unfired inline reaction this cell carries: release an
        // owned closure env. Its `rx_source` is a back-pointer, not
        // a stake — a queued reaction, the only kind that holds its
        // source, cannot reach here (`reaction.rs`, "Ownership").
        if (*pp).rx_kind != RX_NONE {
            let cb = (*pp).rx_cb;
            let kind = (*pp).rx_kind;
            (*pp).rx_kind = RX_NONE;
            (*pp).rx_source = ptr::null_mut();
            (*pp).rx_cb = ptr::null_mut();
            if kind & RX_CLOSURE != 0 && !cb.is_null() {
                __torajs_value_drop_heap(cb);
            }
        }
        // Heap-typed resolved value gets a type-specific drop.
        if (*pp).value_is_heap != 0 && (*pp).state != STATE_PENDING && (*pp).value != 0 {
            __torajs_value_drop_heap((*pp).value as *mut c_void);
        }
        if (*pp).header.flags & FLAG_SUBCLASSED != 0 {
            __torajs_subclass_drop_entry(pp as *mut c_void);
        }
        // Expando props dynobj (defineProperty landings) — the
        // universal dispatcher routes it to the dynobj drop; NULLed
        // so a reissued block starts clean.
        if !(*pp).props.is_null() {
            __torajs_value_drop_heap((*pp).props);
            (*pp).props = ptr::null_mut();
        }
        // Scrub from the root buffer before the memory goes away: a
        // cell buffered above that later normal-drops to zero would
        // leave a dangling candidate. The bit is read here so the
        // common never-buffered promise skips the call.
        if (*pp).header.flags & FLAG_BUFFERED != 0 {
            __torajs_cycle_unbuffer(pp as *mut c_void);
        }
        promise_release_(pp);
    }
}

/// Give up on `p`, a pending promise that will never settle: the
/// reactions in its list would never run, so they are released now, as
/// its death would release them, rather than keeping alive what they
/// capture until then. A reaction that captures `p` itself would
/// otherwise close a ring that only the cycle collector can take.
/// `p` stays pending with its count, value, bag and own reaction as
/// they were; a settled `p` is left alone.
///
/// # Safety
/// `p` is a live Promise cell the caller holds a reference on, and
/// nothing settles it afterwards: a settlement would run over an empty
/// list, and a rejection would be reported as unhandled. `p` is one no
/// program code can reach (fetch's kernel promise is one): an async frame
/// parked on a reachable `p` would be released early.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_abandon(p: *mut c_void) {
    let pp = as_promise(p);
    unsafe {
        if (*pp).state != STATE_PENDING || (*pp).callbacks.is_null() {
            return;
        }
        // the tree derived from `pp` is empty from here; marks on its
        // ancestors stay, a stale mark costs one look
        (*pp).header.flags &= !FLAG_LIST_EDGE;
        let mut dead: *mut Promise = ptr::null_mut();
        release_reactions(pp, |d| {
            (*d).rx_next = dead as *mut PromiseCb;
            dead = d;
        });
        while !dead.is_null() {
            let d = dead;
            dead = (*d).rx_next as *mut Promise;
            (*d).rx_next = ptr::null_mut();
            free_chain(d);
        }
    }
}

/// Release the unfired reactions in `pp`'s list, which will never run,
/// and empty the list. A derived cell the release leaves unreferenced
/// goes to `on_dead`.
#[inline(always)]
unsafe fn release_reactions(pp: *mut Promise, mut on_dead: impl FnMut(*mut Promise)) {
    unsafe {
        // A heap record is freed, its block released through its
        // `ops` and the block's stake on its derived promise let go
        // here; an inline derived cell has its back-pointer to `pp`
        // cut and the list's stake on it let go; a parked async frame
        // the same, its result left pending for good (`frame.rs`).
        // The list is taken off `pp` first: a release can drop the
        // last reference to a closure that holds `pp` alive, offer it
        // as a cycle root and start a collection that walks its list.
        let mut link = (*pp).callbacks;
        (*pp).callbacks = ptr::null_mut();
        while !link.is_null() {
            if link as usize & CB_INLINE_TAG != 0 {
                let derived = inline_cell(link);
                link = (*derived).rx_next;
                (*derived).rx_source = ptr::null_mut();
                if rc_dec_cell(derived as *mut c_void) {
                    on_dead(derived);
                } else {
                    (*derived).rx_next = ptr::null_mut();
                    released_alive(derived);
                }
            } else if link as usize & CB_FRAME_TAG != 0 {
                let frame = frame_cell(link);
                link = (*frame).next;
                crate::frame::source_died(frame);
            } else {
                let r = link;
                let next = (*r).next;
                let held = ((*(*r).ops).release)((*r).arg) as *mut Promise;
                if !held.is_null() {
                    if rc_dec_cell(held as *mut c_void) {
                        on_dead(held);
                    } else {
                        released_alive(held);
                    }
                }
                free(r as *mut c_void, core::mem::size_of::<PromiseCb>());
                link = next;
            }
        }
    }
}

/// Free `first`, which just lost its last reference, and every derived
/// cell its death leaves unreferenced, and theirs in turn. They wait on
/// a stack threaded through their `rx_next` words (unused once a cell
/// is out of its source's list, and never used by a cell a record's
/// block holds; a cell at rc 0 is in no list, as a list entry holds a
/// reference), so a pending chain of a million links released at its
/// head is a million iterations here, not a million nested calls.
#[inline(never)]
unsafe fn free_chain(first: *mut Promise) {
    let mut pp = first;
    let mut dead: *mut Promise = ptr::null_mut();
    loop {
        unsafe {
            free_cell(pp, |d| {
                (*d).rx_next = dead as *mut PromiseCb;
                dead = d;
            });
            if dead.is_null() {
                return;
            }
            pp = dead;
            dead = (*pp).rx_next as *mut Promise;
            (*pp).rx_next = ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{HeapHeader, RX_THEN, STATE_FULFILLED, TAG_PROMISE};

    fn dead() -> Promise {
        Promise {
            header: HeapHeader {
                refcount: 0,
                type_tag: TAG_PROMISE,
                flags: 0,
            },
            state: STATE_FULFILLED,
            value_is_heap: 0,
            has_handler: 1,
            value_repr: 0xff,
            deferred_state: 0xff,
            rx_kind: RX_NONE,
            rx_ret_repr: 0xff,
            rx_param_repr: 0xff,
            value: 7,
            callbacks: ptr::null_mut(),
            props: ptr::null_mut(),
            rx_next: ptr::null_mut(),
            rx_source: ptr::null_mut(),
            rx_cb: ptr::null_mut(),
        }
    }

    fn owns(edit: impl FnOnce(&mut Promise)) -> bool {
        let mut p = dead();
        edit(&mut p);
        !unsafe { owns_nothing(&mut p) }
    }

    #[test]
    fn only_an_owning_fact_turns_a_dead_cell_away() {
        // the other bytes of the state word and the trailing words own nothing
        assert!(!owns(|_| {}));
        assert!(!owns(|p| p.rx_cb = 0x3000 as *mut c_void));
        assert!(owns(|p| p.value_is_heap = 1));
        assert!(owns(|p| p.rx_kind = RX_THEN));
        assert!(owns(|p| p.callbacks = 0x1000 as *mut PromiseCb));
        assert!(owns(|p| p.props = 0x2000 as *mut c_void));
        assert!(owns(|p| p.header.flags = FLAG_SUBCLASSED));
        assert!(owns(|p| p.header.flags = FLAG_BUFFERED));
    }
}
