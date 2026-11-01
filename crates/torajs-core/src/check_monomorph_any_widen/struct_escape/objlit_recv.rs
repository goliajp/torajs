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
//! A method no path hands another receiver keeps no twin
//! ([`super::recv_gate`]).
//!
//! A body reading `arguments` keeps its argv pointer in the twin. A
//! body storing into an outer binding of a type the twin's `any`
//! values cannot go into (`string[]`, a `Map`) widens its receiver
//! alone. A value it reads off the receiver and stores there is `any`
//! in the twin, and an array of numbers, strings or booleans takes it
//! through the assignment's decode-copy (a non-array is the TypeError
//! of that crossing). The copy is unobservable only for a fresh value
//! (an array literal, a call's result), which nothing else holds:
//! `out = this._n` makes `out` the receiver's own array, and a copy
//! would part them. So the twin is minted when every such store is
//! a fresh value into such an array; any other store has no twin, and
//! only a fitting receiver runs the body.

use std::collections::{HashMap, HashSet, VecDeque};

use super::closure::{all_any, mint_one, outer_binding_ty, typed_outer_writes, untwinned};
use super::is_twin;
use super::recv_gate::RecvGate;
use super::target::objlit_accessor_twin_params;
use crate::ast::desugar_with::walk::{expr_children, stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, NameRead, Param, Stmt, body_reads, walk_stmts};
use crate::check::{Checker, Type};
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
    for (name, reads, accessor) in nominal_members(owned_ast, &c.expr_types, from) {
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
        // writes; what it stores there off `this` must have a crossing
        let typed_outer = typed_outer_writes(c, owned_ast, &name);
        let plan = if typed_outer.is_empty() {
            all_any(&params)
        } else if receiver_stores(owned_ast, &name, &typed_outer).is_some_and(|st| {
            st.iter().all(|(w, v)| {
                fresh(owned_ast, *v) && outer_binding_ty(c, &name, w).is_some_and(scalar_array)
            })
        }) {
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
/// body reads it and whether it is an accessor. A method no path hands
/// another receiver ([`RecvGate`]) is left out.
fn nominal_members(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    from: usize,
) -> Vec<(String, bool, bool)> {
    let mut gate: Option<RecvGate> = None;
    let mut seen: HashSet<&str> = HashSet::new();
    let mut names: Vec<(&str, bool)> = Vec::new();
    for e in &ast.exprs[from.min(ast.exprs.len())..] {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        for (key, v) in fields {
            let Expr::Closure { fn_name, .. } = ast.get_expr(*v) else {
                continue;
            };
            let accessor = key.starts_with("__getter_") || key.starts_with("__setter_");
            if is_twin(fn_name)
                || (!accessor
                    && !(gate.get_or_insert_with(|| RecvGate::new(ast, types))).may_rebind(key))
                || !seen.insert(fn_name)
            {
                continue;
            }
            names.push((fn_name, accessor));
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
            && seen.contains(name.as_str())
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

/// The stores into a binding among `outer` the body of `name` makes of
/// a value read off its receiver: `__this`, or a local of its own
/// holding one. A closure capturing such a name counts as reading it.
/// Every binding the body introduces counts: a for-of variable holds
/// what its element expression reads, a `using` what its initializer
/// reads, and a caught value may be anything. A body that builds a
/// closure answers every store into `outer` (the closure's own writes to
/// the body's locals are not walked here, so any local may hold such a
/// value), and `None` when one of its closures stores into `outer`
/// itself.
fn receiver_stores(ast: &Ast, name: &str, outer: &[String]) -> Option<Vec<(String, ExprId)>> {
    let body = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name: n, body, .. } if n == name => Some(body),
        _ => None,
    })?;
    let mut stores: Vec<(String, ExprId)> = Vec::new();
    let mut tainted: HashSet<String> = HashSet::from(["__this".to_string()]);
    let mut closures: Vec<String> = Vec::new();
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
            closures_in(ast, e, &mut closures);
            assigns_in(ast, e, &mut stores);
        }
    });
    if !closures.is_empty() {
        if closures_write(ast, closures, outer) {
            return None;
        }
        stores.retain(|(n, _)| outer.contains(n));
        return Some(stores);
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
    Some(
        (stores.into_iter())
            .filter(|(n, v)| outer.contains(n) && reads_any(ast, *v, &tainted))
            .collect(),
    )
}

/// Does expression `e` answer a value nothing else holds: an array
/// literal, or what a call or `new` returns (the shapes the let-decl
/// boundary decode-copies, `maybe_arr_any_to_typed`)?
fn fresh(ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::Array(_)
        | Expr::Call { .. }
        | Expr::New { .. }
        | Expr::NewDynamic { .. }
        | Expr::OptCall { .. } => true,
        Expr::As { expr: e, .. } | Expr::Sequence { right: e, .. } => fresh(ast, *e),
        _ => false,
    }
}

/// An array of numbers, strings or booleans: the binding types whose
/// assignment decode-copies an `any` value into a fresh block.
fn scalar_array(ty: &Type) -> bool {
    matches!(ty, Type::Array(e) if matches!(**e, Type::Number | Type::String | Type::Boolean))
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

/// The lifted closures built under expression `e`.
fn closures_in(ast: &Ast, e: ExprId, out: &mut Vec<String>) {
    if let Expr::Closure { fn_name, .. } = ast.get_expr(e) {
        out.push(fn_name.clone());
    }
    for c in expr_children(ast, e) {
        closures_in(ast, c, out);
    }
}

/// Does one of the lifted closures `names`, or one they build, store
/// into a binding among `outer`?
fn closures_write(ast: &Ast, mut names: Vec<String>, outer: &[String]) -> bool {
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(n) = names.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        for s in &ast.stmts {
            let Stmt::FnDecl { name, body, .. } = s else {
                continue;
            };
            if *name != n {
                continue;
            }
            let writes = crate::ast::free_vars_write::outer_writes(ast, s);
            if writes.iter().any(|w| outer.contains(w)) {
                return true;
            }
            walk_stmts(body, &mut |st| {
                for e in stmt_exprs(st) {
                    closures_in(ast, e, &mut names);
                }
            });
        }
    }
    false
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
