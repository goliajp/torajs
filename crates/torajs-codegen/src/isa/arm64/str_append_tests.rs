use torajs_core::ssa::id_hash::HashMap;

use torajs_abi::str::LIT_META_LEN_SHIFT;
use torajs_core::ssa::{FuncId, Operand, ValueId};

use super::*;
use crate::isa::arm64::enc::{
    b_cond_imm19, b_imm26, cbz_x, eor_imm, ldr_x_lit, movk_imm, movz_imm, sub_imm, sub_reg_lsl,
    tst_imm,
};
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
        kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(OP.func), args),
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
            torajs_core::ssa::CallTarget::post_settle(FuncId(8)),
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

fn utf16_alloc() -> Assignment {
    Assignment::from_parts(
        HashMap::from_iter([(0, Reg::Gpr(Gpr::X19)), (1, Reg::Gpr(Gpr::X19))]),
        HashMap::default(),
        0,
        32,
        true,
    )
}

/// The fast path ahead of the literal: header, length and room.
fn utf16_head(a: Gpr, slow: i32) -> Vec<u32> {
    let (len, cap, need) = (Gpr::X10, Gpr::X11, Gpr::X12);
    let flags = logical_imm(u64::from(STR_FLAG_HAS_CAPACITY) << 48).unwrap();
    vec![
        cbz_x(a, slow),
        ldr_x_imm12(len, a, 0),
        sub_imm(len, len, 1),
        eor_imm(len, len, flags),
        tst_imm(len, 1, 16, 47),
        b_cond_imm19(cond::NE, slow - 5 * 4),
        ldr_w_imm12(len, a, 8),
        ldr_w_imm12(cap, a, 12),
        sub_reg_lsl(need, cap, len, 1),
        cmp_imm(need, 4),
        b_cond_imm19(cond::LT, slow - 10 * 4),
        add_reg_lsl(cap, a, len, 1),
    ]
}

fn slow_words(a: Gpr, m: i64, back: Option<i32>) -> Vec<u32> {
    let mut code = Vec::new();
    slot::sp_str_x(&mut code, Gpr::X6, 24);
    for w in [
        mov_x_reg(Gpr::X0, a),
        movz_imm(Gpr::X1, 0x4E2D, 0),
        movk_imm(Gpr::X1, 0x6587, 1),
        movz_imm(Gpr::X2, m as u16, 0),
        bl_imm26(0),
        mov_x_reg(a, Gpr::X0),
    ] {
        code.extend_from_slice(&w.to_le_bytes());
    }
    slot::sp_ldr_x(&mut code, Gpr::X6, 24);
    let mut w = words(&code);
    w.extend(back.map(b_imm26));
    w
}

#[test]
fn the_count_and_flags_mask_skips_the_tag() {
    assert_eq!(
        logical_imm(0xFFFF_0000_FFFF_FFFF),
        Some(COUNT_AND_FLAGS),
        "tst of bits 0..32 and 48..64"
    );
}

#[test]
fn the_inline_arm_is_the_kernels_in_place_case() {
    // "中文" onto a UTF-16 accumulator, the slow arm in place
    let m = meta(2, 0);
    let inst = call(vec![
        acc(),
        Operand::ConstI64(0x6587_4E2D),
        Operand::ConstI64(m),
    ]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    let saves = [(Reg::Gpr(Gpr::X6), 24)];
    let site = (&inst, &saves[..]);
    let mut tail = ColdTail::default();
    assert!(try_emit(
        &mut bytes,
        &mut relocs,
        site,
        &utf16_alloc(),
        OP,
        &mut tail
    ));

    let a = Gpr::X19;
    let (len, cap, need) = (Gpr::X10, Gpr::X11, Gpr::X12);
    let mut expect = utf16_head(a, 18 * 4);
    expect.extend([
        movz_imm(need, 0x4E2D, 0),
        movk_imm(need, 0x6587, 1),
        stur_w_imm9(need, cap, 16),
        add_w_imm(len, len, 2),
        str_w_imm12(len, a, 8),
        b_imm26(9 * 4),
    ]);
    expect.extend(slow_words(a, m, None));
    assert_eq!(words(&bytes), expect);
    assert_eq!(relocs.len(), 1);
    assert_eq!(relocs[0].byte_offset, 23 * 4);
}

#[test]
fn the_tail_takes_the_slow_arm_and_the_literal() {
    let m = meta(2, 0);
    let inst = call(vec![
        acc(),
        Operand::ConstI64(0x6587_4E2D),
        Operand::ConstI64(m),
    ]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    let saves = [(Reg::Gpr(Gpr::X6), 24)];
    let site = (&inst, &saves[..]);
    let mut tail = ColdTail::new(true);
    assert!(try_emit(
        &mut bytes,
        &mut relocs,
        site,
        &utf16_alloc(),
        OP,
        &mut tail
    ));
    assert_eq!(bytes.len(), 16 * 4, "the hot path falls through");
    assert!(tail.place(&mut bytes, &mut relocs));

    let a = Gpr::X19;
    let (len, cap, need) = (Gpr::X10, Gpr::X11, Gpr::X12);
    // the arm at 64, its branch back at 96, the pool past a pad at 104
    let mut expect = utf16_head(a, 16 * 4);
    expect.extend([
        ldr_x_lit(need, 104 - 12 * 4),
        stur_w_imm9(need, cap, 16),
        add_w_imm(len, len, 2),
        str_w_imm12(len, a, 8),
    ]);
    expect.extend(slow_words(a, m, Some(-8 * 4)));
    expect.extend([0, 0x6587_4E2D, 0]);
    assert_eq!(words(&bytes), expect);
    assert_eq!(relocs.len(), 1);
    assert_eq!(relocs[0].byte_offset, (16 + 5) * 4);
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
        let mut tail = ColdTail::default();
        let site = (&inst, &[][..]);
        assert!(try_emit(
            &mut bytes,
            &mut relocs,
            site,
            &alloc,
            OP,
            &mut tail
        ));
        let w = words(&bytes);
        let keep = logical_imm(!u64::from(STR_FLAG_IS_ASCII)).unwrap();
        assert_eq!(w[2], cmp_w_imm(Gpr::X10, 1), "n = {n}");
        assert_eq!(w[5], and_imm(Gpr::X10, Gpr::X10, keep), "n = {n}");
        assert_eq!(
            w[6],
            cmp_imm(Gpr::X10, STR_FLAG_HAS_CAPACITY | STR_FLAG_IS_LATIN1)
        );
        // Latin-1: the used bytes are the length itself
        assert_eq!(
            w[10],
            sub_reg_lsl(Gpr::X12, Gpr::X11, Gpr::X10, 0),
            "n = {n}"
        );
        assert_eq!(w[11], cmp_imm(Gpr::X12, n as u16), "n = {n}");
        assert_eq!(w[13], add_reg_lsl(Gpr::X11, Gpr::X3, Gpr::X10, 0));
    }
}
