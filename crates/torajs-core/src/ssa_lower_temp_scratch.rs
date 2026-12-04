//! Parked owned-temp scratch threaded through `LowerCtx` — operands
//! whose mint site and release site straddle other emission (a runtime
//! helper call, a may-throw lower of a sibling subexpression), moved
//! out of `ssa_lower_ctx_struct.rs` as their own state family.

use crate::ssa::{Operand, Type, ValueId};

#[derive(Default)]
pub(crate) struct TempScratch {
    /// RFC 20260712 chunk B — fresh-owned operands parked in a str
    /// method's argv (ToString-coerced searchValue/replaceValue,
    /// fresh temp args) that must drop AFTER the runtime helper
    /// call consumes them. `populate_argv` pushes; `dispatch_
    /// intrinsic` drains right after the emit. Pre-B these leaked
    /// (300k `replace(n.slice(0,1), ..)` churned 16MB). Rotation
    /// 550 — each entry also carries its `throw_live` token
    /// (`LowerCtx::park_argv_owned`): a later argument's lower or the
    /// kernel's own check can raise while the temp is parked here,
    /// and the drain unparks before it drops.
    pub(crate) argv_owned: Vec<(Operand, Type, usize)>,
    /// Rotation 549 — owned temps alive across a may-throw region.
    /// A consumer holding an owned temp while it emits anything
    /// that can raise parks it (`LowerCtx::push_throw_temp`) and
    /// unparks (`pop_throw_temp`) at its normal-path release site;
    /// every `emit_throw_check_inner`'s throw path drops the live slots
    /// (newest first) before branching to the catch / propagate
    /// destination — neither destination can know about a value
    /// that never reached a local. Slots are `Option` so unpark
    /// order need not mirror park order (Object.create releases its
    /// proto temp while the fresh dynobj parked after it is still
    /// live). Pre-549 every such temp leaked on the throw path:
    /// 600k of `try { Object.defineProperty({} as any, "p",
    /// badDesc) } catch {}` churned 175MB against a 1.9MB flat
    /// baseline.
    pub(crate) throw_live: Vec<Option<ThrowTemp>>,
    /// An owned temporary array receiver of `pop` / `shift` /
    /// `unshift` (`[1, 2].pop()`, `mk().shift()`), lowered once by the
    /// dispatcher so the receiver resolver can hand it to the arm and
    /// the dispatcher can release it after (`ssa_lower_arr_mutator_recv`).
    pub(crate) mutator_recv: Option<(crate::ast::ExprId, Operand)>,
    /// The entry slot every `__torajs_any_member_get_pair` read in this
    /// function writes its value into, loaded right after the call.
    /// One slot per function: a slot per read keeps one more stack
    /// address live across the body for each read site.
    pub(crate) get_pair_slot: Option<ValueId>,
    /// The entry slot of this function's `__torajs_fnprops_get_own`
    /// reads, kept apart from `get_pair_slot`: the dispatch judge reads
    /// that slot's loads as `get_pair` answers.
    pub(crate) fnprops_slot: Option<ValueId>,
    /// The references this function's calls hold on values read out
    /// of a place (`ssa_lower::call_hold`), each piece behind its own
    /// guard, for the module-wide pass to keep or remove.
    pub(crate) holds: Vec<crate::ssa::CallHold>,
    /// The `return` being lowered offers its call to the any lane's
    /// tail-position form (`ssa_lower_tail_call`).
    pub(crate) tail: crate::ssa_lower_tail_call::TailSite,
}

/// One parked temp: a value with its drop type, or a relocation slot
/// whose CURRENT pointee is the temp — an object literal's dynobj
/// resizes under its own per-field sets, so a parked pointer would go
/// stale; the slot always holds the live block and the throw path
/// loads it there (no hot-path cost: nothing is read on the normal
/// path).
#[derive(Clone)]
pub(crate) enum ThrowTemp {
    Value(Operand, Type),
    DynobjSlot(ValueId),
    /// A stack record a kernel holds resources through (the replace
    /// walk's transcoded subject): the throw path calls its close
    /// kernel on the record, the normal path calls it at the exit.
    Close(crate::ssa::Kernel, ValueId),
    /// Rotation 550 — a typed alloca whose current pointee is the
    /// temp (a HOF loop's growing dst array, a reduce accumulator):
    /// the throw path loads it with its type and runs the typed drop.
    Slot(ValueId, Type),
    /// A pre-reserved HOF dst whose length word is deferred
    /// (`PreReserveState::defer_len`): the running count lives in the
    /// third field's alloca, so the throw path writes it back to the
    /// cell before the typed drop — otherwise the drop walks a stale
    /// (shorter) length and every element already pushed leaks.
    ArrSlotDeferLen(ValueId, Type, ValueId),
    /// A call's own reference on a value it read out of a place, the
    /// hold at this index of `TempScratch::holds`: the throw path
    /// releases it behind a guard of that hold.
    Held(Operand, Type, usize),
}
