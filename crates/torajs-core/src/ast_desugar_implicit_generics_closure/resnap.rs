//! Another look at the closures whose captures the first construction-
//! site snapshot could not name.
//!
//! The first snapshot is taken before any closure's signature is
//! published, so a capture whose initializer is a closure, or a call of
//! one, reads nothing there and the closure's return falls to `any`.
//! Once the signatures are published, a new snapshot can name such a
//! capture: the closures that missed one are inferred again against it
//! and their signatures republished. A republished signature can name
//! another closure's capture in turn (`k` captures `g`, `g` captures
//! `h`), so rounds repeat until one changes no return, at most as many
//! rounds as there are such closures: each round names at least one more
//! link of the chain. Only a return that still holds an `any` changes
//! (`any`, or a function or array type spelled with one); a program
//! whose first snapshot named every capture takes none. A closure whose
//! every return hands out a function expression reading `this` keeps
//! its `any`: that is the return the receiver channel promotes through.
//! A republished signature spells the parameters exactly as the first
//! one did; only the return may change.

use std::collections::{HashMap, HashSet};

use super::preinfer::{Sniff, closure_ret, env_caps, publish_closure_sig, seeded_binds_for};
use crate::ast::fnexpr_this_member_ret::returns_only_marked_this;
use crate::ast::type_ann::{fnsig, kw};
use crate::ast::{Expr, ExprId, Param, SiteAnns, Stmt};

/// Re-infer the closures among `inferred` (statement indices) that
/// missed a capture in `site`, leaving `site` the last snapshot taken;
/// answers how many further snapshots that took.
pub(super) fn resnap(
    stmts: &mut [Stmt],
    inferred: &[usize],
    site: &mut SiteAnns,
    snapshot: impl Fn(&[Stmt], &HashMap<String, String>) -> SiteAnns,
    (argv_fns, fn_exprs, (exprs, type_seeds, twin_requests)): Tables,
    fn_sigs: &mut HashMap<String, String>,
) -> usize {
    let missed: Vec<usize> = (inferred.iter().copied())
        .filter(|&i| needs_resnap(&stmts[i], site, exprs, fn_exprs))
        .collect();
    let mut rounds = 0;
    while rounds < missed.len() {
        *site = snapshot(stmts, fn_sigs);
        rounds += 1;
        let mut changed = false;
        for &i in &missed {
            let Stmt::FnDecl {
                name,
                params,
                return_type,
                body,
                ..
            } = &mut stmts[i]
            else {
                continue;
            };
            let seeded = seeded_binds_for(name, params, (&site.top, &site.closures, type_seeds));
            let sniff = (exprs, &*fn_sigs, twin_requests);
            let ret = closure_ret(name, params, body, Some(&seeded), sniff);
            if return_type.as_ref() == Some(&ret) {
                continue;
            }
            debug_assert!(
                return_type.as_deref().is_some_and(mentions_any),
                "a closure's return changes only where it still holds an any"
            );
            *return_type = Some(ret);
            republish(name, params, return_type, body, argv_fns, fn_sigs);
            changed = true;
        }
        // the snapshot just taken read the signatures from before this
        // round's republishing, so a return that changed may yet change
        // another closure's return in the next one; a round with no
        // change leaves the next snapshot as this one
        if !changed {
            break;
        }
    }
    rounds
}

/// The tables a re-inference reads: the argv-face closures, the
/// function-expression nodes, and the return sniff's own.
pub(super) type Tables<'s> = (&'s HashSet<String>, &'s HashSet<ExprId>, Sniff<'s>);

/// Publish the closure's signature again over its new return; the
/// parameters stay spelled as the first publication spelled them.
fn republish(
    name: &str,
    params: &[Param],
    return_type: &Option<String>,
    body: &[Stmt],
    argv_fns: &HashSet<String>,
    fn_sigs: &mut HashMap<String, String>,
) {
    let old = fn_sigs.get(name).cloned();
    publish_closure_sig(name, params, return_type, body, argv_fns, fn_sigs);
    let new = fn_sigs.get(name);
    debug_assert!(
        old.as_deref().map(sig_params) == new.map(|s| sig_params(s)),
        "closure `{name}` republished with other parameters: {old:?} -> {new:?}"
    );
}

/// The parameter part of a published closure signature: the text
/// between `__fn(` and the `)->` that closes it.
fn sig_params(sig: &str) -> &str {
    fnsig::bare_fn_params(sig)
        .and_then(|rest| fnsig::close_paren(rest).map(|end| &rest[..end]))
        .unwrap_or(sig)
}

/// Does the closure `s` declares take another inference? It must miss
/// a capture, and not return only function expressions reading `this`.
fn needs_resnap(s: &Stmt, site: &SiteAnns, exprs: &[Expr], fn_exprs: &HashSet<ExprId>) -> bool {
    misses_capture(s, site)
        && !matches!(s, Stmt::FnDecl { body, .. } if returns_only_marked_this(body, exprs, fn_exprs))
}

/// Does the annotation `a` spell `any` anywhere, as a whole word?
fn mentions_any(a: &str) -> bool {
    a.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(kw::is_any)
}

/// Does the closure `s` declares capture a name `site` has no
/// annotation for? A receiver is left out: its annotation comes from a
/// parameter, never from a published closure signature, so no later
/// snapshot names it either.
fn misses_capture(s: &Stmt, site: &SiteAnns) -> bool {
    let Stmt::FnDecl { name, params, .. } = s else {
        return false;
    };
    let snap = site.closures.get(name);
    env_caps(params).any(|c| c != "__this" && snap.is_none_or(|s| !s.contains_key(c)))
}

#[cfg(test)]
mod tests;
