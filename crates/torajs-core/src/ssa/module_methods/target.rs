//! What the passes ahead of codegen know about the target instruction
//! set.

/// The target facts lowering and the e-graph read. Each target's
/// codegen states its own (`Isa::FACTS` in torajs-codegen), and the
/// lower entry writes them into the module. The default is a target
/// that keeps no pinned scalar in a register, makes no promise about
/// NaN results and has no optional instruction: every pass is correct
/// under it, only without what those facts allow.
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
    /// The target has AArch64 FEAT_JSCVT (Armv8.3): ToInt32 of an f64
    /// is one `fjcvtzs`. Every Apple arm64 core has it; the Armv8.0
    /// baseline (Cortex-A55 / A76, Neoverse N1) does not, and there
    /// ToInt32 is a conversion and an overflow test, with a longer
    /// path for magnitudes from 2^62 up.
    pub jscvt: bool,
    /// Codegen lowers the two-lane vector nodes (`InstKind::Vec`) and
    /// `CtpopRangeSum`, which expands to them; without it no pass forms
    /// either.
    pub vectors: bool,
    /// Codegen keeps a pin cluster's array in registers (`Pinned`,
    /// `PinSet` and the cluster's entry loads); without it the e-graph
    /// forms no cluster from `Module::pins`.
    pub pins: bool,
}
