//! A class's heritage type arguments under the name it has once the
//! nested classes are hoisted.
//!
//! The readers of `class_parent_type_args` look a class up by name, and
//! two classes of one name in two scopes each recorded theirs under it,
//! the second over the first. The hoist gives each its own name; the
//! arguments kept under each class's `decl_id` then go under that name.

use crate::ast::{Ast, Expr, StaticInit, Stmt};

pub(crate) fn publish(ast: &mut Ast) {
    let mut named: Vec<(String, u32)> = Vec::new();
    classes(&ast.stmts, &mut named);
    for e in &ast.exprs {
        if let Expr::ArrowFn { body, .. } = e {
            classes(body, &mut named);
        }
    }
    for (name, decl_id) in named {
        if let Some(args) = ast.decl_type_params.heritage.get(&decl_id) {
            ast.class_parent_type_args.insert(name, args.clone());
        }
    }
}

fn classes(stmts: &[Stmt], out: &mut Vec<(String, u32)>) {
    for s in stmts {
        match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => classes(std::slice::from_ref(inner), out),
            Stmt::ClassDecl {
                name,
                decl_id,
                ctor,
                methods,
                static_methods,
                static_init,
                ..
            } => {
                out.push((name.clone(), *decl_id));
                if let Some(c) = ctor {
                    classes(&c.body, out);
                }
                for m in methods.iter().chain(static_methods.iter()) {
                    classes(&m.body, out);
                }
                for si in static_init {
                    if let StaticInit::Block(v) = si {
                        classes(v, out);
                    }
                }
            }
            _ => {}
        }
        crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |inner| classes(inner, out));
    }
}
