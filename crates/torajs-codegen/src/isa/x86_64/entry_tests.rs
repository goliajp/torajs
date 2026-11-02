//! x86-64 parameter entry moves, checked against bytes built with the
//! encoder and against the bytes GNU as (`as --64`, Intel syntax)
//! assembles the same text into.

use torajs_core::ssa::{BinOp, Function, InstKind, Operand, Terminator, Type, ValueId};
use torajs_x86::{Gpr as X, mov_rr, movapd_xx, ret};

use super::X86_64;
use super::body::emit_entry_moves;
use super::tests::{bytes, check, code, func, ret_of};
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
}

#[test]
fn an_entry_move_into_a_spill_slot_is_a_store() {
    let moves = [
        (Reg::Gpr(Gpr::RDX), Reg::SpillGpr(8)),
        (Reg::Fpr(Fpr::XMM2), Reg::SpillFpr(16)),
    ];
    let mut got = Vec::new();
    emit_entry_moves(&mut got, &moves).expect("registers and slots");
    use torajs_x86::{Mem, Xmm, mov_mr, movsd_mx};
    let want = [
        mov_mr(Mem::base_disp(X::Rsp, 8), X::Rdx),
        movsd_mx(Mem::base_disp(X::Rsp, 16), Xmm::Xmm2),
    ];
    check(
        &got,
        &want,
        &[
            0x48, 0x89, 0x54, 0x24, 0x08, 0xF2, 0x0F, 0x11, 0x54, 0x24, 0x10,
        ],
    );
}

/// `f(a, b, c, d, e, g)` reads all six: c, in rdx, moves to r10, the
/// one caller-saved register no parameter arrives in; d, in rcx, finds
/// none left and takes a callee-saved one.
#[test]
fn a_reserved_param_without_a_free_caller_saved_register_takes_a_callee_saved_one() {
    let alloc = reads(&[0, 1, 2, 3, 4, 5]);
    assert_eq!(alloc.of(ValueId(2)), Reg::Gpr(Gpr::R10));
    assert_eq!(alloc.of(ValueId(3)), Reg::Gpr(Gpr::R15));
    for (p, g) in [(0, Gpr::RDI), (1, Gpr::RSI), (4, Gpr::R8), (5, Gpr::R9)] {
        assert_eq!(alloc.of(ValueId(p)), Reg::Gpr(g));
    }
}

/// `f(a, b, c) { return a }`: c arrives in rdx and nothing reads it,
/// so it neither moves nor takes a register.
#[test]
fn an_unread_reserved_param_stays_where_it_arrives() {
    let f = func(
        &[Type::I64, Type::I64, Type::I64],
        Type::I64,
        vec![ret_of(0)],
    );
    let alloc = crate::linear_scan::allocate_linear_scan::<X86_64>(&f);
    assert!(alloc.param_entry_moves.is_empty());
    assert_eq!(code(&f), bytes(&[mov_rr(X::Rax, X::Rdi), ret()]));
}

/// `f(a, b, c, d, e, g)` reads all but g, which arrives in r9: g takes
/// no register, so d, in rcx, moves into r9 after c takes r10.
#[test]
fn an_unread_param_leaves_its_arrival_register_to_a_reserved_one() {
    let got = reads(&[0, 1, 2, 3, 4]);
    assert_eq!(got.of(ValueId(2)), Reg::Gpr(Gpr::R10));
    assert_eq!(got.of(ValueId(3)), Reg::Gpr(Gpr::R9));
    let (rdx, rcx) = (Reg::Gpr(Gpr::RDX), Reg::Gpr(Gpr::RCX));
    let moves = [(rdx, Reg::Gpr(Gpr::R10)), (rcx, Reg::Gpr(Gpr::R9))];
    assert_eq!(got.param_entry_moves, moves);
}

/// `f(a, b, c, d, e, g)` reads c, d, e and g but not a or b: d finds
/// r10 taken and r8 / r9 still to be read, and moves into rsi, b's
/// arrival register, instead of a callee-saved one.
#[test]
fn a_reserved_param_moves_into_the_arrival_register_of_an_unread_one() {
    let got = reads(&[2, 3, 4, 5]);
    assert_eq!(got.of(ValueId(2)), Reg::Gpr(Gpr::R10));
    assert_eq!(got.of(ValueId(3)), Reg::Gpr(Gpr::RSI));
    assert_eq!(got.used_callee_gpr_mask, 0);
}

/// The assignment of `f(p0, .., p5)`, six i64 params, that returns the
/// sum of the params `read`.
fn reads(read: &[usize]) -> crate::regalloc::Assignment {
    let mut f = Function::new("f", Type::I64);
    let entry = f.add_block();
    let ps: Vec<ValueId> = (0..6)
        .map(|i| f.add_param(Type::I64, &format!("p{i}")))
        .collect();
    let mut acc = ps[read[0]];
    for &p in &read[1..] {
        let kind = InstKind::BinOp(BinOp::Add, Operand::Value(acc), Operand::Value(ps[p]));
        acc = f.append_inst(entry, kind, Type::I64, None);
    }
    f.set_term(entry, Terminator::Ret(Some(Operand::Value(acc))));
    crate::linear_scan::allocate_linear_scan::<X86_64>(&f)
}
