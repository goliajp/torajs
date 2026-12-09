use crate::test_support::call_to;
use torajs_core::ssa::id_hash::HashMap;

use torajs_core::ssa::ValueId;

use super::*;
use crate::isa::arm64::enc::{adrp, b_imm26, cbz_x, movz_imm, tbnz};
use crate::isa::arm64::slot;

const CELLS: CellOps = CellOps {
    alloc: FuncId(3),
    free: FuncId(4),
};
// 48 B: the 64 class
const CLASS: u32 = 2;
const ROW_OFF: i32 = (CLASS as usize * TLAB_ROW_STRIDE) as i32;
const LINK: u32 = FREE_LINK_OFF as u32;

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

fn call(fid: FuncId, args: Vec<Operand>, result: Option<u32>) -> Inst {
    Inst {
        result: result.map(ValueId),
        kind: call_to(fid, args),
        origin: None,
    }
}

#[test]
fn only_constant_classed_cell_calls_open_inline() {
    let class = |inst: &Inst| CELLS.inline_class(&inst.kind);
    let p = Operand::Value(ValueId(0));
    assert_eq!(
        class(&call(CELLS.alloc, vec![Operand::ConstI64(48)], Some(1))),
        Some(2)
    );
    assert_eq!(
        class(&call(CELLS.alloc, vec![Operand::ConstI64(32)], Some(1))),
        Some(1)
    );
    assert_eq!(
        class(&call(CELLS.free, vec![p, Operand::ConstI64(64)], None)),
        Some(2)
    );
    // no size class: zero, and past the largest
    assert_eq!(
        class(&call(CELLS.alloc, vec![Operand::ConstI64(0)], Some(1))),
        None
    );
    assert_eq!(
        class(&call(CELLS.alloc, vec![Operand::ConstI64(4097)], Some(1))),
        None
    );
    // a size only known at run time
    assert_eq!(class(&call(CELLS.alloc, vec![p], Some(1))), None);
    // another callee
    assert_eq!(
        class(&call(FuncId(9), vec![Operand::ConstI64(48)], Some(1))),
        None
    );
}

#[test]
fn alloc_pops_the_row_and_calls_only_when_it_is_empty() {
    let alloc = Assignment::from_parts(
        HashMap::from_iter([(1, Reg::Gpr(Gpr::X5))]),
        HashMap::default(),
        0,
        32,
        true,
    );
    let inst = call(CELLS.alloc, vec![Operand::ConstI64(48)], Some(1));
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    let saves = [(Reg::Gpr(Gpr::X6), 24)];
    assert!(try_emit(
        &mut bytes,
        &mut relocs,
        &inst,
        &alloc,
        &saves,
        CELLS
    ));

    let (tlab, len, link) = (Gpr::X9, Gpr::X10, Gpr::X11);
    let mut expect: Vec<u8> = Vec::new();
    let mut w = |word: u32| expect.extend_from_slice(&word.to_le_bytes());
    w(adrp(tlab, 0));
    w(add_imm(tlab, tlab, 0));
    w(ldp_x_off(Gpr::X5, len, tlab, ROW_OFF));
    w(cbz_x(Gpr::X5, 5 * 4));
    w(ldr_x_imm12(link, Gpr::X5, LINK));
    w(sub_imm(len, len, 1));
    w(stp_x_off(link, len, tlab, ROW_OFF));
    w(b_imm26(6 * 4));
    slot::sp_str_x(&mut expect, Gpr::X6, 24);
    let mut w = |word: u32| expect.extend_from_slice(&word.to_le_bytes());
    w(movz_imm(Gpr::X0, 48, 0));
    w(bl_imm26(0));
    w(mov_x_reg(Gpr::X5, Gpr::X0));
    slot::sp_ldr_x(&mut expect, Gpr::X6, 24);
    assert_eq!(words(&bytes), words(&expect));

    // tlab page + pageoff, then the slow arm's call
    assert_eq!(relocs.len(), 3);
    assert_eq!(relocs[2].byte_offset, 10 * 4);
    assert!(matches!(
        &relocs[2].kind,
        RelocKind::CallSite { target: CallTarget::Func(f) } if *f == CELLS.alloc
    ));
}

#[test]
fn free_pushes_the_row_and_calls_only_when_it_is_full() {
    let alloc = Assignment::from_parts(
        HashMap::from_iter([(0, Reg::Gpr(Gpr::X19))]),
        HashMap::default(),
        0,
        32,
        true,
    );
    let p = Operand::Value(ValueId(0));
    let inst = call(CELLS.free, vec![p, Operand::ConstI64(48)], None);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    assert!(try_emit(&mut bytes, &mut relocs, &inst, &alloc, &[], CELLS));

    let (tlab, head, len) = (Gpr::X9, Gpr::X10, Gpr::X11);
    let expect = [
        adrp(tlab, 0),
        add_imm(tlab, tlab, 0),
        ldp_x_off(head, len, tlab, ROW_OFF),
        tbnz(len, 8, 5 * 4),
        str_x_imm12(head, Gpr::X19, LINK),
        add_imm(len, len, 1),
        stp_x_off(Gpr::X19, len, tlab, ROW_OFF),
        b_imm26(4 * 4),
        mov_x_reg(Gpr::X0, Gpr::X19),
        movz_imm(Gpr::X1, 48, 0),
        bl_imm26(0),
    ];
    assert_eq!(words(&bytes), expect);
    assert_eq!(relocs[2].byte_offset, 10 * 4);
}

/// The template's row test is one bit, so the allocator's spill
/// mark must be the power of two the bit names.
#[test]
fn full_bit_names_spill_at() {
    assert_eq!(1usize << FULL_BIT, SPILL_AT);
}
