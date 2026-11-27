//! The published returns a body's call sniff may read.
//!
//! The call arm answers `h()` with the return annotation the top-level
//! `h` published, looked up by name. A body that binds `h` itself -- a
//! parameter, a capture, or a declaration anywhere in its statements --
//! calls that binding wherever the binding's scope reaches, so the
//! published answer would type the call off another function. Such a
//! name leaves the table for this body: the call then names nothing and
//! the return falls to the floor the callers already take. A
//! declaration in a block the call is not inside counts too; the floor
//! is a wider type there, never a wrong one.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::ast::desugar_with::walk::stmt_children_ref;
use crate::ast::type_ann::marker;
use crate::ast::{Param, Stmt};

/// `fn_sigs` without the names `body`, its `params` or its captures
/// (the `__env(..)` list) bind; borrowed when none of them is published.
pub(super) fn unshadowed_sigs<'a>(
    body: &[Stmt],
    params: &[Param],
    fn_sigs: &'a HashMap<String, String>,
) -> Cow<'a, HashMap<String, String>> {
    let mut bound: Vec<&str> = Vec::new();
    for p in params {
        bound.push(&p.name);
        if let Some(caps) = p.type_ann.as_deref().and_then(marker::env_caps) {
            bound.extend(caps.split('|'));
        }
    }
    for s in body {
        declared(s, &mut bound);
    }
    bound.retain(|n| fn_sigs.contains_key(*n));
    if bound.is_empty() {
        return Cow::Borrowed(fn_sigs);
    }
    let mut sigs = fn_sigs.clone();
    for n in bound {
        sigs.remove(n);
    }
    Cow::Owned(sigs)
}

/// The names `s` and the statements under it declare; a nested
/// function's own body is its scope, not this one's.
fn declared<'s>(s: &'s Stmt, out: &mut Vec<&'s str>) {
    match s {
        Stmt::LetDecl { name, .. }
        | Stmt::UsingDecl { name, .. }
        | Stmt::FnDecl { name, .. }
        | Stmt::ClassDecl { name, .. } => out.push(name),
        Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => out.push(var_name),
        Stmt::Try {
            catch_param: Some(p),
            ..
        } => out.push(p),
        _ => {}
    }
    for c in stmt_children_ref(s) {
        declared(c, out);
    }
}

#[cfg(test)]
mod tests;
