//! A method declared to return `this` answers the type of the receiver
//! it is called on, not the class that declares it: `sub.m()` through
//! an inherited `m(): this` is a `Sub` (polymorphic `this`). Desugar
//! pins the annotation to the declaring class, so the receiver's class
//! is put back here when it sits below that class.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

pub(super) fn narrow(
    checker: &Checker,
    ast: &Ast,
    callee: ExprId,
    args: &[ExprId],
    ty: Type,
) -> Type {
    if ast.this_returns.is_empty() {
        return ty;
    }
    let Expr::Ident(f) = ast.get_expr(callee) else {
        return ty;
    };
    let f = f.split("$$").next().unwrap_or(f);
    if !ast.this_returns.contains(f) {
        return ty;
    }
    let Some(recv @ Type::ClassRef(r)) = args.first().and_then(|a| checker.expr_types.get(a))
    else {
        return ty;
    };
    let (declared, nullable) = match &ty {
        Type::ClassRef(d) => (d, None),
        Type::Nullable(inner, n) => match &**inner {
            Type::ClassRef(d) => (d, Some(*n)),
            _ => return ty,
        },
        _ => return ty,
    };
    if r == declared || !below(ast, class_name(r), class_name(declared)) {
        return ty;
    }
    match nullable {
        Some(n) => Type::Nullable(Box::new(recv.clone()), n),
        None => recv.clone(),
    }
}

/// The class a reference names, without type arguments or a mono suffix.
fn class_name(c: &str) -> &str {
    let c = c.split('<').next().unwrap_or(c);
    c.split("$$").next().unwrap_or(c)
}

/// Whether `sub` is a strict descendant of `sup`.
fn below(ast: &Ast, sub: &str, sup: &str) -> bool {
    let parents = &ast.class_parents;
    std::iter::successors(parents.get(sub).cloned().flatten(), |c| {
        parents.get(c).cloned().flatten()
    })
    .take(parents.len())
    .any(|a| a == sup)
}

/// Whether a method of class `param` receives `arg`, a strict ancestor
/// of it, as its receiver: a base class body calling a method only a
/// subclass declares (`this.f()` in the base constructor) runs it on an
/// instance of that subclass.
pub(in crate::check_type_of_call) fn base_receiver(ast: &Ast, param: &Type, arg: &Type) -> bool {
    match (param, arg) {
        (Type::ClassRef(p), Type::ClassRef(a)) => below(ast, class_name(p), class_name(a)),
        _ => false,
    }
}
