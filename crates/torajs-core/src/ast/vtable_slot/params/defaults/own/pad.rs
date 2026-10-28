//! What a call through a slot is padded with, and what a required row
//! binds where its slot cannot spell the `undefined` a call sent.

use std::collections::HashMap;

use super::super::super::super::super::{Ast, Expr, Param};
use super::{Binds, Pad, Table};
use crate::check::{Lit, Type};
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
/// `false`), so there the row binds the pad's boolean literal, the
/// value the call site padded it with before the slot moved; `None`
/// when the pad holds no such literal, and the position keeps the pad.
pub(super) fn arrival(ast: &Ast, p: &Param, pad: Pad, i: usize) -> Option<Binds> {
    if spells_undefined(p) {
        return Some(Binds::Arrived);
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
        for t in ["number", "string", "any", "__nullable(boolean)"] {
            assert!(spells_undefined(&param(t)), "{t}");
        }
    }

    #[test]
    fn a_bool_slot_binds_the_pads_literal() {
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
        let at = |i| arrival(&ast, &param("boolean"), Some(&pad), i);
        assert!(matches!(at(0), Some(Binds::Pad(true))));
        assert!(at(1).is_none());
        assert!(at(2).is_none());
        let num = arrival(&ast, &param("number"), Some(&pad), 1);
        assert!(matches!(num, Some(Binds::Arrived)));
    }
}
