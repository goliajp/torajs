//! Sibling calls in whole functions through the allocator: the
//! arguments, the epilogue and the `jmp`, checked against the encoder
//! and against bytes LLVM MC (`llvm-mc -triple=x86_64`, Intel syntax)
//! assembles, written out literally; the `xchg`, which LLVM encodes
//! with its operands the other way round, is the form its
//! disassembler reads back as `xchg rsi, rdi`. A `jmp rel32`'s field
//! holds -4.

use torajs_core::ssa::{FuncId, Function, InstKind, Operand, SigId, Terminator, Type};
use torajs_x86::{
    Gpr as X, call_rel32, jmp_r, jmp_rel32, mov_mi32, mov_rr, pop_r, push_r, xchg_rr,
};

use super::X86_64;
use super::call_tests::{call_site, len};
use super::operand::slot;
use super::tests::check;
use crate::CompiledFunction;
use crate::compile::{ModuleFacts, compile_with_role};
use crate::reloc::CallTarget;

const I: Type = Type::I64;
const BODY: FuncId = FuncId(0);
const DECL: FuncId = FuncId(1);
const SEVEN: FuncId = FuncId(2);
const EIGHT: FuncId = FuncId(3);

/// `BODY(i64, i64) -> i64`, `SEVEN(i64 x 7) -> i64` and
/// `EIGHT(i64 x 8) -> i64` have bodies, `DECL() -> void` has none;
/// signature 0 returns i64.
fn facts() -> ModuleFacts {
    ModuleFacts {
        fn_sigs: [vec![I, I], Vec::new(), vec![I; 7], vec![I; 8]]
            .into_iter()
            .collect(),
        fn_rets: vec![Some(I), None, Some(I), Some(I)],
        sig_rets: vec![I],
        ..ModuleFacts::default()
    }
}

fn compile(f: &Function) -> CompiledFunction {
    compile_reusing(f, 0)
}

/// [`compile`] for a function that may overwrite `in_slots` incoming
/// stack slots.
fn compile_reusing(f: &Function, in_slots: u32) -> CompiledFunction {
    let facts = facts();
    let alloc = crate::linear_scan::allocate_linear_scan_with::<X86_64>(f, facts.inline);
    let roles = (Default::default(), Default::default(), (in_slots, 0));
    (compile_with_role::<X86_64>(f, alloc, &facts, roles).expect("covered")).0
}

fn ends_in_a_jmp_to(c: &CompiledFunction, callee: FuncId) {
    assert!(
        c.bytes.ends_with(&[0xE9, 0xFC, 0xFF, 0xFF, 0xFF]),
        "{:02x?}",
        c.bytes
    );
    let site = call_site(c.bytes.len() as u32 - 4, CallTarget::Func(callee));
    assert_eq!(format!("{:?}", c.relocs), format!("{:?}", [site]));
}

/// `f(params) -> i64 { return call(...) }`, the call built by `call`
/// from the parameters, after a call to `DECL` when `first`.
fn tail(params: &[Type], first: bool, call: fn(&[Operand]) -> InstKind) -> Function {
    let mut f = Function::new("f", I);
    let ps: Vec<Operand> = (params.iter().enumerate())
        .map(|(i, &ty)| Operand::Value(f.add_param(ty, &format!("p{i}"))))
        .collect();
    let b = f.add_block();
    if first {
        f.append_void(
            b,
            InstKind::Call(torajs_core::ssa::CallTarget::post_settle(DECL), Vec::new()),
        );
    }
    let r = f.append_inst(b, call(&ps), I, None);
    f.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
    f
}

#[test]
fn a_direct_sibling_call_swaps_its_arguments_and_jumps() {
    // f(a, b) { return g(b, a) }
    let f = tail(&[I, I], false, |p| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(BODY),
            vec![p[1], p[0]],
        )
    });
    let c = compile(&f);
    let head = [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        xchg_rr(X::Rdi, X::Rsi),
        pop_r(X::Rbp),
    ];
    let mut want = head.to_vec();
    want.push(jmp_rel32());
    check(
        &c.bytes,
        &want,
        &[
            0x55, 0x48, 0x89, 0xE5, 0x48, 0x87, 0xF7, 0x5D, 0xE9, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
    let site = call_site(len(&head) + 1, CallTarget::Func(BODY));
    assert_eq!(format!("{:?}", c.relocs), format!("{:?}", [site]));
}

#[test]
fn a_fn_pointer_in_an_argument_register_is_parked_in_r11() {
    // f(p, a) { return (*p)(a) }
    let f = tail(&[Type::Ptr, I], false, |p| {
        InstKind::CallIndirect(
            torajs_core::ssa::IndirectTag::post_settle(),
            SigId(0),
            p[0],
            vec![p[1]],
        )
    });
    let c = compile(&f);
    let want = [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        mov_rr(X::R11, X::Rdi),
        mov_rr(X::Rdi, X::Rsi),
        pop_r(X::Rbp),
        jmp_r(X::R11),
    ];
    check(
        &c.bytes,
        &want,
        &[
            0x55, 0x48, 0x89, 0xE5, 0x49, 0x89, 0xFB, 0x48, 0x89, 0xF7, 0x5D, 0x41, 0xFF, 0xE3,
        ],
    );
    assert!(c.relocs.is_empty());
}

#[test]
fn an_argument_in_a_callee_saved_register_is_read_before_the_epilogue() {
    // f(a, b) { h(); return g(a, b) }
    let f = tail(&[I, I], true, |p| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(BODY),
            vec![p[0], p[1]],
        )
    });
    let c = compile(&f);
    let head = [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        push_r(X::R15),
        push_r(X::R13),
        mov_rr(X::R15, X::Rdi),
        mov_rr(X::R13, X::Rsi),
        call_rel32(),
        mov_rr(X::Rdi, X::R15),
        mov_rr(X::Rsi, X::R13),
        pop_r(X::R13),
        pop_r(X::R15),
        pop_r(X::Rbp),
    ];
    let mut want = head.to_vec();
    want.push(jmp_rel32());
    check(
        &c.bytes,
        &want,
        &[
            0x55, 0x48, 0x89, 0xE5, 0x41, 0x57, 0x41, 0x55, 0x49, 0x89, 0xFF, 0x49, 0x89, 0xF5,
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF, 0x4C, 0x89, 0xFF, 0x4C, 0x89, 0xEE, 0x41, 0x5D, 0x41,
            0x5F, 0x5D, 0xE9, 0xFC, 0xFF, 0xFF, 0xFF,
        ],
    );
    let call = call_site(len(&head[..6]) + 1, CallTarget::Func(DECL));
    let jmp = call_site(len(&head) + 1, CallTarget::Func(BODY));
    assert_eq!(format!("{:?}", c.relocs), format!("{:?}", [call, jmp]));
}

#[test]
fn a_seventh_integer_argument_on_the_stack_keeps_the_call() {
    // f() { return g(1, ..., 7) }: AArch64 passes all seven in
    // registers, System V the seventh on the stack, in the frame the
    // epilogue would release; arm64 keeps the call for a stack
    // argument too
    let f = tail(&[], false, |_| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(SEVEN),
            (1..=7).map(Operand::ConstI64).collect(),
        )
    });
    let c = compile(&f);
    let site = c.relocs[0].byte_offset as usize;
    assert_eq!(c.bytes[site - 1], 0xE8, "a call rel32");
    assert_eq!(c.bytes.last(), Some(&0xC3), "then a ret");
}

#[test]
fn a_callee_without_a_body_keeps_the_call() {
    // f() { return DECL() } with DECL declared: a call site opened or
    // rewritten downstream
    let f = tail(&[], false, |_| {
        InstKind::Call(torajs_core::ssa::CallTarget::post_settle(DECL), Vec::new())
    });
    let c = compile(&f);
    assert_eq!(c.bytes[c.relocs[0].byte_offset as usize - 1], 0xE8);
    assert_eq!(c.bytes.last(), Some(&0xC3));
}

#[test]
fn a_stack_parameter_of_its_own_still_leaves_by_jmp() {
    // f(p0, ..., p6) { return g(p6, p0) }: p6 is copied out of the
    // caller's frame at entry, and that slot is the caller's to release
    let f = tail(&[I; 7], false, |p| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(BODY),
            vec![p[6], p[0]],
        )
    });
    ends_in_a_jmp_to(&compile(&f), BODY);
}

#[test]
fn a_stack_argument_goes_to_an_incoming_slot_the_function_may_overwrite() {
    // f(p0, ..., p6) { return g(1, ..., 7) } whose callers all fill
    // its one stack slot: 7 is stored there, past the frame (the
    // 16-byte outgoing area a call would use), the saved rbp and the
    // return address, and the call becomes a jmp
    let f = tail(&[I; 7], false, |_| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(SEVEN),
            (1..=7).map(Operand::ConstI64).collect(),
        )
    });
    let c = compile_reusing(&f, 1);
    let store = mov_mi32(slot(32), 7);
    assert!(
        (c.bytes.windows(store.as_bytes().len())).any(|w| w == store.as_bytes()),
        "{:02x?}",
        c.bytes
    );
    // mov qword ptr [rsp + 32], 7
    assert_eq!(
        store.as_bytes(),
        [0x48, 0xC7, 0x44, 0x24, 0x20, 0x07, 0x00, 0x00, 0x00]
    );
    ends_in_a_jmp_to(&c, SEVEN);
}

#[test]
fn more_stack_arguments_than_reusable_slots_keep_the_call() {
    // a callee taking two stack arguments from a function that may
    // overwrite one slot, and one taking one from a function no caller
    // is known to fill a slot for
    let f = tail(&[I; 7], false, |_| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(EIGHT),
            (1..=8).map(Operand::ConstI64).collect(),
        )
    });
    let g = tail(&[I; 7], false, |_| {
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(SEVEN),
            (1..=7).map(Operand::ConstI64).collect(),
        )
    });
    for c in [compile_reusing(&f, 1), compile_reusing(&g, 0)] {
        let site = c.relocs[0].byte_offset as usize;
        assert_eq!(c.bytes[site - 1], 0xE8, "a call rel32");
        assert_eq!(c.bytes.last(), Some(&0xC3), "then a ret");
    }
}
