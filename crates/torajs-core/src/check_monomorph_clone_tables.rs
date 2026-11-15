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
/// * the default pad — the alt is never padded with the class's
///   defaults (they are not the callee's once the receiver is no
///   instance of the class), so the entries the call's own pad left
///   go: its source argc counted the receiver the `__cm_` form passes
///   first (`o.m(1)` on `m(a, b = 5)` answered `arguments.length` 2),
///   and its written-`undefined` slots name positions of that form.
pub(crate) fn carry_demoted(
    c: &mut crate::check::Checker,
    owned_ast: &mut Ast,
    call: ExprId,
    alt: ExprId,
) {
    if let Some(n) = c.arity_pad_count.get(&alt).copied() {
        c.arity_pad_count.insert(call, n);
    }
    owned_ast.default_padded_argc.remove(&call);
    owned_ast.default_undefined_slots.remove(&call);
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
                .map(|a| crate::ssa_lower::substitute_in_ann(a, subst))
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
        if !matches!(owned_ast.get_expr(*callee), Expr::Ident(_)) {
            continue;
        }
        let Some((&recv, rest)) = args.split_first() else {
            continue;
        };
        let rest = rest.to_vec();
        let rest = unpadded(owned_ast, old, &rest);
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
/// apart) with the class's default pad taken off: the alt is never
/// padded (`apply_default_args`), so the clone's alt must not be
/// either. The pad's own records on `old` say what it did — the
/// source-written argc (receiver counted) and the positions where a
/// written `undefined` took a default, which get an `undefined` back.
fn unpadded(ast: &mut Ast, old: ExprId, rest: &[ExprId]) -> Vec<ExprId> {
    let mut out = rest.to_vec();
    if let Some(&written) = ast.default_padded_argc.get(&old) {
        out.truncate(written.saturating_sub(1));
    }
    let slots = ast.default_undefined_slots.get(&old).cloned();
    for slot in slots.into_iter().flatten() {
        let Some(user) = slot.checked_sub(1).filter(|&u| u < out.len()) else {
            continue;
        };
        let span = ast.expr_spans[out[user].0 as usize];
        let undef = ast.add_expr(Expr::Ident("undefined".into()));
        ast.set_expr_span(undef, span);
        out[user] = undef;
    }
    out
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
            debug_assert!(!restored(owned_ast, new, alt), "restored twice");
            owned_ast.exprs[new.0 as usize] = owned_ast.exprs[alt.0 as usize].clone();
            carry_demoted(c, owned_ast, new, alt);
        }
    }
}

/// Whether the rewrite `eid` (its member-call shape `alt`) wears that
/// shape again. A restored rewrite is never checked again: its check
/// would read the member call as the rewrite and decide nothing the
/// lowering reads.
pub(crate) fn restored(ast: &Ast, eid: ExprId, alt: ExprId) -> bool {
    matches!((ast.get_expr(eid), ast.get_expr(alt)),
        (Expr::Call { callee: a, .. }, Expr::Call { callee: b, .. }) if a == b)
}

#[cfg(test)]
mod tests {
    use crate::ast::{Ast, Expr, ExprId};

    fn desugared(src: &str) -> Ast {
        let tokens = crate::lexer::tokenize(src).expect("lex");
        let mut ast = crate::parser::parse(src, &tokens).expect("parse");
        crate::ast::desugar_classes(&mut ast);
        crate::ast::lift_arrow_fns(&mut ast);
        crate::ast::apply_default_args(&mut ast);
        ast
    }

    fn argc(ast: &Ast, call: ExprId) -> usize {
        match ast.get_expr(call) {
            Expr::Call { args, .. } => args.len(),
            other => panic!("not a call: {other:?}"),
        }
    }

    const SRC: &str = "class C { set(k: number, v = 5): number { return v; } }\n\
        const m = new Map<number, any>();\n\
        m.set(1, undefined);\n";

    #[test]
    fn the_alt_of_a_by_name_rewrite_keeps_the_written_arguments() {
        let ast = desugared(SRC);
        let (&call, &alt) = (ast.speculative_cm_rewrites.iter())
            .next()
            .expect("one rewrite");
        // the rewrite carries the receiver and the class's default in
        // place of the written `undefined`; the alt carries what was written
        assert_eq!(argc(&ast, call), 3);
        assert_eq!(ast.default_undefined_slots.get(&call), Some(&vec![2]));
        assert_eq!(argc(&ast, alt), 2);
        let Expr::Call { args, .. } = ast.get_expr(alt) else {
            unreachable!()
        };
        assert!(matches!(ast.get_expr(args[1]), Expr::Ident(n) if n == "undefined"));
    }

    #[test]
    fn a_demoted_rewrite_drops_the_class_pad_records() {
        let ast = desugared(SRC);
        let (&call, _) = (ast.speculative_cm_rewrites.iter())
            .next()
            .expect("one rewrite");
        let (_, _, _, demoted, _, mono, _) = crate::check::check_with_arity(&ast).expect("checks");
        assert!(demoted.contains_key(&call), "a Map receiver demotes");
        let out = &mono.mono_ast;
        assert_eq!(argc(out, call), 2);
        assert!(!out.default_undefined_slots.contains_key(&call));
        assert!(!out.default_padded_argc.contains_key(&call));
    }
}
