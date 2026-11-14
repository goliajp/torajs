use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::lexer::tokenize;
use crate::parser::parse;

fn self_named(src: &str) -> Ast {
    let tokens = tokenize(src).expect("tokenize");
    let mut ast = parse(src, &tokens).expect("parse");
    super::rewrite_class_expr_self_names(&mut ast);
    ast
}

fn class_exprs(stmts: &[Stmt], out: &mut Vec<Stmt>) {
    for s in stmts {
        match s {
            Stmt::ClassDecl { name, .. }
                if name.starts_with(crate::ast::desugar_names::CLASS_EXPR) =>
            {
                out.push(s.clone())
            }
            Stmt::Multi(b) | Stmt::Block(b) => class_exprs(b, out),
            _ => {}
        }
    }
}

/// The one lifted class expression of the program.
fn the_class_expr(ast: &Ast) -> Stmt {
    let mut found = Vec::new();
    class_exprs(&ast.stmts, &mut found);
    assert_eq!(found.len(), 1, "one class expression");
    found.pop().unwrap()
}

fn ident(ast: &Ast, e: ExprId) -> &str {
    match ast.get_expr(e) {
        Expr::Ident(n) => n,
        other => panic!("not an identifier: {other:?}"),
    }
}

fn returned(ast: &Ast, body: &[Stmt]) -> String {
    match body {
        [.., Stmt::Return(Some(e))] => ident(ast, *e).to_string(),
        _ => panic!("no return"),
    }
}

#[test]
fn heritage_closure_reads_the_class_expression_own_name() {
    let ast = self_named(
        "function later(t: any): any { return t; }\nclass K {}\nconst h = class K extends later(() => K) {};\n",
    );
    let Stmt::ClassDecl { name, parent, .. } = the_class_expr(&ast) else {
        unreachable!()
    };
    let Expr::Call { args, .. } = ast.get_expr(parent.expect("heritage")) else {
        panic!("heritage is a call")
    };
    let Expr::ArrowFn { body, .. } = ast.get_expr(args[0]) else {
        panic!("argument is an arrow")
    };
    assert_eq!(returned(&ast, body), name);
}

#[test]
fn named_class_expression_body_reads_its_own_name() {
    let ast = self_named("class K {}\nconst h = class K {\n  static f(): any { return K; }\n};\n");
    let Stmt::ClassDecl {
        name,
        static_methods,
        ..
    } = the_class_expr(&ast)
    else {
        unreachable!()
    };
    assert_eq!(returned(&ast, &static_methods[0].body), name);
}

#[test]
fn anonymous_class_expression_body_reads_the_outer_binding() {
    let ast = self_named("let h: any = class {\n  static f(): any { return h; }\n};\n");
    let Stmt::ClassDecl {
        name,
        static_methods,
        ..
    } = the_class_expr(&ast)
    else {
        unreachable!()
    };
    assert!(ast.class_expr_inferred_names.contains(&name));
    assert_eq!(crate::ast::class_display_name(&ast, &name), "h");
    assert_eq!(returned(&ast, &static_methods[0].body), "h");
}

#[test]
fn using_initializer_reads_the_class_expression_own_name() {
    let ast = self_named(
        "class K {}\nconst h = class K {\n  static f(): any { using r = K; return r; }\n};\n",
    );
    let Stmt::ClassDecl {
        name,
        static_methods,
        ..
    } = the_class_expr(&ast)
    else {
        unreachable!()
    };
    let init = static_methods[0].body.iter().find_map(|s| match s {
        Stmt::UsingDecl { init, .. } => Some(*init),
        Stmt::Multi(b) => b.iter().find_map(|s| match s {
            Stmt::UsingDecl { init, .. } => Some(*init),
            _ => None,
        }),
        _ => None,
    });
    assert_eq!(ident(&ast, init.expect("using declaration")), name);
}
