//! What the passes ahead of codegen know about the target instruction
//! set.

/// The target facts lowering and the e-graph read. Each target's
/// codegen states its own (`Isa::FACTS` in torajs-codegen), and the
/// lower entry writes them into the module. The default is a target
/// that keeps no pinned scalar in a register and makes no promise about
/// NaN results: every pass is correct under it, only without what those
/// two facts allow.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetFacts {
    /// How many scalars a pin cluster may keep in registers while it
    /// runs (`PinFact::scalars`, `PinRegs::scalars`).
    pub pin_scalars: u8,
    /// Every NaN a floating-point instruction produces is the one
    /// default NaN, never an operand's payload carried through, because
    /// the program's entry turns on the target's default-NaN mode. The
    /// F64 `undefined` sentinel does not rest on it: a signaling NaN is
    /// quieted by arithmetic on every target.
    pub fp_default_nan: bool,
}
