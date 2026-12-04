use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{FuncId, Operand, ValueId};

use super::*;
use crate::isa::arm64::enc::cbz_x;
use crate::isa::arm64::slot::{self, X_IMM12_MAX};

const OP: StrAppendSubstr = StrAppendSubstr { func: FuncId(7) };

fn words(bytes: &[u8]) -> Vec<u32> {
    bytes
        .chunks(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect()
}

fn call(fid: FuncId, args: Vec<Operand>) -> Inst {
    Inst {
        result: Some(ValueId(2)),
        kind: InstKind::Call(torajs_core::ssa::CallTarget::post_settle(fid), args),
        origin: None,
    }
}

fn v(id: u32) -> Operand {
    Operand::Value(ValueId(id))
}

fn alloc(homes: [(u32, Gpr); 3]) -> Assignment {
    Assignment::from_parts(
        HashMap::from_iter(homes.map(|(v, g)| (v, Reg::Gpr(g)))),
        HashMap::default(),
        0,
        32,
        true,
    )
}

#[test]
fn only_the_kernel_on_two_values_opens_inline() {
    assert!(OP.matches(&call(OP.func, vec![v(0), v(1)]).kind));
    assert!(!OP.matches(&call(FuncId(8), vec![v(0), v(1)]).kind));
    assert!(!OP.matches(&call(OP.func, vec![Operand::ConstPtrNull, v(1)]).kind));
    assert!(!OP.matches(&call(OP.func, vec![v(0)]).kind));
}

/// The inline arm reads the view and the cell and writes nothing
/// before its last check; only the slow arm stores the saves and
/// calls.
#[test]
fn checks_come_before_writes_and_the_call_is_on_the_slow_arm() {
    let a = alloc([(0, Gpr::X19), (1, Gpr::X27), (2, Gpr::X20)]);
    let inst = call(OP.func, vec![v(0), v(1)]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    let saves = [(Reg::Gpr(Gpr::X6), 24)];
    assert!(try_emit(&mut bytes, &mut relocs, &inst, &a, &saves, OP));
    let w = words(&bytes);
    let slow = relocs[0].byte_offset as usize / 4 - 4;
    assert_eq!(w[0], cbz_x(Gpr::X19, (slow * 4) as i32));
    assert_eq!(w[1], ldr_x_imm12(Gpr::X11, Gpr::X27, 16));
    assert_eq!(w[2], ldr_x_imm12(Gpr::X12, Gpr::X27, 8));
    assert_eq!(w[3], ldr_x_imm12(Gpr::X16, Gpr::X27, 24));
    let first_store = w
        .iter()
        .position(|&x| x == str_w_imm12(Gpr::X17, Gpr::X19, STR_LEN_OFF as u32))
        .expect("the new length is stored");
    let room = w
        .iter()
        .position(|&x| x == cmp_reg(Gpr::X12, Gpr::X17))
        .expect("the room check");
    assert!(room < first_store);
    assert_eq!(relocs.len(), 1);
    let bl = relocs[0].byte_offset as usize / 4;
    let mut save = Vec::new();
    slot::sp_str_x(&mut save, Gpr::X6, 24);
    assert_eq!(words(&save), [w[slow]], "the slow arm starts with the save");
    assert!(first_store < slow);
    assert_eq!(
        &w[bl - 3..=bl + 1],
        &[
            mov_x_reg(Gpr::X17, Gpr::X27),
            mov_x_reg(Gpr::X0, Gpr::X19),
            mov_x_reg(Gpr::X1, Gpr::X17),
            bl_imm26(0),
            mov_x_reg(Gpr::X20, Gpr::X0),
        ]
    );
}

/// The inline arm's words for a view spilled at frame offset `slot`.
fn spilled_view_words(slot: u32) -> Vec<u32> {
    let a = Assignment::from_parts(
        HashMap::from_iter([
            (0, Reg::Gpr(Gpr::X19)),
            (1, Reg::SpillGpr(slot)),
            (2, Reg::Gpr(Gpr::X20)),
        ]),
        HashMap::from_iter([(1, slot)]),
        slot + 32,
        0,
        true,
    );
    let inst = call(OP.func, vec![v(0), v(1)]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    assert!(try_emit(&mut bytes, &mut relocs, &inst, &a, &[], OP));
    words(&bytes)
}

/// A spilled view at the edge of the reach is read off SP; one
/// word past it, its address is added into x17 first, and no field
/// load carries an offset the scaled imm12 cannot encode.
#[test]
fn a_spilled_view_folds_only_within_the_scaled_reach() {
    let w = spilled_view_words(VIEW_REACH);
    assert_eq!(
        &w[1..4],
        &[
            ldr_x_imm12(Gpr::X11, Gpr::SP, VIEW_REACH + 16),
            ldr_x_imm12(Gpr::X12, Gpr::SP, VIEW_REACH + 8),
            ldr_x_imm12(Gpr::X16, Gpr::SP, VIEW_REACH + 24),
        ]
    );
    assert_eq!(VIEW_REACH + 24, X_IMM12_MAX);

    let far = VIEW_REACH + 8;
    let w = spilled_view_words(far);
    let mut add = Vec::new();
    slot::sp_add(&mut add, Gpr::X17, far);
    let add = words(&add);
    assert_eq!(&w[..add.len()], &add[..]);
    let at = add.len() + 1;
    assert_eq!(
        &w[at..at + 3],
        &[
            ldr_x_imm12(Gpr::X11, Gpr::X17, 16),
            ldr_x_imm12(Gpr::X12, Gpr::X17, 8),
            ldr_x_imm12(Gpr::X16, Gpr::X17, 24),
        ]
    );
}

/// The view living in x0 and the cell in x1 cross over on the slow
/// arm without either being lost.
#[test]
fn crossed_argument_homes_are_staged_through_x17() {
    let a = alloc([(0, Gpr::X1), (1, Gpr::X0), (2, Gpr::X1)]);
    let inst = call(OP.func, vec![v(0), v(1)]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    assert!(try_emit(&mut bytes, &mut relocs, &inst, &a, &[], OP));
    let w = words(&bytes);
    let bl = relocs[0].byte_offset as usize / 4;
    assert_eq!(
        &w[bl - 3..=bl + 1],
        &[
            mov_x_reg(Gpr::X17, Gpr::X0),
            mov_x_reg(Gpr::X0, Gpr::X1),
            mov_x_reg(Gpr::X1, Gpr::X17),
            bl_imm26(0),
            mov_x_reg(Gpr::X1, Gpr::X0),
        ]
    );
}
