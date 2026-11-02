//! x86-64 branches and block layout, checked against bytes built with
//! the encoder and against the bytes GNU as (`as --64`, Intel syntax)
//! assembles the same text into.

use torajs_core::ssa::{BlockId, Function, Operand, Terminator, Type, ValueId};
use torajs_x86::{Cond, Gpr as X, jcc_rel8, jcc_rel32, jmp_rel8, mov_rr, ret, test_rr, ud2};

use super::X86_64;
use super::tests::{bytes, check, code, func, ret_of, v};
use crate::reg::{Gpr, Reg};

/// `f(c, a, b) { if (c) return a; return b }`: b arrives in rdx,
/// reserved scratch, and crosses no call, so it moves on entry into
/// r10, a caller-saved register no parameter arrives in: no frame.
fn choose() -> Function {
    let cond = Terminator::CondBr {
        cond: v(0),
        then_blk: BlockId(1),
        else_blk: BlockId(2),
    };
    let params = [Type::Bool, Type::I64, Type::I64];
    func(&params, Type::I64, vec![cond, ret_of(1), ret_of(2)])
}

#[test]
fn a_condition_falls_through_to_its_then_block() {
    let f = choose();
    let alloc = crate::linear_scan::allocate_linear_scan::<X86_64>(&f);
    let b = alloc.of(ValueId(2));
    assert_eq!(b, Reg::Gpr(Gpr::R10));
    assert_eq!(alloc.param_entry_moves, vec![(Reg::Gpr(Gpr::RDX), b)]);
    let got = code(&f);
    let want = [
        mov_rr(X::R10, X::Rdx),
        test_rr(X::Rdi, X::Rdi),
        jcc_rel8(Cond::E, 4),
        mov_rr(X::Rax, X::Rsi),
        ret(),
        mov_rr(X::Rax, X::R10),
        ret(),
    ];
    check(
        &got,
        &want,
        &[
            0x49, 0x89, 0xD2, 0x48, 0x85, 0xFF, 0x74, 0x04, 0x48, 0x89, 0xF0, 0xC3, 0x4C, 0x89,
            0xD0, 0xC3,
        ],
    );
}

#[test]
fn branches_skip_what_falls_through() {
    // b0: if (c) b2 else b3; b1: unreachable; b2: goto b3; b3: return a
    let f = func(
        &[Type::Bool, Type::I64],
        Type::I64,
        vec![
            Terminator::CondBr {
                cond: v(0),
                then_blk: BlockId(2),
                else_blk: BlockId(3),
            },
            Terminator::Unreachable,
            Terminator::Br(BlockId(3)),
            ret_of(1),
        ],
    );
    let got = code(&f);
    let want = bytes(&[
        test_rr(X::Rdi, X::Rdi),
        jcc_rel8(Cond::Ne, 4),
        jmp_rel8(2),
        ud2(),
        mov_rr(X::Rax, X::Rsi),
        ret(),
    ]);
    assert_eq!(got, want);
    #[rustfmt::skip]
    assert_eq!(got, [
        0x48, 0x85, 0xFF,
        0x75, 0x04,
        0xEB, 0x02,
        0x0F, 0x0B,
        0x48, 0x89, 0xF0,
        0xC3,
    ]);
}

#[test]
fn a_constant_condition_is_a_plain_jump() {
    let f = func(
        &[Type::I64],
        Type::I64,
        vec![
            Terminator::CondBr {
                cond: Operand::ConstBool(false),
                then_blk: BlockId(1),
                else_blk: BlockId(2),
            },
            Terminator::Unreachable,
            ret_of(0),
        ],
    );
    let got = code(&f);
    assert_eq!(
        got,
        bytes(&[jmp_rel8(2), ud2(), mov_rr(X::Rax, X::Rdi), ret()])
    );
    assert_eq!(got, [0xEB, 0x02, 0x0F, 0x0B, 0x48, 0x89, 0xF8, 0xC3]);
}

/// `f(c, a)`: the entry branches on `c` past `n` blocks that each
/// return `a` (four bytes apiece) to one more that does.
fn far(n: u32) -> Function {
    let mut terms = vec![Terminator::CondBr {
        cond: v(0),
        then_blk: BlockId(1),
        else_blk: BlockId(n + 1),
    }];
    terms.extend((0..=n).map(|_| ret_of(1)));
    func(&[Type::Bool, Type::I64], Type::I64, terms)
}

#[test]
fn a_branch_in_reach_stays_short() {
    // 31 blocks of 4 bytes: 124, the farthest rel8 reach a multiple of 4
    let got = code(&far(31));
    let mut want = bytes(&[test_rr(X::Rdi, X::Rdi), jcc_rel8(Cond::E, 124)]);
    let tail = bytes(&[mov_rr(X::Rax, X::Rsi), ret()]);
    (0..32).for_each(|_| want.extend(&tail));
    assert_eq!(got, want);
    assert_eq!(got[3..5], [0x74, 0x7C]);
}

#[test]
fn a_branch_out_of_reach_takes_the_long_form() {
    let got = code(&far(32));
    let mut want = bytes(&[test_rr(X::Rdi, X::Rdi)]);
    let mut je = bytes(&[jcc_rel32(Cond::E)]);
    je[2..].copy_from_slice(&128i32.to_le_bytes());
    want.extend(je);
    let tail = bytes(&[mov_rr(X::Rax, X::Rsi), ret()]);
    (0..33).for_each(|_| want.extend(&tail));
    assert_eq!(got, want);
    assert_eq!(got[3..9], [0x0F, 0x84, 0x80, 0x00, 0x00, 0x00]);
}
