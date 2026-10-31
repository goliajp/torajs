//! Target instruction-set descriptions.
//!
//! The register allocator, frame builder and emitters read every
//! register-pool decision through [`Isa`]; each target supplies one
//! implementation. AArch64 ([`Arm64`]) is the only one today.

pub mod arm64;

pub use arm64::Arm64;

use crate::reg::{Fpr, Gpr};

/// Register classes of one target's calling convention, as the
/// allocator and frame builder consume them.
///
/// The reserved scratch registers are in no other pool, and the
/// caller-saved and callee-saved pools are disjoint. An argument
/// register may also sit in the caller-saved pool: between calls it
/// can hold a value whose interval crosses none. Pool order is the
/// initial preference order; a register the allocator frees goes back
/// to the front of its pool and is handed out again first.
pub trait Isa: Copy + Default + core::fmt::Debug + 'static {
    /// Integer argument registers in argument order; the first one also
    /// carries the integer / pointer return value. Caller-saved.
    const ARG_RET: &'static [Gpr];

    /// Integer registers kept out of every allocator pool so the
    /// emitters can use them to materialize operands and to stage a
    /// result bound for a spill slot. A live SSA value never sits in
    /// one, so writing a constant or a spilled result there cannot
    /// clobber another value.
    ///
    /// The emitters take the roles by index: `[0]` the left operand,
    /// `[1]` the right operand, `[2]` a temporary, `[3]` the result
    /// staged for a spill slot. At least four entries.
    const RESERVED_OP_SCRATCH: &'static [Gpr];

    /// Integer registers a callee may clobber, apart from the reserved
    /// ones; argument registers may appear here too. The allocator
    /// gives them only to values whose live interval does not cross a
    /// call.
    const CALLER_SAVED_SCRATCH: &'static [Gpr];

    /// Integer registers a callee must preserve. The allocator parks
    /// call-crossing values here; a function saves and restores the
    /// subset it uses in its prologue / epilogue.
    const CALLEE_SAVED_SCRATCH: &'static [Gpr];

    /// Floating-point argument registers in argument order; the first
    /// one also carries the `f64` return value. Caller-saved.
    const FP_ARG_RET: &'static [Fpr];

    /// Floating-point counterpart of [`Isa::RESERVED_OP_SCRATCH`], by
    /// index: `[0]` the left operand, `[1]` the right operand, `[2]` the
    /// result staged for a spill slot. At least three entries.
    const FP_RESERVED_OP_SCRATCH: &'static [Fpr];

    /// Floating-point counterpart of [`Isa::CALLER_SAVED_SCRATCH`].
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr];

    /// Floating-point counterpart of [`Isa::CALLEE_SAVED_SCRATCH`]; a
    /// save covers whatever width the convention preserves for an
    /// `f64`.
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr];

    /// Callee-saved integer register in which a user function hands a
    /// pending throw back to its caller, so the probe after a call
    /// tests one register.
    const THROW_REG: Gpr;

    /// Callee-saved integer register a pin cluster keeps its pinned
    /// array's length in.
    const PIN_LEN: Gpr;

    /// Callee-saved integer register a pin cluster keeps its pinned
    /// array's data pointer in.
    const PIN_DATA: Gpr;

    /// Callee-saved integer registers of a pin cluster's scalars, by
    /// `PinWord::Scalar` index.
    const PIN_SCALARS: &'static [Gpr];
}
