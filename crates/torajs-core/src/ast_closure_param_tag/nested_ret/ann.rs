//! Fn-type annotations taken apart and put back together, one return
//! level at a time.

use crate::ast::type_ann::fnsig::{close_paren, fn_type_ann, is_bare_fn, is_cls, ret_of_tail};
use crate::check::Nullish;

/// A fn-type annotation taken apart: `(nullish, marker, params, ret)`.
/// Only the two plain-call markers answer; `__mth(` and the rest keep
/// their own lanes.
pub(super) fn split(ann: &str) -> Option<(Option<Nullish>, &str, &str, &str)> {
    let (nullable, inner) = match crate::ast::type_ann::nullish::nullish_marker(ann) {
        Some((n, rest)) => (Some(n), rest.strip_suffix(')')?),
        None => (None, ann),
    };
    let marker = if is_bare_fn(inner) {
        "__fn"
    } else if is_cls(inner) {
        "__cls"
    } else {
        return None;
    };
    let after = &inner[marker.len() + 1..];
    let cp = close_paren(after)?;
    let ret = ret_of_tail(&after[cp + 1..])?;
    Some((nullable, marker, &after[..cp], ret))
}

/// A fn type whose return is a fn type: the only slots whose return
/// has a repr to agree on.
pub(super) fn nested(ann: &str) -> bool {
    split(ann).is_some_and(|(_, _, _, r)| split(r).is_some())
}

/// How many function levels `ann` nests: `() => (x: number) => number`
/// is two, a call through each reaching a non-function value.
pub(super) fn depth(ann: &str) -> usize {
    split(ann).map_or(0, |(_, _, _, r)| 1 + depth(r))
}

fn join(nullable: Option<Nullish>, marker: &str, params: &str, ret: &str) -> String {
    let f = fn_type_ann(marker, params, ret);
    match nullable {
        Some(n) => crate::ast::type_ann::nullish::spell_nullish(n, &f),
        None => f,
    }
}

/// `a` with the closure repr of `l` at its own level and every return
/// level below.
fn align(a: &str, l: &str) -> String {
    match (split(a), split(l)) {
        (Some((n, am, ap, ar)), Some((_, lm, _, lr))) => {
            let marker = if lm == "__cls" { "__cls" } else { am };
            join(n, marker, ap, &align(ar, lr))
        }
        _ => a.to_string(),
    }
}

/// `slot`'s return aligned with `l_ret`, the declared return of a
/// closure delivered into the slot.
pub(super) fn align_ret(slot: &str, l_ret: &str) -> String {
    match split(slot) {
        Some((n, m, p, r)) => join(n, m, p, &align(r, l_ret)),
        None => slot.to_string(),
    }
}
