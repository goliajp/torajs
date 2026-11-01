//! The desugar-side guard of the speculative rewrite: a call whose
//! receiver is `this.<field>` of a builtin type is not a class method
//! call, read off the class whose body holds the call.

use crate::ast::PropKey;
use crate::ast::{Ast, ClassCtor, ClassMethod, Expr, ExprId, StaticInit};

/// For every arena slot, the class whose method / constructor body
/// holds it (an index into `class_index`), or `None` outside every
/// class. The `this` of `this.<field>` names THIS class — not the
/// class that owns the method being called — so the field-type guard
/// below asks the right declaration.
#[allow(clippy::type_complexity)]
pub(crate) fn this_enclosing_classes(
    ast: &Ast,
    class_index: &[(
        usize,
        String,
        Vec<String>,
        Option<String>,
        Vec<(PropKey, String)>,
        Vec<StaticInit>,
        Option<ClassCtor>,
        Vec<ClassMethod>,
        Vec<ClassMethod>,
        u32,
    )],
) -> Vec<Option<usize>> {
    let mut enclosing: Vec<Option<usize>> = vec![None; ast.exprs.len()];
    let mut mask = vec![false; ast.exprs.len()];
    for (ci, (_, _, _, _, _, _, ctor, methods, static_methods, _)) in class_index.iter().enumerate()
    {
        mask.fill(false);
        for m in methods.iter().chain(static_methods.iter()) {
            crate::ast::body_owned_exprs(ast, &m.body, &mut mask);
        }
        if let Some(c) = ctor {
            crate::ast::body_owned_exprs(ast, &c.body, &mut mask);
        }
        for (i, hit) in mask.iter().enumerate() {
            if *hit {
                enclosing[i] = Some(ci);
            }
        }
    }
    enclosing
}

/// True iff the call receiver is `this.<field>` AND the named
/// field has a builtin (Array / Str / Number) type annotation. Used
/// by desugar_classes' single-owner rewrite guard so
/// `this.data.push(v)` (where `data: T[]`) doesn't get rewritten as
/// a self-recursive class-method call.
///
/// The field is read off the class ENCLOSING the call when
/// [`this_enclosing_classes`] knows it, and off `cname` (the method's
/// owner) only for a `this` outside every class body. Asking the owner
/// for a call made inside ANOTHER class read the wrong declaration:
/// `class Service { s = "hi"; async bump() {} }` beside a moved async
/// body whose local `s: Service` became a `__Gen_*` field — the owner's
/// `s: string` said "builtin", the rewrite was skipped, and `this.s.
/// bump()` reached the lowering as an unsupported member call (643,
/// `async-method-inferred-return-001`).
///
/// `class_index` is the snapshot built at the top of desugar_classes
/// — `(usize, name, type_params, parent, fields, ctor, methods)`.
#[allow(clippy::type_complexity)]
pub(crate) fn receiver_is_this_builtin_field(
    ast: &Ast,
    obj_id: ExprId,
    cname: &str,
    enclosing: Option<&str>,
    class_index: &[(
        usize,
        String,
        Vec<String>,
        Option<String>,
        Vec<(PropKey, String)>,
        Vec<StaticInit>,
        Option<ClassCtor>,
        Vec<ClassMethod>,
        Vec<ClassMethod>,
        u32,
    )],
) -> bool {
    let Expr::Member {
        obj: inner_obj,
        name: field_name,
    } = &ast.exprs[obj_id.0 as usize]
    else {
        return false;
    };
    // The This → Ident("__this") rewrite in this same desugar pass
    // may already have fired for low-ExprId nodes by the time we
    // inspect this call (Pass 2 walks 0..n). Accept either shape.
    let inner_is_this = match &ast.exprs[inner_obj.0 as usize] {
        Expr::This => true,
        Expr::Ident(n) if n == "__this" => true,
        _ => false,
    };
    if !inner_is_this {
        return false;
    }
    // Find the class entry and look up the field's type annotation.
    let cname = enclosing.unwrap_or(cname);
    let cls = class_index.iter().find(|(_, n, ..)| n == cname);
    let Some((_, _, _, _, fields, _, _, _, _, _)) = cls else {
        return false;
    };
    let field_ty_ann = fields
        .iter()
        .find(|(fn_, _)| fn_ == field_name)
        .map(|(_, ann)| ann.as_str());
    let Some(ann) = field_ty_ann else {
        return false;
    };
    // Builtin: Array (`T[]`), `string`, or `number`. These dispatch
    // to runtime intrinsics, not user class methods.
    ann.ends_with("[]") || ann == "string" || ann == "number"
}
