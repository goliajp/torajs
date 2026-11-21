//! What a call through a slot is padded with, and what a required row
//! binds where its slot cannot spell the `undefined` a call sent.

use std::collections::HashMap;

use super::super::super::super::super::{Ast, Expr, Param};
use super::{Binds, Pad, Table};
use crate::ast::type_ann::literal::Lit;
use crate::check::Type;
use crate::check_type_ann::resolve_type_ann_full;

/// The `__dispatch_<m>` stubs, by method name.
pub(super) fn stubs_by_method(table: &Table<'_>) -> HashMap<String, Vec<String>> {
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    for n in table.keys() {
        if let Some(rest) = n.strip_prefix("__dispatch_") {
            let m = rest.split_once("$$").map_or(rest, |(m, _)| m);
            out.entry(m.to_string()).or_default().push(n.to_string());
        }
    }
    out.values_mut().for_each(|v| v.sort());
    out
}

/// What a required row's `p` at position `i` binds when a call sends
/// it `undefined`: that `undefined`, where the declared type's slot
/// spells one. A Bool slot does not (`as boolean` would read it
/// `false`), so there the row is held: an `undefined` that arrived
/// enters its held twin. A row whose call cannot be handed on unchanged
/// (`fixed`: a generator's or an async function's `return` settles it
/// a step late, and a handed-on call changes `arguments`) instead
/// binds the pad's boolean literal, the value the call site padded it
/// with before the slot moved; `None` when the pad holds no such
/// literal, and the position keeps the pad.
pub(super) fn arrival(
    ast: &Ast,
    p: &Param,
    pad: Pad,
    i: usize,
    fixed: impl FnOnce() -> bool,
) -> Option<Binds> {
    if spells_undefined(p) {
        return Some(Binds::Arrived);
    }
    if !fixed() {
        return Some(Binds::Held);
    }
    match ast.get_expr(pad?.get(i)?.default?) {
        Expr::Bool(b) => Some(Binds::Pad(*b)),
        _ => None,
    }
}

/// Whether `p`'s declared type, resolved as the checker resolves it,
/// lands in a slot with a spelling of `undefined`.
fn spells_undefined(p: &Param) -> bool {
    let (aliases, generics) = (HashMap::new(), HashMap::new());
    let ty =
        (p.type_ann.as_deref()).and_then(|t| resolve_type_ann_full(t, &aliases, &[], &generics));
    !matches!(ty, Some(Type::Boolean | Type::Literal(Lit::Bool(_))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn param(t: &str) -> Param {
        Param {
            name: "x".into(),
            type_ann: Some(t.into()),
            default: None,
            is_rest: false,
        }
    }

    #[test]
    fn a_bool_slot_has_no_undefined() {
        assert!(!spells_undefined(&param("boolean")));
        assert!(!spells_undefined(&param("__litb(true)")));
        for t in ["number", "string", "any", "__undef(boolean)"] {
            assert!(spells_undefined(&param(t)), "{t}");
        }
    }

    #[test]
    fn a_bool_slot_is_held_unless_the_call_is_fixed() {
        let mut ast = Ast::default();
        let t = ast.add_expr(Expr::Bool(true));
        let n = ast.add_expr(Expr::Number(6.0));
        let pad = [
            Param {
                default: Some(t),
                ..param("boolean")
            },
            Param {
                default: Some(n),
                ..param("boolean")
            },
        ];
        let at = |i| arrival(&ast, &param("boolean"), Some(&pad), i, || true);
        assert!(matches!(at(0), Some(Binds::Pad(true))));
        assert!(at(1).is_none());
        assert!(at(2).is_none());
        let num = arrival(&ast, &param("number"), Some(&pad), 1, || true);
        assert!(matches!(num, Some(Binds::Arrived)));
        let plain = arrival(&ast, &param("boolean"), None, 0, || false);
        assert!(matches!(plain, Some(Binds::Held)));
    }
}
