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
use crate::ast::vtable_slot::heritage::parent_anns;
use crate::check::{Checker, Type};
use crate::check_monomorph::WorkItem;
use crate::ssa_lower_generics_monomorph::{Generics, name_safe};

type Cache = HashMap<(String, Vec<String>), String>;

/// Record the instance `factory_name` + `spec_suffix` was minted as
/// (`vtable_slot::instance::record`), and queue the chain-method
/// specializations riding a `__new_<C>` factory instantiation.
/// Method-level EXTRA type params can't ride the class-only suffix,
/// so those stay out (their slot resolves bare or misses honestly).
/// Answers the instances of every method the factory instance's rows
/// dispatch to, queued now or before.
#[allow(clippy::too_many_arguments)]
pub(crate) fn seed_class_chain_methods(
    checker: &Checker,
    owned_ast: &mut Ast,
    generics: &Generics,
    cache: &mut Cache,
    worklist: &mut VecDeque<WorkItem>,
    factory_name: &str,
    spec_suffix: &str,
    arg_anns: &[String],
    type_args: &[Type],
) -> Vec<String> {
    let mono_name = format!("{factory_name}{spec_suffix}");
    crate::ast::vtable_slot::instance::record(owned_ast, factory_name, &mono_name, arg_anns);
    let mut reached = Vec::new();
    let Some(cname) = factory_name.strip_prefix("__new_") else {
        return reached;
    };
    let owned_ast = &*owned_ast;
    let Some((tps, ..)) = generics.get(factory_name) else {
        return reached;
    };
    if !owned_ast.class_parents.contains_key(cname) {
        return reached;
    }
    let mut m_names: Vec<&String> = owned_ast.method_index.keys().collect();
    m_names.sort();
    for m in m_names {
        let cm = format!("__cm_{cname}__{m}");
        let Some((cm_tps, ..)) = generics.get(&cm) else {
            continue;
        };
        if cm_tps.len() != tps.len() {
            continue;
        }
        let key = (cm.clone(), arg_anns.to_vec());
        if let Some(n) = cache.get(&key) {
            reached.push(n.clone());
            continue;
        }
        reached.push(format!("{cm}{spec_suffix}"));
        cache.insert(key, format!("{cm}{spec_suffix}"));
        worklist.push_back((cm, arg_anns.to_vec(), type_args.to_vec()));
    }
    let seed = Seed {
        checker,
        ast: owned_ast,
        generics,
    };
    seed.inherited(
        (cache, worklist),
        cname,
        &arg_anns[..tps.len().min(arg_anns.len())],
        &mut reached,
    );
    reached
}

/// Queue the instances every NON-generic class inherits slots from
/// (`class A extends Box<number>` → `Box<number>`'s chain methods):
/// its vtable row has no suffix of its own, and no factory
/// instantiation ever names the ancestor's instance for it. Answers
/// those instances, queued now or before.
pub(crate) fn seed_plain_heirs(
    checker: &Checker,
    owned_ast: &Ast,
    generics: &Generics,
    cache: &mut Cache,
    worklist: &mut VecDeque<WorkItem>,
) -> Vec<String> {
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
    let seed = Seed {
        checker,
        ast: owned_ast,
        generics,
    };
    let mut reached = Vec::new();
    for c in classes {
        seed.inherited((cache, worklist), c, &[], &mut reached);
    }
    reached
}

/// What seeding an inherited instance reads.
struct Seed<'a> {
    checker: &'a Checker,
    ast: &'a Ast,
    generics: &'a Generics,
}

impl Seed<'_> {
    /// Walk `cname`'s ancestors, composing the instance each one's
    /// heritage names, and queue each generic ancestor's chain methods
    /// for it — the same spelling `populate_vtables` looks them up
    /// under. A method some class lower on the walk declares is
    /// overridden there and no row of this chain inherits it.
    fn inherited(
        &self,
        (cache, worklist): (&mut Cache, &mut VecDeque<WorkItem>),
        cname: &str,
        anns: &[String],
        reached: &mut Vec<String>,
    ) {
        let ast = self.ast;
        let canon = |a: &str| self.canon(a);
        let mut below: Vec<String> = vec![cname.to_string()];
        let mut cur = cname.to_string();
        let mut anns = anns.to_vec();
        for _ in 0..=ast.class_parents.len() {
            let Some(p) = ast.class_parents.get(&cur).and_then(|p| p.clone()) else {
                return;
            };
            anns = parent_anns(ast, &canon, &cur, &p, &anns);
            if !anns.is_empty() {
                self.methods_of((cache, worklist), &p, (&anns, &below), reached);
            }
            below.push(p.clone());
            cur = p;
        }
    }

    /// Queue `cname`'s class-only chain methods for one instance,
    /// leaving out the ones a class in `below` overrides. An argument
    /// the checker cannot resolve leaves the instance out; a row that
    /// then inherits nothing for a slot is refused at vtable layout.
    fn methods_of(
        &self,
        (cache, worklist): (&mut Cache, &mut VecDeque<WorkItem>),
        cname: &str,
        (anns, below): (&[String], &[String]),
        reached: &mut Vec<String>,
    ) {
        let Some(type_args) = anns
            .iter()
            .map(|a| self.ann_type(a))
            .collect::<Option<Vec<Type>>>()
        else {
            return;
        };
        let suffix: Vec<String> = anns.iter().map(|a| name_safe(a)).collect();
        let mut m_names: Vec<&String> = self.ast.method_index.keys().collect();
        m_names.sort();
        for m in m_names {
            let owners = self.ast.method_owners.get(m.as_str());
            if owners.is_some_and(|o| below.iter().any(|b| o.iter().any(|c| c == b))) {
                continue;
            }
            let cm = format!("__cm_{cname}__{m}");
            let Some((cm_tps, ..)) = self.generics.get(&cm) else {
                continue;
            };
            let key = (cm.clone(), anns.to_vec());
            if cm_tps.len() != anns.len() {
                continue;
            }
            if let Some(n) = cache.get(&key) {
                reached.push(n.clone());
                continue;
            }
            let spec = format!("{cm}$$_{}", suffix.join("_"));
            reached.push(spec.clone());
            cache.insert(key, spec);
            worklist.push_back((cm, anns.to_vec(), type_args.clone()));
        }
    }

    /// The checker type a type-argument annotation names; the lane
    /// spellings (`f64`, `__cls(`) are widths and reprs of a TS type.
    fn ann_type(&self, ann: &str) -> Option<Type> {
        if ann == "f64" {
            return Some(Type::Number);
        }
        let ann = crate::ast::vtable_slot::bare_repr(ann);
        let c = self.checker;
        crate::check_type_ann::resolve_type_ann_full(&ann, &c.aliases, &[], &c.generic_alias_decls)
    }

    /// One spelling per TS type, read off the checker's alias tables
    /// (the ones `InstanceRoots::canon` builds from the same AST).
    fn canon(&self, ann: &str) -> String {
        let c = self.checker;
        crate::check_type_ann::resolve_type_ann_full(ann, &c.aliases, &[], &c.generic_alias_decls)
            .map_or_else(
                || ann.to_string(),
                |ty| crate::check_type_to_ann::type_to_ann(&ty),
            )
    }
}
