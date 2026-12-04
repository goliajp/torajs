//! The arms a typed receiver answers before its own methods do: a
//! string's replace callbacks, a Map / Set's callbacks and stored
//! elements, `concat`'s container literals and an array's stored
//! elements.

use super::super::infer_closure_params_helpers::{
    apply_mapset_stored_arm, apply_stored_elem_arm, mapset_foreach_expected,
    seed_container_arg_hints,
};
use super::super::type_ann::kw;
use super::super::{Ast, ExprId};
use super::replace_cb::seed_replace_cb_anns;
use std::collections::HashMap;

/// Seed the closures of a call `<ann receiver>.name(args)` that one of
/// these arms answers; false when none does.
pub(super) fn seed_receiver_arms(
    ast: &Ast,
    (ann, name): (&str, &str),
    (args, closure_args): (&[ExprId], &[(usize, String)]),
    fn_user_param_count: &HashMap<String, usize>,
    updates: &mut HashMap<String, (Vec<String>, String)>,
) -> bool {
    if ann == kw::STRING && matches!(name, "replace" | "replaceAll") {
        seed_replace_cb_anns(ast, args, closure_args, fn_user_param_count, updates);
        return true;
    }
    // Map<K, V> / Set<T> receivers — forEach is the only
    // callback-bearing method (§23.1.3.5 / §24.2.3.6); cb
    // positional types are (V, K, Map) / (T, T, Set).
    if let Some(expected) = mapset_foreach_expected(ann, name) {
        for (_arg_idx, fn_name) in closure_args {
            updates.insert(fn_name.clone(), expected.clone());
        }
        return true;
    }
    if apply_mapset_stored_arm(ast, ann, name, closure_args, updates) {
        return true;
    }
    // `xs.concat([cb])` — §23.1.3.1 takes containers of elements,
    // not elements, so the literal takes the receiver's own type
    // rather than its element type.
    if name == "concat" {
        for a in args {
            seed_container_arg_hints(ast, ann, *a, updates);
        }
        return true;
    }
    // An arrow at an element position of `push` / `unshift` /
    // `fill` / `with` / `splice` / `toSpliced` is stored, not called — the
    // receiver's element type is its type, the same contextual
    // typing a literal element already gets, in either spelling of
    // the array type.
    if let Some(elem_ann) = super::super::infer_closure_lets::array_elem_ann(ann)
        && apply_stored_elem_arm(ast, (name, args), elem_ann, closure_args, updates)
    {
        return true;
    }
    false
}
