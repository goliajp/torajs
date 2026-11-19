//! The spelling of one field of an all-literal-field object literal
//! — what each member contributes to the `__inlobj(` annotation.

use crate::ast::{Ast, Expr, ExprId, Stmt};

use super::super::shape::{GlobalSlotShape, infer_slot_shape};
use super::{closure_alias_fn_canon, lifted_closure_fn_canon, objlit_literal_inlobj_ann};

/// The spelling of one field holding `val`; `None` keeps the whole
/// literal off this lane.
pub(super) fn field_ann(ast: &Ast, val: ExprId) -> Option<String> {
    if let Some(ann) = fn_field_ann(ast, val) {
        return ann;
    }
    Some(match ast.get_expr(val) {
        Expr::Number(n) => {
            if n.fract() != 0.0 || n.abs() >= 9.223372036854776e18 {
                "f64".to_string()
            } else {
                "number".to_string()
            }
        }
        Expr::String(_) => "string".to_string(),
        Expr::Bool(_) => "boolean".to_string(),
        // a class method read as a value (`{ f: d.n }`) is the
        // prototype's reified cell, an Any — see the predicate
        Expr::Member { .. } if super::super::class_method_value_read(ast, val) => "any".to_string(),
        // the boxed lane refuses accessor keys, so a nested literal
        // holding one reaches named fns only through its own layout
        Expr::ObjectLit { .. } if holds_accessor(ast, val) => objlit_literal_inlobj_ann(ast, val)?,
        _ => shape_field_ann(ast, val)?,
    })
}

/// The spelling of a field whose value is a fn: `None` when `val` is
/// none of the forms below, `Some(None)` to keep the whole literal off
/// this lane.
///
/// - A method (`{ next() { this.count } }`): its lifted fn declares the
///   hidden `__this` receiver first, so the `__fn(` canon would spell
///   the receiver into the signature and every `o.next()` would fail
///   arity. The field spells the receiver-less `__mth(` form the
///   nominal lane mints; the field-call arm pushes the receiver back.
/// - A closure: its `__fn(` canon, retagged the way the parser retags
///   a written `__inlobj(`. A struct field holding a fn is
///   Closure-repr; untagged, it resolves to a bare code pointer and
///   the env-first indirect call through it is a SIGBUS.
/// - A name of a top-level closure binding (`{ f: ga }`): the source
///   binding's own face, as `closure_alias_fn_canon` answers it with
///   its uniqueness argument — the string the same annotation written
///   on the binding resolves to, variadic tail included. Any other
///   name takes the shape table.
/// - A cast to a fn type (`{ f: c as (...xs: number[]) => number }`):
///   the written face, for the reason an alias answers its source's
///   face — the field call goes through it, and the checker's rest
///   test on it routes a rest tail to the boxed dual entry. The
///   literal is still checked against the layout this spells. A
///   non-fn cast is not handled here: an assertion is not the runtime
///   certainty the shape table answers from.
fn fn_field_ann(ast: &Ast, val: ExprId) -> Option<Option<String>> {
    Some(match ast.get_expr(val) {
        Expr::Closure { fn_name, .. } if ast.fnexpr_recv_fns.contains(fn_name) => {
            mth_field_ann(ast, fn_name)
        }
        Expr::Closure { fn_name, .. } => {
            lifted_closure_fn_canon(ast, fn_name).map(|c| crate::ast::retag_field_fn_ann(&c))
        }
        Expr::Ident(_) => match closure_alias_fn_canon(ast, val) {
            Some(canon) => Some(crate::ast::retag_field_fn_ann(&canon)),
            None => shape_field_ann(ast, val),
        },
        Expr::As { ty_ann, .. } if crate::ast::is_fn_like_ann(ty_ann) => {
            Some(crate::ast::retag_field_fn_ann(ty_ann))
        }
        _ => return None,
    })
}

/// Whether the literal `e`, or one nested in it, has an accessor member.
fn holds_accessor(ast: &Ast, e: ExprId) -> bool {
    let Expr::ObjectLit { fields } = ast.get_expr(e) else {
        return false;
    };
    fields.iter().any(|(k, v)| {
        (k.as_str()).is_some_and(|k| k.starts_with("__getter_") || k.starts_with("__setter_"))
            || holds_accessor(ast, *v)
    })
}

/// The field spelling of a value the shape table answers for — the
/// fall-back every non-callable field takes (`{ msg: "a" + b }` is as
/// certainly a string as a literal). `None` keeps the whole literal
/// off this lane, which is what the callers read.
///
/// `number` for a value that turns out fractional is not a hazard:
/// `widen_struct_fields` re-interns the field as F64 from `num_width`'s
/// width of the initializer, so `{ v: 1 / 2 }` reads `0.5`.
fn shape_field_ann(ast: &Ast, val: ExprId) -> Option<String> {
    Some(match infer_slot_shape(ast, val, 0, None)? {
        GlobalSlotShape::Str => "string".to_string(),
        GlobalSlotShape::Bool => "boolean".to_string(),
        GlobalSlotShape::I64 => "number".to_string(),
        GlobalSlotShape::F64 => "f64".to_string(),
        GlobalSlotShape::BigInt => "bigint".to_string(),
        // A regex field keeps the literal off this lane like a symbol
        // does — the field lane was never asked to hold one.
        GlobalSlotShape::Symbol | GlobalSlotShape::RegExp => return None,
    })
}

/// The receiver-less `__mth(P|..)->(R)` spelling of a METHOD's lifted
/// FnDecl — the same string `objlit_nominal::apply_patches`
/// publishes into `fn_sigs`, reassembled from the decl (this module
/// only holds `&Ast`). Mirrors that fn's filter exactly: `__env` and
/// `__this` stay out of the signature; a missing param ann spells
/// `any`; a missing return spells `void`. Variadic sigs answer
/// `None` for the same reason the `__fn(` canon keeps them out.
fn mth_field_ann(ast: &Ast, fn_name: &str) -> Option<String> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name,
            params,
            return_type,
            ..
        } if name == fn_name => {
            let anns: Vec<String> = params
                .iter()
                .filter(|q| q.name != "__env" && q.name != "__this")
                .map(|q| q.type_ann.clone().unwrap_or_else(|| "any".to_string()))
                .collect();
            if anns.iter().any(|a| a.contains("__rest(")) {
                return None;
            }
            let ret = return_type.clone().unwrap_or_else(|| "void".to_string());
            Some(crate::ast::type_ann::fnsig::fn_type_ann(
                "__mth",
                &anns.join("|"),
                &ret,
            ))
        }
        _ => None,
    })
}
