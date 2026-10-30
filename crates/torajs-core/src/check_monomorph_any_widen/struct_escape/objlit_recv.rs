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
use crate::ast::{Ast, Expr, ExprId, NameRead, Param, Stmt, body_reads};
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
    // a nominal literal lists its accessor slots among its method fields
    let accessor_slot = |f: &String| f.starts_with("__getter_") || f.starts_with("__setter_");
    if !owned_ast
        .objlit_method_fields
        .values()
        .any(|fs| fs.iter().any(accessor_slot))
    {
        return false;
    }
    // one look at each node: a node before `objlit_recv_scanned` is
    // never looked at again, nor is a closure skipped below retried.
    // That rests on two premises: the fixpoint only appends to the
    // arena, every literal it appends checked by the time this runs;
    // and a closure's answers here (whether it reads `__this`,
    // `mintable`, `twin_clone_params`) stay put for the rest of it
    let from = owned_ast.objlit_recv_scanned;
    owned_ast.objlit_recv_scanned = owned_ast.exprs.len();
    let mut minted = false;
    for (name, reads) in nominal_accessors(owned_ast, from) {
        if !reads {
            owned_ast.objlit_thisfree_fns.insert(name);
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
        owned_ast.objlit_twinned_fns.insert(name);
        minted = true;
    }
    minted
}

/// The lifted closures, in arena order from node `from` on, standing in
/// an object literal's `__getter_<p>` / `__setter_<p>` slot whose
/// `__this` is the literal's nominal struct, each with whether its
/// body reads it.
fn nominal_accessors(ast: &Ast, from: usize) -> Vec<(String, bool)> {
    let mut names: Vec<&str> = Vec::new();
    for e in &ast.exprs[from.min(ast.exprs.len())..] {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        for (key, v) in fields {
            if !(key.starts_with("__getter_") || key.starts_with("__setter_")) {
                continue;
            }
            if let Expr::Closure { fn_name, .. } = ast.get_expr(*v)
                && !is_twin(fn_name)
                && !names.contains(&fn_name.as_str())
            {
                names.push(fn_name);
            }
        }
    }
    if names.is_empty() {
        return Vec::new();
    }
    let mut decls: HashMap<&str, (&[Param], &[Stmt])> = HashMap::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl {
            name, params, body, ..
        } = s
            && names.contains(&name.as_str())
        {
            decls.insert(name, (params, body));
        }
    }
    names
        .into_iter()
        .filter_map(|n| {
            let (params, body) = decls.get(n)?;
            params
                .iter()
                .any(|p| {
                    p.name == "__this"
                        && p.type_ann
                            .as_deref()
                            .is_some_and(|a| a.starts_with("__ObjLit_"))
                })
                .then(|| {
                    (
                        n.to_string(),
                        body_reads(ast, body, "__this") != NameRead::No,
                    )
                })
        })
        .collect()
}
