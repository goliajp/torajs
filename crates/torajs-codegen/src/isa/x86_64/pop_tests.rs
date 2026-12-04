//! Functions that release their own stack arguments (pop.rs), in whole
//! functions through the allocator, against bytes LLVM MC
//! (`llvm-mc -triple=x86_64`, Intel syntax) assembles, written out
//! literally: the C entry, `ret 16`, a direct call past the C entry
//! and the area given back after it, a frame moved for a callee that
//! takes more stack arguments, and the return address moved up for one
//! that takes none.

use torajs_core::ssa::{FuncId, Function, InstKind, Operand, Terminator, Type};

use super::X86_64;
use crate::CompiledFunction;
use crate::compile::{ModuleFacts, compile_with_role};
use crate::reloc::{CallTarget, RelocKind};

const I: Type = Type::I64;
const BODY: FuncId = FuncId(0);
const DECL: FuncId = FuncId(1);
const SEVEN: FuncId = FuncId(2);

/// The C entry of a function taking one stack slot:
/// `push rbp; mov rbp, rsp; sub rsp, 16; mov rax, [rbp + 16];
/// mov [rsp], rax; call body; pop rbp; ret`.
const C_ENTRY_1: [u8; 23] = [
    0x55, 0x48, 0x89, 0xE5, 0x48, 0x83, 0xEC, 0x10, 0x48, 0x8B, 0x45, 0x10, 0x48, 0x89, 0x04, 0x24,
    0xE8, 0x02, 0x00, 0x00, 0x00, 0x5D, 0xC3,
];

/// `BODY(i64, i64) -> i64` and `SEVEN(i64 x 7) -> i64` have bodies,
/// SEVEN releasing its one stack slot; `DECL() -> void` has none.
fn facts() -> ModuleFacts {
    ModuleFacts {
        fn_sigs: [vec![I, I], Vec::new(), vec![I; 7]].into_iter().collect(),
        fn_rets: vec![Some(I), None, Some(I)],
        pops: vec![0, 0, 1],
        ..ModuleFacts::default()
    }
}

/// `f` compiled releasing `pops` stack slots of its own.
fn compile(f: &Function, pops: u32) -> CompiledFunction {
    let facts = facts();
    let alloc = crate::linear_scan::allocate_linear_scan_with::<X86_64>(f, facts.inline);
    let roles = (Default::default(), Default::default(), (0, pops));
    (compile_with_role::<X86_64>(f, alloc, &facts, roles).expect("covered")).0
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

fn seven(f: &mut Function) -> Operand {
    let args = (1..=7).map(Operand::ConstI64).collect();
    let r = f.append_inst(
        f.blocks[0].id,
        InstKind::Call(torajs_core::ssa::CallTarget::post_settle(SEVEN), args),
        I,
        None,
    );
    Operand::Value(r)
}

/// The rel32 field of the call site to `g`, and the bytes after it.
fn site(c: &CompiledFunction, g: FuncId) -> (&[u8], &[u8]) {
    let r = (c.relocs.iter())
        .find(
            |r| matches!(&r.kind, RelocKind::CallSite { target } if *target == CallTarget::Func(g)),
        )
        .expect("a call site");
    let at = r.byte_offset as usize;
    (&c.bytes[at..at + 4], &c.bytes[at + 4..])
}

#[test]
fn a_releasing_function_starts_with_its_c_entry_and_returns_with_ret_16() {
    // f(p0, ..., p6) { return p0 }
    let c = compile(&func(7, |_, p| p[0]), 1);
    assert_eq!(c.bytes[..23], C_ENTRY_1, "{:02x?}", c.bytes);
    assert_eq!(super::pop::c_entry::<X86_64>(1).0, C_ENTRY_1);
    // ret 16
    assert!(c.bytes.ends_with(&[0xC2, 0x10, 0x00]), "{:02x?}", c.bytes);
    // the body: mov r10, qword ptr [rsp + 8] (p6 to its home, from
    // the slot past the return address); mov rax, rdi
    let body = [0x4C, 0x8B, 0x54, 0x24, 0x08, 0x48, 0x89, 0xF8];
    assert_eq!(c.bytes[23..], [&body[..], &[0xC2, 0x10, 0x00]].concat());
}

#[test]
fn the_c_entry_length_matches_its_bytes_past_each_displacement_width() {
    // the area leaves imm8 at 15 slots, the copies' displacements
    // leave disp8 at 15 and 17
    for n in [1, 13, 14, 15, 16, 17, 100, 8190] {
        assert_eq!(
            super::pop::c_entry_len::<X86_64>(n),
            super::pop::c_entry::<X86_64>(n).0.len(),
            "{n}"
        );
    }
}

#[test]
fn a_direct_call_skips_the_c_entry_and_gives_the_area_back() {
    // f() { r = SEVEN(1, ..., 7); DECL(); return r }
    let c = compile(
        &func(0, |f, _| {
            let r = seven(f);
            f.append_void(
                f.blocks[0].id,
                InstKind::Call(torajs_core::ssa::CallTarget::post_settle(DECL), Vec::new()),
            );
            r
        }),
        0,
    );
    let (field, after) = site(&c, SEVEN);
    // -4, then past the 23-byte C entry
    assert_eq!(field, 19i32.to_le_bytes());
    // sub rsp, 16
    assert_eq!(after[..4], [0x48, 0x83, 0xEC, 0x10], "{:02x?}", c.bytes);
}

#[test]
fn a_tail_call_handing_a_stack_argument_to_a_releasing_function_moves_the_frame() {
    // f() { return SEVEN(1, ..., 7) }: 7 goes to the outgoing area, then
    // up to the slot just below f's return address, which moves below it
    let c = compile(&func(0, |f, _| seven(f)), 0);
    // mov qword ptr [rsp], 7
    let store = [0x48, 0xC7, 0x04, 0x24, 0x07, 0x00, 0x00, 0x00];
    assert!(c.bytes.windows(8).any(|w| w == store), "{:02x?}", c.bytes);
    let tail = [
        // mov rax, qword ptr [rsp + 24]
        0x48, 0x8B, 0x44, 0x24, 0x18, //
        // mov rbp, qword ptr [rsp + 16]
        0x48, 0x8B, 0x6C, 0x24, 0x10, //
        // mov r10, qword ptr [rsp]
        0x4C, 0x8B, 0x14, 0x24, //
        // mov qword ptr [rsp + 16], r10
        0x4C, 0x89, 0x54, 0x24, 0x10, //
        // mov qword ptr [rsp + 8], rax
        0x48, 0x89, 0x44, 0x24, 0x08, //
        // add rsp, 8
        0x48, 0x83, 0xC4, 0x08, //
        // jmp past the C entry
        0xE9, 0x13, 0x00, 0x00, 0x00,
    ];
    assert!(c.bytes.ends_with(&tail), "{:02x?}", c.bytes);
    let (field, after) = site(&c, SEVEN);
    assert_eq!((field, after.len()), (&19i32.to_le_bytes()[..], 0));
}

#[test]
fn a_releasing_function_moves_its_return_address_up_for_a_callee_releasing_none() {
    // f(p0, ..., p6) { return BODY(p1, p0) }, releasing its one slot
    let c = compile(
        &func(7, |f, p| {
            let call = InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(BODY),
                vec![p[1], p[0]],
            );
            Operand::Value(f.append_inst(f.blocks[0].id, call, I, None))
        }),
        1,
    );
    assert_eq!(c.bytes[..23], C_ENTRY_1);
    let tail = [
        // xchg rsi, rdi
        0x48, 0x87, 0xF7, //
        // mov rax, qword ptr [rsp + 8]
        0x48, 0x8B, 0x44, 0x24, 0x08, //
        // mov rbp, qword ptr [rsp]
        0x48, 0x8B, 0x2C, 0x24, //
        // mov qword ptr [rsp + 24], rax
        0x48, 0x89, 0x44, 0x24, 0x18, //
        // add rsp, 24
        0x48, 0x83, 0xC4, 0x18, //
        // jmp rel32
        0xE9, 0xFC, 0xFF, 0xFF, 0xFF,
    ];
    assert!(c.bytes.ends_with(&tail), "{:02x?}", c.bytes);
    // the call site moved past the C entry with the code
    assert_eq!(site(&c, BODY).1.len(), 0);
}
