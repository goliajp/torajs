//! The receiver-polymorphic twin of an object literal's accessor.
//!
//! `{ get g() { return this._v } }` lifts into a closure whose `__this`
//! is typed by the literal's own nominal struct (`objlit_nominal`), so
//! the body reads `this._v` at that layout's offset. §10.1.8.1
//! OrdinaryGet and §10.1.9.2 OrdinarySet run the accessor with the
//! ORIGINAL receiver as `this`, and that receiver need not be the
//! literal: an object inheriting from it (`Object.create(lit).g`), the
//! receiver argument of `Reflect.get` / `Reflect.set`, a primitive.
//! Such a receiver has no slot at that offset. The twin is the closure
//! cloned with `__this` (and every other parameter) `any`, reading the
//! receiver through the generic [[Get]] / [[Set]]; the mono adapter
//! hands it every call whose receiver does not fit the layout
//! (`ssa_lower_boxed_entry::twin_adapter_of`). A receiver of the
//! literal's own layout still runs the typed body.

use std::collections::{HashMap, HashSet, VecDeque};

use super::closure::{mint_one, mintable};
use super::{is_twin, twin_clone_params};
use crate::ast::{Ast, Expr, ExprId, NameRead, Stmt, body_reads};
use crate::check::Checker;
use crate::check_monomorph::WorkItem;
use crate::ssa_lower_generics_monomorph::Generics;

/// Mint the twin of every object-literal accessor closure that reads
/// its receiver and has none yet. True when one was minted.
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
    // every nominal accessor takes the receiver-first mark
    if owned_ast.fnexpr_recv_fns.is_empty() {
        return false;
    }
    let mut minted = false;
    for (name, reads) in nominal_accessors(owned_ast) {
        if !reads {
            owned_ast.objlit_any_recv_fns.insert(name);
            continue;
        }
        if !mintable(c, owned_ast, retired, &name) {
            continue;
        }
        let Some(params) = twin_clone_params(owned_ast, &name, true) else {
            continue;
        };
        let tables = (
            worklist as &mut _,
            call_retargets as &mut _,
            mono_decls as &mut _,
        );
        mint_one(c, owned_ast, (generics, cache), tables, &name, &params);
        owned_ast.objlit_any_recv_fns.insert(name);
        minted = true;
    }
    minted
}

/// The lifted closures, in arena order, standing in an object
/// literal's `__getter_<p>` / `__setter_<p>` slot whose `__this` is the
/// literal's nominal struct, each with whether its body reads it.
fn nominal_accessors(ast: &Ast) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();
    for e in &ast.exprs {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        for (key, v) in fields {
            if !(key.starts_with("__getter_") || key.starts_with("__setter_")) {
                continue;
            }
            let Expr::Closure { fn_name, .. } = ast.get_expr(*v) else {
                continue;
            };
            if is_twin(fn_name) || seen.contains(fn_name.as_str()) {
                continue;
            }
            if let Some(reads) = nominal_receiver_read(ast, fn_name) {
                seen.insert(fn_name.as_str());
                out.push((fn_name.clone(), reads));
            }
        }
    }
    out
}

/// Whether the lifted body `name` reads its `__this`, when that
/// parameter is typed by an object literal's nominal struct.
fn nominal_receiver_read(ast: &Ast, name: &str) -> Option<bool> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            params,
            body,
            ..
        } if n == name => params
            .iter()
            .any(|p| {
                p.name == "__this"
                    && p.type_ann
                        .as_deref()
                        .is_some_and(|a| a.starts_with("__ObjLit_"))
            })
            .then(|| body_reads(ast, body, "__this") != NameRead::No),
        _ => None,
    })
}
