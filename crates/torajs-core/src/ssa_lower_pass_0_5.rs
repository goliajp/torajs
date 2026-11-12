//! Pass 0.5 of `lower_inner` — register user-declared type aliases, run
//! the V3-05 two-phase TypeDecl resolution (placeholder sids → fill +
//! intern), assign each declared class a runtime tag (Phase H.1.b), and
//! init the mutable interner state threaded through Pass 1 / 2
//! (`aliases`, `arr_layouts`, `fn_sigs`, `baked_regex_buf`, `inst_memo`,
//! `generic_struct_decls`, `struct_layouts`, `class_sids`,
//! `class_name_to_tag`). Also folds in the `may_throw` fixed-point
//! collection that immediately preceded the TypeDecl walks in the
//! original Pass 0.5 block.
//!
//! Extracted from `lower_inner` (chunk 328): the returned [`Pass05`]
//! holder hands every binding back to `lower_inner` by name.

use crate::ast::{GenericStructDecls, PropKey};
use std::collections::{HashMap, HashSet};

pub(crate) mod arr_head_census;
mod class_field_width;
pub(crate) mod generic_views;
pub(crate) mod live_field_census;
mod type_decls;
pub(crate) mod value_class_census;
pub use value_class_census::queries::{
    constructor_reaches_code, value_class_inits, value_class_names, value_class_verdicts,
};

use crate::ast::{Ast, ExprId};
use crate::check_monomorph::MonoOutput;
use crate::ssa::{BakedRegexEntry, Module, Type};

pub(crate) struct Pass05 {
    pub aliases: HashMap<String, Type>,
    pub arr_layouts: crate::ssa::ArrLayouts,
    pub baked_regex_buf: Vec<BakedRegexEntry>,
    pub fn_sigs: crate::ssa::FnSigs,
    pub may_throw: HashSet<String>,
    pub facts: crate::ssa_lower::proofs::ProgramFactsRc,
    pub generic_struct_decls: GenericStructDecls,
    pub struct_layouts: Vec<Vec<(PropKey, Type)>>,
    pub inst_memo: crate::ssa_lower_parse_type::InstMemo,
    pub class_name_to_tag: HashMap<String, u32>,
}

pub(crate) fn run(
    expr_types: &HashMap<ExprId, crate::check::Type>,
    module: &mut Module,
    mono: &MonoOutput,
    (held_as_cells, scans): (&HashSet<String>, &crate::ssa_lower_ctx_state::ModuleScans),
) -> Pass05 {
    let (ast, num_f64_slots) = (&mono.mono_ast, &mono.widths);
    let widths = (num_f64_slots, &mono.call_retargets);
    let dead_twins = arr_head_census::unreachable_twin_exprs(ast, expr_types);
    let ctor_runs_code = crate::ast::dynamic_code::constructor_reaches_code(ast, expr_types, |e| {
        dead_twins.contains(e)
    });
    let live =
        live_field_census::program_live(ast, expr_types, widths, (&dead_twins, ctor_runs_code));
    let generic_views = generic_views::generic_views(ast, expr_types);
    let names = (&live, scans.proto_shadow.hook_written("hasInstance"));
    let throws = generic_views.may_throw_fns(ast, expr_types, num_f64_slots, names);
    let catch_types =
        crate::ast_throw_info::catch_types::infer(ast, expr_types, num_f64_slots, &live, &throws);
    let (may_throw, nonint_reads_run_code) = (throws.may_throw, throws.props_run_code);
    let arr_head_pinned =
        arr_head_census::program_pins_arr_head(ast, expr_types, &dead_twins, ctor_runs_code);
    let mut value_class_names =
        value_class_census::program_value_classes(ast, expr_types, &dead_twins, arr_head_pinned);
    value_class_names.retain(|(n, _)| !held_as_cells.contains(n));

    let layouts = std::mem::take(&mut module.struct_layouts);
    let mut d = type_decls::TypeDecls::resolve(ast, num_f64_slots, layouts);
    let value_inits = value_class_census::value_sids(
        &value_class_names,
        &d.aliases,
        &d.struct_layouts,
        ast,
        num_f64_slots,
    );
    d.arr_layouts.hold_in_place(value_inits.keys().copied());

    Pass05 {
        aliases: d.aliases,
        arr_layouts: d.arr_layouts,
        baked_regex_buf: Vec::new(),
        fn_sigs: d.fn_sigs,
        may_throw,
        facts: std::rc::Rc::new(crate::ssa_lower::proofs::ProgramFacts {
            arr_head_pinned,
            live,
            nonint_reads_run_code,
            value_classes: value_inits.keys().copied().collect(),
            value_inits,
            twins_unreachable: !dead_twins.is_empty(),
            ctor_runs_code,
            assigned: Default::default(),
            decl_reads: Default::default(),
            catch: catch_types,
            generic_views,
            asserted_from_any: crate::ssa_lower_toplevel_globals::var_seed::asserted_from_any(
                ast, expr_types,
            ),
        }),
        generic_struct_decls: d.generic_struct_decls,
        struct_layouts: d.struct_layouts,
        inst_memo: d.inst_memo,
        class_name_to_tag: class_tags(ast),
    }
}

/// Phase H.1.b — assign each declared class a runtime tag. Tags are
/// keyed by class name (not sid) because structurally identical classes
/// share a single sid via the intern table; keying by sid would
/// silently mis-route `__dispatch_<M>`. Tag 0 is reserved for "not a
/// class". Walk names in lexical order so codegen stays deterministic
/// across builds (HashMap iteration is unordered).
///
/// Named tags start after [`tag_base`]'s reserved rows.
fn class_tags(ast: &Ast) -> HashMap<String, u32> {
    let base = tag_base(ast);
    let mut class_names: Vec<&String> = ast.class_parents.keys().collect();
    class_names.sort();
    class_names
        .iter()
        .enumerate()
        .map(|(i, cname)| ((*cname).clone(), base + (i as u32) + 1))
        .collect()
}

/// The tags `[1..=base]` held back below the program's own: a
/// precompiled builtin unit owns that range, so code compiled before
/// the program was seen agrees with it on every tag. A unit compiled
/// on its own carries its base; otherwise it is read from
/// `TORAJS_TAG_BASE`, where only a decimal count counts and anything
/// else reads as 0, the layout every build had before.
pub(crate) fn tag_base(ast: &Ast) -> u32 {
    if let Some(unit) = &ast.units.unit {
        return unit.tag_base;
    }
    std::env::var("TORAJS_TAG_BASE")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
}

/// One past the highest named class tag: where the anonymous shapes'
/// tags begin.
pub(crate) fn named_tag_end(ast: &Ast, class_name_to_tag: &HashMap<String, u32>) -> u32 {
    tag_base(ast) + class_name_to_tag.len() as u32
}
