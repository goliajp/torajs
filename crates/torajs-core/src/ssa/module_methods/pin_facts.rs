//! What the e-graph's last pass decided about keeping a pinned array
//! field, and the scalars beside it, in registers (`InstKind::Pinned`).

use crate::ssa::{ArrId, DataId, FuncId, StructId, Type};

/// The functions that find a pinned array field's length in x27 and
/// its data pointer in x28 (`InstKind::Pinned`), as the e-graph's last
/// pass placed them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PinRegs {
    /// Bodies entered with the two registers loaded: they keep them as
    /// they are, and only each other call them with that receiver.
    pub inner: Vec<FuncId>,
    /// `(entry, body, field_off)`: `entry` keeps its caller's two
    /// registers, loads them from the field at `field_off` of its
    /// receiver, and calls `body`, an inner one.
    pub entries: Vec<(FuncId, FuncId, u64)>,
    /// The members of `inner` and `entries` whose cluster also keeps
    /// its first one or two scalars (`PinFact::scalars`) in x26 / x25,
    /// with how many; a member not named keeps none.
    pub scalars: Vec<(FuncId, u8)>,
}

/// An array field of class `sid` at `field_off` that only its
/// constructor writes, read by the methods of `cluster`: each passes
/// its own receiver on to the others it calls, and nothing that runs
/// while one of them is on the stack grows or shrinks an array of
/// layout `arr`. `entries` are the members something outside the
/// cluster calls; `direct_only` holds when nothing reaches a member
/// but a direct call (no address taken, no vtable row). `quiet` are the
/// functions that name a member but never run (a method row's adapter
/// while no name wakes the rows). `scalars` are the slots the cluster
/// could keep in a register while it runs, most accessed first; the
/// e-graph keeps at most `TargetFacts::pin_scalars` of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinFact {
    pub sid: StructId,
    pub field_off: u64,
    pub arr: ArrId,
    pub cluster: Vec<FuncId>,
    pub entries: Vec<FuncId>,
    pub direct_only: bool,
    pub quiet: Vec<FuncId>,
    pub scalars: Vec<PinScalar>,
}

/// A word a cluster could keep in a register while it runs: nothing
/// reachable from a member but the members reads or writes it, each
/// member only on its own receiver, and nothing reached enters the
/// cluster again. It is written back to memory when the cluster
/// returns, so code that runs outside it reads memory as before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinScalar {
    /// The field at `off` of the receiver's cell, of type `ty`.
    Field { off: u64, ty: Type },
    /// The module's data global `data`, of type `ty`.
    Global { data: DataId, ty: Type },
}

/// A word a cluster member reads as `InstKind::Pinned`: a header word
/// of the pinned array field (`PinFact`), the length or the data
/// pointer, or the `k`th of the cluster's scalars.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PinWord {
    Len,
    Data,
    Scalar(u8),
}
