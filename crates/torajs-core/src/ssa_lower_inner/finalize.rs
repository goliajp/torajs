//! What `lower_inner` does to the module after the body passes: the
//! interner write-backs, the vtable / class layout metadata, and the
//! steps around them. Moved out of the parent whole.

use std::collections::HashMap;

use crate::ast::{Ast, PropKey};
use crate::ssa::{self, FuncId, Module, Type};
use crate::ssa_lower_call_vtable_dispatch::vd_bind;
use crate::ssa_lower_module_metadata_slot_abi::assert_vtable_slot_abi;
use crate::ssa_lower_pass_0_5::generic_views::GenericViews;

use super::callable_infra::CallableInfra;

/// What [`after_bodies`] takes besides the module and the two function
/// tables: the four tables it hands to [`finalize_module`] by value,
/// and the read-only state the steps consult.
pub(super) struct AfterBodiesParts<'a> {
    pub(super) arr_layouts: ssa::ArrLayouts,
    pub(super) fn_sigs: ssa::FnSigs,
    pub(super) struct_layouts: Vec<Vec<(PropKey, Type)>>,
    pub(super) baked_regex_buf: Vec<ssa::BakedRegexEntry>,
    pub(super) ast: &'a Ast,
    pub(super) class_name_to_tag: &'a HashMap<String, u32>,
    pub(super) aliases: &'a HashMap<String, Type>,
    pub(super) facts: &'a crate::ssa_lower::proofs::ProgramFactsRc,
    pub(super) infra: &'a CallableInfra,
    pub(super) scans: &'a crate::ssa_lower_ctx_state::ModuleScans,
    pub(super) stamp_pool: &'a crate::ssa_lower_anon_stamp::AnonStampPoolCell,
    pub(super) pass15_len: usize,
    pub(super) boxed_entries: &'a HashMap<FuncId, (FuncId, ssa::SigId)>,
}

/// Everything between the body passes and the cell-size check, in this
/// order: the object-return root mark, [`finalize_module`], the `then`
/// twins, and the closure-release settle.
pub(super) fn after_bodies(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sig_ids: &mut crate::ssa::id_hash::HashMap<FuncId, ssa::SigId>,
    parts: AfterBodiesParts<'_>,
) {
    let AfterBodiesParts {
        arr_layouts,
        mut fn_sigs,
        struct_layouts,
        baked_regex_buf,
        ast,
        class_name_to_tag,
        aliases,
        facts,
        infra,
        scans,
        stamp_pool,
        pass15_len,
        boxed_entries,
    } = parts;
    crate::ssa_lower_promise_thunk::obj_return::root_obj_return_mark(
        module,
        fn_table,
        &mut fn_sigs,
        fn_sig_ids,
    );

    finalize_module(
        module,
        ast,
        fn_table,
        fn_sig_ids,
        boxed_entries,
        (arr_layouts, fn_sigs, struct_layouts),
        baked_regex_buf,
        class_name_to_tag,
        (aliases, &facts.generic_views),
        (stamp_pool, pass15_len),
    );
    crate::ssa_lower_promise_thunk::twins::push_then_twins(
        boxed_entries,
        &infra.promise_thunks,
        module,
    );
    if scans.closure_releases.get() {
        crate::ssa_lower_emit_drop_value::closure::settle_releases(module);
    }
}

/// Interner write-backs + vtable / ClassLayoutMeta emit.
#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_module(
    module: &mut Module,
    ast: &Ast,
    fn_table: &crate::ssa::FnTable,
    fn_sig_ids: &crate::ssa::id_hash::HashMap<FuncId, ssa::SigId>,
    boxed_entries: &HashMap<FuncId, (FuncId, ssa::SigId)>,
    (arr_layouts, fn_sigs, struct_layouts): (
        ssa::ArrLayouts,
        ssa::FnSigs,
        Vec<Vec<(PropKey, Type)>>,
    ),
    baked_regex_buf: Vec<ssa::BakedRegexEntry>,
    class_name_to_tag: &HashMap<String, u32>,
    (aliases, views): (&HashMap<String, Type>, &GenericViews),
    snapshot: (&crate::ssa_lower_anon_stamp::AnonStampPoolCell, usize),
) {
    module.arr_layouts = arr_layouts;
    module.signatures = fn_sigs.into_rows();
    module.struct_layouts = struct_layouts;
    module.baked_regex_entries = baked_regex_buf;

    // T-24 vtables (per-class slot dispatch) + T-26.C named-class
    // ClassLayoutMeta + W-J Phase A0 anonymous-struct ClassLayoutMeta
    // — see [`crate::ssa_lower_module_metadata`] for the consolidated
    // builder docs.
    crate::ssa_lower_module_metadata_vtables::populate_vtables(ast, fn_table, module);
    // 507-02 — one slot, one ABI: the indirect call through a slot
    // takes ITS signature from a single owner, so the table is only
    // callable if every row agrees. Nothing else pins that; the
    // union-find that establishes it (`num_width::slot_abi`) is a
    // different pass with its own idea of which bodies share a slot.
    let ret_of = |f| Some(module.signatures[fn_sig_ids.get(&f)?.0 as usize].1);
    let layouts = &module.struct_layouts;
    let layout_of = |r: &str| crate::ssa_lower::proofs::row_layout(r, fn_table, ret_of, layouts);
    let sig = |f| Some(&module.signatures[fn_sig_ids.get(&f)?.0 as usize]);
    let sig_of = |r: &str, m: &str| crate::ssa_lower::proofs::row_sig((ast, fn_table), r, m, sig);
    let laid = views.laid(layout_of, sig_of);
    assert_vtable_slot_abi(ast, module, fn_sig_ids, (laid, fn_table));
    let generic_ids = crate::ssa_lower_module_metadata::populate_class_layouts(
        ast,
        fn_table,
        boxed_entries,
        class_name_to_tag,
        aliases,
        module,
        snapshot,
    );

    // W-J Phase A1 follow-up — append `ClassLayoutMeta` rows for
    // each Pass 2 fresh tag recorded in `anon_stamp_pool` (plain
    // anon sids + the 405-03 generic-factory rows, merged by tag).
    crate::ssa_lower_anon_stamp::append_fresh_class_layouts(
        snapshot.0,
        &generic_ids,
        class_name_to_tag,
        module,
    );
    vd_bind::bind(ast, module, fn_table, fn_sig_ids);
}
