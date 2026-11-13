//! A generator's iterator and its all-`any` twin's
//! (`desugar_generators_any_twin`) meeting in one inferred slot.
//!
//! A call handing the generator an `any` argument runs the twin, whose
//! iterator is an instance of its own class, a sibling of the
//! original's: neither admits the other. A binding, an object literal's
//! field or an array's element the compiler typed by one class from the
//! initializer, and later stored the other's instance (or a value
//! choosing between the two, which joins to `any`), holds a value of
//! another kind than its inference. TS types both calls alike, so the
//! program is legal; the binding is `any` from its declaration, as for
//! any other value of another kind stored into an inferred slot. A
//! program that never hands the generator an `any` argument has no
//! twin and keeps its typed bindings.

use std::collections::HashMap;

use super::{Binding, Walker};
use crate::ast::desugar_generators_any_twin::twin_classes;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;
use crate::check_assign_target::twin_field::twin_join;

impl Walker<'_> {
    /// `recv.f = value` / `recv[i] = value` on a binding without an
    /// annotation whose initializer is an object literal or an array,
    /// or on a field or element read off one: widened when `value` meets the field's or element's class,
    /// or is a primitive of another type than it (`super::scalar`).
    pub(super) fn scan_twin_store(&mut self, target: ExprId, value: ExprId) {
        let Some(types) = self.types else { return };
        let (recv, field) = match self.ast.get_expr(target) {
            Expr::Member { obj, name } => (*obj, Some(name)),
            Expr::Index { obj, .. } => (*obj, None),
            _ => return,
        };
        // a receiver reached through the binding's fields or elements
        // (`o.inner.it = v`, `a[0][1] = v`) widens the binding itself
        let (init, recv_ty) = match self.inferred_init(recv) {
            Some(init) => (init, types.get(&init)),
            None => match self.inferred_init(root_of(self.ast, recv)) {
                Some(init) => (init, types.get(&recv)),
                None => return,
            },
        };
        let slot = match (recv_ty, field) {
            (Some(Type::Struct(fields)), Some(f)) => {
                (fields.iter()).find(|(k, _)| k == f).map(|(_, t)| t)
            }
            (Some(Type::Array(el)), None) => Some(&**el),
            _ => None,
        };
        if slot.is_some_and(|slot| {
            twin_meet(types, self.ast, slot, value)
                || super::scalar::scalars_meet(Some(slot), types.get(&value))
        }) {
            self.out.insert(init);
        }
    }

    /// The initializer of the binding `recv` names, when it is one
    /// without an annotation (`let` or `const`).
    pub(super) fn inferred_init(&self, recv: ExprId) -> Option<ExprId> {
        let Expr::Ident(recv) = self.ast.get_expr(recv) else {
            return None;
        };
        match self.scopes.iter().rev().find_map(|s| s.get(recv)) {
            Some(Binding::Tracked { init, .. } | Binding::Fixed { init }) => Some(*init),
            _ => None,
        }
    }
}

/// The binding a chain of field reads and element reads starts from.
fn root_of(ast: &Ast, mut e: ExprId) -> ExprId {
    while let Expr::Member { obj, .. } | Expr::Index { obj, .. } = ast.get_expr(e) {
        e = *obj;
    }
    e
}

/// Whether `value` stored into a slot typed `slot` meets the other one
/// of a generator's and its twin's iterator classes.
pub(super) fn twin_meet(
    types: &HashMap<ExprId, Type>,
    ast: &Ast,
    slot: &Type,
    value: ExprId,
) -> bool {
    let Type::ClassRef(a) = slot else {
        return false;
    };
    match types.get(&value) {
        Some(Type::ClassRef(b)) if twin_classes(a, b) => true,
        _ => twin_join(types, ast, value),
    }
}

/// Both classes stored into one binding (`let it = g(1); it =
/// g(anyv)`).
pub(super) fn twin_classes_meet(a: Option<&Type>, b: Option<&Type>) -> bool {
    let (Some(Type::ClassRef(a)), Some(Type::ClassRef(b))) = (a, b) else {
        return false;
    };
    twin_classes(a, b)
}
