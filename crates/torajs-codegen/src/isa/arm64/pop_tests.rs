//! Functions that release their own stack arguments (pop.rs), in whole
//! functions through the allocator, against words LLVM MC
//! (`llvm-mc -triple=aarch64`) assembles, written out literally: the
//! area released on return, a frameless return and a long epilogue
//! included, the area given back after a direct call, a frame moved
//! for a callee that takes more stack arguments, and one moved up for
//! a callee that takes none.

use torajs_core::ssa::{FuncId, Function, InstKind, Operand, Terminator, Type};

use super::super::Arm64;
use crate::CompiledFunction;
use crate::compile::{ModuleFacts, compile_with_role};
use crate::frame::FrameLayout;
use crate::reloc::{CallTarget, RelocKind};

const I: Type = Type::I64;
const BODY: FuncId = FuncId(0);
const DECL: FuncId = FuncId(1);
const NINE: FuncId = FuncId(2);

const RET: u32 = 0xD65F_03C0;
const B: u32 = 0x1400_0000;
const BL: u32 = 0x9400_0000;
/// add sp, sp, #16
const ADD_SP_16: u32 = 0x9100_43FF;
/// sub sp, sp, #16
const SUB_SP_16: u32 = 0xD100_43FF;

/// `BODY(i64, i64) -> i64` and `NINE(i64 x 9) -> i64` have bodies,
/// NINE releasing its one stack slot; `DECL() -> void` has none.
fn facts() -> ModuleFacts {
    ModuleFacts {
        fn_sigs: [vec![I, I], Vec::new(), vec![I; 9]].into_iter().collect(),
        fn_rets: vec![Some(I), None, Some(I)],
        pops: vec![0, 0, 1],
        ..ModuleFacts::default()
    }
}

/// `f` compiled releasing `pops` stack slots of its own.
fn compile(f: &Function, pops: u32) -> CompiledFunction {
    let facts = facts();
    let alloc = crate::linear_scan::allocate_linear_scan_with::<Arm64>(f, facts.inline);
    let roles = (Default::default(), Default::default(), (0, pops));
    (compile_with_role::<Arm64>(f, alloc, &facts, roles).expect("covered")).0
}

/// `f(params) -> i64`, its block built by `body` from the parameters.
fn func(params: usize, body: fn(&mut Function, &[Operand]) -> Operand) -> Function {
    let mut f = Function::new("f", I);
    let ps: Vec<Operand> = (0..params)
        .map(|i| Operand::Value(f.add_param(I, &format!("p{i}"))))
        .collect();
    let b = f.add_block();
    let r = body(&mut f, &ps);
    f.set_term(b, Terminator::Ret(Some(r)));
    f
}

fn nine(f: &mut Function) -> Operand {
    let args = (1..=9).map(Operand::ConstI64).collect();
    let r = f.append_inst(f.blocks[0].id, InstKind::Call(NINE, args), I, None);
    Operand::Value(r)
}

fn words(bytes: &[u8]) -> Vec<u32> {
    let word = |w: &[u8; 4]| u32::from_le_bytes(*w);
    bytes.as_chunks::<4>().0.iter().map(word).collect()
}

/// The words from the call site to `g` on.
fn from_site(c: &CompiledFunction, g: FuncId) -> Vec<u32> {
    let r = (c.relocs.iter())
        .find(
            |r| matches!(&r.kind, RelocKind::CallSite { target } if *target == CallTarget::Func(g)),
        )
        .expect("a call site");
    words(&c.bytes[r.byte_offset as usize..])
}

#[test]
fn a_frameless_releasing_function_releases_its_area_before_ret() {
    // f(p0, ..., p8) { return p0 }
    let c = compile(&func(9, |_, p| p[0]), 1);
    // ldr x13, [sp]: p8 to its home
    assert_eq!(words(&c.bytes), [0xF940_03ED, ADD_SP_16, RET]);
}

#[test]
fn the_epilogue_releases_the_area_with_the_frame() {
    // f(p0, ..., p8) { DECL(); return 7 }: the frame record and the
    // 16-byte area go in one post-index load
    let c = compile(
        &func(9, |f, _| {
            f.append_void(f.blocks[0].id, InstKind::Call(DECL, Vec::new()));
            Operand::ConstI64(7)
        }),
        1,
    );
    let tail = [
        // mov x0, #7
        0xD280_00E0,
        // ldp x29, x30, [sp], #32
        0xA8C2_7BFD,
        RET,
    ];
    assert!(words(&c.bytes).ends_with(&tail), "{:08x?}", words(&c.bytes));
}

#[test]
fn a_long_epilogue_releases_the_area_with_the_frame_record() {
    let frame = |alloca| FrameLayout {
        pops: 1,
        ..FrameLayout::from_alloca_bytes(alloca, true)
    };
    let mut bytes = Vec::new();
    frame(512).emit_epilogue_past(&mut bytes, 16);
    // add sp, sp, #512; ldp x29, x30, [sp], #32
    assert_eq!(words(&bytes), [0x9108_03FF, 0xA8C2_7BFD]);
    let mut bytes = Vec::new();
    frame(512).emit_epilogue_past(&mut bytes, 4096);
    // add sp, sp, #512; ldp x29, x30, [sp], #16; add sp, sp, #1, lsl #12
    assert_eq!(words(&bytes), [0x9108_03FF, 0xA8C1_7BFD, 0x9140_07FF]);
}

#[test]
fn a_direct_call_gives_the_area_back_right_after_the_bl() {
    // f() { r = NINE(1, ..., 9); DECL(); return r }
    let c = compile(
        &func(0, |f, _| {
            let r = nine(f);
            f.append_void(f.blocks[0].id, InstKind::Call(DECL, Vec::new()));
            r
        }),
        0,
    );
    assert_eq!(
        from_site(&c, NINE)[..2],
        [BL, SUB_SP_16],
        "{:08x?}",
        words(&c.bytes)
    );
    // a callee releasing nothing is followed by no give-back
    assert_ne!(from_site(&c, DECL)[1], SUB_SP_16);
}

#[test]
fn a_tail_call_handing_a_stack_argument_to_a_releasing_function_moves_the_frame() {
    // f() { return NINE(1, ..., 9) }: 9 goes to the outgoing area, then
    // up to the 16 bytes just below f's incoming sp
    let c = compile(&func(0, |f, _| nine(f)), 0);
    let tail = [
        // ldp x29, x30, [sp, #16]
        0xA941_7BFD,
        // ldr x9, [sp]
        0xF940_03E9,
        // str x9, [sp, #16]
        0xF900_0BE9,
        ADD_SP_16,
        B,
    ];
    assert!(words(&c.bytes).ends_with(&tail), "{:08x?}", words(&c.bytes));
    assert_eq!(from_site(&c, NINE), [B]);
}

#[test]
fn a_releasing_function_releases_its_area_for_a_callee_releasing_none() {
    // f(p0, ..., p8) { return BODY(p1, p0) }, releasing its one slot
    let c = compile(
        &func(9, |f, p| {
            let call = InstKind::Call(BODY, vec![p[1], p[0]]);
            Operand::Value(f.append_inst(f.blocks[0].id, call, I, None))
        }),
        1,
    );
    let tail = [
        // ldp x29, x30, [sp]
        0xA940_7BFD,
        // add sp, sp, #32: the frame record and the area
        0x9100_83FF,
        B,
    ];
    assert!(words(&c.bytes).ends_with(&tail), "{:08x?}", words(&c.bytes));
}
