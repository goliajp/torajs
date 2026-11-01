//! x86-64 output, checked two ways: against bytes built with the
//! encoder, and against the bytes GNU as (`as --64`, Intel syntax)
//! assembles the same text into, written out literally.

use torajs_core::ssa::{
    BinOp, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
};
use torajs_x86::{
    Cond, Gpr as X, add_ri, jcc_rel8, jcc_rel32, jmp_rel8, mov_rr, movapd_xx, pop_r, push_r, ret,
    sub_ri, test_rr, ud2,
};

use super::body::emit_entry_moves;
use super::{Unsupported, X86_64};
use crate::reg::{Fpr, Gpr, Reg};

pub(super) fn bytes(insns: &[torajs_x86::Insn]) -> Vec<u8> {
    insns
        .iter()
        .flat_map(|i| i.as_bytes().iter().copied())
        .collect()
}

/// A function of `params` (values 0..) whose blocks, numbered from 0,
/// hold no instruction.
fn func(params: &[Type], ret: Type, terms: Vec<Terminator>) -> Function {
    Function {
        name: "f".into(),
        params: (0..params.len() as u32).map(ValueId).collect(),
        ret,
        values: (params.iter())
            .map(|&ty| ValueInfo { ty, name: None })
            .collect(),
        blocks: (terms.into_iter().enumerate())
            .map(|(i, term)| Block {
                id: BlockId(i as u32),
                insts: Vec::new(),
                term,
            })
            .collect(),
        current_origin: None,
    }
}

fn v(id: u32) -> Operand {
    Operand::Value(ValueId(id))
}

fn ret_of(id: u32) -> Terminator {
    Terminator::Ret(Some(v(id)))
}

fn code(f: &Function) -> Vec<u8> {
    X86_64::compile_function(f).expect("covered").bytes
}

#[test]
fn an_empty_function_is_a_bare_ret() {
    let f = func(&[], Type::Void, vec![Terminator::Ret(None)]);
    let got = code(&f);
    assert_eq!(got, bytes(&[ret()]));
    assert_eq!(got, [0xC3]);
}

#[test]
fn a_param_returns_through_rax() {
    // f(a, b) { return b }
    let f = func(&[Type::I64, Type::I64], Type::I64, vec![ret_of(1)]);
    let got = code(&f);
    assert_eq!(got, bytes(&[mov_rr(X::Rax, X::Rsi), ret()]));
    assert_eq!(got, [0x48, 0x89, 0xF0, 0xC3]);
}

#[test]
fn an_f64_param_returns_through_xmm0() {
    // f(x, y: f64) { return y }
    let f = func(&[Type::F64, Type::F64], Type::F64, vec![ret_of(1)]);
    let got = code(&f);
    use torajs_x86::Xmm;
    assert_eq!(got, bytes(&[movapd_xx(Xmm::Xmm0, Xmm::Xmm1), ret()]));
    assert_eq!(got, [0x66, 0x0F, 0x28, 0xC1, 0xC3]);
}

/// `f(c, a, b) { if (c) return a; return b }`: b arrives in rdx,
/// reserved scratch, and moves out on entry, into a callee-saved
/// register today, so both returns restore it.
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
    assert_eq!(alloc.param_entry_moves, vec![(Reg::Gpr(Gpr::RDX), b)]);
    assert_eq!(b, Reg::Gpr(Gpr::R15));
    let got = code(&f);
    let exit = [add_ri(X::Rsp, 8), pop_r(X::R15), pop_r(X::Rbp), ret()];
    let mut want = bytes(&[
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        push_r(X::R15),
        sub_ri(X::Rsp, 8),
        mov_rr(X::R15, X::Rdx),
        test_rr(X::Rdi, X::Rdi),
        jcc_rel8(Cond::E, 11),
        mov_rr(X::Rax, X::Rsi),
    ]);
    want.extend(bytes(&exit));
    want.extend(bytes(&[mov_rr(X::Rax, X::R15)]));
    want.extend(bytes(&exit));
    assert_eq!(got, want);
    #[rustfmt::skip]
    assert_eq!(got, [
        0x55,
        0x48, 0x89, 0xE5,
        0x41, 0x57,
        0x48, 0x83, 0xEC, 0x08,
        0x49, 0x89, 0xD7,
        0x48, 0x85, 0xFF,
        0x74, 0x0B,
        0x48, 0x89, 0xF0,
        0x48, 0x83, 0xC4, 0x08,
        0x41, 0x5F,
        0x5D,
        0xC3,
        0x4C, 0x89, 0xF8,
        0x48, 0x83, 0xC4, 0x08,
        0x41, 0x5F,
        0x5D,
        0xC3,
    ]);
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

#[test]
fn an_instruction_is_reported_where_it_sits() {
    let mut f = func(&[Type::I64], Type::I64, vec![ret_of(0), ret_of(1)]);
    f.values.push(ValueInfo {
        ty: Type::I64,
        name: None,
    });
    f.blocks[0].term = Terminator::Br(BlockId(1));
    f.blocks[1].insts.push(Inst {
        result: Some(ValueId(1)),
        kind: InstKind::BinOp(BinOp::Add, v(0), v(0)),
        origin: None,
    });
    let err = X86_64::compile_function(&f).map(|c| c.bytes);
    let (block, index) = (BlockId(1), 0);
    assert_eq!(err, Err(Unsupported::Inst { block, index }));
}

#[test]
fn a_constant_return_is_reported() {
    let f = func(
        &[],
        Type::I64,
        vec![Terminator::Ret(Some(Operand::ConstI64(7)))],
    );
    let err = X86_64::compile_function(&f).map(|c| c.bytes);
    let block = BlockId(0);
    assert_eq!(err, Err(Unsupported::TermOperand { block }));
}

#[test]
fn a_throw_signalling_or_reading_function_is_reported() {
    use crate::compile::throw_reg::Role;
    use crate::compile::{ModuleFacts, compile_with_role};
    let f = func(&[], Type::Void, vec![Terminator::Ret(None)]);
    let facts = ModuleFacts::default();
    let signals = Role {
        signals: true,
        ..Role::default()
    };
    let reads = Role {
        reads: true,
        ..Role::default()
    };
    for role in [signals, reads] {
        let alloc = crate::linear_scan::allocate_linear_scan_with::<X86_64>(&f, Default::default());
        let got = compile_with_role::<X86_64>(&f, alloc, &facts, (role, Default::default()));
        assert_eq!(got.map(|(c, _)| c.bytes), Err(Unsupported::ThrowRole));
    }
}
