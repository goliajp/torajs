//! x86-64 parameter entry moves, checked against bytes built with the
//! encoder and against the bytes GNU as (`as --64`, Intel syntax)
//! assembles the same text into.

use torajs_x86::{Gpr as X, mov_rr, movapd_xx};

use super::Unsupported;
use super::body::emit_entry_moves;
use super::tests::bytes;
use crate::reg::{Fpr, Gpr, Reg};

#[test]
fn an_entry_move_waits_for_the_read_of_its_destination() {
    let (rdx, rsi, rbx) = (Gpr::RDX, Gpr::RSI, Gpr::RBX);
    let moves = [
        (Reg::Gpr(rdx), Reg::Gpr(rsi)),
        (Reg::Gpr(rsi), Reg::Gpr(rbx)),
        (Reg::Fpr(Fpr::XMM1), Reg::Fpr(Fpr::XMM8)),
    ];
    let mut got = Vec::new();
    emit_entry_moves(&mut got, &moves).expect("registers only");
    use torajs_x86::Xmm;
    let want = bytes(&[
        mov_rr(X::Rbx, X::Rsi),
        mov_rr(X::Rsi, X::Rdx),
        movapd_xx(Xmm::Xmm8, Xmm::Xmm1),
    ]);
    assert_eq!(got, want);
    #[rustfmt::skip]
    assert_eq!(got, [
        0x48, 0x89, 0xF3,
        0x48, 0x89, 0xD6,
        0x66, 0x44, 0x0F, 0x28, 0xC1,
    ]);
    let spill = [(Reg::Gpr(rdx), Reg::SpillGpr(8))];
    let err = emit_entry_moves(&mut Vec::new(), &spill);
    assert_eq!(err, Err(Unsupported::ParamEntry));
}
