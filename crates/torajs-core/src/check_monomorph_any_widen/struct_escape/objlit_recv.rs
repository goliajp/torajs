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
//! alone. The twin is minted only when every such store is an array
//! literal or what a call or `new` answers, into an array of numbers,
//! strings or booleans. A literal keeps its element type in the twin;
//! a call off the `any` receiver (`out = this.get()`) answers `any`
//! there, and a binding assigned an `any` value is `any` from its
//! declaration (`crate::let_widen`), so `out` holds the very array the
//! call answered, uncopied. A store of a read off the receiver (`out =
//! this._n`) has no twin, and only a fitting receiver runs the body.

use std::collections::{HashMap, HashSet, VecDeque};

use super::closure::{all_any, mint_one, outer_binding_ty, typed_outer_writes, untwinned};
use super::declares_lossy_slot;
use super::is_twin;
use super::recv_gate::RecvGate;
use super::target::objlit_accessor_twin_params;
use crate::ast::{Ast, Expr, ExprId, NameRead, Param, Stmt, body_reads};
use crate::check::Checker;
use crate::check_monomorph::WorkItem;
use crate::check_monomorph_any_widen::WidenTarget;
use crate::ssa_lower_generics_monomorph::Generics;
use stores::{receiver_stores, scalar_array, twin_store};

mod stores;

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
    for (name, reads, accessor, args_only) in nominal_members(c, owned_ast, from) {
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
        // a method admitted for a call off an `any` value alone needs
        // its argument slots widened, so a twin widening its receiver
        // alone would only cost
        let plan = if typed_outer.is_empty() {
            all_any(&params)
        } else if !args_only
            && receiver_stores(owned_ast, &name, &typed_outer).is_some_and(|st| {
                st.iter().all(|(w, v)| {
                    twin_store(owned_ast, *v)
                        && outer_binding_ty(c, &name, w).is_some_and(scalar_array)
                })
            })
        {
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
/// body reads it, whether it is an accessor, and whether only a call off
/// an `any` value admits it. A method no path hands another receiver
/// ([`RecvGate`]) is left out, but for one called off an `any` value
/// that declares a slot such a call may hand what it cannot hold. A
/// method whose body never reads `this` takes no nominal `__this`, so
/// is no member: the lifted-closure twin covers it.
fn nominal_members(c: &Checker, ast: &Ast, from: usize) -> Vec<(String, bool, bool, bool)> {
    let mut gate: Option<RecvGate> = None;
    let mut seen: HashSet<&str> = HashSet::new();
    // name, accessor, admitted for its arguments alone
    let mut names: Vec<(&str, bool, bool)> = Vec::new();
    for e in &ast.exprs[from.min(ast.exprs.len())..] {
        let Expr::ObjectLit { fields } = e else {
            continue;
        };
        for (key, v) in fields {
            let Expr::Closure { fn_name, .. } = ast.get_expr(*v) else {
                continue;
            };
            let accessor = key.starts_with("__getter_") || key.starts_with("__setter_");
            if is_twin(fn_name) {
                continue;
            }
            let mut args_only = false;
            if !accessor {
                let gate = gate.get_or_insert_with(|| RecvGate::new(ast, &c.expr_types, None));
                args_only = !gate.may_rebind(key);
                if args_only && !gate.called_off_any(key) {
                    continue;
                }
            }
            if seen.insert(fn_name) {
                names.push((fn_name, accessor, args_only));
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
            && seen.contains(name.as_str())
        {
            decls.insert(name, (params, body));
        }
    }
    names
        .into_iter()
        .filter_map(|(n, accessor, args_only)| {
            let (params, body) = decls.get(n)?;
            let nominal = |p: &Param| {
                p.name == "__this"
                    && (p.type_ann.as_deref())
                        .is_some_and(|a| a.starts_with(crate::ast::desugar_names::OBJLIT_CLASS))
            };
            (params.iter().any(nominal)
                && (!args_only
                    || declares_lossy_slot(&c.aliases, &c.generic_alias_decls, params.iter())))
            .then(|| {
                (
                    n.to_string(),
                    body_reads(ast, body, "__this") != NameRead::No,
                    accessor,
                    args_only,
                )
            })
        })
        .collect()
}
