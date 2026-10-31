use super::{Arm64, Enc};
use crate::isa::Isa;
use crate::reg::{Fpr, Gpr};

#[test]
fn arg_ret_covers_x0_x7() {
    assert_eq!(Arm64::ARG_RET[0], Gpr::X0);
    assert_eq!(Arm64::ARG_RET[7], Gpr::X7);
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
    for r in &Arm64::ARG_RET[1..] {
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
fn fp_arg_ret_covers_v0_v7() {
    assert_eq!(Arm64::FP_ARG_RET[0], Fpr::V0);
    assert_eq!(Arm64::FP_ARG_RET[7], Fpr::V7);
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
