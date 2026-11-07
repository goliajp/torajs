//! The classes a declaration file cannot name. tsc spells an instance
//! of one by its shape; the checker keeps a class's instance by name
//! only, so a type that holds one has no spelling here.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, StaticInit, Stmt};
use crate::check::Type;

/// The classes declared in `ast` other than at its top level, and not
/// also declared there: in a function body (an arrow's too), a block,
/// a class's methods, constructor or static block.
pub(super) fn nested_classes(ast: &Ast) -> HashSet<String> {
    let mut top = HashSet::new();
    let mut stack: Vec<&Stmt> = Vec::new();
    for s in &ast.stmts {
        match s {
            Stmt::ClassDecl { name, .. } => {
                top.insert(name.as_str());
            }
            Stmt::ExportDecl { inner: Some(i), .. } => {
                if let Stmt::ClassDecl { name, .. } = &**i {
                    top.insert(name.as_str());
                }
            }
            _ => {}
        }
        stack.push(s);
    }
    for e in &ast.exprs {
        if let Expr::ArrowFn { body, .. } = e {
            stack.extend(body.iter());
        }
    }
    let mut nested = HashSet::new();
    while let Some(s) = stack.pop() {
        if let Stmt::ClassDecl {
            name,
            ctor,
            methods,
            static_methods,
            static_init,
            ..
        } = s
        {
            if !top.contains(name.as_str()) {
                nested.insert(name.clone());
            }
            for m in methods.iter().chain(static_methods) {
                stack.extend(m.body.iter());
            }
            if let Some(c) = ctor {
                stack.extend(c.body.iter());
            }
            for i in static_init {
                if let StaticInit::Block(b) = i {
                    stack.extend(b.iter());
                }
            }
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    nested
}

/// Does `t` name a class `hidden` holds, at any depth?
pub(super) fn names_class(t: &Type, hidden: &dyn Fn(&str) -> bool) -> bool {
    let r = |t: &Type| names_class(t, hidden);
    match t {
        // a generic class's instance is named with its arguments
        Type::ClassRef(n) => hidden(n.split('<').next().unwrap_or(n)),
        Type::Map(a, b) | Type::Dict(a, b) => r(a) || r(b),
        Type::Array(e)
        | Type::Rest(e)
        | Type::Promise(e)
        | Type::MapIter(e)
        | Type::Nullable(e, _) => r(e),
        Type::Function(ps, ret) => ps.iter().any(r) || r(ret),
        Type::Union(ms) => ms.iter().any(r),
        Type::Struct(fields) => fields.iter().any(|(_, f)| r(f)),
        _ => false,
    }
}
