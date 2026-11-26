//! The state a push loop hoists for an array it pre-reserved.

use crate::ssa::ValueId;

/// v0.6+1 perf checkpoint — per-array hoisted state for the push-loop
/// pre-reserve fast-push. See `ssa_lower_arr_prereserve::PreReserve`.
#[derive(Clone, Copy)]
pub(crate) struct PreReserveState {
    /// The array's cell pointer at loop entry. B1: the cell is fixed
    /// across grow, so this stays valid; used for the post-loop
    /// len-writeback.
    pub(crate) arr_ptr: ValueId,
    /// The address of slot[0] — the data buffer loaded once after
    /// `arr_reserve`, plus `head * 8` — and the StoreDyn base of every
    /// fast-path slot write. Loop-invariant: the reserve guarantees no
    /// grow (which would swap the buffer), and the pattern detector
    /// excludes any body that could shift/unshift the array. None on a
    /// guarded loop, and on a walk whose reserve may grow between
    /// appends; their appends read it off the header.
    pub(crate) slot0: Option<ValueId>,
    /// Local alloca'd i64 holding the running length. Initialized
    /// to the array's len at loop entry; bumped per push; written
    /// back to the array's len field at loop exit. mem2reg promotes
    /// this to a phi-register at -O1+.
    pub(crate) len_slot: ValueId,
    /// Whether the cell's own length word may stay behind the running
    /// count until the loop's normal exit.
    ///
    /// True needs a proof that nothing can look at the array while the
    /// loop runs, and the shape detectors do not supply one: they
    /// constrain the push *statement*, leaving the push *argument*
    /// free to read the array (`xs.push(xs.length)`) or to call
    /// something that does — or that throws, taking an exit the
    /// settlement does not sit on. So the lanes decide: the
    /// `map` / `filter` destination is a temporary no user code can
    /// name, and the `for` / `while` lanes ask whether every push
    /// argument in the body is inert
    /// ([`crate::ssa_lower_push_loop_detect::push_args_all_inert`]).
    ///
    /// When false, each append writes the length word too, and there
    /// is nothing left to settle. That store costs about half the run
    /// of a push-dominated loop (measured: 10M `xs.push(i)` appends,
    /// +55%), which is why it is not simply always on.
    pub(crate) defer_len: bool,
    /// Set by a lane that reserves nothing (the string walk): each
    /// append then tests for room and grows on a cold edge, and reads
    /// slot[0] off the header (`ssa_lower_arr_prereserve::guard`).
    pub(crate) guard: Option<crate::ssa_lower_arr_prereserve::Guard>,
}
