//! The receiver-polymorphic twin of an object literal's method or
//! accessor.
//!
//! `{ get g() { return this._v } }` lifts into a closure whose `__this`
//! is typed by the literal's own nominal struct (`objlit_nominal`), so
//! the body reads `this._v` at that layout's offset. §10.1.8.1
//! OrdinaryGet and §10.1.9.2 OrdinarySet run the accessor with the
//! ORIGINAL receiver as `this`, and that receiver need not be the
//! literal: an object inheriting from it (`Object.create(lit).g`), the
//! receiver argument of `Reflect.get` / `Reflect.set`, a primitive.
//! A method reading `this` meets the same receivers through
//! §10.2.1.2 OrdinaryCallBindThis (`Object.create(mk()).m()`, `.call`).
//! Such a receiver has no slot at that offset. The twin is the closure
//! cloned with `__this` (and every other parameter) `any`, reading the
//! receiver through the generic [[Get]] / [[Set]]; the mono adapter
//! hands it every call whose receiver does not fit the layout
//! (`ssa_lower_boxed_entry::twin_adapter_of`). A receiver of the
//! literal's own layout still runs the typed body.
//!
//! A body reading `arguments` keeps its argv pointer in the twin. A
//! body storing into an outer binding of a type the twin's `any`
//! values cannot go into (`string[]`, a `Map`) widens its receiver
//! alone, unless the stored value is read off the receiver: such a
//! body has no twin, and only a fitting receiver runs it.

use std::collections::{HashMap, HashSet, VecDeque};

use super::closure::{all_any, mint_one, typed_outer_writes, untwinned};
use super::is_twin;
use super::target::objlit_accessor_twin_params;
use crate::ast::desugar_with::walk::{expr_children, stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, NameRead, Param, Stmt, body_reads, walk_stmts};
use crate::check::Checker;
use crate::check_monomorph::WorkItem;
use crate::check_monomorph_any_widen::WidenTarget;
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
    // a nominal literal lists its methods and accessor slots among its
    // method fields
    if owned_ast.objlit_method_fields.values().all(Vec::is_empty) {
        return false;
    }
    // one look at each node: a node before `objlit_recv_scanned` is
    // never looked at again, nor is a closure skipped below retried.
    // That rests on two premises: the fixpoint only appends to the
    // arena, every literal it appends checked by the time this runs;
    // and a closure's answers here (whether it reads `__this`,
    // `untwinned`, `objlit_accessor_twin_params`) stay put for the rest of it
    let from = owned_ast.objlit_recv_scanned;
    owned_ast.objlit_recv_scanned = owned_ast.exprs.len();
    let mut minted = false;
    for (name, reads, accessor) in nominal_members(owned_ast, from) {
        if !reads {
            if accessor {
                owned_ast.objlit_thisfree_fns.insert(name);
            }
            continue;
        }
        if !untwinned(c, retired, &name) {
            continue;
        }
        let Some(params) = objlit_accessor_twin_params(owned_ast, &name) else {
            continue;
        };
        // a body storing into an outer binding the all-`any` values
        // cannot go into widens its receiver alone: its other slots
        // bind as the original's do, so it writes what the original
        // writes, unless what it stores there is read off `this`
        let typed_outer = typed_outer_writes(c, owned_ast, &name);
        let plan = if typed_outer.is_empty() {
            all_any(&params)
        } else if !stores_receiver_value(owned_ast, &name, &typed_outer) {
            vec![(0, WidenTarget::Scalar)]
        } else {
            continue;
        };
        let tables = (
            worklist as &mut _,
            call_retargets as &mut _,
            mono_decls as &mut _,
        );
        mint_one(c, owned_ast, (generics, cache), tables, &name, &plan);
        owned_ast.objlit_twinned_fns.insert(name);
        minted = true;
    }
    minted
}

/// The lifted closures, in arena order from node `from` on, standing in
/// an object literal's method or `__getter_<p>` / `__setter_<p>` slot
/// whose `__this` is the literal's nominal struct, each with whether its
/// body reads it and whether it is an accessor.
fn nominal_members(ast: &Ast, from: usize) -> Vec<(String, bool, bool)> {
    let mut names: Vec<(&str, bool)> = Vec::new();
    for e in &ast.exprs[from.min(ast.exprs.len())..] {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        for (key, v) in fields {
            let accessor = key.starts_with("__getter_") || key.starts_with("__setter_");
            if let Expr::Closure { fn_name, .. } = ast.get_expr(*v)
                && !is_twin(fn_name)
                && !names.iter().any(|(n, _)| n == fn_name)
            {
                names.push((fn_name, accessor));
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
            && names.iter().any(|(n, _)| n == name)
        {
            decls.insert(name, (params, body));
        }
    }
    names
        .into_iter()
        .filter_map(|(n, accessor)| {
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
                        accessor,
                    )
                })
        })
        .collect()
}

/// Does the body of `name` assign one of the bindings `outer` a value
/// read off its receiver: `__this`, or a local of its own holding one?
/// A closure capturing such a name counts as reading it. Every binding
/// the body introduces counts: a for-of variable holds what its element
/// expression reads, a `using` what its initializer reads, and a caught
/// value may be anything. A body that builds a closure answers yes: the
/// closure's own writes to the body's locals are not walked here.
fn stores_receiver_value(ast: &Ast, name: &str, outer: &[String]) -> bool {
    let Some(body) = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name: n, body, .. } if n == name => Some(body),
        _ => None,
    }) else {
        return true;
    };
    let mut stores: Vec<(String, ExprId)> = Vec::new();
    let mut tainted: HashSet<String> = HashSet::from(["__this".to_string()]);
    let mut builds_closure = false;
    walk_stmts(body, &mut |s| {
        match s {
            Stmt::LetDecl { name, init, .. } | Stmt::UsingDecl { name, init, .. } => {
                stores.push((name.clone(), *init))
            }
            Stmt::ForOf {
                var_name,
                elem_expr,
                ..
            } => stores.push((var_name.clone(), *elem_expr)),
            Stmt::ForOfSplitIter {
                var_name, parent, ..
            } => stores.push((var_name.clone(), *parent)),
            Stmt::Try {
                catch_param: Some(p),
                ..
            } => {
                tainted.insert(p.clone());
            }
            _ => {}
        }
        for e in stmt_exprs(s) {
            builds_closure |= has_closure(ast, e);
            assigns_in(ast, e, &mut stores);
        }
    });
    if builds_closure {
        return true;
    }
    loop {
        let before = tainted.len();
        for (n, v) in &stores {
            if reads_any(ast, *v, &tainted) {
                tainted.insert(n.clone());
            }
        }
        if tainted.len() == before {
            break;
        }
    }
    outer.iter().any(|o| tainted.contains(o))
}

/// Every `name = value` (plain or compound) under expression `e`.
fn assigns_in(ast: &Ast, e: ExprId, out: &mut Vec<(String, ExprId)>) {
    if let Expr::Assign { target, value } = ast.get_expr(e)
        && let Expr::Ident(n) = ast.get_expr(*target)
    {
        out.push((n.clone(), *value));
    }
    for c in expr_children(ast, e) {
        assigns_in(ast, c, out);
    }
}

/// Is there a closure under expression `e`?
fn has_closure(ast: &Ast, e: ExprId) -> bool {
    matches!(ast.get_expr(e), Expr::Closure { .. })
        || expr_children(ast, e)
            .into_iter()
            .any(|c| has_closure(ast, c))
}

/// Does expression `e` read one of `names`?
fn reads_any(ast: &Ast, e: ExprId, names: &HashSet<String>) -> bool {
    let here = match ast.get_expr(e) {
        Expr::Ident(n) => names.contains(n),
        Expr::Closure { captures, .. } => captures.iter().any(|c| names.contains(c)),
        _ => false,
    };
    here || expr_children(ast, e)
        .into_iter()
        .any(|c| reads_any(ast, c, names))
}
