//! Calls in whole functions through the allocator: the frame a call
//! needs, values kept across it, the outgoing slots, and parameters
//! that arrive on the stack. Checked against the encoder and against
//! GNU as (`as --64`, Intel syntax) bytes written out literally.

use torajs_core::ssa::{FuncId, Inst, InstKind, Operand, Type, ValueId};
use torajs_x86::{Gpr as X, Mem, add_ri, call_rel32, mov_mi32, mov_rm, mov_rr, mov32_ri, pop_r};
use torajs_x86::{push_r, ret, sub_ri};

use super::tests::{check, code, func, ret_of};

const I: Type = Type::I64;

fn call(result: Option<u32>, args: Vec<Operand>) -> Inst {
    Inst {
        result: result.map(ValueId),
        kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(FuncId(1)), args),
        origin: None,
    }
}

#[test]
fn a_parameter_kept_across_a_call_rides_a_callee_saved_register() {
    // f(a) { g(); return a }
    let mut f = func(&[I], I, vec![ret_of(0)]);
    f.blocks[0].insts.push(call(None, Vec::new()));
    let want = [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        push_r(X::R15),
        sub_ri(X::Rsp, 8),
        mov_rr(X::R15, X::Rdi),
        call_rel32(),
        mov_rr(X::Rax, X::R15),
        add_ri(X::Rsp, 8),
        pop_r(X::R15),
        pop_r(X::Rbp),
        ret(),
    ];
    check(
        &code(&f),
        &want,
        &[
            0x55, 0x48, 0x89, 0xE5, 0x41, 0x57, 0x48, 0x83, 0xEC, 0x08, 0x49, 0x89, 0xFF, 0xE8,
            0xFC, 0xFF, 0xFF, 0xFF, 0x4C, 0x89, 0xF8, 0x48, 0x83, 0xC4, 0x08, 0x41, 0x5F, 0x5D,
            0xC3,
        ],
    );
}

#[test]
fn outgoing_arguments_sit_at_the_bottom_of_the_frame() {
    // f() { return g(1, ..., 8) }
    let mut f = func(&[], I, vec![ret_of(0)]);
    f.values
        .push(torajs_core::ssa::ValueInfo { ty: I, name: None });
    f.blocks[0]
        .insts
        .push(call(Some(0), (1..=8).map(Operand::ConstI64).collect()));
    let at = |d| Mem::base_disp(X::Rsp, d);
    let want = [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        sub_ri(X::Rsp, 16),
        mov_mi32(at(0), 7),
        mov_mi32(at(8), 8),
        mov32_ri(X::Rdi, 1),
        mov32_ri(X::Rsi, 2),
        mov32_ri(X::Rdx, 3),
        mov32_ri(X::Rcx, 4),
        mov32_ri(X::R8, 5),
        mov32_ri(X::R9, 6),
        call_rel32(),
        // no pool holds rax, so the result passes through r10
        mov_rr(X::R10, X::Rax),
        mov_rr(X::Rax, X::R10),
        add_ri(X::Rsp, 16),
        pop_r(X::Rbp),
        ret(),
    ];
    check(
        &code(&f),
        &want,
        &[
            0x55, 0x48, 0x89, 0xE5, 0x48, 0x83, 0xEC, 0x10, 0x48, 0xC7, 0x04, 0x24, 0x07, 0x00,
            0x00, 0x00, 0x48, 0xC7, 0x44, 0x24, 0x08, 0x08, 0x00, 0x00, 0x00, 0xBF, 0x01, 0x00,
            0x00, 0x00, 0xBE, 0x02, 0x00, 0x00, 0x00, 0xBA, 0x03, 0x00, 0x00, 0x00, 0xB9, 0x04,
            0x00, 0x00, 0x00, 0x41, 0xB8, 0x05, 0x00, 0x00, 0x00, 0x41, 0xB9, 0x06, 0x00, 0x00,
            0x00, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x49, 0x89, 0xC2, 0x4C, 0x89, 0xD0, 0x48, 0x83,
            0xC4, 0x10, 0x5D, 0xC3,
        ],
    );
}

#[test]
fn a_leaf_reads_a_stack_parameter_above_its_return_address() {
    // f(p0, ..., p6) { return p6 }
    let f = func(&[I; 7], I, vec![ret_of(6)]);
    let want = [
        mov_rm(X::R10, Mem::base_disp(X::Rsp, 8)),
        mov_rr(X::Rax, X::R10),
        ret(),
    ];
    check(
        &code(&f),
        &want,
        &[0x4C, 0x8B, 0x54, 0x24, 0x08, 0x4C, 0x89, 0xD0, 0xC3],
    );
}

#[test]
fn a_framed_function_reads_a_stack_parameter_above_its_frame() {
    // f(p0, ..., p6) { g(); return p6 }
    let mut f = func(&[I; 7], I, vec![ret_of(6)]);
    f.blocks[0].insts.push(call(None, Vec::new()));
    let want = [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        push_r(X::R15),
        sub_ri(X::Rsp, 8),
        mov_rm(X::R15, Mem::base_disp(X::Rsp, 32)),
        call_rel32(),
        mov_rr(X::Rax, X::R15),
        add_ri(X::Rsp, 8),
        pop_r(X::R15),
        pop_r(X::Rbp),
        ret(),
    ];
    check(
        &code(&f),
        &want,
        &[
            0x55, 0x48, 0x89, 0xE5, 0x41, 0x57, 0x48, 0x83, 0xEC, 0x08, 0x4C, 0x8B, 0x7C, 0x24,
            0x20, 0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x4C, 0x89, 0xF8, 0x48, 0x83, 0xC4, 0x08, 0x41,
            0x5F, 0x5D, 0xC3,
        ],
    );
}
