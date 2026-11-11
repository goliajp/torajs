//! The all-`any` twin of a plain class method that declares a slot a
//! call through `any` may hand what it cannot hold, minted only behind
//! a call that may hand it over.
//!
//! `const o: any = new C(); o.m()` runs `__cm_C__m` through its boxed
//! adapter with the arguments as passed, a missing one `undefined`
//! (§10.2.1.4): a `bigint`, `Date` or `number` slot cannot hold that,
//! so the adapter hands such a call to `__cmany_C__m`, which binds every
//! argument as it is. A typed call (`c.m(1n)` with `c: C`) checks its
//! arguments against the slots and never needs it. So the twin is cut
//! only for a key the receiver gate of a literal's methods
//! ([`RecvGate`]) says some call off an `any` value may name, or that
//! may be read as a value or through a computed key; for a key only
//! called off `any`, when an instance of the method's class may reach
//! an `any` value at all ([`InstanceReach`]: sixty classes sharing a
//! key `m` take one twin for the one class a program boxes, not
//! sixty). A class whose instances the check admitted where another
//! class's are expected takes it too: a call through that class's type
//! hands the method the arguments written for the other's
//! (`class_crossing`). Once an `any` may stand behind a class type
//! (`class_open`), a call through that type retargeted to an any-widen
//! clone goes by name, and hands its `any` arguments to the method of
//! whatever class the value holds. The desugar left
//! these methods to this lane (`ast.deferred_cmany`); a method whose
//! body reads its receiver or `arguments` took its twin there.
//!
//! Paid by a program without such a method: one look at an empty table.
//! With one: one pass over the declarations, and one over the arena per
//! round of the widen fixpoint while a method whose slots need the twin
//! has none, and one walk over the statements in a round where a key
//! is called off `any` alone.

use std::collections::{HashMap, HashSet, VecDeque};

use super::closure::{all_any, inner_suffix};
use super::declares_lossy_slot;
use super::instance_reach::InstanceReach;
use super::recv_gate::RecvGate;
use crate::ast::{Ast, ExprId, Param, Stmt, mangle_key};
use crate::check::Checker;
use crate::check_monomorph::WorkItem;
use crate::check_monomorph_any_widen::{RetFace, emit_widened_spec};
use crate::ssa::id_hash::HashSet as IdSet;
use crate::ssa_lower_generics_monomorph::Generics;

/// The twins of methods a receiver other than their own, or arguments
/// a typed call would not pass, may reach: an object literal's
/// ([`super::objlit_recv`]) and a class's ([`run`]). True when one was
/// minted.
#[allow(clippy::too_many_arguments)]
pub(in crate::check_monomorph_any_widen) fn receivers(
    c: &mut Checker,
    owned_ast: &mut Ast,
    generics: &Generics,
    cache: &mut HashMap<(String, Vec<String>), String>,
    worklist: &mut VecDeque<WorkItem>,
    call_retargets: &mut HashMap<ExprId, String>,
    mono_decls: &mut Vec<Stmt>,
    retired: &HashSet<String>,
) -> bool {
    let lit = super::objlit_recv::run(
        c,
        owned_ast,
        generics,
        cache,
        worklist,
        call_retargets,
        mono_decls,
        retired,
    );
    let tables = (worklist, call_retargets, mono_decls);
    lit | run(c, owned_ast, (generics, cache), tables)
}

/// Mint the twin of every deferred method a call through `any` may now
/// reach. True when one was minted.
pub(super) fn run(
    c: &mut Checker,
    owned_ast: &mut Ast,
    (generics, cache): (&Generics, &mut HashMap<(String, Vec<String>), String>),
    (worklist, call_retargets, mono_decls): (
        &mut VecDeque<WorkItem>,
        &mut HashMap<ExprId, String>,
        &mut Vec<Stmt>,
    ),
) -> bool {
    if owned_ast.deferred_cmany.is_empty() {
        return false;
    }
    // a method none of whose slots needs the twin never will
    let ast = &*owned_ast;
    let mut lossy: Vec<(String, Vec<Param>)> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, params, .. } if ast.deferred_cmany.contains_key(name) => {
                Some((name.clone(), params.clone()))
            }
            _ => None,
        })
        .filter(|(_, ps)| declares_lossy_slot(&c.aliases, &c.generic_alias_decls, ps.iter()))
        .collect();
    let kept: HashSet<&str> = lossy.iter().map(|(m, _)| m.as_str()).collect();
    let mut deferred = std::mem::take(&mut owned_ast.deferred_cmany);
    deferred.retain(|m, _| kept.contains(m.as_str()));
    drop(kept);
    owned_ast.deferred_cmany = deferred;
    if lossy.is_empty() {
        return false;
    }
    let ast = &*owned_ast;
    let keys: Option<IdSet<&str>> = (lossy.iter())
        .map(|(m, _)| ast.deferred_cmany[m].as_str())
        .collect();
    let gate = RecvGate::new(ast, &c.expr_types, keys.as_ref());
    // an instance admitted where another class's is expected runs its
    // method with the arguments a call through that class's type writes
    let crossed: HashSet<String> = (crate::check_assignable::class_crossing::noted())
        .into_values()
        .flatten()
        .collect();
    // a call off `any` reaches a method only through an instance that
    // reached `any`
    let mut reach: Option<InstanceReach> = None;
    // once an `any` may stand behind a class type, a call through that
    // type that hands an `any` argument to a widened clone goes by name,
    // and reaches whatever class the value holds
    let open = crate::check_assignable::class_open::size().0;
    let (checker, pending, retargets) = (&*c, &*mono_decls, &*call_retargets);
    lossy.retain(|(m, _)| {
        let key = &ast.deferred_cmany[m];
        let class = (m.strip_prefix("__cm_"))
            .and_then(|r| r.strip_suffix(&format!("__{}", mangle_key(key))));
        if gate.may_rebind(key)
            || gate.called_with_spread(key)
            || class.is_some_and(|c| crossed.contains(c))
        {
            return true;
        }
        if !gate.called_off_any(key) && !(open && widened_call(retargets, key)) {
            return false;
        }
        let reach =
            reach.get_or_insert_with(|| InstanceReach::new(checker, ast, pending, retargets));
        class.is_none_or(|class| reach.may_reach_any(class))
    });
    // the twins seed the fixpoint in a fixed order
    lossy.sort_by(|a, b| a.0.cmp(&b.0));
    for (mono, params) in &lossy {
        let twin = format!("__cmany_{}", &mono["__cm_".len()..]);
        emit_widened_spec(
            c,
            owned_ast,
            generics,
            cache,
            worklist,
            call_retargets,
            mono_decls,
            mono,
            &twin,
            &inner_suffix(mono),
            &all_any(params),
            RetFace::Any,
        );
        owned_ast.deferred_cmany.remove(mono);
        owned_ast.cmany_twins.insert(mono.clone(), twin);
    }
    !lossy.is_empty()
}

/// Is some call retargeted to an any-widen clone `__cm_<C>__<key>$$anyw…`
/// of a method stored under `key`?
fn widened_call(retargets: &HashMap<ExprId, String>, key: &crate::ast::PropKey) -> bool {
    let tail = format!("__{}", mangle_key(key));
    (retargets.values()).any(|t| {
        t.rsplit_once("$$anyw")
            .is_some_and(|(b, _)| b.starts_with("__cm_") && b.ends_with(&tail))
    })
}
