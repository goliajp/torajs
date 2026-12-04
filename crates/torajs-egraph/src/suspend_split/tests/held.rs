//! Which frame word reports a value the body holds at a suspension:
//! the word of the cell it crossed in, while nothing writes the cell
//! before the park.

use super::*;

/// `let s = make(); await null; use(s)` with `s` in a stack cell; the
/// suspension holds `s` as the lowering read it, or as the e-graph
/// forwarded the stored value; `rewritten` stores another value in the
/// cell between that read and the suspension.
fn held_local(forwarded: bool, rewritten: bool) -> Vec<Vec<trace::Word>> {
    let (mut f, _, _) = body(Type::Void, &[]);
    let b = f.blocks[0].id;
    let slot = f.append_inst(b, InstKind::Alloca(Type::Str), Type::Ptr, None);
    let s = f.append_inst(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(51)),
            vec![],
        ),
        Type::Str,
        None,
    );
    f.append_void(
        b,
        InstKind::Store(Operand::Value(s), Operand::Value(slot), 0),
    );
    let held = if forwarded {
        s
    } else {
        let read = InstKind::Load(Type::Str, Operand::Value(slot), 0);
        f.append_inst(b, read, Type::Str, None)
    };
    if rewritten {
        let other = f.append_inst(
            b,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(52)),
                vec![],
            ),
            Type::Str,
            None,
        );
        f.append_void(
            b,
            InstKind::Store(Operand::Value(other), Operand::Value(slot), 0),
        );
    }
    f.append_void(b, direct(vec![Operand::Value(held)]));
    let read = InstKind::Load(Type::Str, Operand::Value(slot), 0);
    let after = f.append_inst(b, read, Type::Str, None);
    f.append_void(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(50)),
            vec![Operand::Value(after)],
        ),
    );
    f.set_term(b, Terminator::Ret(None));
    split_function(&mut f, &sfn(0, 7), &RT).0
}

/// A value the body owns at a point is reported from the frame word of
/// the cell it crosses in, whether the lowering's read of the cell
/// survived or the e-graph forwarded the stored value to it; a cell
/// written after the read holds something else and is not reported.
#[test]
fn a_held_value_is_found_in_the_frame_word_of_its_cell() {
    let word = vec![vec![(FRAME_PARAMS_OFF, false)]];
    assert_eq!(held_local(false, false), word);
    assert_eq!(held_local(true, false), word);
    assert_eq!(held_local(false, true), vec![Vec::<trace::Word>::new()]);
}

/// `s` in a cell whose address escapes (so the cell lives in the
/// frame), read and held at the suspension; `called` makes a call
/// between the read and the park, which may write through the address.
fn held_in_moved_cell(called: bool) -> Vec<Vec<trace::Word>> {
    let (mut f, _, _) = body(Type::Void, &[]);
    let b = f.blocks[0].id;
    let slot = f.append_inst(b, InstKind::Alloca(Type::Str), Type::Ptr, None);
    let s = f.append_inst(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(51)),
            vec![],
        ),
        Type::Str,
        None,
    );
    f.append_void(
        b,
        InstKind::Store(Operand::Value(s), Operand::Value(slot), 0),
    );
    f.append_void(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(53)),
            vec![Operand::Value(slot)],
        ),
    );
    let read = InstKind::Load(Type::Str, Operand::Value(slot), 0);
    let held = f.append_inst(b, read, Type::Str, None);
    if called {
        f.append_void(
            b,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(54)),
                vec![],
            ),
        );
    }
    f.append_void(b, direct(vec![Operand::Value(held)]));
    f.set_term(b, Terminator::Ret(None));
    split_function(&mut f, &sfn(0, 7), &RT).0
}

/// A value read from a cell that lives in the frame is reported from
/// that word only when nothing between the read and the park may write
/// it: a call may, through the address the cell gave out.
#[test]
fn a_frame_cell_written_after_the_read_is_not_reported() {
    let word = vec![vec![(FRAME_PARAMS_OFF, false)]];
    assert_eq!(held_in_moved_cell(false), word);
    assert_eq!(held_in_moved_cell(true), vec![Vec::<trace::Word>::new()]);
}

/// `s` stored into a cell on one arm of a branch only, the cell holding
/// another value on the other arm, and held at a suspension after the
/// join: the store does not dominate the park, so the cell's word is
/// not known to hold `s` there and is not reported.
#[test]
fn a_store_on_one_arm_does_not_report_the_cell() {
    let (mut f, _, _) = body(Type::Void, &[]);
    let entry = f.blocks[0].id;
    let (arm, join) = (f.add_block(), f.add_block());
    let slot = f.append_inst(entry, InstKind::Alloca(Type::Str), Type::Ptr, None);
    let other = f.append_inst(
        entry,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(52)),
            vec![],
        ),
        Type::Str,
        None,
    );
    f.append_void(
        entry,
        InstKind::Store(Operand::Value(other), Operand::Value(slot), 0),
    );
    let s = f.append_inst(
        entry,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(51)),
            vec![],
        ),
        Type::Str,
        None,
    );
    let c = f.append_inst(
        entry,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(55)),
            vec![],
        ),
        Type::Bool,
        None,
    );
    f.set_term(
        entry,
        Terminator::CondBr {
            cond: Operand::Value(c),
            then_blk: arm,
            else_blk: join,
        },
    );
    f.append_void(
        arm,
        InstKind::Store(Operand::Value(s), Operand::Value(slot), 0),
    );
    f.set_term(arm, Terminator::Br(join));
    f.append_void(join, direct(vec![Operand::Value(s)]));
    let read = InstKind::Load(Type::Str, Operand::Value(slot), 0);
    let after = f.append_inst(join, read, Type::Str, None);
    f.append_void(
        join,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(50)),
            vec![Operand::Value(after)],
        ),
    );
    f.set_term(join, Terminator::Ret(None));
    let (words, _) = split_function(&mut f, &sfn(0, 7), &RT);
    assert_eq!(words, vec![Vec::<trace::Word>::new()]);
}
