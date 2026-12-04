//! Microsoft x64 code, in whole functions through the allocator,
//! against bytes LLVM MC (`llvm-mc --triple=x86_64-pc-windows-msvc`,
//! Intel syntax) assembles the text in each comment into, written out
//! literally. A direct call's rel32 field holds -4.

use torajs_core::ssa::{BinOp, FuncId, Function, InstKind, Operand, Terminator, Type};

use super::X86_64Win64 as W;
use crate::CompiledFunction;
use crate::compile::{ModuleFacts, compile_with_role};
use crate::isa::Isa;
use crate::linear_scan_lanes::{ArgLane, classify_lanes};
use crate::reg::{Fpr, Gpr, Reg};

const I: Type = Type::I64;
const F: Type = Type::F64;
/// `G(i64, f64, i64, f64, i64, f64) -> f64`, releasing nothing.
const G: FuncId = FuncId(0);
/// `H(f64) -> f64`.
const H: FuncId = FuncId(1);
/// `P(i64 x 6) -> i64`, releasing its two stack slots.
const P: FuncId = FuncId(2);
/// `V() -> void`.
const V: FuncId = FuncId(3);

const MIXED: [Type; 6] = [I, F, I, F, I, F];

fn facts() -> ModuleFacts {
    ModuleFacts {
        fn_sigs: [MIXED.to_vec(), vec![F], vec![I; 6], Vec::new()]
            .into_iter()
            .collect(),
        fn_rets: vec![Some(F), Some(F), Some(I), None],
        pops: vec![0, 0, 2, 0],
        ..ModuleFacts::default()
    }
}

/// `f` compiled releasing `pops` stack slots of its own.
fn compile(f: &Function, pops: u32) -> CompiledFunction {
    let facts = facts();
    let alloc = crate::linear_scan::allocate_linear_scan_with::<W>(f, facts.inline);
    let roles = (Default::default(), Default::default(), (0, pops));
    (compile_with_role::<W>(f, alloc, &facts, roles).expect("covered")).0
}

/// `f(params) -> ret`, its block built by `body` from the parameters.
fn func(
    params: &[Type],
    ret: Type,
    body: impl FnOnce(&mut Function, &[Operand]) -> Operand,
) -> Function {
    let mut f = Function::new("f", ret);
    let ps: Vec<Operand> = (params.iter().enumerate())
        .map(|(i, &ty)| Operand::Value(f.add_param(ty, &format!("p{i}"))))
        .collect();
    let b = f.add_block();
    let r = body(&mut f, &ps);
    f.set_term(b, Terminator::Ret(Some(r)));
    f
}

fn inst(f: &mut Function, kind: InstKind, ty: Type) -> Operand {
    Operand::Value(f.append_inst(f.blocks[0].id, kind, ty, None))
}

fn call(f: &mut Function, g: FuncId, args: Vec<Operand>, ty: Type) -> Operand {
    inst(
        f,
        InstKind::Call(torajs_core::ssa::CallTarget::post_settle(g), args),
        ty,
    )
}

fn call_v(f: &mut Function) {
    f.append_void(
        f.blocks[0].id,
        InstKind::Call(torajs_core::ssa::CallTarget::post_settle(V), Vec::new()),
    );
}

fn unhex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn same(got: &[u8], want: &str) {
    assert_eq!(got, unhex(want), "{got:02x?}");
}

#[test]
fn arguments_take_their_register_by_position_and_then_the_stack() {
    let lanes = classify_lanes::<W>(MIXED.iter().map(|&t| t == F));
    let (g, x) = (|r| ArgLane::Reg(Reg::Gpr(r)), |r| ArgLane::Reg(Reg::Fpr(r)));
    let want = [
        g(Gpr::RCX),
        x(Fpr::XMM1),
        g(Gpr::R8),
        x(Fpr::XMM3),
        ArgLane::Stack(0),
        ArgLane::Stack(1),
    ];
    assert_eq!(lanes, want);
}

#[test]
fn the_pools_keep_to_what_the_convention_preserves() {
    // rbx, rbp, rdi, rsi, rsp, r12-r15 and xmm6-xmm15 are nonvolatile;
    // rbp is the frame pointer and rsp the stack pointer, in no pool
    let nonvolatile: u64 = [3, 5, 6, 7, 4, 12, 13, 14, 15]
        .iter()
        .fold(0, |m, n| m | 1 << n);
    let fp_nonvolatile: u64 = (6..16).fold(0, |m, n| m | 1 << (32 + n));
    assert_eq!(W::CALLEE_GPR_MASK, nonvolatile & !(1 << 5 | 1 << 4));
    assert_eq!(W::CALLEE_FPR_MASK, fp_nonvolatile);
    let reserved = super::super::gpr_mask(W::RESERVED_OP_SCRATCH);
    assert_eq!((W::CALLER_GPR_MASK | reserved) & nonvolatile, 0);
    let fp_reserved = super::super::fpr_mask(W::FP_RESERVED_OP_SCRATCH);
    assert_eq!((W::CALLER_FPR_MASK | fp_reserved) & fp_nonvolatile, 0);
    assert_eq!(W::FP_SAVE_BYTES, 16);
}

#[test]
fn each_parameter_arrives_where_the_caller_put_it() {
    // f(p0: i64, p1: f64, p2: i64, p3: f64, p4: i64, p5: f64) { return
    // pk }; the stack ones sit past the return address and the home
    // area, at [rsp + 40] and [rsp + 48], and are loaded on entry
    let want = [
        // mov r10, rcx; mov r9, [rsp + 40]; movsd xmm2, [rsp + 48];
        // mov rax, r10; ret
        "4989ca 4c8b4c2428 f20f10542430 4c89d0 c3",
        // mov r10, [rsp + 40]; movsd xmm2, [rsp + 48];
        // movapd xmm0, xmm1; ret
        "4c8b542428 f20f10542430 660f28c1 c3",
        // mov r10, [rsp + 40]; movsd xmm2, [rsp + 48]; mov rax, r8; ret
        "4c8b542428 f20f10542430 4c89c0 c3",
        // movapd xmm2, xmm3 (xmm3 is the right operand scratch);
        // mov r10, [rsp + 40]; movsd xmm1, [rsp + 48];
        // movapd xmm0, xmm2; ret
        "660f28d3 4c8b542428 f20f104c2430 660f28c2 c3",
        // mov r10, [rsp + 40]; movsd xmm2, [rsp + 48]; mov rax, r10; ret
        "4c8b542428 f20f10542430 4c89d0 c3",
        // mov r10, [rsp + 40]; movsd xmm2, [rsp + 48];
        // movapd xmm0, xmm2; ret
        "4c8b542428 f20f10542430 660f28c2 c3",
    ];
    for (k, want) in want.iter().enumerate() {
        let c = compile(&func(&MIXED, MIXED[k], |_, p| p[k]), 0);
        same(&c.bytes, want);
    }
}

#[test]
fn a_c_call_reserves_the_home_area() {
    // f(x, y: f64) { return x % y }: fmod(x, y) with x, y already in
    // xmm0, xmm1. push rbp; mov rbp, rsp; sub rsp, 32; call fmod;
    // movapd xmm2, xmm0; movapd xmm0, xmm2; add rsp, 32; pop rbp; ret
    let c = compile(
        &func(&[F, F], F, |f, p| {
            inst(f, InstKind::BinOp(BinOp::FRem, p[0], p[1]), F)
        }),
        0,
    );
    same(
        &c.bytes,
        "55 4889e5 4883ec20 e8fcffffff 660f28d0 660f28c2 4883c420 5d c3",
    );
}

#[test]
fn stack_arguments_go_above_the_home_area_and_a_call_crossing_double_into_xmm6() {
    // f() { r = G(1, 2.0, 3, 4.0, 5, 6.0); V(); return r }
    let c = compile(
        &func(&[], F, |f, _| {
            let args = vec![
                Operand::ConstI64(1),
                Operand::ConstF64(2.0),
                Operand::ConstI64(3),
                Operand::ConstF64(4.0),
                Operand::ConstI64(5),
                Operand::ConstF64(6.0),
            ];
            let r = call(f, G, args, F);
            call_v(f);
            r
        }),
        0,
    );
    // home 32 + two slots + 32 of scratch (a direct call passing stack
    // arguments) = 80, xmm6's slot above: push rbp; mov rbp, rsp;
    // sub rsp, 96; movaps [rsp + 80], xmm6; mov qword ptr [rsp + 32],
    // 5; movabs rax, 6.0; movq xmm4, rax; movsd [rsp + 40], xmm4;
    // mov ecx, 1; movabs rax, 2.0; movq xmm1, rax; mov r8d, 3;
    // movabs rax, 4.0; movq xmm3, rax; call G; movapd xmm6, xmm0;
    // call V; movapd xmm0, xmm6; movaps xmm6, [rsp + 80];
    // add rsp, 96; pop rbp; ret
    same(&c.bytes, CALL_G);
}

const CALL_G: &str = "\
    554889e54883ec600f2974245048c74424200500000048b8000000000000184066480f6ee0f20f11 \
    642428b90100000048b8000000000000004066480f6ec841b80300000048b8000000000000104066 \
    480f6ed8e8fcffffff660f28f0e8fcffffff660f28c60f287424504883c4605dc3";

#[test]
fn call_crossing_values_take_rsi_and_xmm6_xmm7_saved_whole() {
    // f(x: f64, n: i64) { t = H(x); V(); return (t + x) * n }: n
    // arrives in rdx, the second position
    let c = compile(
        &func(&[F, I], F, |f, p| {
            let t = call(f, H, vec![p[0]], F);
            call_v(f);
            let y = inst(f, InstKind::SiToFp(p[1]), F);
            let s = inst(f, InstKind::BinOp(BinOp::FAdd, t, p[0]), F);
            inst(f, InstKind::BinOp(BinOp::FMul, s, y), F)
        }),
        0,
    );
    // push rbp; mov rbp, rsp; push rsi; sub rsp, 72;
    // movaps [rsp + 32], xmm6; movaps [rsp + 48], xmm7;
    // movapd xmm6, xmm0; mov rsi, rdx; movapd xmm0, xmm6; call H;
    // movapd xmm7, xmm0; call V; xorpd xmm2, xmm2; cvtsi2sd xmm2, rsi;
    // movapd xmm1, xmm7; addsd xmm1, xmm6; movapd xmm0, xmm1;
    // mulsd xmm0, xmm2; movaps xmm6, [rsp + 32]; movaps xmm7,
    // [rsp + 48]; add rsp, 72; pop rsi; pop rbp; ret
    same(&c.bytes, SAVES);
}

const SAVES: &str = "\
    554889e5564883ec480f297424200f297c2430660f28f04889d6660f28c6e8fcffffff660f28f8e8 \
    fcffffff660f57d2f2480f2ad6660f28cff20f58ce660f28c1f20f59c20f287424200f287c243048 \
    83c4485e5dc3";

/// The C entry of a function releasing two stack slots: push rbp;
/// mov rbp, rsp; sub rsp, 80 (home 32 + 16, and 32 of scratch);
/// mov rax, [rbp + 48]; mov [rsp + 32], rax; mov rax, [rbp + 56];
/// mov [rsp + 40], rax; call body; lea rsp, [rbp]; pop rbp; ret.
const C_ENTRY_2: &str = "55 4889e5 4883ec50 488b4530 4889442420 488b4538 4889442428 e806000000 \
                         488d6500 5d c3";

#[test]
fn a_releasing_function_frees_its_home_area_with_its_stack_slots() {
    // f(p0, ..., p5) { return p5 }, releasing its two slots:
    // mov r10, [rsp + 40]; mov r9, [rsp + 48]; mov rax, r9; ret 48
    let c = compile(&func(&[I; 6], I, |_, p| p[5]), 2);
    assert_eq!(super::pop::c_entry::<W>(2).0, unhex(C_ENTRY_2));
    let body = "4c8b542428 4c8b4c2430 4c89c8 c23000";
    same(&c.bytes, &format!("{C_ENTRY_2}{body}"));
    // 8186 slots, the most whose area with the home area `ret imm16` frees
    for n in [1, 2, 3, 13, 14, 15, 100, 8186] {
        assert_eq!(
            super::pop::c_entry_len::<W>(n),
            super::pop::c_entry::<W>(n).0.len()
        );
    }
}

#[test]
fn a_direct_call_to_a_releasing_function_keeps_scratch_above_its_area() {
    // f() { r = P(1, ..., 6); V(); return r }: push rbp; mov rbp, rsp;
    // push rsi; sub rsp, 88; mov qword ptr [rsp + 32], 5;
    // mov qword ptr [rsp + 40], 6; mov ecx, 1; mov edx, 2; mov r8d, 3;
    // mov r9d, 4; call P past its C entry; sub rsp, 48; mov rsi, rax;
    // call V; mov rax, rsi; add rsp, 88; pop rsi; pop rbp; ret
    let c = compile(
        &func(&[], I, |f, _| {
            let r = call(f, P, (1..=6).map(Operand::ConstI64).collect(), I);
            call_v(f);
            r
        }),
        0,
    );
    same(&c.bytes, CALL_P);
}

const CALL_P: &str = "\
    554889e5564883ec5848c74424200500000048c744242806000000b901000000ba0200000041b803 \
    00000041b904000000e8210000004883ec304889c6e8fcffffff4889f04883c4585e5dc3";

#[test]
fn tail_calls_move_the_frame_by_what_each_side_releases() {
    // f() { return P(1, ..., 6) }: P's area goes right below f's
    // incoming home area, which is P's scratch. push rbp; mov rbp, rsp;
    // sub rsp, 80; mov qword ptr [rsp + 32], 5; mov qword ptr
    // [rsp + 40], 6; mov ecx, 1; mov edx, 2; mov r8d, 3; mov r9d, 4;
    // mov rax, [rsp + 88]; mov rbp, [rsp + 80]; mov r10, [rsp + 40];
    // mov [rsp + 88], r10; mov r10, [rsp + 32]; mov [rsp + 80], r10;
    // mov [rsp + 40], rax; add rsp, 40; jmp P past its C entry
    let c = compile(
        &func(&[], I, |f, _| {
            call(f, P, (1..=6).map(Operand::ConstI64).collect(), I)
        }),
        0,
    );
    same(&c.bytes, TAIL_P);
    // f(p0, ..., p5) { return H(1.0) }, releasing its two slots: H
    // releases nothing, so its return address goes to the top of f's
    // area and its home area is the scratch above. push rbp;
    // mov rbp, rsp; sub rsp, 32; mov r10, [rsp + 80]; mov r9,
    // [rsp + 88]; movabs rax, 1.0; movq xmm0, rax; mov rax, [rsp + 40];
    // mov rbp, [rsp + 32]; mov [rsp + 88], rax; add rsp, 88; jmp H
    let c = compile(
        &func(&[I; 6], F, |f, _| {
            call(f, H, vec![Operand::ConstF64(1.0)], F)
        }),
        2,
    );
    same(&c.bytes, &format!("{C_ENTRY_2}{POP_TAIL_H}"));
    // f(p0, ..., p5) { return P(p5, p4, p3, p2, p1, p0) }, both
    // releasing two slots: P's area replaces f's
    let c = compile(
        &func(&[I; 6], I, |f, p| {
            let args = vec![p[5], p[4], p[3], p[2], p[1], p[0]];
            call(f, P, args, I)
        }),
        2,
    );
    same(&c.bytes, &format!("{C_ENTRY_2}{POP_TAIL_P}"));
}

const TAIL_P: &str = "\
    554889e54883ec5048c74424200500000048c744242806000000b901000000ba0200000041b80300 \
    000041b904000000488b442458488b6c24504c8b5424284c895424584c8b5424204c895424504889 \
    4424284883c428e921000000";
const POP_TAIL_H: &str = "\
    554889e54883ec204c8b5424504c8b4c245848b8000000000000f03f66480f6ec0488b442428488b \
    6c242048894424584883c458e9fcffffff";
const POP_TAIL_P: &str = "\
    554889e55657415741554883ec504989ca4889d6488bbc24a00000004c8bbc24a800000048897424 \
    204c895424284c89f94889fa4d87c8488b442478488b742468488b7c24604c8b7c24584c8b6c2450 \
    488b6c24704c8b5424284c899424a80000004c8b5424204c899424a000000048894424784883c478 \
    e921000000";
