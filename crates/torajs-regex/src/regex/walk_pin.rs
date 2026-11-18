//! What a replace walk that calls user code between two matches holds
//! while it runs, when its caller says the callback could take it
//! away.
//!
//! §22.2.6.11 collects every match before step 14 runs the first
//! replacer, so nothing a replacer does can change the matches of the
//! call it runs in. The walks interleave the two, which is the same
//! only while the regex and the subject stay alive and the regex keeps
//! the body the walk began with. A replacer can break that two ways:
//!
//! - it drops the last reference to the regex or the subject: the
//!   caller asks for [`HOLD_RE`] / [`HOLD_STR`] when the operand came
//!   from a place the replacer can rewrite, and the walk owns a
//!   reference to it for as long as it runs;
//! - it calls Annex B `compile` on the regex, which swaps a new body
//!   into the receiver's cell: the caller asks for [`WALK`] when the
//!   program may call `compile`. The walk registers on the cell; while
//!   one is registered, `compile` parks the old body here instead of
//!   releasing it, and the walk, seeing the cell's generation move
//!   after a callback, searches on with the parked body — its program,
//!   DFA and capture table belong together, and the matcher and its
//!   row width were taken from it when the walk began. The parked
//!   bodies of a cell are released when its last walk leaves.
//!
//! The parking table is process-wide and touched only on those rare
//! paths, so a cell carries just two `u32`s in its alignment holes and
//! no product pays thread-local storage for it.

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering};

use alloc::boxed::Box;

use super::RegExp;
use super::lifecycle::{__torajs_regex_drop, free_last_ref};

/// Hold a reference to the regex for the walk.
pub const HOLD_RE: i64 = 1;
/// Hold a reference to the subject for the walk.
pub const HOLD_STR: i64 = 2;
/// Register on the cell so a `compile` in a callback parks the body.
pub const WALK: i64 = 4;
/// Everything: a walk entered from run-time dispatch, whose caller
/// cannot tell where its operands came from.
pub const GUARD_ALL: i64 = HOLD_RE | HOLD_STR | WALK;

/// One parked body: the cell it was swapped out of, the generation it
/// had there, and the body itself. An empty entry has a null cell.
struct Parked {
    cell: AtomicPtr<RegExp>,
    generation: AtomicU32,
    body: AtomicPtr<RegExp>,
}

impl Parked {
    const fn new() -> Self {
        Parked {
            cell: AtomicPtr::new(null_mut()),
            generation: AtomicU32::new(0),
            body: AtomicPtr::new(null_mut()),
        }
    }
}

/// Entries past [`SLOTS`], never released, reused once emptied.
struct Node {
    entry: Parked,
    next: *mut Node,
}

static SLOTS: [Parked; 4] = [const { Parked::new() }; 4];
static MORE: AtomicPtr<Node> = AtomicPtr::new(null_mut());
/// Bodies parked now; lets a walk that leaves skip the table.
static LIVE: AtomicUsize = AtomicUsize::new(0);

/// Visit every entry until `f` answers true.
fn find(mut f: impl FnMut(&Parked) -> bool) -> bool {
    if SLOTS.iter().any(&mut f) {
        return true;
    }
    let mut n = MORE.load(Ordering::Acquire);
    while !n.is_null() {
        // SAFETY: nodes are published whole and never released.
        let node = unsafe { &*n };
        if f(&node.entry) {
            return true;
        }
        n = node.next;
    }
    false
}

fn fill(e: &Parked, cell: *mut RegExp, generation: u32, body: *mut RegExp) -> bool {
    if e.cell
        .compare_exchange(null_mut(), cell, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return false;
    }
    e.generation.store(generation, Ordering::Relaxed);
    e.body.store(body, Ordering::Release);
    true
}

/// Park `body`, swapped out of `cell` at generation `generation`, until
/// the cell's last walk leaves.
///
/// # Safety
///
/// `body` is a cell `compile` just swapped out, owned by this call.
pub(super) unsafe fn park(cell: *mut RegExp, generation: u32, body: *mut RegExp) {
    LIVE.fetch_add(1, Ordering::Relaxed);
    if find(|e| fill(e, cell, generation, body)) {
        return;
    }
    let node = Box::into_raw(Box::new(Node {
        entry: Parked::new(),
        next: null_mut(),
    }));
    // SAFETY: not yet published.
    unsafe { fill(&(*node).entry, cell, generation, body) };
    let mut head = MORE.load(Ordering::Relaxed);
    loop {
        // SAFETY: not yet published.
        unsafe { (*node).next = head };
        match MORE.compare_exchange(head, node, Ordering::AcqRel, Ordering::Relaxed) {
            Ok(_) => return,
            Err(h) => head = h,
        }
    }
}

/// The body parked from `cell` at generation `generation`.
fn parked(cell: *mut RegExp, generation: u32) -> *mut RegExp {
    let mut out = null_mut();
    find(|e| {
        let b = e.body.load(Ordering::Acquire);
        let hit = !b.is_null()
            && e.cell.load(Ordering::Relaxed) == cell
            && e.generation.load(Ordering::Relaxed) == generation;
        if hit {
            out = b;
        }
        hit
    });
    debug_assert!(!out.is_null(), "a walk lost the body it began with");
    out
}

/// How many bodies are parked from `cell`.
#[cfg(test)]
pub(crate) fn parked_from(cell: *mut RegExp) -> usize {
    let mut n = 0;
    find(|e| {
        if !e.body.load(Ordering::Acquire).is_null() && e.cell.load(Ordering::Relaxed) == cell {
            n += 1;
        }
        false
    });
    n
}

// The two roads that only a `compile` opens — finding the body a walk
// began with after the cell's generation moved, and releasing the
// bodies parked from a cell — go through seams whose default
// definitions live in torajs-dispatch, a separate archive member, so
// the link can shadow both in a program that cannot reach `compile`:
// there the generation never moves and nothing is ever parked.
// Unit-test binaries carry no dispatch member and bridge to the impls.
#[cfg(not(test))]
unsafe extern "C" {
    fn __torajs_regex_walk_parked(cell: *mut c_void, generation: u32) -> *mut c_void;
    fn __torajs_regex_walk_release_parked(cell: *mut c_void);
}

#[cfg(test)]
unsafe fn __torajs_regex_walk_parked(cell: *mut c_void, generation: u32) -> *mut c_void {
    unsafe { __torajs_regex_walk_parked_impl(cell, generation) }
}

#[cfg(test)]
unsafe fn __torajs_regex_walk_release_parked(cell: *mut c_void) {
    unsafe { __torajs_regex_walk_release_parked_impl(cell) }
}

/// The body parked from `cell` at generation `generation`, behind its
/// seam.
///
/// # Safety
///
/// A `compile` moved `cell` past `generation` while a walk that began
/// there was registered.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_walk_parked_impl(
    cell: *mut c_void,
    generation: u32,
) -> *mut c_void {
    parked(cell as *mut RegExp, generation) as *mut c_void
}

/// Release every body parked from `cell`, behind its seam.
///
/// # Safety
///
/// No walk is registered on `cell`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_regex_walk_release_parked_impl(cell: *mut c_void) {
    let cell = cell as *mut RegExp;
    find(|e| {
        if e.cell.load(Ordering::Acquire) == cell {
            let b = e.body.swap(null_mut(), Ordering::AcqRel);
            e.cell.store(null_mut(), Ordering::Release);
            if !b.is_null() {
                LIVE.fetch_sub(1, Ordering::Relaxed);
                // SAFETY: the entry owned the parked body.
                unsafe { __torajs_regex_drop(b as *mut c_void) };
            }
        }
        false
    });
}

/// Begin a walk over `cell` under `mode`; answers the generation it
/// began at.
///
/// # Safety
///
/// `cell` is a live `*RegExp`; [`leave`] follows once with the same
/// `mode`.
pub(crate) unsafe fn enter(cell: *mut RegExp, mode: i64) -> u32 {
    unsafe {
        if mode & HOLD_RE != 0 {
            super::__torajs_rc_inc(cell as *mut c_void);
        }
        if mode & WALK != 0 {
            (*cell).walkers += 1;
        }
        (*cell).generation
    }
}

/// After user code ran in a walk over `cell` that began at `gen0` and
/// still searches with the cell itself: the body to search with from
/// now on, when a `compile` swapped it out.
///
/// # Safety
///
/// The walk registered under [`WALK`] and has not left.
pub(crate) unsafe fn moved_body(cell: *mut RegExp, gen0: u32) -> Option<*mut RegExp> {
    if unsafe { (*cell).generation } == gen0 {
        return None;
    }
    Some(unsafe { __torajs_regex_walk_parked(cell as *mut c_void, gen0) } as *mut RegExp)
}

/// End a walk [`enter`] began; the cell's last registered walk releases
/// its parked bodies, then the walk's own reference goes.
///
/// # Safety
///
/// Pairs one [`enter`] with the same `mode`.
pub(crate) unsafe fn leave(cell: *mut RegExp, mode: i64) {
    unsafe {
        if mode & WALK != 0 {
            (*cell).walkers -= 1;
            if (*cell).walkers == 0 && LIVE.load(Ordering::Relaxed) != 0 {
                __torajs_regex_walk_release_parked(cell as *mut c_void);
            }
        }
        // the reference `enter` took and this one cancel out, so the
        // release does not make the cell a cycle candidate the way an
        // ordinary drop to a nonzero count does
        if mode & HOLD_RE != 0 && super::__torajs_rc_dec(cell as *mut c_void) != 0 {
            free_last_ref(cell as *mut c_void);
        }
    }
}

/// What a kernel walk asks after each callback.
pub(crate) trait Guard {
    /// The body to search with from now on, when it changed.
    ///
    /// # Safety
    ///
    /// The walk has not ended.
    unsafe fn settle(&mut self) -> Option<*mut RegExp>;
}

/// A walk whose caller proved there is nothing to guard: no `compile`
/// is reachable and the replacer cannot reach the operands' last
/// references.
pub(crate) struct Unguarded;

impl Guard for Unguarded {
    #[inline(always)]
    unsafe fn settle(&mut self) -> Option<*mut RegExp> {
        None
    }
}

/// A kernel walk's guard under a `mode`, released on every way out.
pub(crate) struct WalkGuard {
    cell: *mut RegExp,
    subject: *const c_void,
    mode: i64,
    gen0: u32,
    moved: bool,
}

impl WalkGuard {
    /// # Safety
    ///
    /// `cell` is a live `*RegExp`, `subject` a live `*Str`.
    pub(crate) unsafe fn new(cell: *mut RegExp, subject: *const c_void, mode: i64) -> Self {
        unsafe {
            if mode & HOLD_STR != 0 {
                super::__torajs_rc_inc(subject as *mut c_void);
            }
            WalkGuard {
                cell,
                subject,
                mode,
                gen0: enter(cell, mode),
                moved: false,
            }
        }
    }
}

impl Guard for WalkGuard {
    unsafe fn settle(&mut self) -> Option<*mut RegExp> {
        if self.mode & WALK == 0 || self.moved {
            return None;
        }
        let b = unsafe { moved_body(self.cell, self.gen0) }?;
        self.moved = true;
        Some(b)
    }
}

impl Drop for WalkGuard {
    fn drop(&mut self) {
        // SAFETY: `new` entered the walk; this is its one end.
        unsafe {
            leave(self.cell, self.mode);
            if self.mode & HOLD_STR != 0 {
                super::__torajs_str_drop(self.subject as *mut c_void);
            }
        }
    }
}
