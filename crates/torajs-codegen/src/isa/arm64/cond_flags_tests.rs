use super::super::compile_function;
use super::*;
use crate::isa::Arm64;
use crate::isa::arm64::enc::{self, cond};
use torajs_core::ssa::{BinOp, Block, BlockId, Function, IPred, Terminator, Type, ValueInfo};

const CMP_ZERO_MASK: u32 = 0xFFFF_FC1F;
const CMP_ZERO: u32 = 0xF100_001F;

fn mk(result: u32, kind: InstKind) -> Inst {
    Inst {
        result: Some(ValueId(result)),
        kind,
        origin: None,
    }
}

fn val(v: u32) -> Operand {
    Operand::Value(ValueId(v))
}

/// `f(c: bool, a: i64, b: i64)`: `s1 = c ? a : 0`, then `between`
/// (each defining the next value id), then `s2 = c ? b : s1`, and
/// `ret s2`, or `ret s2 + <last between value>`.
fn two_selects(between: Vec<InstKind>) -> Function {
    let mut insts = vec![mk(
        3,
        InstKind::Select(Type::I64, val(0), val(1), Operand::ConstI64(0)),
    )];
    let mut values = vec![
        ValueInfo {
            ty: Type::Bool,
            name: None,
        },
        ValueInfo {
            ty: Type::I64,
            name: None,
        },
        ValueInfo {
            ty: Type::I64,
            name: None,
        },
        ValueInfo {
            ty: Type::I64,
            name: None,
        },
    ];
    let mut extra = None;
    for kind in between {
        let id = values.len() as u32;
        let ty = if matches!(kind, InstKind::ICmp(..)) {
            Type::Bool
        } else {
            Type::I64
        };
        values.push(ValueInfo { ty, name: None });
        insts.push(mk(id, kind));
        extra = Some(val(id));
    }
    let s2 = values.len() as u32;
    values.push(ValueInfo {
        ty: Type::I64,
        name: None,
    });
    insts.push(mk(s2, InstKind::Select(Type::I64, val(0), val(2), val(3))));
    let mut ret = s2;
    if let Some(extra) = extra {
        ret = values.len() as u32;
        values.push(ValueInfo {
            ty: Type::I64,
            name: None,
        });
        insts.push(mk(ret, InstKind::BinOp(BinOp::Add, val(s2), extra)));
    }
    Function {
        name: "two_selects".into(),
        params: vec![ValueId(0), ValueId(1), ValueId(2)],
        ret: Type::I64,
        values,
        blocks: vec![Block {
            id: BlockId(0),
            insts,
            term: Terminator::Ret(Some(val(ret))),
        }],
        current_origin: None,
        throw_ledger: None,
        local: false,
        origin: Default::default(),
    }
}

fn words(func: &Function) -> Vec<u32> {
    compile_function::<Arm64>(func)
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect()
}

fn cmp_zero_count(words: &[u32]) -> usize {
    words
        .iter()
        .filter(|&&w| w & CMP_ZERO_MASK == CMP_ZERO)
        .count()
}

fn csels(words: &[u32]) -> Vec<u32> {
    words
        .iter()
        .copied()
        .filter(|&w| w & 0xFFE0_0C00 == 0x9A80_0000)
        .collect()
}

#[test]
fn zero_arm_reads_xzr() {
    let w = words(&two_selects(Vec::new()));
    let first = csels(&w)[0];
    assert_eq!((first >> 16) & 31, 31, "else arm must be XZR: {first:08X}");
    assert_eq!((first >> 12) & 15, cond::NE as u32);
    assert!(
        !w.iter()
            .any(|&x| x & 0xFFFF_FFE0 == enc::movz_imm(Gpr::X0, 0, 0)),
        "no MOVZ #0 for the zero arm: {w:08X?}"
    );
}

#[test]
fn adjacent_selects_on_one_cond_share_its_compare() {
    let w = words(&two_selects(Vec::new()));
    assert_eq!(csels(&w).len(), 2);
    assert_eq!(cmp_zero_count(&w), 1, "{w:08X?}");
}

#[test]
fn a_third_select_takes_a_fresh_compare() {
    let mid = InstKind::Select(Type::I64, val(0), val(1), val(2));
    let w = words(&two_selects(vec![mid]));
    assert_eq!(csels(&w).len(), 3);
    assert_eq!(cmp_zero_count(&w), 2, "{w:08X?}");
}

#[test]
fn a_move_between_keeps_the_shared_compare() {
    let w = words(&two_selects(vec![InstKind::Copy(Type::I64, val(1))]));
    assert_eq!(cmp_zero_count(&w), 1, "{w:08X?}");
}

#[test]
fn a_flag_writer_between_forces_a_new_compare() {
    let icmp = InstKind::ICmp(IPred::Slt, val(1), val(2));
    let zext = InstKind::ZExtBoolToI64(val(4));
    let w = words(&two_selects(vec![icmp, zext]));
    assert_eq!(cmp_zero_count(&w), 2, "{w:08X?}");
}

#[test]
fn a_flag_setting_word_is_not_a_keeper() {
    assert!(!keeps_nzcv(enc::cmp_imm(Gpr::X1, 0)));
    assert!(!keeps_nzcv(enc::cmp_reg(Gpr::X1, Gpr::X2)));
    assert!(keeps_nzcv(enc::mov_x_reg(Gpr::X1, Gpr::X2)));
    assert!(keeps_nzcv(enc::csel_cond(
        Gpr::X1,
        Gpr::X2,
        Gpr::XZR,
        cond::NE
    )));
    assert!(keeps_nzcv(enc::movz_imm(Gpr::X1, 7, 0)));
    assert!(keeps_nzcv(enc::ldr_x_imm12(Gpr::X1, Gpr::SP, 16)));
    assert!(keeps_nzcv(enc::str_x_imm12(Gpr::X1, Gpr::SP, 16)));
}
