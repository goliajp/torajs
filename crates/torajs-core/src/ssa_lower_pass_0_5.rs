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
    pub may_throw: crate::ssa_lower::throw_calls::Predicted,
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
    let layouts = std::mem::take(&mut module.struct_layouts);
    let mut d = type_decls::TypeDecls::resolve(ast, num_f64_slots, layouts);
    // the may-throw scan asks which reads go by name over the named
    // layouts just resolved, as the lowering asks it
    let open_spreads = std::cell::OnceCell::new();
    let cross = crate::ssa_lower::proofs::crossed::Cross {
        ast,
        expr_types,
        aliases: &d.aliases,
        struct_layouts: &d.struct_layouts,
        open: &open_spreads,
    };
    let names = (&live, scans.proto_shadow.hook_written("hasInstance"));
    let throws = generic_views.may_throw_fns(ast, expr_types, num_f64_slots, (names, &cross));
    let catch_types = crate::ast_throw_info::catch_types::infer(
        ast,
        expr_types,
        num_f64_slots,
        &live,
        (&throws, &cross),
    );
    let may_throw =
        crate::ssa_lower::throw_calls::Predicted::new(throws.may_throw, throws.props_run_code)
            .with_interim(throws.interim);
    let arr_head_pinned =
        arr_head_census::program_pins_arr_head(ast, expr_types, &dead_twins, ctor_runs_code);
    let mut value_class_names =
        value_class_census::program_value_classes(ast, expr_types, &dead_twins, arr_head_pinned);
    value_class_names.retain(|(n, _)| !held_as_cells.contains(n));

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
            value_classes: value_inits.keys().copied().collect(),
            value_inits,
            twins_unreachable: !dead_twins.is_empty(),
            ctor_runs_code,
            compiles_strings: ast.compiles_strings,
            assigned: Default::default(),
            decl_reads: Default::default(),
            catch: catch_types,
            generic_views,
            asserted_from_any: crate::ssa_lower_toplevel_globals::var_seed::asserted_from_any(
                ast, expr_types,
            ),
            open_spreads,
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
/// Named tags start after [`tag_base`]'s reserved rows; under a unit's
/// tags (`TORAJS_UNIT_TAGS`) a class the unit declares keeps the unit's
/// tag, and the rest follow in the same order.
fn class_tags(ast: &Ast) -> HashMap<String, u32> {
    let base = tag_base(ast);
    let unit = ast.units.tags.as_deref();
    let mut class_names: Vec<&String> = ast.class_parents.keys().collect();
    class_names.sort();
    let mut next = base;
    let mut tags = HashMap::with_capacity(class_names.len());
    for cname in class_names {
        let tag = match unit.and_then(|u| u.named.get(cname)) {
            Some(&t) => t,
            None => {
                next += 1;
                next
            }
        };
        tags.insert(cname.clone(), tag);
    }
    tags
}

/// The tags `[1..=base]` held back below the program's own: a
/// precompiled builtin unit owns that range, so code compiled before
/// the program was seen agrees with it on every tag. A unit compiled
/// on its own carries its base, and a program compiled against a
/// unit's tags takes the unit's range; otherwise it is read from
/// `TORAJS_TAG_BASE`, where only a decimal count counts and anything
/// else reads as 0, the layout every build had before.
pub(crate) fn tag_base(ast: &Ast) -> u32 {
    if let Some(unit) = &ast.units.unit {
        return unit.tag_base;
    }
    if let Some(tags) = &ast.units.tags {
        return tags.last;
    }
    std::env::var("TORAJS_TAG_BASE")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
}

/// The last tag before the anonymous shapes: the %Proxy% constructor
/// object's when the program reads it as a value, else [`named_top`].
pub(crate) fn named_tag_end(ast: &Ast, class_name_to_tag: &HashMap<String, u32>) -> u32 {
    proxy_ctor_tag(ast, class_name_to_tag).unwrap_or_else(|| named_top(ast, class_name_to_tag))
}

/// The tag of the %Proxy% constructor object in a program that reads
/// it as a value: one past the named classes, before the anonymous
/// shapes, so it stays inside the class registry like any class.
pub(crate) fn proxy_ctor_tag(ast: &Ast, class_name_to_tag: &HashMap<String, u32>) -> Option<u32> {
    crate::ssa_lower_ident_proxy::reads_value(ast).then(|| named_top(ast, class_name_to_tag) + 1)
}

/// The highest named class tag, or [`tag_base`] when it is higher.
fn named_top(ast: &Ast, class_name_to_tag: &HashMap<String, u32>) -> u32 {
    let top = class_name_to_tag.values().copied().max().unwrap_or(0);
    tag_base(ast).max(top)
}
