//! Two object literals assigned to one binding.

use super::Walker;
use super::family::strip_as;
use std::collections::HashMap;

use crate::ast::{Ast, Expr, ExprId};
use crate::check::Type;

impl Walker<'_> {
    /// Two object literals assigned to the same binding are the same
    /// `Family::Obj`, and for a binding WITH an initializer that is
    /// the right answer: the init gave it a declared type, and
    /// whether the second literal fits is the checker's question
    /// (tsc agrees — `var o = {j(){}}; o = {}` is TS2741).
    ///
    /// A binding written `let x;` has no declared type to fit. tsc
    /// types it as an evolving `any` and accepts every shape;
    /// `desugar_uninit_let` hides the difference by promoting the
    /// first assignment into the init slot, so the two spellings
    /// arrive here looking alike and `Ast::spliced_uninit_inits` is
    /// what tells them apart.
    ///
    /// Keyed on the field NAMES only, and that is a BOUNDARY rather
    /// than agreement with tsc: an evolving `any` accepts every
    /// shape, so tsc takes `val = {toString(){return {}}}` followed
    /// by `val = {toString(){}}` as well, and tr still refuses it
    /// (test262 `built-ins/Symbol/desc-to-string`). Telling those
    /// two apart needs the VALUE types, which this pass runs too
    /// early to have. The module doc's rule applies — a shape the
    /// judgment misses keeps today's loud reject, never a silent
    /// wrong — and widening on names alone is as far as a syntactic
    /// judgment reaches. The type half reads the value types: a pair
    /// the check admits is widened by [`literal_layouts_meet`].
    pub(super) fn object_shapes_disagree(&self, init: ExprId, value: ExprId) -> bool {
        if !self.ast.spliced_uninit_inits.contains(&init) {
            return false;
        }
        match (obj_keys(self.ast, init), obj_keys(self.ast, value)) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        }
    }
}

/// An object literal stored into a binding an object literal
/// initializes, a method, accessor or function-valued field of the
/// second taking another signature than the first's, and the check
/// admitting the second into the first's type: `var v = { toString()
/// { throw e; } }; v = { toString() { return s; } }` with `s: any`.
/// The lowering types each such slot by its closure signature, so the
/// two literals take layouts neither can be read through as the other,
/// and §13.15.2 stores the second cell as it is: the binding is `any`
/// from its declaration, as one assigned an `any` value is. Every
/// other field the lowering brings to the first layout (a nullable
/// type and its inner one, `any` and a scalar, the numeric widths),
/// so a pair differing only there keeps its typed lane. A literal the
/// check refuses keeps its loud reject.
pub(super) fn literal_layouts_meet(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    init: ExprId,
    value: ExprId,
) -> bool {
    let is_lit = |e: ExprId| matches!(ast.get_expr(strip_as(ast, e)), Expr::ObjectLit { .. });
    if !is_lit(init) || !is_lit(value) {
        return false;
    }
    let (Some(to @ Type::Struct(tf)), Some(from @ Type::Struct(ff))) =
        (types.get(&init), types.get(&value))
    else {
        return false;
    };
    let faces_differ = tf.iter().any(|(n, t)| {
        ff.iter().any(|(m, f)| {
            m == n
                && (matches!(t, Type::Function(..)) || matches!(f, Type::Function(..)))
                && face(t) != face(f)
        })
    });
    let none = HashMap::new();
    faces_differ
        && crate::check_assignable::is_assignable_to_resolved(
            to,
            from,
            &none,
            &none,
            &HashMap::new(),
        )
}

/// A closure field's type as its slot carries it: a nullable
/// pointer-shaped type is that type (its null rides in band), a
/// literal type its base, a union `any`.
fn face(t: &Type) -> Type {
    match t {
        Type::Function(ps, r) => Type::Function(ps.iter().map(face).collect(), Box::new(face(r))),
        Type::Nullable(inner, _) if !matches!(**inner, Type::Number | Type::Boolean) => face(inner),
        Type::Literal(l) => l.base(),
        t => t.clone().lane(),
    }
}

/// The sorted field names of an object literal, or `None` for
/// anything else. Computed keys carry no static name and make the
/// shape unknowable, so a literal holding one answers `None` and
/// never disagrees with anything.
fn obj_keys(ast: &Ast, e: ExprId) -> Option<Vec<String>> {
    let Expr::ObjectLit { fields } = ast.get_expr(strip_as(ast, e)) else {
        return None;
    };
    let mut out = Vec::with_capacity(fields.len());
    for (k, v) in fields {
        if ast.objlit_computed_keys.contains_key(v) {
            return None;
        }
        out.push(format!("{k:?}"));
    }
    out.sort_unstable();
    Some(out)
}
