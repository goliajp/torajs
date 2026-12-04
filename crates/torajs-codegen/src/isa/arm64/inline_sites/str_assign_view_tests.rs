use torajs_core::ssa::id_hash::HashMap;
use torajs_core::ssa::{FuncId, Operand, ValueId};

use super::*;
use crate::isa::arm64::enc::cbz_x;
use crate::isa::arm64::slot;

const OP: StrAssignView = StrAssignView { func: FuncId(7) };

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

/// The old cell in x19, the result in x20, and the view value 1 in
/// `view`, with a frame slot at offset 0 when `on_stack`.
fn alloc(view: Gpr, on_stack: bool) -> Assignment {
    let slots = if on_stack {
        HashMap::from_iter([(1, 0)])
    } else {
        HashMap::default()
    };
    Assignment::from_parts(
        HashMap::from_iter([
            (0, Reg::Gpr(Gpr::X19)),
            (1, Reg::Gpr(view)),
            (2, Reg::Gpr(Gpr::X20)),
        ]),
        slots,
        32,
        0,
        true,
    )
}

fn emit(a: &Assignment, saves: &[(Reg, u32)]) -> Option<(Vec<u32>, Vec<Reloc>)> {
    let inst = call(OP.func, vec![v(0), v(1)]);
    let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
    try_emit(&mut bytes, &mut relocs, &inst, a, saves, OP).then(|| (words(&bytes), relocs))
}

#[test]
fn only_the_kernel_on_two_values_matches() {
    assert!(OP.matches(&call(OP.func, vec![v(0), v(1)]).kind));
    assert!(!OP.matches(&call(FuncId(8), vec![v(0), v(1)]).kind));
    assert!(!OP.matches(&call(OP.func, vec![Operand::ConstPtrNull, v(1)]).kind));
}

/// A view the frame does not hold may be the static `undefined` view,
/// which only the kernel answers: the site leaves it to the plain call.
#[test]
fn a_view_off_the_frame_takes_the_plain_call() {
    assert!(emit(&alloc(Gpr::X21, false), &[]).is_none());
}

/// The inline arm reads the view and the cell and writes nothing
/// before its last check; only the slow arm stores the saves and calls.
#[test]
fn checks_come_before_writes_and_the_call_is_on_the_slow_arm() {
    let saves = [(Reg::Gpr(Gpr::X6), 24)];
    let (w, relocs) = emit(&alloc(Gpr::X21, true), &saves).expect("a frame view opens inline");
    let slow = relocs[0].byte_offset as usize / 4 - 4;
    assert_eq!(w[0], cbz_x(Gpr::X19, (slow * 4) as i32));
    assert_eq!(w[1], ldr_x_imm12(Gpr::X11, Gpr::X21, 16));
    assert_eq!(w[2], ldr_x_imm12(Gpr::X12, Gpr::X21, 8));
    assert_eq!(w[3], ldr_x_imm12(Gpr::X16, Gpr::X21, 24));
    let first_store = w
        .iter()
        .position(|&x| x == str_w_imm12(Gpr::X12, Gpr::X19, STR_LEN_OFF as u32))
        .expect("the new length is stored");
    let class = w
        .iter()
        .position(|&x| x == cmp_imm(Gpr::X17, STR_POOL_MIN_TAG as u16))
        .expect("the class check");
    let width = w
        .iter()
        .position(|&x| x == cmp_imm(Gpr::X12, MAX_INLINE_BYTES))
        .expect("the length check");
    assert!(class < first_store && width < first_store);
    assert_eq!(relocs.len(), 1);
    let mut save = Vec::new();
    slot::sp_str_x(&mut save, Gpr::X6, 24);
    assert_eq!(words(&save), [w[slow]], "the slow arm starts with the save");
    let bl = relocs[0].byte_offset as usize / 4;
    assert_eq!(
        &w[bl - 3..=bl + 1],
        &[
            mov_x_reg(Gpr::X17, Gpr::X21),
            mov_x_reg(Gpr::X0, Gpr::X19),
            mov_x_reg(Gpr::X1, Gpr::X17),
            bl_imm26(0),
            mov_x_reg(Gpr::X20, Gpr::X0),
        ]
    );
}

/// The copy writes through a scratch copy of the cell, so the cell
/// itself is what the inline arm answers.
#[test]
fn the_inline_arm_answers_the_old_cell() {
    let (w, relocs) = emit(&alloc(Gpr::X21, true), &[]).expect("a frame view opens inline");
    let slow = relocs[0].byte_offset as usize / 4 - 3;
    assert_eq!(w[slow - 2], mov_x_reg(Gpr::X20, Gpr::X19));
    assert!(w.contains(&mov_x_reg(Gpr::X16, Gpr::X19)));
}
