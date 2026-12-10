//! Symbol addresses, checked against the encoder and against what GNU
//! as (`as --64`, Intel syntax) assembles `lea r, [rip + sym]` into.
//! GNU as writes RELA, leaving the field 0 and the addend in the
//! record, where the field here holds the addend itself: the two agree
//! when the field, read as the addend, is put back to 0.

use torajs_core::ssa::{
    FuncId, GlobalTarget, Inst, InstKind, Operand, StringId, Terminator, Type, ValueId,
};
use torajs_x86::{Gpr as X, Mem, lea_rm, mov_mr};

use super::X86_64;
use super::tests::{bytes, func};
use crate::reg::{Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{AsmReloc as Reloc, AsmRelocKind as RelocKind};

/// The code of the address-of `kind` alone, its result homed at `home`.
fn address(kind: InstKind, home: Reg) -> (Vec<u8>, Vec<Reloc>) {
    let mut f = torajs_core::ssa::Function::new("f", Type::Void);
    f.values = vec![torajs_core::ssa::ValueInfo {
        ty: Type::Ptr,
        name: None,
    }];
    let alloc = Assignment::from_parts(
        [(0, home)].into_iter().collect(),
        Default::default(),
        0,
        0,
        false,
    );
    let inst = Inst {
        result: Some(ValueId(0)),
        kind,
        origin: None,
    };
    let (mut code, mut relocs) = (Vec::new(), Vec::new());
    assert!(super::refs::emit((&mut code, &mut relocs), &inst, &alloc));
    (code, relocs)
}

/// `(offset, symbol, addend)` of each Pc32 reloc, and `code` with its
/// fields put back to 0.
fn as_rela(mut code: Vec<u8>, relocs: &[Reloc]) -> (Vec<u8>, Vec<(u32, String, i32)>) {
    let mut records = Vec::new();
    for r in relocs {
        let RelocKind::Pc32 { target_sym } = &r.kind else {
            panic!("not a Pc32: {r:?}");
        };
        let at = r.byte_offset as usize;
        let field: [u8; 4] = code[at..at + 4].try_into().unwrap();
        records.push((
            r.byte_offset,
            target_sym.legacy_name().into_owned(),
            i32::from_le_bytes(field),
        ));
        code[at..at + 4].fill(0);
    }
    (code, records)
}

fn rec(at: u32, sym: &str) -> (u32, String, i32) {
    (at, sym.into(), -4)
}

#[test]
fn each_address_of_kind_is_one_rip_relative_lea() {
    let cases = [
        (
            InstKind::GlobalRef(GlobalTarget::Data(torajs_core::ssa::DataId(7))),
            Gpr::R10,
            X::R10,
            "%%data.7",
        ),
        (
            InstKind::StringRef(StringId(3)),
            Gpr::RDI,
            X::Rdi,
            "__torajs_str_dyn_3",
        ),
        (
            InstKind::StaticStrRef(StringId(4)),
            Gpr::R15,
            X::R15,
            "__torajs_str_lit_4",
        ),
        (
            InstKind::FnAddr(FuncId(7)),
            Gpr::RBX,
            X::Rbx,
            "__torajs_fn_7",
        ),
        (
            InstKind::BoxedEntryAddr(FuncId(7)),
            Gpr::RSI,
            X::Rsi,
            "__torajs_boxed_7",
        ),
    ];
    let gas: [[u8; 3]; 5] = [
        [0x4C, 0x8D, 0x15],
        [0x48, 0x8D, 0x3D],
        [0x4C, 0x8D, 0x3D],
        [0x48, 0x8D, 0x1D],
        [0x48, 0x8D, 0x35],
    ];
    for ((kind, home, reg, sym), gas) in cases.into_iter().zip(gas) {
        let (got, relocs) = address(kind, Reg::Gpr(home));
        assert_eq!(
            got,
            bytes(&[lea_rm(reg, Mem::rip(0))]),
            "against the encoder"
        );
        let (zeroed, records) = as_rela(got, &relocs);
        let mut want = gas.to_vec();
        want.extend([0; 4]);
        assert_eq!(zeroed, want, "against GNU as");
        assert_eq!(records, [rec(3, sym)]);
    }
}

#[test]
fn a_spilled_address_is_stored_from_r11() {
    let (got, relocs) = address(
        InstKind::GlobalRef(GlobalTarget::Data(torajs_core::ssa::DataId(7))),
        Reg::SpillGpr(16),
    );
    let want = [
        lea_rm(X::R11, Mem::rip(0)),
        mov_mr(Mem::base_disp(X::Rsp, 16), X::R11),
    ];
    assert_eq!(got, bytes(&want), "against the encoder");
    let (zeroed, records) = as_rela(got, &relocs);
    let gas = [
        0x4C, 0x8D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x4C, 0x89, 0x5C, 0x24, 0x10,
    ];
    assert_eq!(zeroed, gas, "against GNU as");
    assert_eq!(records, [rec(3, "%%data.7")]);
}

#[test]
fn an_instruction_other_than_an_address_of_is_left_alone() {
    let inst = Inst {
        result: Some(ValueId(0)),
        kind: InstKind::PtrToInt(Operand::ConstPtrNull),
        origin: None,
    };
    let alloc = Assignment::from_parts(Default::default(), Default::default(), 0, 0, false);
    let (mut code, mut relocs) = (Vec::new(), Vec::new());
    assert!(!super::refs::emit((&mut code, &mut relocs), &inst, &alloc));
    assert!(code.is_empty() && relocs.is_empty());
}

#[test]
fn the_reloc_offset_counts_the_code_before_it() {
    // f(a) { if a { return fnaddr 2 } return 0 }: the lea sits after
    // the test and the branch, and its field three bytes into it
    let mut f = func(
        &[Type::I64],
        Type::Ptr,
        vec![
            Terminator::CondBr {
                cond: super::tests::v(0),
                then_blk: torajs_core::ssa::BlockId(1),
                else_blk: torajs_core::ssa::BlockId(2),
            },
            Terminator::Ret(Some(super::tests::v(1))),
            Terminator::Ret(Some(Operand::ConstPtrNull)),
        ],
    );
    f.values.push(torajs_core::ssa::ValueInfo {
        ty: Type::Ptr,
        name: None,
    });
    f.blocks[1].insts.push(Inst {
        result: Some(ValueId(1)),
        kind: InstKind::FnAddr(FuncId(2)),
        origin: None,
    });
    let c = X86_64::compile_function(&f).expect("covered");
    let [r] = c.relocs.as_slice() else {
        panic!("one reloc: {:?}", c.relocs);
    };
    let at = r.byte_offset as usize;
    assert!(at > 3, "{at}");
    // lea's opcode and a rip-relative ModRM (mod 00, r/m 101)
    assert_eq!(c.bytes[at - 2], 0x8D);
    assert_eq!(c.bytes[at - 1] & 0xC7, 0x05);
    assert_eq!(c.bytes[at..at + 4], (-4i32).to_le_bytes());
    assert!(
        matches!(&r.kind, RelocKind::Pc32 { target_sym } if target_sym.legacy_name() == "__torajs_fn_2")
    );
}
