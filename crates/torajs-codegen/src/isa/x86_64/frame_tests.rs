//! The x86-64 prologue and epilogue, checked against bytes built with
//! the encoder and against the bytes GNU as (`as --64`, Intel syntax)
//! assembles the same text into.

use torajs_x86::{Gpr as X, add_ri, mov_rr, pop_r, push_r, sub_ri, xor32_rr};

use super::X86_64;
use super::frame::{epilogue, prologue};
use super::tests::bytes;
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::reg::Gpr;

fn frame_code(frame: &FrameLayout) -> (Vec<u8>, Vec<u8>) {
    let (mut pro, mut epi) = (Vec::new(), Vec::new());
    let mut relocs = Vec::new();
    prologue::<X86_64>(frame, &mut pro, &mut relocs);
    // System V has no stack probe
    assert!(relocs.is_empty());
    epilogue::<X86_64>(frame, &mut epi);
    (pro, epi)
}

fn mask(regs: &[Gpr]) -> u32 {
    regs.iter().fold(0, |m, g| m | 1 << g.number())
}

#[test]
fn a_trivial_frame_emits_nothing() {
    let (pro, epi) = frame_code(&FrameLayout::leaf_no_spill());
    assert!(pro.is_empty() && epi.is_empty());
}

#[test]
fn a_calling_frame_keeps_the_frame_record() {
    let (pro, epi) = frame_code(&FrameLayout::from_alloca_bytes(0, true));
    assert_eq!(pro, bytes(&[push_r(X::Rbp), mov_rr(X::Rbp, X::Rsp)]));
    assert_eq!(epi, bytes(&[pop_r(X::Rbp)]));
    assert_eq!(
        (&pro[..], &epi[..]),
        (&[0x55, 0x48, 0x89, 0xE5][..], &[0x5D][..])
    );
}

#[test]
fn callee_saved_registers_are_pushed_in_pool_order_and_popped_back() {
    // r12 guarded (zeroed after the saves), plus rbx and r15; 16 bytes
    // of slots: 16 + 3 * 8 rounds to 48, of which the pushes take 24
    let regs = [Gpr::RBX, Gpr::R12, Gpr::R15];
    let frame = FrameLayout {
        zeroed: Some(Gpr::R12),
        ..FrameLayout::with_callee_saved(16, mask(&regs), 0, true)
    };
    assert_eq!(frame.frame_size(), 48);
    let (pro, epi) = frame_code(&frame);
    let want_pro = bytes(&[
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        push_r(X::R15),
        push_r(X::Rbx),
        push_r(X::R12),
        sub_ri(X::Rsp, 24),
        xor32_rr(X::R12, X::R12),
    ]);
    let want_epi = bytes(&[
        add_ri(X::Rsp, 24),
        pop_r(X::R12),
        pop_r(X::Rbx),
        pop_r(X::R15),
        pop_r(X::Rbp),
    ]);
    assert_eq!((&pro, &epi), (&want_pro, &want_epi));
    #[rustfmt::skip]
    assert_eq!(pro, [
        0x55,
        0x48, 0x89, 0xE5,
        0x41, 0x57,
        0x53,
        0x41, 0x54,
        0x48, 0x83, 0xEC, 0x18,
        0x45, 0x31, 0xE4,
    ]);
    #[rustfmt::skip]
    assert_eq!(epi, [
        0x48, 0x83, 0xC4, 0x18,
        0x41, 0x5C,
        0x5B,
        0x41, 0x5F,
        0x5D,
    ]);
}

#[test]
fn a_large_frame_takes_a_32_bit_carve() {
    let frame = FrameLayout::with_callee_saved(1 << 20, mask(&[Gpr::R13]), 0, true);
    let (pro, epi) = frame_code(&frame);
    // 1 MiB + one push rounds to 1 MiB + 16: the carve is 1 MiB + 8
    let carve = (1 << 20) + 8;
    let want_pro = bytes(&[
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        push_r(X::R13),
        sub_ri(X::Rsp, carve),
    ]);
    let want_epi = bytes(&[add_ri(X::Rsp, carve), pop_r(X::R13), pop_r(X::Rbp)]);
    assert_eq!((&pro, &epi), (&want_pro, &want_epi));
    #[rustfmt::skip]
    assert_eq!(pro, [
        0x55,
        0x48, 0x89, 0xE5,
        0x41, 0x55,
        0x48, 0x81, 0xEC, 0x08, 0x00, 0x10, 0x00,
    ]);
    #[rustfmt::skip]
    assert_eq!(epi, [
        0x48, 0x81, 0xC4, 0x08, 0x00, 0x10, 0x00,
        0x41, 0x5D,
        0x5D,
    ]);
}

/// The pushes of a prologue and the immediate of the `sub rsp` that
/// ends it (0 without one), read back from its bytes.
fn pushes_and_carve(pro: &[u8]) -> (usize, usize) {
    let (mut i, mut pushes, mut carve) = (0, 0, None);
    while i < pro.len() {
        // the sub patterns match only the bytes left, so it ends the prologue
        match pro[i..] {
            [0x50..=0x57, ..] => (pushes, i) = (pushes + 1, i + 1),
            [0x41, 0x50..=0x57, ..] => (pushes, i) = (pushes + 1, i + 2),
            // mov rbp, rsp
            [0x48, 0x89, 0xE5, ..] => i += 3,
            // sub rsp, imm8 (83 /5 ib) or imm32 (81 /5 id)
            [0x48, 0x83, 0xEC, ib] => (carve, i) = (Some(ib as i8 as i64), i + 4),
            [0x48, 0x81, 0xEC, a, b, c, d] => {
                (carve, i) = (Some(i32::from_le_bytes([a, b, c, d]) as i64), i + 7)
            }
            _ => panic!("unexpected prologue byte {:#04x} at {i}", pro[i]),
        }
    }
    let carve = carve.unwrap_or(0);
    assert!(carve >= 0);
    (pushes, carve as usize)
}

#[test]
fn every_frame_leaves_rsp_16_aligned() {
    // on entry rsp + 8 is 16-aligned
    let pool = X86_64::CALLEE_SAVED_SCRATCH;
    for n in 0..=pool.len() {
        for alloca in [0, 8, 16, 24, 40, 4096] {
            let frame = FrameLayout::with_callee_saved(alloca, mask(&pool[..n]), 0, true);
            let (pro, _) = frame_code(&frame);
            let (pushes, carve) = pushes_and_carve(&pro);
            let at = format!("{n} saves, {alloca} bytes");
            assert_eq!(pushes, 1 + n, "{at}");
            assert_eq!((8 + 8 * pushes + carve) % 16, 0, "{at}");
            assert!(carve >= frame.alloca_bytes as usize, "{at}");
        }
    }
}
