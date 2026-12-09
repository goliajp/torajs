//! The object literals laid out at a written annotation whose `any`
//! members meet a slot that raises on a value of the wrong kind: an
//! object or array slot the lowering casts into, or a single-family
//! heap slot it tests (`super::cell`).

use super::{cast_binding_ann, elem_ann, instance_fields};
use crate::ast::type_ann::nullish::strip_nullish;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::Type;
use std::collections::HashMap;

/// Which slots an `any` member raises at.
#[derive(Clone, Copy)]
pub(crate) enum Leaf {
    /// An object type or any array ([`cast_binding_ann`]).
    Obj,
    /// A single-family heap type, `Promise` among them ([`super::cell_ann`]).
    Cell,
}

impl Leaf {
    fn admits(self, ast: &Ast, ann: &str) -> bool {
        match self {
            Leaf::Obj => cast_binding_ann(ast, ann),
            Leaf::Cell => super::cell_ann(ast, ann, true),
        }
    }
}

/// Whether the object literal `lit`, lowered against the annotation
/// `ann`, holds an `any` member that the annotation gives a slot
/// `leaf` admits, at any depth: the lowering casts or tests that
/// member into its slot (`ssa_lower_object_lit::declared`). An array
/// literal lowered against an array annotation lays its object literal
/// elements out at the element type (`ssa_lower_array`), so it meets
/// one when one of them does.
pub(crate) fn lit_member_meets(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    ann: &str,
    lit: ExprId,
    leaf: Leaf,
) -> bool {
    if let Expr::Array(elems) = ast.get_expr(lit) {
        let Some(elem) = elem_ann(ast, ann) else {
            return false;
        };
        return (elems.iter()).any(|e| lit_member_meets(ast, expr_types, &elem, *e, leaf));
    }
    let Expr::ObjectLit { fields } = ast.get_expr(lit) else {
        return false;
    };
    let owner = strip_nullish(ann.trim()).trim();
    let anns: Vec<(Vec<u8>, String)> =
        match crate::ast_collect_fn_closure_init::inlobj_fields(owner) {
            Some(f) => (f.into_iter())
                .map(|(k, _, a)| (k.into_bytes(), a))
                .collect(),
            None => match instance_fields(ast, owner) {
                Some(f) => (f.into_iter())
                    .map(|(k, a)| (k.as_wtf8().as_bytes().to_vec(), a))
                    .collect(),
                None => return false,
            },
        };
    fields.iter().any(|(k, v)| {
        let key = k.as_wtf8().as_bytes();
        let Some((_, a)) = anns.iter().find(|(n, _)| n == key) else {
            return false;
        };
        match expr_types.get(v) {
            Some(Type::Any) => leaf.admits(ast, a),
            _ => lit_member_meets(ast, expr_types, a, *v, leaf),
        }
    })
}

/// [`lit_member_meets`] for the slots the lowering casts into.
pub(crate) fn lit_casts_member(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    ann: &str,
    lit: ExprId,
) -> bool {
    lit_member_meets(ast, expr_types, ann, lit, Leaf::Obj)
}

/// Whether the object literal `lit`, or an object literal element of
/// the array literal `lit`, holds an `any` member at any depth: the one
/// shape [`lit_member_meets`] can answer yes for.
pub(crate) fn lit_has_any_member(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    lit: ExprId,
) -> bool {
    if let Expr::Array(elems) = ast.get_expr(lit) {
        return (elems.iter()).any(|e| lit_has_any_member(ast, expr_types, *e));
    }
    let Expr::ObjectLit { fields } = ast.get_expr(lit) else {
        return false;
    };
    (fields.iter()).any(|(_, v)| {
        expr_types.get(v) == Some(&Type::Any) || lit_has_any_member(ast, expr_types, *v)
    })
}

/// Whether the object literal `lit` assigned to the binding `name`
/// holds a member [`lit_member_meets`] answers for against the
/// annotation of that binding (`ssa_lower_assign_ident` pins the
/// literal to it). Every parameter and `let` of the name anywhere in
/// the program is read: a closure's write reaches the binding it
/// captures.
pub(crate) fn lit_into_binding_casts(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    (name, lit): (&str, ExprId),
    leaf: Leaf,
) -> bool {
    if !lit_has_any_member(ast, expr_types, lit) {
        return false;
    }
    let casts =
        |a: Option<&String>| a.is_some_and(|a| lit_member_meets(ast, expr_types, a, lit, leaf));
    let param = |ps: &[crate::ast::Param]| {
        (ps.iter()).any(|p| p.name == name && casts(p.type_ann.as_ref()))
    };
    let mut hit = false;
    crate::ast::walk_stmts(&ast.stmts, &mut |s| match s {
        Stmt::LetDecl {
            name: n, type_ann, ..
        } if n == name => hit |= casts(type_ann.as_ref()),
        Stmt::FnDecl { params, .. } => hit |= param(params),
        _ => {}
    });
    hit || (ast.exprs.iter()).any(|e| matches!(e, Expr::ArrowFn { params, .. } if param(params)))
}

/// Whether a call of the module function `callee` passes, as one of
/// `args`, an object literal with a member [`lit_member_meets`]
/// answers for against the parameter's annotation
/// (`ssa_lower_call_terminal` pins the literal to it).
pub(crate) fn lit_arg_casts_member(
    ast: &Ast,
    expr_types: &HashMap<ExprId, Type>,
    (callee, args): (&str, &[ExprId]),
    leaf: Leaf,
) -> bool {
    if !(args.iter()).any(|a| lit_has_any_member(ast, expr_types, *a)) {
        return false;
    }
    let Some(params) = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name, params, .. } if name == callee => Some(params),
        _ => None,
    }) else {
        return false;
    };
    (args.iter().zip(params)).any(|(a, p)| {
        (p.type_ann.as_deref()).is_some_and(|t| lit_member_meets(ast, expr_types, t, *a, leaf))
    })
}
