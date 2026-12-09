//! x86-64 output, checked two ways: against bytes built with the
//! encoder, and against the bytes GNU as (`as --64`, Intel syntax)
//! assembles the same text into, written out literally.

use torajs_core::ssa::{
    Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
};
use torajs_x86::{Gpr as X, mov_rr, movapd_xx, ret};

use super::{Unsupported, X86_64};
use crate::reg::Reg;

pub(super) fn bytes(insns: &[torajs_x86::Insn]) -> Vec<u8> {
    insns
        .iter()
        .flat_map(|i| i.as_bytes().iter().copied())
        .collect()
}

/// `got` against the encoder's bytes for `want` and against what GNU as
/// assembled the same text into.
pub(super) fn check(got: &[u8], want: &[torajs_x86::Insn], gas: &[u8]) {
    assert_eq!(got, bytes(want), "against the encoder");
    assert_eq!(got, gas, "against GNU as");
}

/// The code of `kind` alone, whose result is the last of the values
/// typed `types`, under `homes` and the alloca slots `allocas`; `None`
/// when the emitters do not cover it.
pub(super) fn one(
    types: &[Type],
    kind: InstKind,
    homes: &[(u32, Reg)],
    allocas: &[(u32, u32)],
) -> Option<Vec<u8>> {
    let mut f = Function::new("f", Type::Void);
    f.values = (types.iter())
        .map(|&ty| ValueInfo { ty, name: None })
        .collect();
    let alloc = crate::regalloc::Assignment::from_parts(
        homes.iter().copied().collect(),
        allocas.iter().copied().collect(),
        0,
        0,
        false,
    );
    let inst = Inst {
        result: Some(ValueId(types.len() as u32 - 1)),
        kind,
        origin: None,
    };
    let mut code = Vec::new();
    super::inst::emit::<X86_64>(&mut code, &f, &inst, &alloc).then_some(code)
}

/// A function of `params` (values 0..) whose blocks, numbered from 0,
/// hold no instruction.
pub(super) fn func(params: &[Type], ret: Type, terms: Vec<Terminator>) -> Function {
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
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    }
}

pub(super) fn v(id: u32) -> Operand {
    Operand::Value(ValueId(id))
}

pub(super) fn ret_of(id: u32) -> Terminator {
    Terminator::Ret(Some(v(id)))
}

pub(super) fn code(f: &Function) -> Vec<u8> {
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
        kind: InstKind::AnyIsNumber(v(0)),
        origin: None,
    });
    let err = X86_64::compile_function(&f).map(|c| c.bytes);
    let (block, index) = (BlockId(1), 0);
    assert_eq!(err, Err(Unsupported::Inst { block, index }));
}

#[test]
fn a_constant_returns_through_the_register_of_its_class() {
    let ret_const = |ret, c| func(&[], ret, vec![Terminator::Ret(Some(c))]);
    let got = code(&ret_const(Type::I64, Operand::ConstI64(7)));
    assert_eq!(got, bytes(&[torajs_x86::mov32_ri(X::Rax, 7), ret()]));
    let got = code(&ret_const(Type::F64, Operand::ConstF64(0.0)));
    use torajs_x86::{Xmm, xorpd_xx};
    check(
        &got,
        &[xorpd_xx(Xmm::Xmm0, Xmm::Xmm0), ret()],
        &[0x66, 0x0F, 0x57, 0xC0, 0xC3],
    );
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
        let got =
            compile_with_role::<X86_64>(&f, alloc, &facts, (role, Default::default(), (0, 0)));
        assert_eq!(got.map(|(c, _)| c.bytes), Err(Unsupported::ThrowRole));
    }
}

#[test]
fn a_module_function_handing_a_throw_on_needs_no_throw_register() {
    use crate::isa::Complete;
    use torajs_core::ssa::{FuncId, IPred, Module};
    // f(x) { x != 0 ? <throw> : x }
    let mut f = Function::new("f", Type::I64);
    let b = f.add_block();
    let x = f.add_param(Type::I64, "x");
    let thrown = f.add_block();
    f.append_void(thrown, InstKind::ThrowSignal);
    f.set_term(thrown, Terminator::Ret(Some(Operand::ConstI64(0))));
    let ok = f.add_block();
    let ne = InstKind::ICmp(IPred::Ne, Operand::Value(x), Operand::ConstI64(0));
    let c = f.append_inst(b, ne, Type::Bool, None);
    let (then_blk, else_blk) = (thrown, ok);
    let cond = Operand::Value(c);
    f.set_term(
        b,
        Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        },
    );
    f.set_term(ok, Terminator::Ret(Some(Operand::Value(x))));
    let mut m = Module::default();
    m.funcs.push(f.clone());
    let facts = X86_64::module_facts(&m);
    let got = X86_64::compile_module_function(&m.funcs[0], FuncId(0), &facts);
    // the signal marks the return and writes nothing
    f.blocks[thrown.0 as usize].insts.clear();
    assert_eq!(got.map(|(c, _)| c.bytes), Ok(code(&f)));
}
