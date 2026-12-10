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
pub(crate) mod family;
mod held_heap;
pub(crate) mod store;
#[cfg(test)]
mod store_tests;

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
    /// the top-level array bindings whose literal made them `any[]`, by
    /// the heap type their annotation declares for the elements
    /// (`family::held_elem_decl`)
    pub(crate) elem_globals: HashMap<String, Type>,
    /// whether any binding has such a declared element type
    pub(crate) elems: bool,
    /// whether any `number` / `string` / `boolean` binding holds one, or
    /// any binding typed `any` reads at a heap type
    /// (`super::any_scalar_slot::note_held`)
    pub(crate) scalars: bool,
    /// whether any binding of an object, a class or a function type
    /// holds one
    pub(crate) objects: bool,
    /// the declared type of every read of a binding that holds one and
    /// is typed `any` for the lowering
    pub(crate) reads: HashMap<ExprId, Type>,
    /// every read of such a binding of an object shape that keeps its
    /// declared type as the receiver of a member access: the lowering
    /// still reads the box by name, so the census counts it apart
    pub(crate) shape_receivers: HashSet<ExprId>,
    /// the signature a declaration file gives each top-level function
    /// it types (`Ast::declared_faces`), resolved (`declared_face`)
    pub(crate) declared: HashMap<String, Type>,
    /// every expression read as the receiver of a member access
    receivers: Option<HashSet<ExprId>>,
    /// every expression in the callee position of a call
    callees: Option<HashSet<ExprId>>,
    /// the value of each write through an assertion
    /// (`Ast::asserted_targets`) that does not fit the binding's type,
    /// which the next round writes as `any`
    pub(crate) unfit_views: HashSet<ExprId>,
    /// each update through an assertion that steps a binding of another
    /// type (`check_type_of_post_incr`), with the binding's initializer
    /// and its type in this run
    pub(crate) stepped_views: HashMap<ExprId, (ExprId, Type)>,
    /// each (function, parameter) such an update steps; the next round
    /// declares the parameter holding an `any` value
    pub(crate) stepped_params: HashSet<(String, String)>,
    /// each `string` or `boolean` property such an update steps, whose
    /// receiver the next check spells `as any`
    pub(crate) stepped_fields: HashSet<ExprId>,
    /// [`Self::stepped_params`] as the checker's last round declared them
    pub(crate) settled_params: HashSet<(String, String)>,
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

/// Check `value`, written to `target` through a type assertion, against
/// the asserted type ([`check_asserted_write`]), and note it when it does
/// not fit the binding's type `slot`: §13.15.2 stores it as it is.
pub(crate) fn note_view_write(
    c: &mut crate::check::Checker,
    ast: &Ast,
    (target, value): (ExprId, ExprId),
    (slot, ty): (&Type, &Type),
) -> Result<(), String> {
    if !ast.asserted_targets.contains_key(&target) {
        return Ok(());
    }
    check_asserted_write(c, ast, target, ty)?;
    if !fits(c, slot, ty) {
        c.held_any.unfit_views.insert(value);
    }
    Ok(())
}

/// A write through an assertion on `target` (`(k as T) = v`) is checked
/// against `T` as tsc checks it: a value of type `ty` that does not fit
/// is a type error, whatever the reference under the assertion holds.
pub(crate) fn check_asserted_write(
    c: &crate::check::Checker,
    ast: &Ast,
    target: ExprId,
    ty: &Type,
) -> Result<(), String> {
    let Some(view) = ast.asserted_targets.get(&target) else {
        return Ok(());
    };
    if matches!(view.as_str(), "any" | "unknown") {
        return Ok(());
    }
    let (aliases, generic) = (&c.aliases, &c.generic_alias_decls);
    let asserted = crate::check_type_ann::resolve_type_ann_full(view, aliases, &[], generic)
        .ok_or_else(|| format!("unknown cast target type `{view}`"))?;
    if fits(c, &asserted, ty) {
        return Ok(());
    }
    Err(format!(
        "type mismatch writing through `as {view}`: value is {ty:?}"
    ))
}

fn fits(c: &crate::check::Checker, slot: &Type, ty: &Type) -> bool {
    let (structs, aliases, generic) = (&c.class_structs, &c.aliases, &c.generic_alias_decls);
    crate::check_assignable::is_assignable_to_resolved(slot, ty, structs, aliases, generic)
        || crate::check_assignable::fn_slot_admits(slot, ty, structs, aliases, generic)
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
