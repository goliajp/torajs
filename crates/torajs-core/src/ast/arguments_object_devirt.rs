//! RFC 20260801-arguments-method-face — fn-value alias
//! devirtualization, a pre-pass of
//! [`super::arguments_object::desugar_arguments_object`].
//!
//! A declare-then-assign fn-NAME value (`var ref; ref = <genexpr /
//! named fn>`) folds to `let ref = Closure __forward_<f>` (uninit-let
//! splice + the forwarder rename). Calls through the alias then ride
//! the forwarder's declared-arity relay, which drops every over-arity
//! arg — so a generator factory's `[...arguments]` capture reaches
//! the body empty, and the static-argv face never admits `f` (the
//! alias's value read is a non-call reference). When the alias is
//! consumed EXCLUSIVELY by direct calls, rewrite each call's callee
//! to `f` itself and drop the alias decl: the sites become ordinary
//! direct calls, the face analyses see them uniformly, and the relay
//! (plus its arg drop) is bypassed entirely (test262
//! gen-func-expr-args-trailing-comma family).
//!
//! Gated on `f`'s body touching `arguments`: a fn with no arguments
//! face keeps its alias untouched — an over-arity direct call would
//! otherwise turn today's legal pad/drop closure call into a checker
//! arity error.
//!
//! A relay the fold leaves unreferenced goes too. Its body still
//! calls `f`, and once `desugar_implicit_generics` has made an
//! untyped `f` a generic template, that template never lowers under
//! its own name — the dead relay's call then died at
//! `resolve_callee` ("unknown function `f`") for exactly the aliases
//! this pass had already folded (`const cg = g; cg(1); cg(1, 2)` on
//! `function g(a, b) { … arguments.length }`).

use super::arguments_object_walkers::{
    body_has_arguments_length, body_has_non_length_arguments_touch,
};
use super::{Ast, Expr, ExprId, NameRead, Stmt, body_reads};
use crate::ast::type_ann::kw;
use crate::check_monomorph_any_widen::struct_escape::twin_clone_params;

pub(super) fn devirtualize_fn_value_aliases(ast: &mut Ast) {
    use std::collections::{HashMap, HashSet};
    // alias binding name → forwarder target fn name, for top-level
    // `let x = Closure __forward_<f> captures=[]` decls whose target
    // exists as a top-level FnDecl with an arguments touch.
    let mut aliases: HashMap<String, (usize, String)> = HashMap::new();
    // alias binding name → (its init expr, the relay it holds)
    let mut alias_relays: HashMap<String, (ExprId, String)> = HashMap::new();
    for (si, s) in ast.stmts.iter().enumerate() {
        let Stmt::LetDecl { name, init, .. } = s else {
            continue;
        };
        let Expr::Closure { fn_name, captures } = ast.get_expr(*init) else {
            continue;
        };
        if !captures.is_empty() {
            continue;
        }
        let Some(target) = relay_target(ast, fn_name) else {
            continue;
        };
        if keeps_any_call_rules(ast, s, &target) {
            continue;
        }
        alias_relays.insert(name.clone(), (*init, fn_name.clone()));
        if touches_arguments(ast, &target) {
            aliases.insert(name.clone(), (si, target));
        }
    }
    if aliases.is_empty() {
        return;
    }
    // An alias survives only when every arena reference is a direct
    // Call callee or its own decl init slot — same conservatism as
    // the binding-safety walk (any other use kills it: those sites
    // still need the closure value).
    let mut drop_idxs: Vec<usize> = Vec::new();
    let mut folded_relays: HashSet<String> = HashSet::new();
    for (name, (si, target)) in &aliases {
        let eids: HashSet<u32> = (0..ast.exprs.len() as u32)
            .filter(|&i| matches!(&ast.exprs[i as usize], Expr::Ident(n) if n == name))
            .collect();
        let mut call_sites: Vec<u32> = Vec::new();
        let mut call_idxs: Vec<usize> = Vec::new();
        for (ci, e) in ast.exprs.iter().enumerate() {
            if let Expr::Call { callee, .. } = e
                && eids.contains(&callee.0)
            {
                call_sites.push(callee.0);
                call_idxs.push(ci);
            }
        }
        if eids.len() != call_sites.len() || call_sites.is_empty() {
            continue;
        }
        // Knife 5 (rotation 273) — a `__this`-first target (a
        // this-reading static's `__smany_<C>__<m>(__this: any, …)`
        // twin, or a `bind_this_param` declaration) is called through
        // the relay's PUBLIC face, which skips the receiver slot and
        // feeds `undefined`. Bypassing the relay
        // must do the same, or the first user argument lands in the
        // receiver slot (probe: `ref(9, "z")` fed 9 into `__this`
        // and dropped "z", and the shifted argc broke the static
        // face's uniform vote next to a normal direct call).
        let takes_this = ast.stmts.iter().any(|s| {
            matches!(s, Stmt::FnDecl { name: n, params, .. }
                if n == target && params.first().is_some_and(|p| p.name == "__this"))
        });
        let undef_args: Vec<ExprId> = call_idxs
            .iter()
            .map(|_| ast.add_expr(Expr::Ident("undefined".into())))
            .collect();
        for (k, eid) in call_sites.iter().enumerate() {
            ast.exprs[*eid as usize] = Expr::Ident(target.clone());
            if takes_this && let Expr::Call { args, .. } = &mut ast.exprs[call_idxs[k]] {
                args.insert(0, undef_args[k]);
            }
        }
        drop_idxs.push(*si);
        // The dropped decl's init stays in the arena as a dead expr;
        // neutralize it so the reference count below sees only live
        // holders of the relay.
        let (init, relay) = &alias_relays[name];
        ast.exprs[init.0 as usize] = Expr::Ident("undefined".into());
        folded_relays.insert(relay.clone());
    }
    drop_idxs.sort_unstable_by(|a, b| b.cmp(a));
    for si in drop_idxs {
        ast.stmts.remove(si);
    }
    let still_held: HashSet<&str> = ast
        .exprs
        .iter()
        .filter_map(|e| match e {
            Expr::Closure { fn_name, .. } if folded_relays.contains(fn_name) => {
                Some(fn_name.as_str())
            }
            _ => None,
        })
        .collect();
    let dead: HashSet<String> = folded_relays
        .iter()
        .filter(|r| !still_held.contains(r.as_str()))
        .cloned()
        .collect();
    if !dead.is_empty() {
        ast.stmts
            .retain(|s| !matches!(s, Stmt::FnDecl { name, .. } if dead.contains(name)));
    }
}

/// The fn a `__forward_` relay's body calls — read off the forwarding
/// call, not off the prefix (the `ssa_lower_boxed_entry::relay`
/// account, rotation 626). The two differ for a `this`-reading STATIC
/// method: its relay forwards to the receiver-polymorphic `__smany_`
/// twin with an `undefined` receiver (`ast/forwarder_synth.rs`), and
/// a bypass that read `__sm_<C>__<m>` off the prefix entered the
/// mono instead — whose `this` is the class object by compile-time
/// mint — so `var r = C.m; r(1, 2)` answered `this === C` true for
/// exactly the bodies that also read `arguments`.
fn relay_target(ast: &Ast, fn_name: &str) -> Option<String> {
    super::shell_target(fn_name)?;
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name, body, .. } if name == fn_name => match body.as_slice() {
            [Stmt::Return(Some(eid))] => match ast.get_expr(*eid) {
                Expr::Call { callee, .. } => match ast.get_expr(*callee) {
                    Expr::Ident(target) => Some(target.clone()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        },
        _ => None,
    })
}

fn touches_arguments(ast: &Ast, target: &str) -> bool {
    ast.stmts.iter().any(|s| {
        matches!(s, Stmt::FnDecl { name, body, .. }
            if name == target
                && (body_has_arguments_length(ast, body)
                    || body_has_non_length_arguments_touch(ast, body)))
    })
}

/// Whether the alias `decl` keeps its own call rules rather than being
/// folded into `target()`, whose arity the checker would then test: it
/// is annotated `any` (`const gv: any = g` makes `gv()` legal at any
/// width, and makes the relay a value called through `any`) and the
/// `any` lane answers every call of `target` as the source wrote it.
///
/// The target is a plain declaration: no generator, async body,
/// receiver head or other hidden parameter, and no parameter default
/// (the call site pads defaults, and the `any` lane would count the
/// padding). With every parameter untyped or `any`, nothing is
/// converted. Otherwise the body reads nothing but `arguments.length`,
/// reads each typed parameter in its own scope only, and the
/// struct-escape lane can clone it ([`twin_clone_params`]): its
/// all-`any` twin carries the hidden
/// argc and takes every argument a parameter the body reads cannot
/// hold as passed, `undefined` included. A body reading argument
/// values has no such twin, and a typed parameter would bind a missing
/// argument as its type's zero. Every other target keeps the fold, and
/// with it the checker's arity test.
fn keeps_any_call_rules(ast: &Ast, decl: &Stmt, target: &str) -> bool {
    if !matches!(decl, Stmt::LetDecl { type_ann: Some(t), .. } if kw::is_any(t)) {
        return false;
    }
    ast.stmts.iter().any(|s| match s {
        Stmt::FnDecl {
            name,
            params,
            body,
            is_generator,
            ..
        } if name == target => {
            let plain = !is_generator
                && !ast.async_fns.contains(target)
                && params
                    .iter()
                    .all(|p| !p.name.starts_with("__") && p.default.is_none());
            let typed = |p: &&super::Param| p.type_ann.as_deref().is_some_and(|t| !kw::is_any(t));
            let all_any = !params.iter().any(|p| typed(&p));
            // a closure in the twin still captures into the typed
            // body's environment layout
            let twinned = !body_has_non_length_arguments_touch(ast, body)
                && twin_clone_params(ast, target, false).is_some()
                && params
                    .iter()
                    .filter(typed)
                    .all(|p| body_reads(ast, body, &p.name) != NameRead::Nested);
            plain && (all_any || twinned)
        }
        _ => false,
    })
}
