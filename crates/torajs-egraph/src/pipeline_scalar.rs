use torajs_core::ssa::Module;

use crate::pass_gates::{dump_after, gated_pass};
use crate::{
    alloc_null_fold, anynum, frem_narrow, late_gvn, merge_sroa, pass_timer, phi_promote,
    phi_thread, str_len_fold,
};

/// The passes between the egraph pass and the integer cloning: φ promotion
/// and what reads its promoted form, the number-box expansion, and the
/// scalar folds the interval analysis then sees.
pub(crate) fn promote_and_expand(module: &mut Module) {
    // Full mem2reg φ promotion — loop-carried / join-slot cells the
    // earlier passes left behind. AFTER the egraph pass (GVN /
    // elaborate never see the multi-def Copy it emits), before
    // rc_peephole (which treats Copy as rc-transparent).
    // `TORAJS_MEM2REG_PHI_OFF=1` skips (bisect gate).
    gated_pass("MEM2REG_PHI", module, phi_promote::promote_phi_slots);
    // Stack cells merged through one Copy (the inlined generator step
    // object) read field by field (`merge_sroa`): needs that Copy.
    gated_pass("MERGE_SROA", module, merge_sroa::replace_merged_cells);
    // a fresh `Array<Any>`'s null tests answer before the number lanes copy its loops
    gated_pass("ALLOC_NULL_FOLD", module, alloc_null_fold::fold);
    // The typed number-box nodes expand to the NaN-box bit operations
    // here: after φ promotion (the number flow through a loop cell is
    // read in the promoted form), before late_gvn and every pass that
    // matches the bit shapes. It is part of the lowering — codegen has
    // no rule for the nodes — so it has no off switch.
    // A loop's number-valued `any` cells run as scalar lanes in a
    // copy of the loop (`anynum`), before the nodes expand.
    // `TORAJS_ANYNUM_CELL_OFF=1` skips.
    gated_pass("ANYNUM_CELL", module, anynum::unbox_loop_cells);
    // `rc_inc_any` / `rc_dec_any` of a value every path has tested
    // as a number go (`anynum::rc_fold`). `TORAJS_ANYNUM_RC_OFF=1` skips.
    gated_pass("ANYNUM_RC", module, anynum::rc_fold::fold_number_rcs);
    pass_timer::timed("ANYNUM_EXPAND", || {
        anynum::expand::expand_number_nodes(module)
    });
    dump_after("ANYNUM_EXPAND", module);
    // Post-φ dominator GVN — the main egraph GVN ran before φ
    // promotion (it must not see multi-def Copies), so loop-carried
    // reads were opaque Loads to it and cross-block CSE of shapes
    // like mandelbrot's duplicated `zr * zr` never fired. This pass
    // re-runs a scoped GVN on the promoted form; entries touching
    // φ-web multi-def values ride a restricted EBB-chain scope (see
    // late_gvn.rs module doc). `TORAJS_LATE_GVN_OFF=1` skips.
    late_gvn::run(module);
    // A goto's `state = copy K; br head` jumps past the compare chain
    // its constant decides (`phi_thread`); needs the φ-destructed
    // copies, so after MEM2REG_PHI. `TORAJS_PHI_THREAD_OFF=1` skips.
    gated_pass("PHI_THREAD", module, phi_thread::thread_phi_constants);
    // frem truncation recovery (W3 C2, ann-width RFC §5.3) — narrows
    // the -0-insensitive float `%` shapes C1 minted (single-use frem
    // into an integral fcmp or an fptosi sink) back to srem, so the
    // interval analysis / float_demote below see the recovered int
    // loops directly. `TORAJS_FREM_NARROW_OFF=1` skips (bisect gate).
    gated_pass("FREM_NARROW", module, frem_narrow::narrow_frems);
    // Index checks a string's known length answers (`str_len_fold`).
    gated_pass("STR_LEN_FOLD", module, str_len_fold::fold_checks);
}
