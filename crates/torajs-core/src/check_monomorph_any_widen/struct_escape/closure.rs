//! The all-`any` twin of a lifted closure whose value may be called
//! through `any`.
//!
//! `const f: any = (s: string) => s.length; f(null)` enters the
//! closure's boxed adapter, and a string slot cannot hold `null`: the
//! body read `.length` off no string at all. §13.3.2.1 makes `s.length`
//! a [[Get]] on whatever `s` holds, so `f(null)` throws a TypeError and
//! `f(42)` answers `undefined`. A lifted body already wears the
//! `__env` face the adapter calls with, so the twin is one clone,
//! `<closure>$$anyws`, with every non-rest parameter `any` and its
//! return `any`, checked at the original's construction site with the
//! capture types recorded there and reading the original's env layout
//! (551-03, `widen_clone_origin`). The mono adapter tests each slot and
//! hands a non-fitting call to the twin's adapter
//! (`ssa_lower_boxed_entry::twin_adapter_of`).
//!
//! Only a closure whose value may leave typed calls gets one
//! ([`super::loose`]).
//!
//! A closure of a generic body is cloned per specialization
//! (`__closure_N$$…`); the clones are the closures that run, so they
//! are twinned and the retired original is not. The twins' inner
//! closures are cloned under [`inner_suffix`], never under the twin
//! suffix, which would read as the inner closure's own twin. The
//! suffix names the twin's original: the twin of a closure and the
//! twin of the closure it builds both clone the innermost one, and
//! one shared spelling would declare that clone twice.

use std::collections::{HashMap, HashSet, VecDeque};

use super::loose::loose_closures;
use super::{twin_name, widenable_target};
use crate::ast::{Ast, ExprId, Param, Stmt};
use crate::check::{Checker, Type};
use crate::check_local_info::LocalInfo;
use crate::check_monomorph::WorkItem;
use crate::check_monomorph_any_widen::{RetFace, WidenTarget, emit_widened_spec};
use crate::ssa_lower_generics_monomorph::Generics;

/// The suffix of the inner closures the twin of `owner` clones.
pub(in crate::check_monomorph_any_widen) fn inner_suffix(owner: &str) -> String {
    format!("$$anywsc_{owner}")
}

/// The all-`any` widen plan of a twin: every user slot, a rest slot
/// collecting `any` elements.
pub(in crate::check_monomorph_any_widen) fn all_any(params: &[Param]) -> Vec<(usize, WidenTarget)> {
    let slot = |p: &Param| match p.is_rest {
        true => WidenTarget::Arr,
        false => WidenTarget::Scalar,
    };
    params.iter().map(slot).enumerate().collect()
}

/// Mint the twin of every lifted closure that may be called through
/// `any` and declares a struct, string, array, `number` or `boolean`
/// parameter, and has none yet. Part of the widen fixpoint: a specialization drained
/// there constructs closures of its own. `retired` are the generic
/// originals, whose bodies never lower. True when one was minted.
///
/// A function expression reading `this` keeps its `any` receiver head
/// on the twin: `({ m(a: number, j: number) { return this.k + j } })`
/// stored into an `any` value meets `o.m(1)`, whose missing `j` is
/// `undefined` (§10.2.1.4), not the 0 an integer slot would make of
/// it. A method typed by its literal's own layout takes its twin from
/// [`super::objlit_recv`], only where another receiver can reach it.
#[allow(clippy::too_many_arguments)]
pub(in crate::check_monomorph_any_widen) fn run(
    c: &mut Checker,
    owned_ast: &mut Ast,
    generics: &Generics,
    cache: &mut HashMap<(String, Vec<String>), String>,
    worklist: &mut VecDeque<WorkItem>,
    call_retargets: &mut HashMap<ExprId, String>,
    mono_decls: &mut Vec<Stmt>,
    retired: &HashSet<String>,
) -> bool {
    let mut names = loose_closures(c, owned_ast);
    if !names.is_empty() {
        let nominal = nominal_recv_closures(owned_ast);
        names.retain(|n| !nominal.contains(n.as_str()));
    }
    mint(
        c,
        owned_ast,
        generics,
        cache,
        worklist,
        call_retargets,
        mono_decls,
        retired,
        names,
        true,
    )
}

/// The lifted closures whose `__this` is typed by an object literal's
/// nominal layout.
fn nominal_recv_closures(ast: &Ast) -> HashSet<&str> {
    let nominal = |p: &Param| {
        p.name == "__this"
            && (p.type_ann.as_deref())
                .is_some_and(|a| a.starts_with(crate::ast::desugar_names::OBJLIT_CLASS))
    };
    (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl { name, params, .. } if params.iter().any(nominal) => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

/// Mint the twin of each of the lifted closures `names` that has none
/// yet and can take one; `recv` admits a receiver head
/// ([`widenable_target`]). True when one was minted.
#[allow(clippy::too_many_arguments)]
pub(super) fn mint(
    c: &mut Checker,
    owned_ast: &mut Ast,
    generics: &Generics,
    cache: &mut HashMap<(String, Vec<String>), String>,
    worklist: &mut VecDeque<WorkItem>,
    call_retargets: &mut HashMap<ExprId, String>,
    mono_decls: &mut Vec<Stmt>,
    retired: &HashSet<String>,
    names: Vec<String>,
    recv: bool,
) -> bool {
    let mut minted = false;
    for name in names {
        if !untwinned(c, retired, &name) {
            continue;
        }
        let blockers = typed_outer_writes(c, owned_ast, &name);
        if !blockers.is_empty() {
            note_fn_blockers(c, &name, blockers);
            continue;
        }
        let Some(params) = widenable_target(c, owned_ast, &name, recv).map(|t| t.params) else {
            continue;
        };
        let tables = (
            worklist as &mut _,
            call_retargets as &mut _,
            mono_decls as &mut _,
        );
        mint_one(
            c,
            owned_ast,
            (generics, cache),
            tables,
            &name,
            &all_any(&params),
        );
        minted = true;
    }
    minted
}

/// Emit the twin of lifted closure `name`, widening the slots of
/// `plan` (indices into its [`super::twin_clone_params`]).
pub(super) fn mint_one(
    c: &mut Checker,
    owned_ast: &mut Ast,
    (generics, cache): (&Generics, &mut HashMap<(String, Vec<String>), String>),
    (worklist, call_retargets, mono_decls): (
        &mut VecDeque<WorkItem>,
        &mut HashMap<ExprId, String>,
        &mut Vec<Stmt>,
    ),
    name: &str,
    plan: &[(usize, WidenTarget)],
) {
    // the twin is checked at the original's construction site, whose
    // scope (an enclosing body's locals) is gone by now: bind the
    // capture types recorded there
    let caps = c.closure_captures.get(name).cloned().unwrap_or_default();
    c.scopes
        .push(caps.into_iter().map(|(n, ty)| (n, captured(ty))).collect());
    emit_widened_spec(
        c,
        owned_ast,
        generics,
        cache,
        worklist,
        call_retargets,
        mono_decls,
        name,
        &twin_name(name),
        &inner_suffix(name),
        plan,
        RetFace::Any,
    );
    c.scopes.pop();
}

/// Record the outer bindings `blockers` that keep lifted closure `name`
/// from its twin when every one of them is fn-typed. The twin would
/// store its `any` parameters there (`fail = no` in an executor), and a
/// fn-typed slot cannot hold an `any` value: a bound or builtin
/// function (a `Promise.withResolvers()` resolver) has only its boxed
/// entry. Without the twin, the boxed adapter unboxes such an argument
/// into the closure's fn-typed parameter and a typed call through it
/// throws. The width analysis retypes a binding the closure stores one
/// of its own parameters into `any`, and the next round twins it.
fn note_fn_blockers(c: &mut Checker, name: &str, blockers: Vec<String>) {
    let fn_typed = |w: &String| {
        let ty = outer_binding_ty(c, name, w);
        let ty = match ty {
            Some(Type::Nullable(inner, _)) => Some(&**inner),
            t => t,
        };
        matches!(ty, Some(Type::Function(..)))
    };
    if blockers.iter().all(fn_typed) {
        let pairs = blockers.into_iter().map(|w| (name.to_string(), w));
        c.twin_fn_stores.extend(pairs);
    }
}

/// Is lifted closure `name` checked, not a retired generic original,
/// and without a twin yet?
pub(super) fn untwinned(c: &Checker, retired: &HashSet<String>, name: &str) -> bool {
    !retired.contains(name)
        && !c.globals.contains_key(&twin_name(name))
        && c.globals.contains_key(name)
}

/// The bindings outside the body of `name` it writes that cannot take
/// the twin's values. The twin's `any` values would be stored into a
/// container-typed slot (`Map<number, string> | undefined`), which
/// lowering refuses; such a closure keeps the coercion kernel. An `any`
/// binding takes them as they are, and a number / string / boolean one
/// takes what its own assignments compute: one that may store an `any`
/// element as it is was retyped `any` (`num_width::hidden_any`), as is
/// a fn-typed one the closure stores its own parameter into
/// ([`note_fn_blockers`]).
pub(super) fn typed_outer_writes(c: &Checker, ast: &Ast, name: &str) -> Vec<String> {
    let takes_twin_values = |w: &String| {
        matches!(
            outer_binding_ty(c, name, w),
            Some(Type::Any | Type::Number | Type::String | Type::Boolean)
        )
    };
    ast.stmts
        .iter()
        .filter(|s| matches!(s, Stmt::FnDecl { name: n, .. } if n == name))
        .flat_map(|s| crate::ast::free_vars_write::outer_writes(ast, s))
        .filter(|w| !takes_twin_values(w))
        .collect()
}

/// The type of the binding `w` outside the body of `name`: a capture
/// it recorded, or a module global.
pub(super) fn outer_binding_ty<'c>(c: &'c Checker, name: &str, w: &str) -> Option<&'c Type> {
    (c.closure_captures.get(name))
        .and_then(|cs| cs.iter().find(|(n, _)| n == w))
        .map(|(_, t)| t)
        .or_else(|| c.globals.get(w))
}

fn captured(ty: Type) -> LocalInfo {
    LocalInfo::plain(ty)
}

#[cfg(test)]
#[path = "closure_tests.rs"]
mod tests;
