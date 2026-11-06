use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::parser::Dialect;

fn parse(src: &str) -> Result<Ast, String> {
    let tokens = crate::lexer::tokenize_as(src, false, Dialect::Ts)?;
    crate::parser::parse_program(src, &tokens, false, Dialect::Ts)
}

fn assign_of(ast: &Ast) -> (ExprId, ExprId) {
    let e = (ast.stmts.iter().rev())
        .find_map(|s| match s {
            Stmt::Expr(e) => Some(*e),
            _ => None,
        })
        .expect("an expression statement");
    match ast.get_expr(e) {
        Expr::Assign { target, value } => (*target, *value),
        other => panic!("not an assignment: {other:?}"),
    }
}

fn view_of(ast: &Ast, t: ExprId) -> Option<&str> {
    ast.asserted_targets.get(&t).map(String::as_str)
}

#[test]
fn an_assertion_writes_the_bare_name_and_records_its_type() {
    for (src, view) in [
        ("let k = 1; (k as any) = \"s\";", "any"),
        ("let k = 1; (k as unknown) = \"s\";", "unknown"),
        ("let k = 1; (k! as any) = 2;", "any"),
        ("let k = 1; (<any>k) = 2;", "any"),
        ("let k = 1; (k as number) = 2;", "number"),
    ] {
        let ast = parse(src).unwrap();
        let (t, v) = assign_of(&ast);
        assert!(
            matches!(ast.get_expr(t), Expr::Ident(n) if n == "k"),
            "{src}"
        );
        assert!(!matches!(ast.get_expr(v), Expr::As { .. }), "{src}");
        assert_eq!(view_of(&ast, t), Some(view), "{src}");
    }
}

#[test]
fn the_outermost_assertion_is_the_view() {
    for (src, view) in [
        ("let k = 1; (k as any as number) = 2;", "number"),
        ("let k = \"\"; (k as unknown as number) = 2;", "number"),
        ("let k = 1; ((k as number) as any)! = 2;", "any"),
    ] {
        let ast = parse(src).unwrap();
        let (t, _) = assign_of(&ast);
        assert!(
            matches!(ast.get_expr(t), Expr::Ident(n) if n == "k"),
            "{src}"
        );
        assert_eq!(view_of(&ast, t), Some(view), "{src}");
    }
    let ast = parse("let k: number | undefined = 1; k! = 2;").unwrap();
    assert!(ast.asserted_targets.is_empty());
}

#[test]
fn a_property_under_an_assertion_is_recorded() {
    let ast = parse("const o = { v: 1 }; (o.v as any) = 2;").unwrap();
    let (t, _) = assign_of(&ast);
    assert!(matches!(ast.get_expr(t), Expr::Member { name, .. } if name == "v"));
    assert_eq!(view_of(&ast, t), Some("any"));
}

#[test]
fn update_compound_and_pattern_targets_peel() {
    for src in [
        "let k = 1; (k as any)++;",
        "let k = 1; --(<any>k);",
        "let k = 1; (k as any) += 2;",
        "let k = 1; [k as any] = [5];",
        "let k = 1; [k as any = 0] = [];",
        "let k = 1; ({ a: k as any } = { a: 7 });",
        "let k = 1; ({ a: k as any = 0 } = { a: 7 });",
        "const o = { x: 1 }; [o.x as any] = [2];",
        "const a = { b: { c: 1 } }; (a?.b).c = 2;",
    ] {
        parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    }
}

#[test]
fn a_call_or_an_optional_chain_under_the_assertion_is_refused() {
    for src in [
        "function f() { return 1; } (f() as any) = 1;",
        "function f() { return 1; } (f() as any) += 1;",
        "function f() { return 1; } (f() as any)++;",
        "const a = { b: 1 }; (a?.b as any) = 1;",
        "const a = { b: { c: 1 } }; (a?.b.c as any) += 1;",
        "const a = { b: { c: 1 } }; a?.b.c = 1;",
        "const a = { b: { c: 1 } }; (a?.b.c) = 1;",
        "const a = { b: { c: 1 } }; a?.b.c++;",
        "const a = { b: [1] }; a?.b[0] ??= 1;",
        "const a = { b: { c: 1 } }; [a?.b.c] = [1];",
        "const a = { b: { c: 1 } }; [...a?.b.c] = [];",
        "const a = { b: { c: 1 } }; [(a?.b.c as any)] = [1];",
        "const a = { b: 1 }; [(a?.b as any)] = [1];",
        "const a = { b: 1 }; ({ x: (a?.b as any) } = { x: 1 });",
        "const a = { b: 1 }; ({ x: (a?.b as any) = 2 } = { x: 1 });",
    ] {
        assert!(parse(src).is_err(), "{src} parsed");
    }
}

#[test]
fn a_chain_through_an_optional_call_is_refused() {
    for src in [
        "const a: any = null; a?.().c = 1;",
        "const a: any = null; a?.()[0] = 1;",
        "const a: any = null; a?.().c += 1;",
        "const a: any = null; a?.().c ??= 1;",
        "const a: any = null; a?.().c++;",
        "const a: any = null; --a?.().c;",
        "const a: any = null; a?.()().c = 1;",
        "const a: any = null; [a?.().c] = [1];",
        "const a: any = null; ({ x: a?.().c } = { x: 1 });",
        "const a: any = null; (a?.().c as any) = 1;",
        "const a: any = null; for (a?.().c of [1]) {}",
        "const a: any = null; for (a?.b.c of [1]) {}",
        "const a: any = null; for (a?.b.c in { x: 1 }) {}",
        "const a: any = null; for (a?.b() of [1]) {}",
    ] {
        assert!(parse(src).is_err(), "{src} parsed");
    }
    for src in [
        "const a: any = () => ({ c: 0 }); (a?.()).c = 1;",
        "const a: any = () => [0]; (a?.())[0] += 1;",
        "const a: any = { b: () => ({ c: 0 }) }; (a?.b()).c++;",
        "const a: any = { b: () => ({ c: 0 }) }; [(a?.b()).c] = [1];",
        "const a: any = { b: {} }; for ((a?.b).c of [1]) {}",
        "const a: any = () => ({}); for ((a?.()).c of [1]) {}",
    ] {
        parse(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    }
}

#[test]
fn a_literal_under_the_assertion_is_no_pattern() {
    let ast = parse("const o = { a: 1 }; let a = 0; ({ a } as any) = o;").unwrap();
    assert!(matches!(ast.get_expr(assign_of(&ast).0), Expr::As { .. }));
}

#[test]
fn an_update_records_the_outermost_assertion() {
    for (src, view) in [
        ("let k = \"5\"; (k as any)++;", "any"),
        ("let k = \"5\"; --(<any>k);", "any"),
        ("let k = \"5\"; (k as unknown as number)--;", "number"),
    ] {
        let ast = parse(src).unwrap();
        let e = match ast.stmts.last() {
            Some(Stmt::Expr(e)) => *e,
            other => panic!("{other:?}"),
        };
        let Expr::PostIncr { target, .. } = ast.get_expr(e) else {
            panic!("{src}: not an update");
        };
        assert!(matches!(ast.get_expr(*target), Expr::Ident(n) if n == "k"));
        assert_eq!(view_of(&ast, *target), Some(view), "{src}");
    }
}
