//! Side-table migration for [`super::clone_body::BodyCloner`] (RFC
//! 20260804-method-rebind-generic-body blade 1).
//!
//! Every ExprId-keyed side table on [`Ast`] gets its hits copied to
//! the cloned ids. Tables filled by later pipeline stages are empty
//! (or hold no cloned-domain ids) at the clone point — copying is a
//! no-op there, so the walk covers ALL ExprId-keyed tables rather
//! than a hand-picked "filled by now" subset that would rot when a
//! new parser-stage table lands.
//!
//! ExprId-VALUED entries (`speculative_cm_rewrites`,
//! `objlit_computed_keys`, `guarded_writes`): a value inside the cloned domain follows
//! the mapping; a value outside it is deep-cloned too — sharing one
//! id across two bodies is exactly the collision this module exists
//! to prevent. Those run FIRST: the deep clone extends the mapping,
//! and the keyed-copy pass snapshots pairs after it so entries on a
//! freshly-cloned value subtree migrate in the same call.

use super::clone_body::BodyCloner;
use crate::ast::ExprId;

/// Copy every hit of the ExprId-keyed `table` to the cloned ids. An
/// empty table costs one check.
macro_rules! copy_map {
    ($cloner:ident, $pairs:ident, $($table:ident).+) => {
        if !$cloner.ast.$($table).+.is_empty() {
            for (old, new) in &$pairs {
                if let Some(v) = $cloner.ast.$($table).+.get(old).cloned() {
                    $cloner.ast.$($table).+.insert(*new, v);
                }
            }
        }
    };
}

/// The set form of `copy_map`.
macro_rules! copy_set {
    ($cloner:ident, $pairs:ident, $($table:ident).+) => {
        if !$cloner.ast.$($table).+.is_empty() {
            for (old, new) in &$pairs {
                if $cloner.ast.$($table).+.contains(old) {
                    $cloner.ast.$($table).+.insert(*new);
                }
            }
        }
    };
}

pub(crate) fn migrate(cloner: &mut BodyCloner<'_>) {
    // ExprId-valued tables first — may extend cloner.map.
    // Clone order (new ids are minted in sequence), not hash order:
    // `resolve_value` may deep-clone, and those new exprs land in this order.
    let mut seed: Vec<(ExprId, ExprId)> = cloner.map.iter().map(|(o, n)| (*o, *n)).collect();
    seed.sort_unstable_by_key(|(_, n)| n.0);
    for (old, new) in &seed {
        if let Some(v) = cloner.ast.speculative_cm_rewrites.get(old).copied() {
            let v2 = resolve_value(cloner, v);
            cloner.ast.speculative_cm_rewrites.insert(*new, v2);
        }
        if let Some(v) = cloner.ast.objlit_computed_keys.get(old).copied() {
            let v2 = resolve_value(cloner, v);
            cloner.ast.objlit_computed_keys.insert(*new, v2);
        }
        if let Some(v) = cloner.ast.cm_this_static_calls.get(old).copied() {
            let v2 = resolve_value(cloner, v);
            cloner.ast.cm_this_static_calls.insert(*new, v2);
        }
        if let Some(v) = cloner.ast.guarded_writes.get(old).copied() {
            let v2 = resolve_value(cloner, v);
            cloner.ast.guarded_writes.insert(*new, v2);
        }
    }

    let mut pairs: Vec<(ExprId, ExprId)> = cloner.map.iter().map(|(o, n)| (*o, *n)).collect();
    pairs.sort_unstable_by_key(|(_, n)| n.0);

    copy_map!(cloner, pairs, fn_expr_self_names);
    copy_map!(cloner, pairs, super_static_sites);
    copy_map!(cloner, pairs, dstr_default_names);
    copy_map!(cloner, pairs, ary_destr_groups);
    copy_map!(cloner, pairs, asserted_targets);
    copy_map!(cloner, pairs, iter_destr_srcs);
    copy_set!(cloner, pairs, dstr_deferred_rest);
    copy_map!(cloner, pairs, undeclared_reads);
    copy_set!(cloner, pairs, module_foreign_reads);
    copy_set!(cloner, pairs, self_name_writes);
    copy_set!(cloner, pairs, const_writes);
    copy_set!(cloner, pairs, tdz_reads);
    copy_set!(cloner, pairs, with_fallthrough_idents);
    copy_set!(cloner, pairs, spliced_uninit_inits);
    copy_map!(cloner, pairs, call_type_args);
    copy_map!(cloner, pairs, decl_type_params.news);
    copy_map!(cloner, pairs, regex_parse_errors);
    copy_map!(cloner, pairs, objlit_computed_accessors);
    copy_map!(cloner, pairs, gen_fn_exprs);
    copy_set!(cloner, pairs, objlit_method_exprs);
    copy_set!(cloner, pairs, objlit_shorthand_proto_exprs);
    copy_set!(cloner, pairs, objlit_cover_init_exprs);
    copy_set!(cloner, pairs, objlit_dup_proto_exprs);
    copy_set!(cloner, pairs, arrlit_trailing_comma_after_rest);
    copy_set!(cloner, pairs, dstr_default_member_loads);
    copy_set!(cloner, pairs, index_spelled_props);
    copy_set!(cloner, pairs, await_value_reads);
    copy_set!(cloner, pairs, fn_expr_exprs);
    copy_set!(cloner, pairs, template_str_calls);
    // Its neighbour above marks the same `String(sub)` node from the
    // other side, and the two have to travel together: `desugar_with`
    // clones a value expression per guard arm, so a NESTED `with` sees
    // the clone rather than the original. Without this the clone is
    // just a name spelled `String`, and the outer object answers it.
    copy_set!(cloner, pairs, synth_global_refs);
    copy_set!(cloner, pairs, fnexpr_recv_faces);
    copy_set!(cloner, pairs, fnexpr_recv_foreign_uses);
    copy_set!(cloner, pairs, fn_shadowed_new);
    copy_set!(cloner, pairs, fnexpr_bind_local_inits);
    copy_set!(cloner, pairs, async_fn_value_exprs);
    copy_set!(cloner, pairs, async_sm_value_exprs);
    copy_set!(cloner, pairs, async_ssa.value_exprs);
    copy_set!(cloner, pairs, async_ssa.return_calls);
    // the async desugar's own settle calls: a cloned body's are its
    // own too, and never reach a user's replacement of the static
    copy_set!(cloner, pairs, synth_promise_static_calls);
    copy_set!(cloner, pairs, await_yield_values);
    // The value names another expr of the same body: a cloned origin
    // gets the clone's id, one outside the clone keeps its own.
    for (old, new) in &pairs {
        if let Some(origin) = cloner.ast.yield_into_await_origins.get(old).copied() {
            let origin = cloner.map.get(&origin).copied().unwrap_or(origin);
            cloner.ast.yield_into_await_origins.insert(*new, origin);
        }
    }
    // An optional call keeps its chain base, a node under the call: the
    // cloned call is guarded by the cloned base.
    for (old, new) in &pairs {
        if let Some(base) = cloner.ast.optchain_calls.get(old).copied() {
            let base = cloner.map.get(&base).copied().unwrap_or(base);
            cloner.ast.optchain_calls.insert(*new, base);
        }
    }
    copy_set!(cloner, pairs, stack_array_literals);
    copy_set!(cloner, pairs, paren_optchains);
    copy_set!(cloner, pairs, paren_target_values);
    copy_set!(cloner, pairs, paren_optchain_calls);
    copy_set!(cloner, pairs, regex_result_props_unread);
    copy_map!(cloner, pairs, regex_exec_record_callees);
    copy_map!(cloner, pairs, eval_var_sites);
    copy_set!(cloner, pairs, escaped_use_strict);
    copy_set!(cloner, pairs, new_target_fn_exprs);
    copy_set!(cloner, pairs, implicit_rest_arrows);
    copy_set!(cloner, pairs, param_destr_inits);
    copy_set!(cloner, pairs, spread_filled_args);
    copy_map!(cloner, pairs, rest_packed_sites);
    copy_set!(cloner, pairs, rest_packed_from);
    copy_set!(cloner, pairs, twin_body_exprs);
}

fn resolve_value(cloner: &mut BodyCloner<'_>, v: ExprId) -> ExprId {
    if let Some(mapped) = cloner.map.get(&v) {
        *mapped
    } else {
        cloner.clone_expr(v)
    }
}
