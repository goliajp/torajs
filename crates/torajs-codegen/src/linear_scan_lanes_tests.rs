//! Lanes counted per class and by position.

use torajs_core::ssa::{Function, TargetFacts};

use super::{ArgLane, classify_lanes, stack_slots};
use crate::compile::pin_reg::PinRole;
use crate::compile::throw_reg::Role;
use crate::compile::{EmittedBody, ModuleFacts};
use crate::frame::FrameLayout;
use crate::isa::{Arm64, Isa};
use crate::reg::{Fpr, Gpr, Reg};
use crate::regalloc::Assignment;

/// AArch64's pools with four argument registers of each class, picked
/// by position, as Microsoft x64 picks them.
#[derive(Copy, Clone, Default, Debug)]
struct Positional;

impl Isa for Positional {
    const ARG: &'static [Gpr] = &[Gpr::X0, Gpr::X1, Gpr::X2, Gpr::X3];
    const RET: Gpr = Arm64::RET;
    const RESERVED_OP_SCRATCH: &'static [Gpr] = Arm64::RESERVED_OP_SCRATCH;
    const CALLER_SAVED_SCRATCH: &'static [Gpr] = Arm64::CALLER_SAVED_SCRATCH;
    const CALLEE_SAVED_SCRATCH: &'static [Gpr] = Arm64::CALLEE_SAVED_SCRATCH;
    const FP_ARG: &'static [Fpr] = &[Fpr::V0, Fpr::V1, Fpr::V2, Fpr::V3];
    const FP_RET: Fpr = Arm64::FP_RET;
    const ARG_BY_POSITION: bool = true;
    const SHADOW_BYTES: u32 = 32;
    const FP_RESERVED_OP_SCRATCH: &'static [Fpr] = Arm64::FP_RESERVED_OP_SCRATCH;
    const FP_CALLER_SAVED_SCRATCH: &'static [Fpr] = Arm64::FP_CALLER_SAVED_SCRATCH;
    const FP_CALLEE_SAVED_SCRATCH: &'static [Fpr] = Arm64::FP_CALLEE_SAVED_SCRATCH;
    const FP_SAVE_BYTES: u32 = Arm64::FP_SAVE_BYTES;
    const THROW_REG: Gpr = Arm64::THROW_REG;
    const PIN_LEN: Gpr = Arm64::PIN_LEN;
    const PIN_DATA: Gpr = Arm64::PIN_DATA;
    const PIN_SCALARS: &'static [Gpr] = Arm64::PIN_SCALARS;
    const FACTS: TargetFacts = Arm64::FACTS;

    type Unsupported = core::convert::Infallible;

    fn emit_function(
        _: &Function,
        _: &Assignment,
        _: &ModuleFacts,
        _: &FrameLayout,
        _: (Role, PinRole),
    ) -> Result<EmittedBody, Self::Unsupported> {
        unreachable!("lane-only test target")
    }
}

/// int, double, int, double, int, double.
const MIXED: [bool; 6] = [false, true, false, true, false, true];

#[test]
fn by_position_an_argument_leaves_the_other_class_register_at_its_position() {
    let gpr = |g| ArgLane::Reg(Reg::Gpr(g));
    let fpr = |f| ArgLane::Reg(Reg::Fpr(f));
    assert_eq!(
        classify_lanes::<Positional>(MIXED.into_iter()),
        [
            gpr(Gpr::X0),
            fpr(Fpr::V1),
            gpr(Gpr::X2),
            fpr(Fpr::V3),
            ArgLane::Stack(0),
            ArgLane::Stack(1),
        ]
    );
    assert_eq!(stack_slots::<Positional>(MIXED.into_iter()), 2);
}

#[test]
fn per_class_each_class_counts_its_own_arguments() {
    let lanes = classify_lanes::<Arm64>(MIXED.into_iter());
    assert_eq!(lanes[1], ArgLane::Reg(Reg::Fpr(Arm64::FP_ARG[0])));
    assert_eq!(lanes[4], ArgLane::Reg(Reg::Gpr(Arm64::ARG[2])));
    assert_eq!(stack_slots::<Arm64>(MIXED.into_iter()), 0);
}

#[test]
fn the_stack_slot_count_matches_the_lanes_past_the_registers() {
    let on_stack = |lanes: Vec<ArgLane>| {
        (lanes.iter())
            .filter(|l| matches!(l, ArgLane::Stack(_)))
            .count() as u32
    };
    for n in 0..20u32 {
        let seq = (0..n).map(|i| i % 3 == 1);
        assert_eq!(
            stack_slots::<Positional>(seq.clone()),
            on_stack(classify_lanes::<Positional>(seq.clone()))
        );
        assert_eq!(
            stack_slots::<Arm64>(seq.clone()),
            on_stack(classify_lanes::<Arm64>(seq))
        );
    }
}
