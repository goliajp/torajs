use super::*;
use crate::isa::arm64::enc::{str_d_imm12, str_x_imm12};

/// Frame past imm12 (RC-4 F1a fallout: guard-heavy fixtures hit
/// 7184) carves and releases sp with the shifted-imm pair:
/// SUB #hi LSL#12 + SUB #lo, mirrored in the epilogue.
#[test]
fn prologue_epilogue_large_frame_shifted_imm_pair() {
    let f = FrameLayout::from_alloca_bytes(7184, true);
    assert_eq!(f.frame_size(), 7184);

    let mut prologue = Vec::new();
    f.emit_prologue(&mut prologue);
    let expected_pro = [
        stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
        add_imm(Gpr::X29, Gpr::SP, 0),
        sub_imm_lsl12(Gpr::SP, Gpr::SP, 1), // 4096
        sub_imm(Gpr::SP, Gpr::SP, 3088),    // 7184 - 4096
    ];
    let mut want = Vec::new();
    for w in expected_pro {
        want.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(prologue, want);

    let mut epilogue = Vec::new();
    f.emit_epilogue(&mut epilogue);
    let expected_epi = [
        add_imm_lsl12(Gpr::SP, Gpr::SP, 1),
        add_imm(Gpr::SP, Gpr::SP, 3088),
        ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16),
    ];
    let mut want_epi = Vec::new();
    for w in expected_epi {
        want_epi.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(epilogue, want_epi);
}

/// An exact multiple of 4096 emits only the shifted-imm half.
#[test]
fn large_frame_exact_multiple_single_shifted_sub() {
    let f = FrameLayout::from_alloca_bytes(8192, true);
    let mut prologue = Vec::new();
    f.emit_prologue(&mut prologue);
    let expected = [
        stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
        add_imm(Gpr::X29, Gpr::SP, 0),
        sub_imm_lsl12(Gpr::SP, Gpr::SP, 2),
    ];
    let mut want = Vec::new();
    for w in expected {
        want.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(prologue, want);
}

#[test]
fn prologue_empty_for_trivial_frame() {
    let mut bytes = Vec::new();
    FrameLayout::leaf_no_spill().emit_prologue(&mut bytes);
    assert!(bytes.is_empty());
}

#[test]
fn prologue_16_byte_frame() {
    let mut bytes = Vec::new();
    FrameLayout::from_alloca_bytes(16, false).emit_prologue(&mut bytes);
    let expected_words = [
        stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
        add_imm(Gpr::X29, Gpr::SP, 0),
        sub_imm(Gpr::SP, Gpr::SP, 16),
    ];
    let mut expected = Vec::with_capacity(12);
    for w in expected_words {
        expected.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(bytes, expected);
}

#[test]
fn epilogue_16_byte_frame() {
    let mut bytes = Vec::new();
    FrameLayout::from_alloca_bytes(16, false).emit_epilogue(&mut bytes);
    let expected_words = [
        ldp_x_off(Gpr::X29, Gpr::X30, Gpr::SP, 16),
        add_imm(Gpr::SP, Gpr::SP, 32),
    ];
    let mut expected = Vec::with_capacity(8);
    for w in expected_words {
        expected.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(bytes, expected);
}

/// The frame record comes back first while its slot is in LDP's
/// signed-offset reach (504); a larger frame keeps the release-
/// then-post-index order.
#[test]
fn epilogue_frame_record_first_within_pair_reach() {
    let mut near = Vec::new();
    FrameLayout::from_alloca_bytes(496, false).emit_epilogue(&mut near);
    assert_eq!(
        near[..4],
        ldp_x_off(Gpr::X29, Gpr::X30, Gpr::SP, 496).to_le_bytes()
    );
    assert_eq!(near[4..], add_imm(Gpr::SP, Gpr::SP, 512).to_le_bytes());
    let mut far = Vec::new();
    FrameLayout::from_alloca_bytes(512, false).emit_epilogue(&mut far);
    let mut want = add_imm(Gpr::SP, Gpr::SP, 512).to_le_bytes().to_vec();
    want.extend_from_slice(&ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16).to_le_bytes());
    assert_eq!(far, want);
}

/// Two callee-saved GPRs (X19, X20), no alloca: prologue saves
/// them above the (empty) alloca region at sp+0 / sp+8 after a
/// 16-byte SUB; epilogue restores then releases.
#[test]
fn prologue_epilogue_saves_two_callee_gprs() {
    let mask = (1 << Gpr::X19.number()) | (1 << Gpr::X20.number());
    let frame = FrameLayout::with_callee_saved(0, mask, 0, true);

    let mut prologue = Vec::new();
    frame.emit_prologue(&mut prologue);
    let expected_pro = [
        stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
        add_imm(Gpr::X29, Gpr::SP, 0),
        sub_imm(Gpr::SP, Gpr::SP, 16),
        stp_x_off(Gpr::X19, Gpr::X20, Gpr::SP, 0),
    ];
    let mut want = Vec::new();
    for w in expected_pro {
        want.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(prologue, want);

    let mut epilogue = Vec::new();
    frame.emit_epilogue(&mut epilogue);
    let expected_epi = [
        ldp_x_off(Gpr::X29, Gpr::X30, Gpr::SP, 16),
        ldp_x_off(Gpr::X19, Gpr::X20, Gpr::SP, 0),
        add_imm(Gpr::SP, Gpr::SP, 32),
    ];
    let mut want = Vec::new();
    for w in expected_epi {
        want.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(epilogue, want);
}

/// Mixed GPR + FPR callee-saves with an alloca region: the FPR
/// save sits above the GPR save, which sits above the alloca
/// region. Verifies D-form STR/LDR offsets.
#[test]
fn prologue_saves_gpr_then_fpr_above_alloca() {
    // alloca 16, one GPR (X19), one FPR (V8). cs_bytes = 16,
    // total = align16(16 + 16) = 32.
    let frame =
        FrameLayout::with_callee_saved(16, 1 << Gpr::X19.number(), 1 << Fpr::V8.number(), true);
    assert_eq!(frame.frame_size(), 32);

    let mut prologue = Vec::new();
    frame.emit_prologue(&mut prologue);
    let expected = [
        stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
        add_imm(Gpr::X29, Gpr::SP, 0),
        sub_imm(Gpr::SP, Gpr::SP, 32),
        str_x_imm12(Gpr::X19, Gpr::SP, 16), // GPR slot above alloca[0,16)
        str_d_imm12(Fpr::V8, Gpr::SP, 24),  // FPR slot above the GPR
    ];
    let mut want = Vec::new();
    for w in expected {
        want.extend_from_slice(&w.to_le_bytes());
    }
    assert_eq!(prologue, want);
}
