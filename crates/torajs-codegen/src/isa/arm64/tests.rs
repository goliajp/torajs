use super::{Arm64, Enc};
use crate::isa::Isa;
use crate::reg::{Fpr, Gpr};

#[test]
fn args_cover_x0_x7() {
    assert_eq!(Arm64::ARG[0], Gpr::X0);
    assert_eq!(Arm64::ARG[7], Gpr::X7);
}

#[test]
fn scratch_skips_x18_on_apple() {
    // Apple platforms reserve x18. The scratch pool must not
    // include it.
    assert!(!Arm64::CALLER_SAVED_SCRATCH.contains(&Gpr::X18));
}

#[test]
fn scratch_excludes_reserved_op_scratch() {
    // X9-X12 are reserved for operand-materialization (compile.rs
    // OP_SCRATCH_*); allocator must NOT hand them out — else a
    // spilled-def's STR scratch could alias a live SSA value.
    for r in Arm64::RESERVED_OP_SCRATCH {
        assert!(
            !Arm64::CALLER_SAVED_SCRATCH.contains(r),
            "{r:?} should be reserved, not in allocator pool"
        );
    }
}

#[test]
fn caller_saved_pool_excludes_x0_scratch_and_ip() {
    // X0 is the return lane, X9-X12 op scratch, X16/X17 excluded
    // (linker-veneer risk). A value crossing a call must NOT land
    // here — it goes to CALLEE_SAVED_SCRATCH.
    for r in [Gpr::X0, Gpr::X16, Gpr::X17] {
        assert!(!Arm64::CALLER_SAVED_SCRATCH.contains(&r), "{r:?}");
    }
    assert_eq!(
        &Arm64::CALLER_SAVED_SCRATCH[..3],
        &[Gpr::X13, Gpr::X14, Gpr::X15]
    );
    for r in &Arm64::ARG[1..] {
        assert!(Arm64::CALLER_SAVED_SCRATCH.contains(r), "{r:?}");
    }
}

#[test]
fn callee_saved_pool_is_x19_through_x28() {
    // AAPCS64 §6.1.1 callee-saved GPR range, minus X18 (platform
    // reserved) and X29/X30 (FP/LR, saved by the std prologue).
    assert_eq!(Arm64::CALLEE_SAVED_SCRATCH.len(), 10);
    assert_eq!(Arm64::CALLEE_SAVED_SCRATCH[0], Gpr::X19);
    assert_eq!(Arm64::CALLEE_SAVED_SCRATCH[9], Gpr::X28);
    for r in [Gpr::X16, Gpr::X17, Gpr::X18, Gpr::X29, Gpr::X30] {
        assert!(
            !Arm64::CALLEE_SAVED_SCRATCH.contains(&r),
            "{r:?} must not be in the callee-saved pool"
        );
    }
}

#[test]
fn fp_callee_saved_pool_is_v8_through_v15() {
    // AAPCS64 §5.1.2 — low 64 bits of V8-V15 are callee-saved.
    assert_eq!(Arm64::FP_CALLEE_SAVED_SCRATCH.len(), 8);
    assert_eq!(Arm64::FP_CALLEE_SAVED_SCRATCH[0], Fpr::V8);
    assert_eq!(Arm64::FP_CALLEE_SAVED_SCRATCH[7], Fpr::V15);
}

#[test]
fn caller_and_callee_pools_are_disjoint() {
    for c in Arm64::CALLER_SAVED_SCRATCH {
        assert!(
            !Arm64::CALLEE_SAVED_SCRATCH.contains(c),
            "{c:?} in both caller and callee GPR pools"
        );
    }
    for c in Arm64::FP_CALLER_SAVED_SCRATCH {
        assert!(
            !Arm64::FP_CALLEE_SAVED_SCRATCH.contains(c),
            "{c:?} in both caller and callee FP pools"
        );
    }
}

#[test]
fn fp_args_cover_v0_v7() {
    assert_eq!(Arm64::FP_ARG[0], Fpr::V0);
    assert_eq!(Arm64::FP_ARG[7], Fpr::V7);
}

#[test]
fn returns_ride_the_first_argument_lanes() {
    assert_eq!(Arm64::RET, Arm64::ARG[0]);
    assert_eq!(Arm64::FP_RET, Arm64::FP_ARG[0]);
}

#[test]
fn fp_scratch_excludes_fp_reserved_op_scratch() {
    // V16-V18 are reserved (FP LHS / RHS / RESULT scratches).
    for v in Arm64::FP_RESERVED_OP_SCRATCH {
        assert!(
            !Arm64::FP_CALLER_SAVED_SCRATCH.contains(v),
            "{v:?} should be reserved, not in FP allocator pool"
        );
    }
}

#[test]
fn fp_scratch_pool_starts_at_v19_after_ls3() {
    // LS-3 carved V18 out for FP_SCRATCH_RESULT.
    assert_eq!(Arm64::FP_CALLER_SAVED_SCRATCH[0], Fpr::V19);
    assert_eq!(Arm64::FP_CALLER_SAVED_SCRATCH.len(), 13);
}

#[test]
fn fp_scratch_skips_callee_saved() {
    // v8..v15 are callee-saved (low 64 bits) per AAPCS64 §5.1.2.
    // Our scratch pool must not include them — we'd need a save/
    // restore in prologue/epilogue otherwise.
    for v in [
        Fpr::V8,
        Fpr::V9,
        Fpr::V10,
        Fpr::V11,
        Fpr::V12,
        Fpr::V13,
        Fpr::V14,
        Fpr::V15,
    ] {
        assert!(
            !Arm64::FP_CALLER_SAVED_SCRATCH.contains(&v),
            "{v:?} should not be in caller-saved scratch"
        );
    }
}

#[test]
fn gpr_field_is_its_number() {
    assert_eq!(Gpr::X0.idx(), 0);
    assert_eq!(Gpr::X9.idx(), 9);
    assert_eq!(Gpr::X29.idx(), 29);
    assert_eq!(Gpr::X30.idx(), 30);
}

#[test]
fn sp_and_xzr_both_encode_as_31() {
    assert_eq!(Gpr::SP.idx(), 31);
    assert_eq!(Gpr::XZR.idx(), 31);
}

#[test]
fn fpr_field_is_its_number() {
    assert_eq!(Fpr::V0.idx(), 0);
    assert_eq!(Fpr::V8.idx(), 8);
    assert_eq!(Fpr::V31.idx(), 31);
}

#[test]
fn every_pooled_gpr_is_a_general_register_whose_field_is_its_number() {
    // masks shift by `number()`; SP (31) or XZR (32) in a pool would
    // land on the wrong bit, or encode as the other one
    let pools: [&[Gpr]; 5] = [
        Arm64::ARG,
        Arm64::RESERVED_OP_SCRATCH,
        Arm64::CALLER_SAVED_SCRATCH,
        Arm64::CALLEE_SAVED_SCRATCH,
        Arm64::PIN_SCALARS,
    ];
    let single = [Arm64::THROW_REG, Arm64::PIN_LEN, Arm64::PIN_DATA];
    for r in pools.iter().flat_map(|p| p.iter()).chain(&single) {
        assert!(r.number() < 31, "{r:?}");
        assert_eq!(r.number(), r.idx() as u8, "{r:?}");
    }
}

#[test]
fn every_pooled_fpr_field_is_its_number() {
    // v31 is a real register, so the bound is the 32-bit mask
    let pools: [&[Fpr]; 4] = [
        Arm64::FP_ARG,
        Arm64::FP_RESERVED_OP_SCRATCH,
        Arm64::FP_CALLER_SAVED_SCRATCH,
        Arm64::FP_CALLEE_SAVED_SCRATCH,
    ];
    for v in pools.iter().flat_map(|p| p.iter()) {
        assert!(v.number() < 32, "{v:?}");
        assert_eq!(v.number(), v.idx() as u8, "{v:?}");
    }
}

// every role `compile` indexes: lhs, rhs, tmp, result / lhs, rhs, result
const _: () = assert!(Arm64::RESERVED_OP_SCRATCH.len() >= 4);
const _: () = assert!(Arm64::FP_RESERVED_OP_SCRATCH.len() >= 3);

#[test]
fn pin_scalars_are_x26_then_x25() {
    assert_eq!(Arm64::PIN_SCALARS, &[Gpr::X26, Gpr::X25]);
    assert_eq!(
        (Arm64::FACTS.pin_scalars, Arm64::FACTS.fp_default_nan),
        (2, true)
    );
}

#[test]
#[should_panic]
fn a_cluster_with_more_scalars_than_registers_panics() {
    let _ = crate::compile::pin_reg::PinRole::Inner(3).reserved::<Arm64>();
}

#[test]
fn pool_masks_name_each_pool_register_once() {
    let masks = [
        Arm64::CALLER_GPR_MASK,
        Arm64::CALLEE_GPR_MASK,
        Arm64::CALLER_FPR_MASK,
        Arm64::CALLEE_FPR_MASK,
    ];
    let lens = [
        Arm64::CALLER_SAVED_SCRATCH.len(),
        Arm64::CALLEE_SAVED_SCRATCH.len(),
        Arm64::FP_CALLER_SAVED_SCRATCH.len(),
        Arm64::FP_CALLEE_SAVED_SCRATCH.len(),
    ];
    for (m, n) in masks.into_iter().zip(lens) {
        assert_eq!(m.count_ones() as usize, n);
    }
    assert_eq!(Arm64::CALLER_GPR_MASK & Arm64::CALLEE_GPR_MASK, 0);
    assert_eq!(Arm64::CALLER_FPR_MASK & Arm64::CALLEE_FPR_MASK, 0);
    assert_eq!((Arm64::CALLER_GPR_MASK | Arm64::CALLEE_GPR_MASK) >> 32, 0);
    assert_eq!((Arm64::CALLER_FPR_MASK | Arm64::CALLEE_FPR_MASK) as u32, 0);
}
