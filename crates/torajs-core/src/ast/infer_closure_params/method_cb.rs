//! An arrow handed to a method — `o.arm((res) => res(1))` — takes the
//! parameter types the method declares for that slot, the same
//! contextual typing an arrow handed to a plain function already gets
//! (`apply_user_fn_callee_hint`). The receiver's static type pins which
//! declaration that is (TS reads `o.arm`'s type, never its runtime
//! value), and three spellings of it name one:
//!
//! - a binding the program declares once, annotated with an object type
//!   whose field is a function type and initialized with an object
//!   literal: `const o: { arm: (f: …) => void } = { arm(f) { … } }`.
//!   The literal's method is what runs, and the checker holds it to the
//!   annotation; a value of another kind stored under the annotation (a
//!   class instance, an `any`) runs a method of its own, which TS lets
//!   call the arrow with anything;
//! - a receiver whose type is a class: the method its instances run,
//!   the class's own or the nearest ancestor's ([`super::class_method`]);
//! - an unannotated binding the program declares once, initialized with
//!   an object literal: the literal's method.
//!
//! This is the one place a method's declaration seeds an arrow: a call
//! the class desugar rewrote by the method's name is read as the member
//! call it was written as, so the name alone never chooses a class.
//!
//! Anything else keeps the default the arrow gets with no context. A
//! spelling that names a type parameter the handler cannot see is not
//! projected, and neither is a declaration the value may not run: a
//! subclass overriding the method with another face (TS checks method
//! parameters bivariantly, so the override may call the arrow with
//! anything), a write to a property of that name (for a class, on an
//! object that may be one of its instances), or a write to the
//! literal's binding.

use super::super::infer_closure_lets::{field_ann_of, lifted_closure_name};
use super::super::infer_closure_typevars::{UserFnHintSinks, apply_user_fn_callee_hint};
use super::super::{Ast, Expr, ExprId, Stmt};
use super::class_method::{class_method, class_type, written_on_class};
use super::{AnnScopes, Anns, SoleBindings};
use crate::num_width::{fn_type_canon, split_fn_type};

/// One `recv.m(args)` site with an arrow among its arguments.
pub(super) struct MethodSite<'s> {
    call: ExprId,
    // the bindings the call sees, which may fix a type parameter of a
    // generic method the way they do one of a generic function
    anns: Anns<'s>,
    // the bindings any other site sees
    scopes: &'s AnnScopes,
    obj: ExprId,
    method: &'s str,
    args: &'s [ExprId],
    closure_args: &'s [(usize, String)],
}

impl<'s> MethodSite<'s> {
    pub(super) fn new(
        (call, anns, scopes): (ExprId, Anns<'s>, &'s AnnScopes),
        obj: ExprId,
        method: &'s str,
        args: &'s [ExprId],
        closure_args: &'s [(usize, String)],
    ) -> Self {
        MethodSite {
            call,
            anns,
            scopes,
            obj,
            method,
            args,
            closure_args,
        }
    }
}

pub(super) fn seed_method_cb_anns(
    ast: &Ast,
    site: &MethodSite<'_>,
    obj_ann: Option<&str>,
    sole: &SoleBindings<'_>,
    sinks: UserFnHintSinks<'_>,
) {
    let written_anywhere = || written(ast, None, site.method);
    let declared = match obj_ann {
        Some(ann) => (!written_anywhere())
            .then(|| field_fn_params(ast, ann, site, sole))
            .flatten()
            .or_else(|| class_method_params(ast, ann, site)),
        None if written_anywhere() => None,
        None => literal_method_params(ast, site.obj, site.method, sole),
    };
    let Some((pos_anns, tps)) = declared else {
        return;
    };
    if pos_anns
        .iter()
        .flatten()
        .any(|a| sole.names_type_param(a, &tps))
    {
        return;
    }
    let tps = (!tps.is_empty()).then_some(tps.as_slice());
    apply_user_fn_callee_hint(
        ast,
        (site.call, Some(site.anns)),
        site.args,
        site.closure_args,
        &pos_anns,
        tps,
        sinks,
    );
}

type Declared = (Vec<Option<String>>, Vec<String>);

/// `(o.m as F)(cb)` — the read is typed `F`, so the arrow takes the
/// parameter types `F` declares for its slot, as it would handed to a
/// binding of type `F`, whichever method the value turns out to hold.
pub(super) fn seed_face_params(
    ast: &Ast,
    (call, anns, args, closure_args): (ExprId, Anns<'_>, &[ExprId], &[(usize, String)]),
    face: &str,
    sinks: UserFnHintSinks<'_>,
) {
    let Some(canon) = fn_type_canon(face) else {
        return;
    };
    let Some((params, _)) = split_fn_type(&canon) else {
        return;
    };
    let pos_anns: Vec<Option<String>> = params.iter().map(|p| Some(p.to_string())).collect();
    let site = (call, Some(anns));
    apply_user_fn_callee_hint(ast, site, args, closure_args, &pos_anns, None, sinks);
}

/// `c: C` — the method `C` itself declares, unless the program writes
/// a property of that name on an object that may be a `C`.
fn class_method_params(ast: &Ast, ann: &str, site: &MethodSite<'_>) -> Option<Declared> {
    let class = class_type(ast, ann)?;
    if written_on_class(ast, site.scopes, class.name, site.method) {
        return None;
    }
    let m = class_method(ast, ann, site.method)?;
    Some((m.params, m.own_tps))
}

/// `const o: { arm: (f: F) => void } = { arm(f) { … } }` — the field's
/// own parameter spellings, when the literal supplies the method. The
/// method runs with the parameters it writes itself, so a position the
/// literal annotates (`arm(f: (x: string | number) => void)`) keeps
/// that spelling, and one past the literal's parameters has none.
fn field_fn_params(
    ast: &Ast,
    ann: &str,
    site: &MethodSite<'_>,
    sole: &SoleBindings<'_>,
) -> Option<Declared> {
    let field = field_ann_of(ast, ann, site.method)?;
    let canon = fn_type_canon(&field)?;
    let (params, _) = split_fn_type(&canon)?;
    let Expr::Ident(n) = ast.get_expr(site.obj) else {
        return None;
    };
    let decl = sole.sole(n)?;
    if decl.ann.is_none() || written(ast, Some(n), site.method) {
        return None;
    }
    let (own, tps) = literal_method(ast, decl.init?, site.method)?;
    let anns = (own.into_iter().enumerate())
        .map(|(i, a)| a.or_else(|| params.get(i).map(|p| p.to_string())))
        .collect();
    Some((anns, tps))
}

/// Does the program assign to a property named `method` (`o.m = …`,
/// `o["m"] = …`), or to the binding `obj`?
fn written(ast: &Ast, obj: Option<&str>, method: &str) -> bool {
    ast.exprs.iter().any(|e| {
        let Expr::Assign { target, .. } = e else {
            return false;
        };
        match ast.get_expr(*target) {
            Expr::Member { name, .. } => name == method,
            Expr::Index { index, .. } => {
                matches!(ast.get_expr(*index), Expr::String(s) if s.as_str() == Some(method))
            }
            Expr::Ident(n) => obj == Some(n.as_str()),
            _ => false,
        }
    })
}

/// `const o = { arm(f) { … } }` bound once — the literal's method, when
/// nothing else in the literal can supply that key.
fn literal_method_params(
    ast: &Ast,
    obj: ExprId,
    method: &str,
    sole: &SoleBindings<'_>,
) -> Option<Declared> {
    let Expr::Ident(n) = ast.get_expr(obj) else {
        return None;
    };
    let decl = sole.sole(n)?;
    if decl.ann.is_some() || written(ast, Some(n), method) {
        return None;
    }
    literal_method(ast, decl.init?, method)
}

/// The parameters of the method the object literal `lit` supplies for
/// `method`, when nothing else in the literal can supply that key.
fn literal_method(ast: &Ast, lit: ExprId, method: &str) -> Option<Declared> {
    let Expr::ObjectLit { fields } = ast.get_expr(lit) else {
        return None;
    };
    // a spread, an accessor or a computed key can supply the key too
    if fields
        .iter()
        .any(|(k, _)| k.as_wtf8().as_str().is_none_or(|s| s.starts_with("__")))
    {
        return None;
    }
    let mut hits = fields
        .iter()
        .filter(|(k, _)| k.as_wtf8().as_str() == Some(method));
    let (_, value) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    fn_decl_params(ast, &lifted_closure_name(ast, *value)?)
}

/// The user parameters of the lifted function `name`, with its type
/// parameters.
fn fn_decl_params(ast: &Ast, name: &str) -> Option<Declared> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name: n,
            params,
            type_params,
            ..
        } if n == name => Some((
            params
                .iter()
                .filter(|p| p.name != "__env" && p.name != "__this")
                .map(|p| p.type_ann.clone())
                .collect(),
            type_params.clone(),
        )),
        _ => None,
    })
}
