//! Pass-1.5 boundary helpers split from `ssa_lower_inner.rs` — the
//! `Intrinsics` dispatch-table + boxed-adapter synthesize pair and the
//! `anon_stamp` snapshot builder, both consumed exactly once at the
//! seam between Pass 1 (fn/global registration) and Pass 2 (body
//! lowering). Extracted as the rotation-197 file-size sweep to keep
//! `ssa_lower_inner.rs` under the 500-line hard cap after rotation
//! 197 chunk 2 grew the parent past it. Verbatim moves.

use std::collections::HashMap;

use crate::ast::Ast;
use crate::ssa::{FuncId, Module};

/// The lowering tables the adapter synthesis and the owned tail copies
/// read: the lifted closure decls, the module scans, the checker's
/// expression types and the width analysis.
type AdapterTables<'a> = (
    &'a [(usize, FuncId)],
    &'a mut crate::ssa_lower_ctx_state::ModuleScans,
    &'a HashMap<crate::ast::ExprId, crate::check::Type>,
    &'a crate::num_width::WidthTable,
);

/// Pass-1.5 boundary — build the per-module `Intrinsics` dispatch table
/// then synthesize the boxed dual-entry adapters for every lifted-closure
/// / class-method body.
///
/// C3a-2 (RFC 20260704-any-method-call) — synthesize the boxed
/// dual-entry adapter per lifted closure body. Same freeze-point
/// constraint as the promise thunks: the module fn list must not
/// grow once per-fn lowering starts. Adapters never appear as
/// static call sites, so the `signatures` snapshot above staying
/// adapter-free is fine (their FnAddr refs carry their own sig).
// disjoint borrows of the lowering state under construction
#[allow(clippy::too_many_arguments)]
pub(super) fn build_intrinsics_and_boxed_entries(
    ast: &Ast,
    call_retargets: &crate::ssa_lower::CallRetargets,
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sigs: &mut crate::ssa::FnSigs,
    fn_sig_ids: &mut crate::ssa::id_hash::HashMap<FuncId, crate::ssa::SigId>,
    anon_stamp_pool: &crate::ssa_lower_anon_stamp::AnonStampPoolCell,
    class_name_to_tag: &HashMap<String, u32>,
    aliases: &HashMap<String, crate::ssa::Type>,
    arr_layouts: &crate::ssa::ArrLayouts,
    struct_layouts: &[Vec<(crate::ast::PropKey, crate::ssa::Type)>],
    env_drop_trivial_fid: (FuncId, crate::ssa::SigId),
    init_a: &crate::ssa_lower_intrinsics_init_a::InitA,
    init_b: &crate::ssa_lower_intrinsics_init_b::InitB,
    init_c: &crate::ssa_lower_intrinsics_init_c::InitC,
    init_d: &crate::ssa_lower_intrinsics_init_d::InitD,
    (closure_decls, scans, expr_types, widths): AdapterTables<'_>,
) -> (
    crate::ssa_lower::Intrinsics,
    HashMap<FuncId, (FuncId, crate::ssa::SigId)>,
) {
    let intrinsics = crate::ssa_lower_intrinsics_table::build(
        env_drop_trivial_fid,
        init_a,
        init_b,
        init_c,
        init_d,
    );
    crate::ssa_lower_regex_bake::matcher::synthesize(ast, module, fn_table, fn_sigs, fn_sig_ids);
    let (boxed_entries, rerouted) = crate::ssa_lower_boxed_entry::synthesize_boxed_entries(
        ast,
        call_retargets,
        module,
        fn_table,
        fn_sigs,
        fn_sig_ids,
        &crate::ssa_lower_boxed_entry::BoxedEntryIntrinsics {
            any_box: intrinsics.any_box,
            any_to_number: intrinsics.any_to_number,
            any_to_f64_slot: intrinsics.any_to_f64_slot,
            any_to_bool: intrinsics.any_to_bool,
            any_unbox_tag: intrinsics.any_unbox_tag,
            any_unbox_value: intrinsics.any_unbox_value,
            any_unbox_settle: intrinsics.any_unbox_settle,
            str_drop: intrinsics.str_drop,
            arr_alloc_any: intrinsics.arr_alloc_any,
            arr_any_push: intrinsics.arr_any_push,
            anyv_or_default: intrinsics.anyv_or_default,
            arr_mark_kind: intrinsics.arr_mark_kind,
            anyv_box_str_slot: intrinsics.anyv_box_str_slot,
        },
        anon_stamp_pool,
        class_name_to_tag,
        aliases,
        arr_layouts,
        struct_layouts,
        widths,
    );
    scans.receiver_rerouted = rerouted;
    crate::ssa_lower_boxed_entry::void_entry::synthesize(
        ast,
        module,
        fn_table,
        fn_sigs,
        fn_sig_ids,
        arr_layouts,
        &intrinsics,
    );
    // the owned tail copies clone the adapters just built
    scans.tail_own = crate::ssa_lower_tail_call::own::declare(
        ast,
        (closure_decls, expr_types),
        module,
        fn_table,
        fn_sig_ids,
        &boxed_entries,
    );
    (intrinsics, boxed_entries)
}

/// W-J Phase A1 (RFC 20260614-w-j-struct-reflect §3) — anon_sid_to_tag
/// snapshot for ObjectLit alloc stamping. Build at Pass 1.5 boundary
/// (just after collect_toplevel_globals) so the Pass 2 lowerers can
/// stamp `class_tag@+8` on anonymous ObjectLit allocations via the map.
///
/// MVP scope: sids visible at snapshot time get their stamp; sids
/// interned later inside Pass 2 (e.g. generic mono spawning a fresh
/// `{a:1}` shape per specialization) fall back to `unwrap_or(0)` and
/// stay anon-untagged. The downstream reflection consumers (Phase B+)
/// see those as "no struct layout" — graceful degradation, not a crash.
///
/// Tag space layout (must align with the class_layouts emit loop's
/// push order — A0 + this anon push both walk `struct_layouts.iter()
/// .enumerate().filter(|(idx,_)| !named_sids.contains(idx))`):
///   - [1 .. base]                                   = reserved (`tag_base`)
///   - [base+1 .. n_named]                           = named classes
///   - [n_named+1 .. n_named+n_anon] (per anon_idx)  = anonymous structs
///     Cycle visitor indexes class_layouts via `class_tag - 1`, so the
///     table is laid out by tag (`ssa_lower_module_metadata::anon::place`).
///     Under a unit's tags (`TORAJS_UNIT_TAGS`) `base` is the unit's
///     range, and the classes and shapes it lists keep their tags in it.
///
/// P1 rc bug 2026-07-23 fix — also return the Pass-1.5 snapshot boundary
/// so populate_class_layouts stays in sync with pool tag assignments.
/// Every sid appended past this index is Pass-2 territory: either fresh
/// (pool-assigned tag via append) or pool-agnostic (e.g. iter_next's
/// IteratorResult hardcodes class_tag=0, never looked up in
/// class_layouts). Emitting either shape in populate shifts anon indices
/// and breaks the pool's `next_tag_start = n_named + snapshot.len() + 1`
/// invariant.
pub(super) fn stamp_pool(
    (class_name_to_tag, ast, aliases): ClassInputs<'_>,
    (structs, arrs, sigs): ShapeInputs<'_>,
) -> (crate::ssa_lower_anon_stamp::AnonStampPoolCell, usize) {
    let sigs = &sigs[..];
    let t = crate::ssa::ShapeTables {
        structs,
        arrs,
        sigs,
    };
    let n_named = crate::ssa_lower_pass_0_5::named_tag_end(ast, class_name_to_tag);
    let anon_stamp_pool = crate::ssa_lower_anon_stamp::build_snapshot_pool(
        (class_name_to_tag, n_named),
        aliases,
        (t, ast.units.tags.as_deref()),
    );
    let struct_layouts_pass15_len = t.structs.len();
    (anon_stamp_pool, struct_layouts_pass15_len)
}

/// The class tags, the program and its type aliases.
type ClassInputs<'a> = (
    &'a HashMap<String, u32>,
    &'a Ast,
    &'a HashMap<String, crate::ssa::Type>,
);

/// The struct layouts, array element types and signatures interned so far.
type ShapeInputs<'a> = (
    &'a [Vec<(crate::ast::PropKey, crate::ssa::Type)>],
    &'a crate::ssa::ArrLayouts,
    &'a crate::ssa::FnSigs,
);

/// The names that denote the structs in `sids`.
pub(super) fn struct_names(
    aliases: &HashMap<String, crate::ssa::Type>,
    sids: &[crate::ssa::StructId],
) -> Vec<String> {
    let names: Vec<String> = (aliases.iter())
        .filter(|(_, t)| matches!(t, crate::ssa::Type::Obj(s) if sids.contains(s)))
        .map(|(n, _)| n.clone())
        .collect();
    // an empty answer reads as "no disagreement" and keeps the lowering
    debug_assert!(sids.is_empty() || !names.is_empty());
    names
}
