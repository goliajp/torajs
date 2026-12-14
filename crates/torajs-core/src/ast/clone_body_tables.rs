//! The ExprId-indexed side tables, and the three things done to a
//! node's marks: a body clone copies them ([`carry_tables`]; the
//! desugar passes' [`super::clone_body::BodyCloner`] and the generic
//! specialization's `deep_clone_stmt` through [`carry_pairs`]), a
//! thrown-away parse forgets them ([`drop_marks_from`]), and a node that
//! moves to another slot takes them along ([`move_marks`]). All three
//! read one list, `with_mark_tables`, so a table is in all of them or
//! its absence is written down below.
//!
//! The copy class holds every table whose mark changes what a marked
//! node means, so a copy without it would run differently: a read that
//! must raise, a write that must not, a node a later desugar pass
//! rewrites, a type the checker gives. It also holds the lowering
//! lanes `stack_array_literals`, `regex_result_props_unread`,
//! `regex_exec_record_callees`, `spread_filled_args` and
//! `spread_len_guards` (a copied loop keeps its bounds proof); the checker
//! reads `regex_exec_record_callees` too (it types `m.index` a number
//! on the lane), so a specialization keeps the typing its source has.
//!
//! Drop class — a parse writes them, so a thrown-away parse must clear
//! them, but a clone leaves them off:
//!
//! * read by desugar passes only, all run before any specialization:
//!   `field_init_names`, `class_expr_iife_calls`;
//!   `static_this_sites` is re-keyed by the one desugar clone that
//!   needs it (`desugar_classes_generic_twin`); `synth_strict_directives`
//!   is read by `tr fmt` alone, `jsx_origins` by the JSX desugar alone.
//! * keyed by class, the ExprId a value: `class_field_init_roots`,
//!   `class_computed_keys`, `class_computed_static_fields`; a clone
//!   copies the class declaration they describe, not the table rows.
//! * filled by the eval desugar for the statements it inlines at the
//!   top level, never inside a body a clone copies:
//!   `eval_global_names.{heads,inert_sites}`.
//!
//! Left off the list entirely, because no parse writes them and every
//! writer runs after the eval desugar, which is the last pass that
//! throws a parse away or moves a parsed node:
//!
//! * `var_typed_inits`, `deferred_inits` (keyed by name); the ExprIds
//!   held inside a struct (`face_slots`, `lit_pins`,
//!   `objlit_argv_slots`, `contested_defaults`, `hof_len_shrinks`,
//!   `regex_reinit`, `accessor_field_names`, `gen_env_captures`,
//!   `gen_env_methods`), filled by the checker, a lowering analysis or
//!   a later desugar pass; and the tables named below.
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

/// Every ExprId-indexed table a parse can fill, each tagged with what a
/// clone does with it and how it is shaped; [`carry_tables`],
/// [`drop_marks_from`] and [`move_marks`] all expand from this one list.
///
/// Class: `copy` — a clone copies the hit onto its id (`copy_map` /
/// `copy_set`); `own` — [`carry_tables`] carries it by hand, the value
/// being an ExprId that follows the mapping; `drop` — a clone leaves it
/// off (module doc), while a drop or a move still applies.
///
/// Shape: `map` / `set` are keyed by ExprId; `roots` is a `Vec<ExprId>`
/// kept sorted; `valued` is a map whose VALUE is the ExprId, `valued3`
/// a `Vec` whose third field is.
macro_rules! with_mark_tables {
    ($m:ident!($($arg:tt)*)) => {
        $m!($($arg)*;
            copy map fn_expr_self_names,
            copy map super_static_sites,
            // a `delete super.x` raises in every copy of the method it is in
            copy set super_delete_operands,
            copy map dstr_default_names,
            copy map ary_destr_groups,
            copy map asserted_targets,
            copy map iter_destr_srcs,
            copy set dstr_deferred_rest,
            copy map undeclared_reads,
            copy set module_foreign_reads,
            copy set self_name_writes,
            copy set const_writes,
            copy set tdz_reads,
            copy set with_fallthrough_idents,
            copy set spliced_uninit_inits,
            copy map call_type_args,
            copy map decl_type_params.news,
            copy map regex_parse_errors,
            copy map objlit_computed_accessors,
            copy map gen_fn_exprs,
            copy set objlit_method_exprs,
            copy set objlit_shorthand_proto_exprs,
            copy set objlit_cover_init_exprs,
            copy set objlit_dup_proto_exprs,
            copy set arrlit_trailing_comma_after_rest,
            copy set dstr_default_member_loads,
            copy set index_spelled_props,
            copy set await_value_reads,
            copy set fn_expr_exprs,
            copy set template_str_calls,
            // Its neighbour above marks the same `String(sub)` node from
            // the other side: `desugar_with` clones a value per guard
            // arm, so a NESTED `with` sees the clone, which without this
            // is just a name spelled `String` that the outer object
            // answers.
            copy set synth_global_refs,
            copy set fnexpr_recv_faces,
            copy set fnexpr_recv_foreign_uses,
            copy set fn_shadowed_new,
            copy set fnexpr_bind_local_inits,
            copy set async_fn_value_exprs,
            copy set async_ssa.value_exprs,
            copy set async_ssa.return_calls,
            // the async desugar's own settle calls: a cloned body's are
            // its own too, and never reach a user's replacement of the
            // static
            copy set synth_promise_static_calls,
            copy set await_yield_values,
            copy set stack_array_literals,
            copy set optchain.paren,
            copy set paren_target_values,
            copy set optchain.paren_calls,
            copy set optchain.callee_calls,
            copy set regex_result_props_unread,
            copy map regex_exec_record_callees,
            copy map eval_var_sites,
            copy set escaped_use_strict,
            copy set new_target_fn_exprs,
            copy set implicit_rest_arrows,
            copy set param_destr_inits,
            copy set spread_filled_args,
            copy map spread_len_guards,
            copy map rest_packed_sites,
            copy set rest_packed_from,
            copy set twin_body_exprs,
            copy map default_padded_argc,
            copy map default_undefined_slots,
            copy set arity_hole_args,
            copy map field_default_objlits,
            copy set lifted_init_assigns,
            copy set type_only_inits,
            copy set eval_result_exprs,
            own map yield_into_await_origins,
            own map optchain.calls,
            own map speculative_cm_rewrites,
            own map objlit_computed_keys,
            own map cm_this_static_calls,
            own map guarded_writes,
            drop map field_init_names,
            drop map static_this_sites,
            drop map class_expr_iife_calls,
            drop set synth_strict_directives,
            drop map jsx_origins,
            drop roots class_field_init_roots,
            // A drop retires both tables together. A move remaps each independently.
            drop valued class_computed_keys,
            drop valued3 class_computed_static_fields,
            drop map eval_global_names.heads,
            drop set eval_global_names.inert_sites,
        )
    };
}

macro_rules! carry_listed {
    ($ast:ident, $pairs:ident; $($class:ident $shape:ident $($t:ident).+,)*) => {
        $(carry_one!($ast, $pairs, $class $shape $($t).+);)*
    };
}

macro_rules! carry_one {
    ($ast:ident, $pairs:ident, copy map $($t:ident).+) => { copy_map!($ast, $pairs, $($t).+) };
    ($ast:ident, $pairs:ident, copy set $($t:ident).+) => { copy_set!($ast, $pairs, $($t).+) };
    ($ast:ident, $pairs:ident, $class:ident $shape:ident $($t:ident).+) => {};
}

macro_rules! drop_listed {
    ($ast:ident, $first:ident; $($class:ident $shape:ident $($t:ident).+,)*) => {
        $(drop_one!($ast, $first, $shape $($t).+);)*
    };
}

macro_rules! drop_one {
    ($ast:ident, $first:ident, map $($t:ident).+) => {
        $ast.$($t).+.retain(|k, _| k.0 < $first)
    };
    ($ast:ident, $first:ident, set $($t:ident).+) => {
        $ast.$($t).+.retain(|k| k.0 < $first)
    };
    ($ast:ident, $first:ident, roots $($t:ident).+) => {{
        let at = $ast.$($t).+.partition_point(|k| k.0 < $first);
        $ast.$($t).+.truncate(at)
    }};
    ($ast:ident, $first:ident, valued class_computed_keys) => {
        super::class_computed_owner::drop_from($ast, $first)
    };
    ($ast:ident, $first:ident, valued3 class_computed_static_fields) => {};
}

macro_rules! move_listed {
    ($ast:ident, $from:ident, $to:ident; $($class:ident $shape:ident $($t:ident).+,)*) => {
        $(move_one!($ast, $from, $to, $shape $($t).+);)*
    };
}

macro_rules! move_one {
    ($ast:ident, $from:ident, $to:ident, map $($t:ident).+) => {{
        let t = &mut $ast.$($t).+;
        t.remove(&$to);
        if let Some(v) = t.remove(&$from) {
            t.insert($to, v);
        }
    }};
    ($ast:ident, $from:ident, $to:ident, set $($t:ident).+) => {{
        let t = &mut $ast.$($t).+;
        t.remove(&$to);
        if t.remove(&$from) {
            t.insert($to);
        }
    }};
    ($ast:ident, $from:ident, $to:ident, roots $($t:ident).+) => {{
        let t = &mut $ast.$($t).+;
        if let Ok(i) = t.binary_search(&$to) {
            t.remove(i);
        }
        if let Ok(i) = t.binary_search(&$from) {
            t.remove(i);
            let at = t.partition_point(|k| *k < $to);
            t.insert(at, $to);
        }
    }};
    ($ast:ident, $from:ident, $to:ident, valued $($t:ident).+) => {{
        let t = &mut $ast.$($t).+;
        t.retain(|_, v| *v != $to);
        t.values_mut().filter(|v| **v == $from).for_each(|v| *v = $to);
    }};
    ($ast:ident, $from:ident, $to:ident, valued3 $($t:ident).+) => {{
        let t = &mut $ast.$($t).+;
        t.retain(|(_, _, v)| *v != $to);
        t.iter_mut().filter(|e| e.2 == $from).for_each(|e| e.2 = $to);
    }};
}

/// Forget every mark on an expression at or after `first`: the caller
/// is throwing away the nodes a parse appended there, and a mark left
/// behind would tell a later pass the blanked slot is still what the
/// parse made of it (a generator marker on a slot that holds no
/// function, a field-init root that is no field).
pub(crate) fn drop_marks_from(ast: &mut Ast, first: usize) {
    let first = first as u32;
    with_mark_tables!(drop_listed!(ast, first));
}

/// Hand `from`'s marks to `to`, which takes over `from`'s node. `to`'s
/// own marks go first: they described the node `to` held before.
pub(crate) fn move_marks(ast: &mut Ast, from: ExprId, to: ExprId) {
    with_mark_tables!(move_listed!(ast, from, to));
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

    with_mark_tables!(carry_listed!(ast, pairs));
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
        if let Some(base) = ast.optchain.calls.get(old).copied() {
            let base = map.get(&base).copied().unwrap_or(base);
            ast.optchain.calls.insert(*new, base);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> ExprId {
        ExprId(n)
    }

    fn key(n: u32) -> (String, String) {
        ("C".to_string(), format!("__ccm_{n}__"))
    }

    #[test]
    fn drop_clears_each_shape_from_first() {
        let mut ast = Ast::default();
        for n in [1, 5] {
            ast.fn_expr_self_names.insert(id(n), "f".into());
            ast.fn_expr_exprs.insert(id(n));
            ast.class_field_init_roots.push(id(n));
            ast.class_computed_keys.insert(key(n), id(n));
            let (c, s) = key(n);
            ast.class_computed_static_fields.push((c, s, id(n)));
        }
        drop_marks_from(&mut ast, 3);
        assert_eq!(ast.fn_expr_self_names.keys().collect::<Vec<_>>(), [&id(1)]);
        assert_eq!(ast.fn_expr_exprs.iter().collect::<Vec<_>>(), [&id(1)]);
        assert_eq!(ast.class_field_init_roots, [id(1)]);
        assert_eq!(
            ast.class_computed_keys.values().collect::<Vec<_>>(),
            [&id(1)]
        );
        assert_eq!(ast.class_computed_static_fields.len(), 1);
        assert_eq!(ast.class_computed_static_fields[0].2, id(1));
    }

    #[test]
    fn move_drops_the_destination_marks_and_carries_the_source_ones() {
        let (from, to) = (id(7), id(2));
        let mut ast = Ast::default();
        // the call the node lands on
        ast.call_type_args.insert(to, vec!["number".into()]);
        ast.spread_filled_args.insert(to);
        // the node that moves
        ast.fn_expr_exprs.insert(from);
        ast.fn_expr_self_names.insert(from, "g".into());
        ast.class_field_init_roots = vec![id(1), from, id(9)];
        ast.class_computed_keys.insert(key(0), from);
        move_marks(&mut ast, from, to);
        assert!(ast.call_type_args.is_empty());
        assert!(ast.spread_filled_args.is_empty());
        assert_eq!(ast.fn_expr_exprs.iter().collect::<Vec<_>>(), [&to]);
        assert_eq!(
            ast.fn_expr_self_names.get(&to).map(String::as_str),
            Some("g")
        );
        assert!(!ast.fn_expr_self_names.contains_key(&from));
        assert_eq!(ast.class_field_init_roots, [id(1), to, id(9)]);
        assert_eq!(ast.class_computed_keys.get(&key(0)), Some(&to));
    }
}

#[cfg(test)]
mod lifecycle_tests;
