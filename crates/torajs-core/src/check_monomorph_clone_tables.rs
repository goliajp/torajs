//! The per-ExprId entries of a specialization clone that the shared
//! side-table list (`ast::clone_body_tables`, which `clone_spec_body`
//! and the lifted-closure clones run through `carry_pairs`) does not
//! cover: the speculative `__cm_` rewrites a generic specialization or
//! an any-widened clone rebuilds over its own receiver (without them
//! the clone's check cannot demote a rewrite, and `o.m()` on a receiver
//! of no class calls that class's method), a call's stated type
//! arguments with the body's type parameters substituted, and the
//! per-call entries a demoted rewrite moves back to its call id.
//!
//! Split from `check_monomorph.rs` at the 500-line file cap.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId, Stmt};

/// A demoted speculative `__cm_` rewrite gets the ALT node's shape
/// back at the CALL ExprId, and lowering consults the call id — so
/// the per-call entries the alt node owns move with it.
///
/// * the T-28 pad count — the demoted re-check typed the alt node; a
///   miss leaves `d.m()` with missing any-params reading garbage
///   registers (the struct-method pad miss).
/// * the default pad's records — the call's own entries counted the
///   receiver the `__cm_` form passes as its first argument (`o.m(1)`
///   on `m(a, b = 5)` answered `arguments.length` 2) and named its
///   positions, and the alt pads only the defaults its callee cannot
///   bind itself (`apply_args_recv::callee_fills`).
pub(crate) fn carry_demoted(
    c: &mut crate::check::Checker,
    owned_ast: &mut Ast,
    call: ExprId,
    alt: ExprId,
) {
    if let Some(n) = c.arity_pad_count.get(&alt).copied() {
        c.arity_pad_count.insert(call, n);
    }
    match owned_ast.default_padded_argc.get(&alt).copied() {
        Some(n) => owned_ast.default_padded_argc.insert(call, n),
        None => owned_ast.default_padded_argc.remove(&call),
    };
    match owned_ast.default_undefined_slots.get(&alt).cloned() {
        Some(s) => owned_ast.default_undefined_slots.insert(call, s),
        None => owned_ast.default_undefined_slots.remove(&call),
    };
}

/// A call's stated type arguments, and a `new`'s defaults, onto its
/// clone with this body's type parameters substituted (`new
/// L<T[]>(...)` in `L<number>`'s specialization states `L<number[]>`);
/// a default only where the class sees them ([`crate::ast::NewDefaults`]).
pub(crate) fn carry_type_args(
    owned_ast: &mut Ast,
    id_map: &[(ExprId, ExprId)],
    subst: &[(String, String)],
) {
    for &(old, new) in id_map {
        let news = owned_ast.decl_type_params.news.get(&old);
        let spelled = (owned_ast.call_type_args.get(&old)).map(|spellings| match news {
            Some(n) => n.specialize_args(spellings, subst),
            None => (spellings.iter())
                .map(|a| crate::ast::type_ann::subst::substitute_in_ann(a, subst))
                .collect(),
        });
        let news = news.map(|n| n.specialize(subst));
        if let Some(spelled) = spelled {
            owned_ast.call_type_args.insert(new, spelled);
        }
        if let Some(n) = news {
            owned_ast.decl_type_params.news.insert(new, n);
        }
    }
}

/// The alt node of a speculative rewrite is no node of the cloned
/// body: rebuild it over the clone's own receiver and arguments. The
/// rewrites the program's own check demoted are in their member-call
/// shape already; the ones it kept may still demote in the clone, whose
/// receiver can type another way (a class parameter widened to `any`).
pub(crate) fn carry_speculative(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let alts: Vec<(ExprId, ExprId, ExprId)> = (id_map.iter())
        .filter_map(|&(old, new)| {
            (owned_ast.speculative_cm_rewrites.get(&old)).map(|&a| (old, new, a))
        })
        .collect();
    for (old, new, alt) in alts {
        let Expr::Call { callee, .. } = owned_ast.get_expr(alt) else {
            continue;
        };
        let Expr::Member { name, .. } = owned_ast.get_expr(*callee) else {
            continue;
        };
        let (name, member_span) = (name.clone(), owned_ast.expr_spans[callee.0 as usize]);
        let Expr::Call { callee, args } = owned_ast.get_expr(new) else {
            continue;
        };
        if !matches!(
            owned_ast.get_expr(*callee),
            Expr::Ident(_) | Expr::UndefSlot(_)
        ) {
            continue;
        }
        let Some((&recv, rest)) = args.split_first() else {
            continue;
        };
        let rest = rest.to_vec();
        let rest = alt_args(owned_ast, old, rest);
        let member = owned_ast.add_expr(Expr::Member { obj: recv, name });
        owned_ast.set_expr_span(member, member_span);
        let call = owned_ast.add_expr(Expr::Call {
            callee: member,
            args: rest,
        });
        owned_ast.set_expr_span(call, owned_ast.expr_spans[new.0 as usize]);
        owned_ast.speculative_cm_rewrites.insert(new, call);
    }
}

/// The clone's user arguments `rest` (the rewrite `old`'s, receiver
/// apart) as the alt carries them: of the class's defaults the rewrite
/// padded, the literal and absent ones come off again, since the alt
/// leaves those to its callee (`apply_args_recv::callee_fills`). The
/// rewrite's own pad records say which positions it padded — the
/// source-written argc (receiver counted) and the positions where a
/// written `undefined` took a default, which get an `undefined` back.
fn alt_args(ast: &mut Ast, old: ExprId, mut rest: Vec<ExprId>) -> Vec<ExprId> {
    use crate::ssa_lower_boxed_entry::DfltLit;
    let written = (ast.default_padded_argc.get(&old)).map_or(rest.len(), |w| w.saturating_sub(1));
    let slots = ast
        .default_undefined_slots
        .get(&old)
        .cloned()
        .unwrap_or_default();
    let absent =
        |ast: &Ast, e: ExprId| crate::ast::apply_args_materialize::is_absent_default(ast, e);
    for (u, arg) in rest.iter_mut().enumerate() {
        let padded = u >= written || slots.contains(&(u + 1));
        if padded && !absent(ast, *arg) && DfltLit::of_default(ast, *arg).is_some() {
            let span = ast.expr_spans[arg.0 as usize];
            *arg = ast.add_expr(Expr::Ident("undefined".into()));
            ast.set_expr_span(*arg, span);
            if u >= written {
                // a missing argument's hole, as `apply_default_args` mints it
                ast.arity_hole_args.insert(*arg);
            }
        }
    }
    while rest.len() > written && rest.last().is_some_and(|&a| absent(ast, a)) {
        rest.pop();
    }
    rest
}

/// A generic specialization's name suffix and type substitution.
type Spec<'a> = (&'a str, &'a [(String, String)]);

/// Clone the lifted closures of the generic specialization `decl`
/// (`check_monomorph_closures::clone_spec_closures`, `spec` its suffix
/// and substitution) and check it as a statement, the speculative
/// rewrites of its body (`id_map`) and of its closures carried; each
/// one the check demoted gets its member-call shape back
/// ([`restore_clone`]). Returns the closures' rename map.
pub(crate) fn check_clone(
    c: &mut crate::check::Checker,
    owned_ast: &mut Ast,
    (decl, spec): (&Stmt, Spec<'_>),
    id_map: &[(ExprId, ExprId)],
) -> HashMap<String, String> {
    let (suffix, subst) = spec;
    let (rename, closure_ids) = crate::check_monomorph_closures::clone_spec_closures(
        c,
        owned_ast,
        (suffix, id_map),
        (subst, true),
        None,
    );
    let saved_spec_body = std::mem::replace(&mut c.checking_spec_body, true);
    crate::let_widen::check_spec_stmt(c, owned_ast, decl);
    c.checking_spec_body = saved_spec_body;
    restore_clone(c, owned_ast, id_map, &closure_ids);
    rename
}

/// After a clone's check (its body's ids `id_map`, its closures'
/// `closure_ids`), give each speculative rewrite the check demoted its
/// member-call shape back, as `monomorphize_and_check` does for the
/// program's own before cloning.
pub(crate) fn restore_clone(
    c: &mut crate::check::Checker,
    owned_ast: &mut Ast,
    id_map: &[(ExprId, ExprId)],
    closure_ids: &[(ExprId, ExprId)],
) {
    for &(_, new) in id_map.iter().chain(closure_ids) {
        if let Some(&alt) = c.demoted_cm_rewrites.get(&new) {
            restore(c, owned_ast, new, alt);
        }
    }
}

/// Give the demoted rewrite `call` its member-call shape `alt` back.
/// It leaves the rewrite table with that: a later check can still walk
/// the restored call (a clone's re-check reaches into the closures it
/// shares with the program), and there, as in the lowering, it is a
/// plain member call whose first argument is not a receiver.
pub(crate) fn restore(
    c: &mut crate::check::Checker,
    owned_ast: &mut Ast,
    call: ExprId,
    alt: ExprId,
) {
    debug_assert!(!restored(owned_ast, call, alt), "restored twice");
    owned_ast.exprs[call.0 as usize] = owned_ast.exprs[alt.0 as usize].clone();
    carry_demoted(c, owned_ast, call, alt);
    owned_ast.speculative_cm_rewrites.remove(&call);
}

/// Whether the rewrite `eid` (its member-call shape `alt`) wears that
/// shape again; only debug checks ask, since `restore` takes a restored
/// rewrite out of the table.
pub(crate) fn restored(ast: &Ast, eid: ExprId, alt: ExprId) -> bool {
    matches!((ast.get_expr(eid), ast.get_expr(alt)),
        (Expr::Call { callee: a, .. }, Expr::Call { callee: b, .. }) if a == b)
}
