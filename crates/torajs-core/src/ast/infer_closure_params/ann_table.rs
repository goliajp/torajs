//! The receiver table and the closure hints the bindings' annotations
//! give, gathered once before the call sites are read.

use super::sole_bindings::Lazy;
use super::{AnnScopes, Collisions, module_and_scopes};
use crate::ast::infer_closure_lets::{collect_let_anns, hints};
use crate::ast::{Ast, Stmt};
use std::collections::HashMap;

/// What the top-level functions declare, gathered one function at a
/// time.
#[derive(Default)]
struct Gather<'a> {
    all_anns: HashMap<String, String>,
    coll: Collisions<'a>,
    // Lifted-closure name → the fn-type annotation of the binding it
    // initializes, for contextual param typing (see `collect_let_anns`).
    closure_hints: HashMap<String, String>,
    // Name → declared return type, for a binding whose initializer is
    // a call. Only declared returns: a sniffed one is a guess, and
    // this table is read as if it were an annotation.
    declared_rets: HashMap<String, String>,
    // Bodies that have a `__this` of their own, with the class it is
    // annotated as — replayed after the program-wide assignment pass.
    this_scopes: Vec<(&'a [Stmt], String)>,
}

/// `fn_ret_anns` and `lazy` serve the bindings an `await` initializes,
/// which read the finished table ([`AnnScopes::settle_awaits`]).
pub(super) fn build_ann_table<'a>(
    ast: &'a Ast,
    fn_ret_anns: &HashMap<String, Option<String>>,
    lazy: &mut Lazy<'a>,
) -> (AnnScopes, HashMap<String, String>) {
    let mut g = Gather::default();
    for s in &ast.stmts {
        collect_fn_anns(ast, s, &mut g);
    }
    let Gather {
        all_anns,
        coll,
        mut closure_hints,
        declared_rets,
        this_scopes,
    } = g;
    let mut anns = module_and_scopes(ast, all_anns, &mut closure_hints, &declared_rets, coll);
    anns.settle_awaits(ast, &declared_rets, fn_ret_anns, lazy);
    // Assignment targets last: resolving one reads the finished
    // annotation table (`fs[0] = cb` needs to know what `fs` is).
    hints::seed_assign_hints(ast, &anns, &mut closure_hints);
    // ...except through `__this`, which names a different object in
    // every function and so cannot be answered from a table keyed by
    // bare name. See `infer_closure_this_scope::seed_this_assign_hints`.
    for (body, this_ann) in this_scopes {
        crate::ast::infer_closure_this_scope::seed_this_assign_hints(
            ast,
            body,
            &this_ann,
            &mut closure_hints,
        );
    }
    (anns, hints::chain_return_hints(ast, closure_hints))
}

/// One top-level function's parameters, bindings and declared return.
fn collect_fn_anns<'a>(ast: &'a Ast, s: &'a Stmt, g: &mut Gather<'a>) {
    let Stmt::FnDecl {
        name,
        params,
        body,
        return_type,
        ..
    } = s
    else {
        return;
    };
    if let Some(rt) = return_type {
        g.declared_rets.insert(name.clone(), rt.clone());
    }
    for p in params {
        if let Some(ann) = &p.type_ann {
            let old = g.all_anns.insert(p.name.clone(), ann.clone());
            g.coll.param(&p.name, old, ann);
            if p.name == "__this" {
                g.this_scopes.push((body, ann.clone()));
            }
        } else {
            g.coll.unannotated(&p.name);
        }
    }
    collect_let_anns(
        ast,
        body,
        &mut g.all_anns,
        &mut g.closure_hints,
        &mut g.coll,
    );
    if let Some(ret_ann) = return_type {
        hints::seed_return_hints(ast, body, ret_ann, &mut g.closure_hints);
    }
}
