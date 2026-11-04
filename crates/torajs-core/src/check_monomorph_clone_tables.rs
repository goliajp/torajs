//! Per-ExprId side tables that must ride a specialization clone.
//!
//! `clone_spec_body` deep-clones a generic body into fresh ExprIds;
//! anything the pipeline recorded against the ORIGINAL ids is
//! invisible to the clone unless copied across the id map. Two
//! registries qualify today — both keyed by a call/destructuring
//! site the clone reproduces verbatim:
//!
//! * `ary_destr_groups` — the array-destructuring group registry, so
//!   the specialization's own check picks each group's lane (it can
//!   differ per instantiation: the same `const [a, b] = xs`
//!   destructures an array in one and a generator in the next).
//! * `default_padded_argc` — the source-written argument count of a
//!   call `apply_default_args` padded; without the carry the fresh
//!   ExprId falls back to the padded length and the head-less tier's
//!   `arguments.length` over-counts.
//! * `default_undefined_slots` — the positions where that pad replaced
//!   a written `undefined` with the declared default, which the clone's
//!   deep copy of the default no longer shows.
//! * `arity_hole_args` — the `undefined` that same pad wrote into a
//!   slot with no default of its own; the mark is what types it
//!   `Any` instead of `Undefined`.
//! * `field_default_objlits` — the class a nested field-default
//!   literal mints a cell of; without it the specialization's copy
//!   falls back to naming the enclosing factory's class.
//! * `speculative_cm_rewrites`, for a generic specialization only
//!   ([`check_clone`]) — the member-call shape of a call desugar
//!   rewrote to a class method by name alone; without it the
//!   specialization's check cannot demote the rewrite, and `o.m()` on
//!   a receiver of no class calls that class's method.
//!
//! Split from `check_monomorph.rs` at the 500-line file cap.

use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ssa_lower_deep_clone_expr::deep_clone_expr;

/// A demoted speculative `__cm_` rewrite gets the ALT node's shape
/// back at the CALL ExprId, and lowering consults the call id — so
/// the per-call entries the alt node owns move with it.
///
/// * the T-28 pad count — the demoted re-check typed the alt node; a
///   miss leaves `d.m()` with missing any-params reading garbage
///   registers (the struct-method pad miss).
/// * the default pad's source argc — the call's own entry counted
///   the receiver the `__cm_` form passes as its first argument, so
///   `o.m(1)` on `m(a, b = 5)` answered `arguments.length` 2.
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
}

/// Copy every per-ExprId registry entry from the cloned-from ids to
/// their clones.
pub(crate) fn carry(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let groups: Vec<(ExprId, i64)> = id_map
        .iter()
        .filter_map(|&(old, new)| {
            owned_ast
                .ary_destr_groups
                .get(&old)
                .map(|&limit| (new, limit))
        })
        .collect();
    owned_ast.ary_destr_groups.extend(groups);
    let argc: Vec<(ExprId, usize)> = id_map
        .iter()
        .filter_map(|&(old, new)| {
            owned_ast
                .default_padded_argc
                .get(&old)
                .map(|&count| (new, count))
        })
        .collect();
    owned_ast.default_padded_argc.extend(argc);
    let slots: Vec<(ExprId, Vec<usize>)> = id_map
        .iter()
        .filter_map(|&(old, new)| {
            (owned_ast.default_undefined_slots.get(&old)).map(|v| (new, v.clone()))
        })
        .collect();
    owned_ast.default_undefined_slots.extend(slots);
    // `synth_promise_static_calls` — the async desugar's own settle
    // spellings: a cloned async body reproduces those Call sites, and
    // the clone bypasses the Promise-static patch probe as they do.
    let synth: Vec<ExprId> = id_map
        .iter()
        .filter_map(|&(old, new)| {
            owned_ast
                .synth_promise_static_calls
                .contains(&old)
                .then_some(new)
        })
        .collect();
    owned_ast.synth_promise_static_calls.extend(synth);
    carry_awaits(owned_ast, id_map);
    // `arity_hole_args` — the default pad's hole fillers (rotation
    // 515). A cloned body reproduces the padded call verbatim, and a
    // clone whose hole lost the mark types it `Undefined` again,
    // which is the disagreement the mark exists to close.
    let holes: Vec<ExprId> = id_map
        .iter()
        .filter_map(|&(old, new)| owned_ast.arity_hole_args.contains(&old).then_some(new))
        .collect();
    owned_ast.arity_hole_args.extend(holes);
    // `field_default_objlits` — a generic class's specialization
    // reproduces its factory's `__this` seed verbatim, nested field
    // defaults included; a clone that lost the mark stamps the
    // factory's identity on a cell of another class again.
    let owners: Vec<(ExprId, String)> = id_map
        .iter()
        .filter_map(|&(old, new)| {
            owned_ast
                .field_default_objlits
                .get(&old)
                .map(|cname| (new, cname.clone()))
        })
        .collect();
    owned_ast.field_default_objlits.extend(owners);
    carry_optchain(owned_ast, id_map);
    carry_rest_packed(owned_ast, id_map);
    carry_guarded_writes(owned_ast, id_map);
}

/// `guarded_writes` — a cloned write keeps its dead-zone check, on a
/// copy of its own: the check is no child of the body, and one id read
/// from two bodies is the collision a clone exists to avoid.
pub(crate) fn carry_guarded_writes(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    for &(old, new) in id_map {
        if let Some(&ok) = owned_ast.guarded_writes.get(&old) {
            let copy = deep_clone_expr(owned_ast, &mut Vec::new(), ok);
            owned_ast.guarded_writes.insert(new, copy);
        }
    }
}

/// `rest_packed_sites` / `rest_packed_from` — a cloned body reproduces
/// its packed rest calls, and a clone that lost the marks reads the
/// packed tail as a written array: the checker widens no rest slot for
/// it and `Array.from` walks a spread source as an array-like.
pub(crate) fn carry_rest_packed(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    for &(old, new) in id_map {
        if let Some(&given) = owned_ast.rest_packed_sites.get(&old) {
            owned_ast.rest_packed_sites.insert(new, given);
        }
        if owned_ast.rest_packed_from.contains(&old) {
            owned_ast.rest_packed_from.insert(new);
        }
    }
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
        if let Some(spellings) = owned_ast.call_type_args.get(&old) {
            let spelled = match news {
                Some(n) => n.specialize_args(spellings, subst),
                None => (spellings.iter())
                    .map(|a| crate::ssa_lower::substitute_in_ann(a, subst))
                    .collect(),
            };
            owned_ast.call_type_args.insert(new, spelled);
        }
        if let Some(n) = owned_ast.decl_type_params.news.get(&old) {
            let n = n.specialize(subst);
            owned_ast.decl_type_params.news.insert(new, n);
        }
    }
}

/// The alt node of a speculative rewrite is no node of the cloned
/// body: rebuild it over the clone's own receiver and arguments. A body
/// the program's own check walked (a lifted closure, a plain function's
/// widened clone) holds the rewrites that check demoted in their
/// member-call shape already; those are no rewrites to carry.
pub(crate) fn carry_speculative(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let alts: Vec<(ExprId, ExprId)> = (id_map.iter())
        .filter_map(|&(old, new)| (owned_ast.speculative_cm_rewrites.get(&old)).map(|&a| (new, a)))
        .collect();
    for (new, alt) in alts {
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
        if !matches!(owned_ast.get_expr(*callee), Expr::Ident(_)) {
            continue;
        }
        let Some((&recv, rest)) = args.split_first() else {
            continue;
        };
        let rest = rest.to_vec();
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

/// A generic specialization's name suffix and type substitution.
type Spec<'a> = (&'a str, &'a [(String, String)]);

/// Clone the lifted closures of the generic specialization `decl`
/// (`check_monomorph_closures::clone_spec_closures`, `spec` its suffix
/// and substitution) and check it as a statement, the speculative
/// rewrites of its body (`id_map`) and of its closures carried; each
/// one the check demoted gets its member-call shape back, as
/// `monomorphize_and_check` gives the program's own before cloning.
/// Returns the closures' rename map.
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
    carry_speculative(owned_ast, id_map);
    let saved_spec_body = std::mem::replace(&mut c.checking_spec_body, true);
    crate::let_widen::check_spec_stmt(c, owned_ast, decl);
    c.checking_spec_body = saved_spec_body;
    restore_demoted(c, owned_ast, id_map);
    restore_demoted(c, owned_ast, &closure_ids);
    rename
}

fn restore_demoted(
    c: &mut crate::check::Checker,
    owned_ast: &mut Ast,
    id_map: &[(ExprId, ExprId)],
) {
    for &(_, new) in id_map {
        if let Some(&alt) = c.demoted_cm_rewrites.get(&new) {
            owned_ast.exprs[new.0 as usize] = owned_ast.exprs[alt.0 as usize].clone();
            carry_demoted(c, owned_ast, new, alt);
        }
    }
}

/// An `await` read and the frame-settled return of a suspending body:
/// a clone that lost the first reads the awaited operand's `value`
/// field, one that lost the second returns the settle call's promise.
pub(crate) fn carry_awaits(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let marks: Vec<(ExprId, bool)> = (id_map.iter())
        .filter_map(|&(old, new)| {
            let read = owned_ast.await_value_reads.contains(&old);
            let ret = owned_ast.async_ssa.return_calls.contains(&old);
            (read || ret).then_some((new, read))
        })
        .collect();
    for (new, read) in marks {
        if read {
            owned_ast.await_value_reads.insert(new);
        } else {
            owned_ast.async_ssa.return_calls.insert(new);
        }
    }
}

/// `optchain_calls` / `paren_optchain_calls` — the guard of an optional
/// call `a?.m()` (§13.3.9): a clone that lost them lowers a plain call,
/// which throws on a nullish `a`. The base is a node under the call, so
/// the clone is guarded by the cloned base.
fn carry_optchain(owned_ast: &mut Ast, id_map: &[(ExprId, ExprId)]) {
    let map: std::collections::HashMap<ExprId, ExprId> = id_map.iter().copied().collect();
    for &(old, new) in id_map {
        if let Some(base) = owned_ast.optchain_calls.get(&old).copied() {
            let base = map.get(&base).copied().unwrap_or(base);
            owned_ast.optchain_calls.insert(new, base);
        }
        if owned_ast.paren_optchain_calls.contains(&old) {
            owned_ast.paren_optchain_calls.insert(new);
        }
    }
}
