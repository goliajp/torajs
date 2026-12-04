//! The capture boxes a suspension holds: found in a frame word whichever
//! way the box pointer crossed, reported as the box, and carried
//! unchanged through the e-graph's elaboration.

use super::*;

/// `let b = box(); [split] await null; drop(b)`: the box made in the
/// block of the suspension, or in an earlier one (`apart`), and released
/// after it, as a cancelled frame's exit does.
fn box_across(apart: bool, used_after: bool) -> Vec<Vec<trace::Word>> {
    let (mut f, _, _) = body(Type::Void, &[]);
    let entry = f.blocks[0].id;
    let b = f.append_inst(
        entry,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(60)),
            vec![],
        ),
        Type::Ptr,
        None,
    );
    let at = if apart {
        let next = f.add_block();
        f.set_term(entry, Terminator::Br(next));
        next
    } else {
        entry
    };
    let susp = InstKind::Suspend(
        SuspendKind::Await,
        SuspendLane::Direct,
        Operand::ConstI64(0),
        Vec::new(),
        vec![Operand::Value(b)],
    );
    f.append_void(at, susp);
    if used_after {
        f.append_void(
            at,
            InstKind::Call(
                torajs_core::ssa::CallTarget::post_settle(FuncId(61)),
                vec![Operand::Value(b)],
            ),
        );
    }
    f.set_term(at, Terminator::Ret(None));
    split_function(&mut f, &sfn(0, 7), &RT).0
}

/// The box pointer crosses in a frame word: from its own slot when the
/// box was made in the suspension's block, from the copy read in that
/// block when it was made before; either way the word is marked a box.
#[test]
fn a_held_box_is_found_in_a_frame_word_and_marked() {
    for apart in [false, true] {
        let words = box_across(apart, true);
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].len(), 1, "apart: {apart}");
        assert!(words[0][0].1, "apart: {apart}");
    }
}

/// A box the body holds at a suspension but keeps in no frame word
/// would leak with a collected frame: the split refuses to go on.
#[test]
#[should_panic(expected = "keeps it in no frame word")]
fn a_held_box_that_crosses_in_no_word_stops_the_split() {
    box_across(true, false);
}

/// A box word is read, skipped when null (an edge the collector cut)
/// and otherwise visited as the box, its value-word pointer less the
/// header.
#[test]
fn the_trace_reports_a_box_word_as_the_box() {
    use torajs_core::ssa::capture_box::VALUE_OFF;
    let mut t = Function::new("__async_trace_t", Type::Void);
    for n in ["frame", "visit", "ctx"] {
        t.add_param(Type::Ptr, n);
    }
    let b = t.add_block();
    t.set_term(b, Terminator::Ret(None));
    points::add_points(&mut t, &[vec![(64, false), (72, true)]], RT.visit_sig);
    let insts: Vec<&InstKind> = (t.blocks.iter().flat_map(|b| &b.insts))
        .map(|i| &i.kind)
        .collect();
    let visits = insts
        .iter()
        .filter(|k| matches!(k, InstKind::CallIndirect(..)))
        .count();
    assert_eq!(visits, 2);
    let null_tests = (insts.iter())
        .filter(|k| matches!(k, InstKind::ICmp(IPred::Ne, _, Operand::ConstPtrNull)))
        .count();
    assert_eq!(null_tests, 1, "only the box word is tested for null");
    let steps_back = (insts.iter())
        .filter(|k| matches!(k, InstKind::BinOp(BinOp::Sub, _, Operand::ConstI64(o)) if *o == VALUE_OFF))
        .count();
    assert_eq!(steps_back, 1);
    // every block the trace grew ends somewhere
    assert!((t.blocks.iter()).all(|b| !matches!(b.term, Terminator::Unreachable)));
}

/// Elaboration rebuilds a suspension through the e-graph's canonical
/// values: the box list keeps its length and order, each entry mapped.
#[test]
fn elaboration_keeps_the_box_list() {
    use crate::egraph::Egraph;
    use torajs_core::ssa::dominator::DominatorTree;
    use torajs_core::ssa::loop_analysis::LoopAnalysis;
    let (mut f, _, _) = body(Type::Void, &[]);
    let b = f.blocks[0].id;
    let x = f.append_inst(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(60)),
            vec![],
        ),
        Type::Ptr,
        None,
    );
    let y = f.append_inst(
        b,
        InstKind::Call(
            torajs_core::ssa::CallTarget::post_settle(FuncId(62)),
            vec![],
        ),
        Type::Ptr,
        None,
    );
    let alias = f.append_inst(b, InstKind::Identity(Operand::Value(x)), Type::Ptr, None);
    let boxes = vec![Operand::Value(y), Operand::Value(alias)];
    let held = vec![Operand::Value(x)];
    let susp = InstKind::Suspend(
        SuspendKind::Await,
        SuspendLane::Direct,
        Operand::ConstI64(0),
        held,
        boxes,
    );
    f.append_void(b, susp);
    f.set_term(b, Terminator::Ret(None));
    let dom = DominatorTree::compute(&f);
    let lp = LoopAnalysis::compute(&f, &dom);
    let mut eg = Egraph::new(f.values.len());
    let (out, _) = crate::elaborate::elaborate(&f, &dom, &lp, &mut eg);
    let kept = (out.blocks.iter().flat_map(|b| &b.insts)).find_map(|i| match &i.kind {
        InstKind::Suspend(_, _, _, held, boxes) => Some((held.clone(), boxes.clone())),
        _ => None,
    });
    let (held, boxes) = kept.expect("the suspension survives elaboration");
    assert_eq!(held, vec![Operand::Value(x)]);
    assert_eq!(boxes, vec![Operand::Value(y), Operand::Value(x)]);
}
