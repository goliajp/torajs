//! vtable completeness for generic classes — instantiating a class
//! instantiates every chain method it declares (the C++
//! class-template rule). The factory's mono suffix names the
//! instance's vtable row, and `populate_vtables` slot resolution
//! tries `__cm_<C>__<m>` under that SAME suffix first — an override
//! specialization no call site ever seeded would leave the slot to
//! fall back on an ancestor's impl (a silently lost override,
//! probe-proven: a generic subclass overriding a non-generic base's
//! method has a non-generic dispatcher, so no retarget names the
//! subclass impl anywhere). Split from `check_monomorph.rs` at the
//! 500-line file cap.

use std::collections::{HashMap, VecDeque};

use crate::ast::Ast;
use crate::ast::vtable_slot::{heritage::parent_anns, instance::InstanceRoots};
use crate::check::{Checker, Type};
use crate::check_monomorph::WorkItem;
use crate::ssa_lower_generics_monomorph::{Generics, name_safe};

type Cache = HashMap<(String, Vec<String>), String>;

/// Queue the chain-method specializations riding a `__new_<C>`
/// factory instantiation. Method-level EXTRA type params can't ride
/// the class-only suffix, so those stay out (their slot resolves
/// bare or misses honestly).
#[allow(clippy::too_many_arguments)]
pub(crate) fn seed_class_chain_methods(
    checker: &Checker,
    owned_ast: &Ast,
    generics: &Generics,
    cache: &mut Cache,
    worklist: &mut VecDeque<WorkItem>,
    factory_name: &str,
    factory_type_params_len: usize,
    spec_suffix: &str,
    arg_anns: &[String],
    type_args: &[Type],
) {
    let Some(cname) = factory_name.strip_prefix("__new_") else {
        return;
    };
    if !owned_ast.class_parents.contains_key(cname) {
        return;
    }
    let mut m_names: Vec<&String> = owned_ast.method_index.keys().collect();
    m_names.sort();
    for m in m_names {
        let cm = format!("__cm_{cname}__{m}");
        let Some((cm_tps, ..)) = generics.get(&cm) else {
            continue;
        };
        if cm_tps.len() != factory_type_params_len {
            continue;
        }
        let key = (cm.clone(), arg_anns.to_vec());
        if cache.contains_key(&key) {
            continue;
        }
        cache.insert(key, format!("{cm}{spec_suffix}"));
        worklist.push_back((cm, arg_anns.to_vec(), type_args.to_vec()));
    }
    let anns = &arg_anns[..factory_type_params_len.min(arg_anns.len())];
    seed_inherited(checker, owned_ast, generics, cache, worklist, cname, anns);
}

/// Queue the instances every NON-generic class inherits slots from
/// (`class A extends Box<number>` → `Box<number>`'s chain methods):
/// its vtable row has no suffix of its own, and no factory
/// instantiation ever names the ancestor's instance for it.
pub(crate) fn seed_plain_heirs(
    checker: &Checker,
    owned_ast: &Ast,
    generics: &Generics,
    cache: &mut Cache,
    worklist: &mut VecDeque<WorkItem>,
) {
    let mut classes: Vec<&String> = owned_ast
        .class_parents
        .keys()
        .filter(|c| {
            owned_ast
                .class_type_params
                .get(*c)
                .is_none_or(Vec::is_empty)
        })
        .collect();
    classes.sort();
    for c in classes {
        seed_inherited(checker, owned_ast, generics, cache, worklist, c, &[]);
    }
}

/// Walk `cname`'s ancestors, composing the instance each one's
/// heritage names, and queue each generic ancestor's chain methods
/// for it — the same spelling `populate_vtables` looks them up under.
fn seed_inherited(
    checker: &Checker,
    owned_ast: &Ast,
    generics: &Generics,
    cache: &mut Cache,
    worklist: &mut VecDeque<WorkItem>,
    cname: &str,
    anns: &[String],
) {
    let roots = InstanceRoots::new(owned_ast);
    let mut cur = cname.to_string();
    let mut anns = anns.to_vec();
    let mut hops = owned_ast.class_parents.len() + 1;
    while let Some(p) = owned_ast.class_parents.get(&cur).and_then(|p| p.clone()) {
        anns = parent_anns(&roots, &cur, &p, &anns);
        cur = p;
        if !anns.is_empty() {
            seed_methods_of(checker, owned_ast, generics, cache, worklist, &cur, &anns);
        }
        hops -= 1;
        if hops == 0 {
            break;
        }
    }
}

/// Queue `cname`'s class-only chain methods for one instance. An
/// argument the checker cannot resolve leaves the instance out (its
/// slots fall back to the row's own spelling, as before).
fn seed_methods_of(
    checker: &Checker,
    owned_ast: &Ast,
    generics: &Generics,
    cache: &mut Cache,
    worklist: &mut VecDeque<WorkItem>,
    cname: &str,
    anns: &[String],
) {
    let Some(type_args) = anns
        .iter()
        .map(|a| ann_type(checker, a))
        .collect::<Option<Vec<Type>>>()
    else {
        return;
    };
    let suffix: Vec<String> = anns.iter().map(|a| name_safe(a)).collect();
    let mut m_names: Vec<&String> = owned_ast.method_index.keys().collect();
    m_names.sort();
    for m in m_names {
        let cm = format!("__cm_{cname}__{m}");
        let Some((cm_tps, ..)) = generics.get(&cm) else {
            continue;
        };
        let key = (cm.clone(), anns.to_vec());
        if cm_tps.len() != anns.len() || cache.contains_key(&key) {
            continue;
        }
        cache.insert(key, format!("{cm}$$_{}", suffix.join("_")));
        worklist.push_back((cm, anns.to_vec(), type_args.clone()));
    }
}

/// The checker type a type-argument annotation names; the lane
/// spellings (`f64`, `__cls(`) are widths and reprs of a TS type.
fn ann_type(checker: &Checker, ann: &str) -> Option<Type> {
    if ann == "f64" {
        return Some(Type::Number);
    }
    let ann = crate::ast::vtable_slot::bare_repr(ann);
    crate::check_type_ann::resolve_type_ann_full(
        &ann,
        &checker.aliases,
        &[],
        &checker.generic_alias_decls,
    )
}
