//! Side-table migration for a body clone: [`super::clone_body::BodyCloner`]
//! (the desugar passes' clones) and the generic specialization's
//! `deep_clone_stmt` ([`carry_pairs`]) share this one table list.
//!
//! The list holds every ExprId-keyed table whose mark changes what a
//! marked node means, so a copy without it would run differently: a
//! read that must raise, a write that must not, a node a later desugar
//! pass rewrites, a type the checker gives. It also holds the lowering
//! lanes `stack_array_literals`, `regex_result_props_unread`,
//! `regex_exec_record_callees` and `spread_filled_args`; the checker
//! reads `regex_exec_record_callees` too (it types `m.index` a number
//! on the lane), so a specialization keeps the typing its source has.
//!
//! Tables left off, and why:
//!
//! * read by desugar passes only, all run before any specialization:
//!   `field_init_names`, `class_expr_iife_calls`, `var_typed_inits`;
//!   `static_this_sites` is re-keyed by the one desugar clone that
//!   needs it (`desugar_classes_generic_twin`); `synth_strict_directives`
//!   is read by `tr fmt` alone, `jsx_origins` by the JSX desugar alone.
//! * filled by the checker under the clone's own ids as it checks the
//!   clone: `spec_throws`, `face_mismatch_lets`, `number_dicts`.
//! * module-scope sites, never inside a function body: `init_writes`,
//!   `init_write_targets`, `ns_binding_fields`.
//! * lowering lanes filled by the analyses that end the AST pipeline,
//!   after every desugar clone, so only a specialization meets them:
//!   `let_owned_elem_inits`, `view_slot_inits`, `view_home_exprs`,
//!   `split_length_only_seps`, `trim_length_only_calls`,
//!   `regex_match_len_callees`, `regex_replace_inline_callees`. Neither
//!   the checker nor any later pass reads them, and every lowering
//!   reader asks them of the clone's own ids, so all of a
//!   specialization's readers agree the mark is absent: the site lowers
//!   the general way, the same value on the slower lane.
//!   `regex_replace_inline_callees` could not simply be copied anyway:
//!   its value names the view twin of a lifted callback, and a
//!   specialization renames its lifted closures.
//!
//! ExprId-VALUED entries (`speculative_cm_rewrites`,
//! `objlit_computed_keys`, `cm_this_static_calls`, `guarded_writes`):
//! a value inside the cloned domain follows the mapping; a value
//! outside it is deep-cloned too — sharing one id across two bodies is
//! exactly the collision this module exists to prevent. Those run
//! FIRST, round by round over the pairs each deep clone adds (a key
//! nested in a key), and the keyed-copy pass snapshots pairs after
//! them so entries on a freshly-cloned value subtree migrate in the
//! same call.

use std::collections::HashMap;

use super::clone_body::BodyCloner;
use crate::ast::{Ast, ExprId};

/// A clone whose side tables [`carry_tables`] migrates.
pub(crate) trait TableCloner {
    /// The arena and the clone's `old → new` map.
    fn parts(&mut self) -> (&mut Ast, &HashMap<ExprId, ExprId>);
    /// A point [`Self::pairs_since`] reads the pairs added after.
    fn mark(&self) -> usize;
    /// The pairs added since `mark`, in clone order.
    fn pairs_since(&self, mark: usize) -> Vec<(ExprId, ExprId)>;
    /// Deep-clone `v`, an expression outside the cloned domain, its
    /// pairs joining the map; a node of the clone `v` holds stays mapped
    /// to the clone's copy.
    fn clone_side(&mut self, v: ExprId) -> ExprId;
}

impl TableCloner for BodyCloner<'_> {
    fn parts(&mut self) -> (&mut Ast, &HashMap<ExprId, ExprId>) {
        (&mut *self.ast, &self.map)
    }
    fn mark(&self) -> usize {
        self.ast.exprs.len()
    }
    fn pairs_since(&self, mark: usize) -> Vec<(ExprId, ExprId)> {
        sorted_pairs(&self.map, mark as u32)
    }
    fn clone_side(&mut self, v: ExprId) -> ExprId {
        self.clone_shared(v)
    }
}

/// A clone that lists its pairs (`deep_clone_stmt` / `deep_clone_expr`,
/// the generic specialization's), the list kept in step with the map.
struct PairCloner<'a> {
    ast: &'a mut Ast,
    pairs: &'a mut Vec<(ExprId, ExprId)>,
    map: HashMap<ExprId, ExprId>,
}

impl TableCloner for PairCloner<'_> {
    fn parts(&mut self) -> (&mut Ast, &HashMap<ExprId, ExprId>) {
        (&mut *self.ast, &self.map)
    }
    fn mark(&self) -> usize {
        self.pairs.len()
    }
    fn pairs_since(&self, mark: usize) -> Vec<(ExprId, ExprId)> {
        self.pairs[mark..].to_vec()
    }
    fn clone_side(&mut self, v: ExprId) -> ExprId {
        let from = self.pairs.len();
        let copy = crate::ssa_lower_deep_clone_expr::deep_clone_expr(self.ast, self.pairs, v);
        // a node of the body the side expression holds is copied again;
        // the body's copy stays the one the map names
        for &(old, new) in &self.pairs[from..] {
            self.map.entry(old).or_insert(new);
        }
        copy
    }
}

/// Copy every hit of the ExprId-keyed `table` to the cloned ids. An
/// empty table costs one check.
macro_rules! copy_map {
    ($ast:ident, $pairs:ident, $($table:ident).+) => {
        if !$ast.$($table).+.is_empty() {
            for (old, new) in &$pairs {
                if let Some(v) = $ast.$($table).+.get(old).cloned() {
                    $ast.$($table).+.insert(*new, v);
                }
            }
        }
    };
}

/// The set form of `copy_map`.
macro_rules! copy_set {
    ($ast:ident, $pairs:ident, $($table:ident).+) => {
        if !$ast.$($table).+.is_empty() {
            for (old, new) in &$pairs {
                if $ast.$($table).+.contains(old) {
                    $ast.$($table).+.insert(*new);
                }
            }
        }
    };
}

pub(crate) fn migrate(cloner: &mut BodyCloner<'_>) {
    carry_tables(cloner, true);
}

/// [`carry_tables`] for a clone that lists its pairs in `pairs`; the
/// pairs of every side expression it deep-clones join the list, so the
/// caller's later walks over it (lifted-closure renames, speculative
/// rewrites, stated type arguments) see those copies too. A generic
/// specialization and an any-widened clone rebuild their speculative
/// rewrites themselves (`check_monomorph_clone_tables::carry_speculative`).
pub(crate) fn carry_pairs(ast: &mut Ast, pairs: &mut Vec<(ExprId, ExprId)>) {
    let map = pairs.iter().copied().collect();
    carry_tables(&mut PairCloner { ast, pairs, map }, false);
}

/// Every side table's hits onto the cloned ids; with `speculative` the
/// `speculative_cm_rewrites` values too.
pub(crate) fn carry_tables(cloner: &mut impl TableCloner, speculative: bool) {
    // ExprId-valued tables first — may extend the map, and a round
    // walks the pairs the previous one's deep clones added.
    // Clone order, not hash order: `resolve_value` may deep-clone, and
    // the new exprs are minted in the order the pairs are walked.
    let mut round = cloner.pairs_since(0);
    while !round.is_empty() {
        let mark = cloner.mark();
        for (old, new) in &round {
            carry_valued(cloner, (*old, *new), speculative);
        }
        round = cloner.pairs_since(mark);
    }

    let pairs = cloner.pairs_since(0);
    let (ast, map) = cloner.parts();

    copy_map!(ast, pairs, fn_expr_self_names);
    copy_map!(ast, pairs, super_static_sites);
    // a `delete super.x` raises in every copy of the method it is in
    copy_set!(ast, pairs, super_delete_operands);
    copy_map!(ast, pairs, dstr_default_names);
    copy_map!(ast, pairs, ary_destr_groups);
    copy_map!(ast, pairs, asserted_targets);
    copy_map!(ast, pairs, iter_destr_srcs);
    copy_set!(ast, pairs, dstr_deferred_rest);
    copy_map!(ast, pairs, undeclared_reads);
    copy_set!(ast, pairs, module_foreign_reads);
    copy_set!(ast, pairs, self_name_writes);
    copy_set!(ast, pairs, const_writes);
    copy_set!(ast, pairs, tdz_reads);
    copy_set!(ast, pairs, with_fallthrough_idents);
    copy_set!(ast, pairs, spliced_uninit_inits);
    copy_map!(ast, pairs, call_type_args);
    copy_map!(ast, pairs, decl_type_params.news);
    copy_map!(ast, pairs, regex_parse_errors);
    copy_map!(ast, pairs, objlit_computed_accessors);
    copy_map!(ast, pairs, gen_fn_exprs);
    copy_set!(ast, pairs, objlit_method_exprs);
    copy_set!(ast, pairs, objlit_shorthand_proto_exprs);
    copy_set!(ast, pairs, objlit_cover_init_exprs);
    copy_set!(ast, pairs, objlit_dup_proto_exprs);
    copy_set!(ast, pairs, arrlit_trailing_comma_after_rest);
    copy_set!(ast, pairs, dstr_default_member_loads);
    copy_set!(ast, pairs, index_spelled_props);
    copy_set!(ast, pairs, await_value_reads);
    copy_set!(ast, pairs, fn_expr_exprs);
    copy_set!(ast, pairs, template_str_calls);
    // Its neighbour above marks the same `String(sub)` node from the
    // other side: `desugar_with` clones a value per guard arm, so a
    // NESTED `with` sees the clone, which without this is just a name
    // spelled `String` that the outer object answers.
    copy_set!(ast, pairs, synth_global_refs);
    copy_set!(ast, pairs, fnexpr_recv_faces);
    copy_set!(ast, pairs, fnexpr_recv_foreign_uses);
    copy_set!(ast, pairs, fn_shadowed_new);
    copy_set!(ast, pairs, fnexpr_bind_local_inits);
    copy_set!(ast, pairs, async_fn_value_exprs);
    copy_set!(ast, pairs, async_ssa.value_exprs);
    copy_set!(ast, pairs, async_ssa.return_calls);
    // the async desugar's own settle calls: a cloned body's are its
    // own too, and never reach a user's replacement of the static
    copy_set!(ast, pairs, synth_promise_static_calls);
    copy_set!(ast, pairs, await_yield_values);
    // The value names another expr of the same body: a cloned origin
    // gets the clone's id, one outside the clone keeps its own.
    for (old, new) in &pairs {
        if let Some(origin) = ast.yield_into_await_origins.get(old).copied() {
            let origin = map.get(&origin).copied().unwrap_or(origin);
            ast.yield_into_await_origins.insert(*new, origin);
        }
    }
    // An optional call keeps its chain base, a node under the call: the
    // cloned call is guarded by the cloned base.
    for (old, new) in &pairs {
        if let Some(base) = ast.optchain_calls.get(old).copied() {
            let base = map.get(&base).copied().unwrap_or(base);
            ast.optchain_calls.insert(*new, base);
        }
    }
    copy_set!(ast, pairs, stack_array_literals);
    copy_set!(ast, pairs, paren_optchains);
    copy_set!(ast, pairs, paren_target_values);
    copy_set!(ast, pairs, paren_optchain_calls);
    copy_set!(ast, pairs, regex_result_props_unread);
    copy_map!(ast, pairs, regex_exec_record_callees);
    copy_map!(ast, pairs, eval_var_sites);
    copy_set!(ast, pairs, escaped_use_strict);
    copy_set!(ast, pairs, new_target_fn_exprs);
    copy_set!(ast, pairs, implicit_rest_arrows);
    copy_set!(ast, pairs, param_destr_inits);
    copy_set!(ast, pairs, spread_filled_args);
    copy_map!(ast, pairs, rest_packed_sites);
    copy_set!(ast, pairs, rest_packed_from);
    copy_set!(ast, pairs, twin_body_exprs);
    copy_map!(ast, pairs, default_padded_argc);
    copy_map!(ast, pairs, default_undefined_slots);
    copy_set!(ast, pairs, arity_hole_args);
    copy_map!(ast, pairs, field_default_objlits);
    copy_set!(ast, pairs, lifted_init_assigns);
    copy_set!(ast, pairs, type_only_inits);
}

/// The ExprId-valued entries of one pair: the value follows the
/// mapping inside the cloned domain and is deep-cloned outside it.
fn carry_valued(cloner: &mut impl TableCloner, (old, new): (ExprId, ExprId), speculative: bool) {
    let ast = cloner.parts().0;
    let spec = match speculative {
        true => ast.speculative_cm_rewrites.get(&old).copied(),
        false => None,
    };
    let key = ast.objlit_computed_keys.get(&old).copied();
    let this_static = ast.cm_this_static_calls.get(&old).copied();
    let guard = ast.guarded_writes.get(&old).copied();
    if let Some(v) = spec {
        let v2 = resolve_value(cloner, v);
        cloner.parts().0.speculative_cm_rewrites.insert(new, v2);
    }
    if let Some(v) = key {
        let v2 = resolve_value(cloner, v);
        cloner.parts().0.objlit_computed_keys.insert(new, v2);
    }
    if let Some(v) = this_static {
        let v2 = resolve_value(cloner, v);
        cloner.parts().0.cm_this_static_calls.insert(new, v2);
    }
    if let Some(v) = guard {
        let v2 = resolve_value(cloner, v);
        cloner.parts().0.guarded_writes.insert(new, v2);
    }
}

/// The map's pairs whose clone was minted at or after `from`, in clone
/// order.
fn sorted_pairs(map: &HashMap<ExprId, ExprId>, from: u32) -> Vec<(ExprId, ExprId)> {
    let mut pairs: Vec<(ExprId, ExprId)> = (map.iter())
        .filter(|(_, n)| n.0 >= from)
        .map(|(o, n)| (*o, *n))
        .collect();
    pairs.sort_unstable_by_key(|(_, n)| n.0);
    pairs
}

fn resolve_value(cloner: &mut impl TableCloner, v: ExprId) -> ExprId {
    match cloner.parts().1.get(&v) {
        Some(mapped) => *mapped,
        None => cloner.clone_side(v),
    }
}
