//! Resolving a specialization's recorded generic calls to mono names.

use std::collections::{HashMap, VecDeque};

use super::{WorkItem, any_fn_param};
use crate::ast::{Ast, ExprId, Stmt};
use crate::check::{Checker, Type};
use crate::ssa_lower_generics_monomorph::{Generics, compute_arg_anns};

/// Resolve each recorded generic call to its mono name: derive the
/// width/closure-shape-aware ann key, reserve the mono name in the
/// shared cache (queueing the instantiation on first sight — the
/// early reservation breaks recursion cycles), and retarget the
/// call's ExprId.
// the per-pass tables the caller threads through every resolution
#[allow(clippy::too_many_arguments)]
pub(crate) fn seed_records(
    owned_ast: &Ast,
    records: &[(ExprId, (String, Vec<Type>))],
    generics: &Generics,
    param_env: &HashMap<String, String>,
    checker: &Checker,
    cache: &mut HashMap<(String, Vec<String>), String>,
    worklist: &mut VecDeque<WorkItem>,
    call_retargets: &mut HashMap<ExprId, String>,
) {
    for (eid, (name, type_args)) in records {
        if !generics.contains_key(name) {
            continue;
        }
        let mut arg_anns = compute_arg_anns(owned_ast, *eid, name, type_args, generics, param_env);
        any_fn_param::mark(&mut arg_anns, owned_ast, *eid, name, generics, checker);
        let cache_key = (name.clone(), arg_anns);
        let mono_name = if let Some(n) = cache.get(&cache_key) {
            n.clone()
        } else {
            let suffix: Vec<String> = cache_key
                .1
                .iter()
                .map(|a| crate::ssa_lower_generics_monomorph::name_safe(a))
                .collect();
            // an all-`any` dispatcher instance takes the method bodies'
            // pre-seeded spelling, so the vtable lane finds its slot
            // signature under the same suffix (`__cm_<Base>__m$$anywv`)
            let mono_name = if name.starts_with("__dispatch_") && suffix.iter().all(|a| a == "any")
            {
                format!("{name}$$anywv")
            } else {
                format!("{}$$_{}", name, suffix.join("_"))
            };
            cache.insert(cache_key.clone(), mono_name.clone());
            worklist.push_back((cache_key.0, cache_key.1, type_args.clone()));
            mono_name
        };
        call_retargets.insert(*eid, mono_name);
    }
}

/// The (param name → substituted ann) environment of one emitted
/// specialization — the seed pass hands it to the width/closure-shape
/// classifiers so param-passthrough args keep their lane.
pub(crate) fn spec_params_env(spec_decl: &Stmt) -> HashMap<String, String> {
    let Stmt::FnDecl { params, .. } = spec_decl else {
        return HashMap::new();
    };
    params
        .iter()
        .filter_map(|p| p.type_ann.as_ref().map(|a| (p.name.clone(), a.clone())))
        .collect()
}
