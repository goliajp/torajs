//! Bindings of an object type that hold an `any` value.
//!
//! `const s: Shape = raw` with `raw: any` converts nothing: `s` is
//! whatever `raw` holds — a dynamic object, a literal of another
//! layout, a class instance with no witness row for `Shape` — so the
//! lowering keeps the box (`any_layout_slot::value_repr`) and reads its
//! members by name. The binding is still a `Shape` to the checker: a
//! member read or a method call through it types as `Shape` declares
//! it, so `const n: string = s.area()` is refused as tsc refuses it.
//!
//! Only a read that hands the whole value on — an argument, an
//! element, an initializer, a return — types as `any`, as the box it
//! is: those positions then take the lanes an `any` value takes into a
//! typed slot, the same as `raw` itself would, and none of them reads
//! the box at `Shape`'s own offsets. Such a read still has the declared
//! type for the TypeScript rules (`face`), so `const t: string = s` is
//! refused as tsc refuses it.

pub(crate) mod declared_face;
pub(crate) mod face;
pub(crate) mod face_class;
#[cfg(test)]
mod face_class_tests;
#[cfg(test)]
mod face_tests;

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

#[derive(Debug, Default)]
pub(crate) struct HeldAny {
    /// the top-level bindings that hold one, reached as globals from
    /// function bodies
    pub(crate) globals: HashSet<String>,
    /// the top-level bindings typed `any` whose reads the TypeScript
    /// rules read at another type (`super::any_scalar_slot::held_decl`),
    /// by that type
    pub(crate) scalar_globals: HashMap<String, Type>,
    /// whether any `number` / `string` / `boolean` binding holds one
    pub(crate) scalars: bool,
    /// whether any binding of an object, a class or a function type
    /// holds one
    pub(crate) objects: bool,
    /// the declared type of every read of a binding that holds one and
    /// is typed `any` for the lowering
    pub(crate) reads: HashMap<ExprId, Type>,
    /// the signature a declaration file gives each top-level function
    /// it types (`Ast::declared_faces`), resolved (`declared_face`)
    pub(crate) declared: HashMap<String, Type>,
    /// every expression read as the receiver of a member access
    receivers: Option<HashSet<ExprId>>,
    /// every expression in the callee position of a call
    callees: Option<HashSet<ExprId>>,
    /// the value of each write through an `any` / `unknown` assertion
    /// (`Ast::view_any_targets`) that does not fit the binding's type,
    /// which the next round writes as `any`
    pub(crate) unfit_views: HashSet<ExprId>,
}

impl HeldAny {
    /// Whether the read `eid` is the receiver of a member access.
    pub(crate) fn is_receiver(&mut self, ast: &Ast, eid: ExprId) -> bool {
        self.receivers
            .get_or_insert_with(|| receivers(ast))
            .contains(&eid)
    }

    /// Whether the read `eid` is the callee of a call.
    pub(crate) fn is_callee(&mut self, ast: &Ast, eid: ExprId) -> bool {
        self.callees
            .get_or_insert_with(|| callees(ast))
            .contains(&eid)
    }
}

/// Note `value`, written to `target` through an `any` / `unknown`
/// assertion, when it does not fit the binding's type `slot`: tsc checks
/// it against the assertion, and §13.15.2 stores it as it is.
pub(crate) fn note_view_write(
    c: &mut crate::check::Checker,
    ast: &Ast,
    (target, value): (ExprId, ExprId),
    (slot, ty): (&Type, &Type),
) {
    if !ast.view_any_targets.contains(&target) {
        return;
    }
    let (structs, aliases, generic) = (&c.class_structs, &c.aliases, &c.generic_alias_decls);
    if !crate::check_assignable::is_assignable_to_resolved(slot, ty, structs, aliases, generic)
        && !crate::check_assignable::fn_slot_admits(slot, ty, structs, aliases, generic)
    {
        c.held_any.unfit_views.insert(value);
    }
}

fn receivers(ast: &Ast) -> HashSet<ExprId> {
    (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Member { obj, .. }
            | Expr::Index { obj, .. }
            | Expr::OptChain { obj, .. }
            | Expr::OptIndex { obj, .. } => Some(*obj),
            _ => None,
        })
        .collect()
}

/// Every callee, past any `as` or non-null assertion wrapping it
/// (`(c.t as any)()`, `c.t!()` still call the method).
fn callees(ast: &Ast) -> HashSet<ExprId> {
    (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
                let mut c = *callee;
                while let Expr::As { expr, .. } = ast.get_expr(c) {
                    c = *expr;
                }
                Some(c)
            }
            _ => None,
        })
        .collect()
}
