use torajs_core::ssa::id_hash::HashMap;

use torajs_core::ssa::{FuncId, Operand, ValueId};
use torajs_str::concat_lit::LIT_META_LEN_SHIFT;

use super::*;
use crate::isa::arm64::enc::{b_cond_imm19, b_imm26, cbz_x, movk_imm, movz_imm};
use crate::isa::arm64::slot;

const OP: StrAppendLit = StrAppendLit { func: FuncId(7) };

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

fn meta(units: u64, flags: u16) -> i64 {
    ((units << LIT_META_LEN_SHIFT) | u64::from(flags)) as i64
}

fn call(args: Vec<Operand>) -> Inst {
    Inst {
        result: Some(ValueId(1)),
        kind: InstKind::Call(OP.func, args),
        origin: None,
    }
}

fn acc() -> Operand {
    Operand::Value(ValueId(0))
}

#[test]
fn only_constant_literal_appends_open_inline() {
    let ascii = meta(1, STR_FLAG_IS_LATIN1 | STR_FLAG_IS_ASCII);
    let lit = |args| OP.literal(&call(args).kind);
    assert!(
        lit(vec![
            acc(),
            Operand::ConstI64(0x2c),
            Operand::ConstI64(ascii)
        ])
        .is_some()
    );
    // a null or constant accumulator, a literal known only at run time
    assert!(
        lit(vec![
            Operand::ConstPtrNull,
            Operand::ConstI64(1),
            Operand::ConstI64(ascii)
        ])
        .is_none()
    );
    assert!(lit(vec![acc(), acc(), Operand::ConstI64(ascii)]).is_none());
    // another callee
    let other = Inst {
        result: Some(ValueId(1)),
        kind: InstKind::Call(
            FuncId(8),
            vec![acc(), Operand::ConstI64(0x2c), Operand::ConstI64(ascii)],
        ),
        origin: None,
    };
    assert!(OP.literal(&other.kind).is_none());
    // four UTF-16 units are eight bytes; five would not travel by value
    assert_eq!(
        lit(vec![
            acc(),
            Operand::ConstI64(0),
            Operand::ConstI64(meta(4, 0))
        ])
        .map(Lit::bytes),
        Some(8)
    );
    assert!(
        lit(vec![
            acc(),
            Operand::ConstI64(0),
            Operand::ConstI64(meta(5, 0))
        ])
        .is_none()
    );
}

#[test]
fn the_inline_arm_is_the_kernels_in_place_case() {
    let alloc = Assignment::from_parts(
        HashMap::from_iter([(0, Reg::Gpr(Gpr::X19)), (1, Reg::Gpr(Gpr::X19))]),
        HashMap::default(),
        0,
        32,
        true,
    );
    // "中文" onto a UTF-16 accumulator
    let bits = 0x6587_4E2D_i64;
    let m = meta(2, 0);
    let inst = call(vec![acc(), Operand::ConstI64(bits), Operand::ConstI64(m)]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    let saves = [(Reg::Gpr(Gpr::X6), 24)];
    assert!(try_emit(&mut bytes, &mut relocs, &inst, &alloc, &saves, OP));

    let a = Gpr::X19;
    let (len, cap, need) = (Gpr::X10, Gpr::X11, Gpr::X12);
    let inline = [
        cbz_x(a, 20 * 4),
        ldr_x_imm12(len, a, 0),
        cmp_w_imm(len, 1),
        b_cond_imm19(cond::NE, 17 * 4),
        lsr_imm(len, len, 48),
        cmp_imm(len, STR_FLAG_HAS_CAPACITY),
        b_cond_imm19(cond::NE, 14 * 4),
        ldr_w_imm12(len, a, 8),
        ldr_w_imm12(cap, a, 12),
        lsl_imm(need, len, 1),
        add_imm(need, need, 4),
        cmp_reg(need, cap),
        b_cond_imm19(cond::HI, 8 * 4),
        add_reg_lsl(cap, a, len, 1),
        movz_imm(need, 0x4E2D, 0),
        movk_imm(need, 0x6587, 1),
        stur_w_imm9(need, cap, 16),
        add_w_imm(len, len, 2),
        str_w_imm12(len, a, 8),
    ];
    let mut expect: Vec<u8> = Vec::new();
    for w in inline {
        expect.extend_from_slice(&w.to_le_bytes());
    }
    expect.extend_from_slice(&b_imm26(9 * 4).to_le_bytes());
    slot::sp_str_x(&mut expect, Gpr::X6, 24);
    for w in [
        mov_x_reg(Gpr::X0, a),
        movz_imm(Gpr::X1, 0x4E2D, 0),
        movk_imm(Gpr::X1, 0x6587, 1),
        movz_imm(Gpr::X2, m as u16, 0),
        bl_imm26(0),
        mov_x_reg(a, Gpr::X0),
    ] {
        expect.extend_from_slice(&w.to_le_bytes());
    }
    slot::sp_ldr_x(&mut expect, Gpr::X6, 24);
    assert_eq!(words(&bytes), words(&expect));
    assert_eq!(relocs.len(), 1);
    assert_eq!(relocs[0].byte_offset, 25 * 4);
}

#[test]
fn an_ascii_literal_masks_the_cells_mark_and_stores_by_length() {
    let alloc = Assignment::from_parts(
        HashMap::from_iter([(0, Reg::Gpr(Gpr::X3)), (1, Reg::Gpr(Gpr::X4))]),
        HashMap::default(),
        0,
        0,
        true,
    );
    for n in 1..=8u64 {
        let bits = 0x3837_3635_3433_3231_u64 & (u64::MAX >> (64 - 8 * n));
        let m = meta(n, STR_FLAG_IS_LATIN1 | STR_FLAG_IS_ASCII);
        let inst = call(vec![
            acc(),
            Operand::ConstI64(bits as i64),
            Operand::ConstI64(m),
        ]);
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        assert!(try_emit(&mut bytes, &mut relocs, &inst, &alloc, &[], OP));
        let w = words(&bytes);
        let keep = logical_imm(!u64::from(STR_FLAG_IS_ASCII)).unwrap();
        assert_eq!(w[5], and_imm(Gpr::X10, Gpr::X10, keep), "n = {n}");
        assert_eq!(
            w[6],
            cmp_imm(Gpr::X10, STR_FLAG_HAS_CAPACITY | STR_FLAG_IS_LATIN1)
        );
        // Latin-1: the used bytes are the length itself
        assert_eq!(w[10], add_imm(Gpr::X12, Gpr::X10, n as u16), "n = {n}");
        assert_eq!(w[13], add_reg_lsl(Gpr::X11, Gpr::X3, Gpr::X10, 0));
    }
}
